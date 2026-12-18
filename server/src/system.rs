//! CN-53: what Studio runs with, and whether each engine can answer now.

use std::{
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use tokio::{io::AsyncReadExt, process::Command, time::timeout};
use uuid::Uuid;

use crate::{
    RunSettings, Studio,
    error::{Error, Result},
    files::private_dir,
    store::{ENGINES, now},
};

const OUTPUT_LIMIT: u64 = 128 * 1024;
/// The CLI gives the engine 15 seconds; the rest covers start-up.
const CHECK_LIMIT: Duration = Duration::from_secs(40);
const STATUS_LIMIT: Duration = Duration::from_secs(20);
/// The time limit of a chat reply the owner may set, in seconds.
const MIN_TIMEOUT: u64 = 30;
const MAX_TIMEOUT: u64 = 3600;
/// Studio always isolates agents with Bubblewrap: CN-56 and Antigravity's terms rely on it.
const SANDBOX: &str = "bubblewrap";

#[derive(Debug, Serialize)]
pub struct SystemInfo {
    pub agent_ctl: String,
    pub engines_config: String,
    /// Sandbox the CLI opens for every engine, as its configuration says.
    pub sandbox: Option<String>,
    /// Time limit of one chat reply; a document step gets three times this.
    pub timeout_seconds: u64,
    pub min_timeout_seconds: u64,
    pub max_timeout_seconds: u64,
    /// The sandbox every run uses; the owner cannot turn it off.
    pub run_sandbox: &'static str,
    pub engines: Vec<&'static str>,
}

/// What the owner changes on the Hệ thống screen (CN-53).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditSystem {
    pub agent_ctl: String,
    pub timeout_seconds: u64,
}

#[derive(Debug, Serialize)]
pub struct EngineCheck {
    pub engine: String,
    pub ready: bool,
    pub detail: String,
    pub seconds: f64,
}

/// Output of a short command, cut at [`OUTPUT_LIMIT`]; `None` when it ran out of time.
async fn output(mut command: Command, limit: Duration) -> Result<Option<(bool, String)>> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let stdout = child.stdout.take().expect("piped stdout");
    let stderr = child.stderr.take().expect("piped stderr");
    let finished = timeout(limit, async {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let (mut stdout, mut stderr) = (stdout.take(OUTPUT_LIMIT), stderr.take(OUTPUT_LIMIT));
        let (read_out, read_err) =
            tokio::join!(stdout.read_to_end(&mut out), stderr.read_to_end(&mut err));
        read_out?;
        read_err?;
        let status = child.wait().await?;
        out.extend_from_slice(&err);
        Ok::<_, std::io::Error>((status.success(), String::from_utf8_lossy(&out).into_owned()))
    })
    .await;
    match finished {
        Ok(result) => Ok(Some(result?)),
        Err(_) => Ok(None),
    }
}

fn setting(db: &Connection, key: &str) -> Result<Option<String>> {
    Ok(db
        .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
            row.get(0)
        })
        .optional()?)
}

fn save_setting(db: &Connection, key: &str, value: &str) -> Result<()> {
    db.execute(
        "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![key, value, now()],
    )?;
    Ok(())
}

/// An `agent-ctl` path Studio may run: absolute, an executable file, outside Studio's data.
fn checked_binary(path: &str, data_dir: &Path) -> Result<PathBuf> {
    let path = Path::new(path.trim());
    if !path.is_absolute() {
        return Err(Error::invalid(
            "Đường dẫn agent-ctl cần đầy đủ, bắt đầu bằng /.",
        ));
    }
    let path = path
        .canonicalize()
        .map_err(|_| Error::invalid("Không tìm thấy tệp ở đường dẫn này."))?;
    let executable = std::fs::metadata(&path)
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0);
    if !executable || path.starts_with(data_dir) {
        return Err(Error::invalid("Tệp ở đường dẫn này không chạy được."));
    }
    Ok(path)
}

impl Studio {
    /// What runs use now (CN-53).
    pub(crate) fn run_settings(&self) -> RunSettings {
        self.0.run_settings.read().expect("settings lock").clone()
    }

    /// Takes over what the owner saved, when Studio starts. A saved path that is gone keeps
    /// the one Studio started with.
    pub(crate) fn load_settings(&self, db: &Connection) -> Result<()> {
        let mut settings = self.0.run_settings.write().expect("settings lock");
        if let Some(path) = setting(db, "agent_ctl")?
            && let Ok(path) = checked_binary(&path, &self.0.config.data_dir)
        {
            settings.agent_ctl = path;
        }
        if let Some(seconds) = setting(db, "timeout_seconds")?.and_then(|s| s.parse().ok())
            && (MIN_TIMEOUT..=MAX_TIMEOUT).contains(&seconds)
        {
            settings.timeout = Duration::from_secs(seconds);
        }
        Ok(())
    }

    async fn listing_of(&self, agent_ctl: &Path) -> Result<String> {
        let mut command = Command::new(agent_ctl);
        command
            .arg("engines")
            .arg("--engines-config")
            .arg(&self.0.config.engines_config);
        match output(command, Duration::from_secs(10)).await? {
            Some((true, listing)) if listing.len() < OUTPUT_LIMIT as usize => Ok(listing),
            _ => Err(Error::Internal(anyhow::anyhow!(
                "Không liệt kê được engine của Studio."
            ))),
        }
    }

    pub(crate) async fn engine_listing(&self) -> Result<String> {
        self.listing_of(&self.run_settings().agent_ctl).await
    }

    pub(crate) async fn system_info(&self) -> Result<SystemInfo> {
        let listing = self.engine_listing().await?;
        let config = &self.0.config;
        let settings = self.run_settings();
        Ok(SystemInfo {
            agent_ctl: settings.agent_ctl.display().to_string(),
            engines_config: config.engines_config.display().to_string(),
            sandbox: listing
                .lines()
                .find_map(|line| line.split_once("Configured Sandbox:"))
                .map(|(_, value)| value.trim().to_owned())
                .filter(|value| !value.is_empty()),
            timeout_seconds: settings.timeout.as_secs(),
            min_timeout_seconds: MIN_TIMEOUT,
            max_timeout_seconds: MAX_TIMEOUT,
            run_sandbox: SANDBOX,
            engines: registered(&listing),
        })
    }

    /// Changes the `agent-ctl` path and the time limit of later runs. A new path must list
    /// at least one engine of Studio's configuration before it is kept.
    pub(crate) async fn edit_system(&self, edit: EditSystem) -> Result<SystemInfo> {
        if !(MIN_TIMEOUT..=MAX_TIMEOUT).contains(&edit.timeout_seconds) {
            return Err(Error::invalid(format!(
                "Giới hạn mỗi lượt từ {MIN_TIMEOUT} đến {MAX_TIMEOUT} giây."
            )));
        }
        let path = checked_binary(&edit.agent_ctl, &self.0.config.data_dir)?;
        if path != self.run_settings().agent_ctl {
            let listing = self.listing_of(&path).await.map_err(|_| {
                Error::invalid(
                    "Chương trình này không liệt kê được engine, có lẽ không phải agent-ctl.",
                )
            })?;
            if registered(&listing).is_empty() {
                return Err(Error::invalid(
                    "Chương trình này không thấy engine nào trong cấu hình của Studio.",
                ));
            }
        }
        let timeout = Duration::from_secs(edit.timeout_seconds);
        let saved = path.clone();
        self.blocking(move |studio| {
            let mut db = studio.db()?;
            let txn = db.transaction()?;
            save_setting(&txn, "agent_ctl", &saved.display().to_string())?;
            save_setting(&txn, "timeout_seconds", &edit.timeout_seconds.to_string())?;
            txn.commit()?;
            Ok(())
        })
        .await?;
        *self.0.run_settings.write().expect("settings lock") = RunSettings {
            agent_ctl: path,
            timeout,
        };
        self.system_info().await
    }

    /// Asks one engine for a one-line answer (Antigravity: only its login status).
    /// One check at a time, so a double click does not pay twice.
    pub(crate) async fn check_engine(&self, engine: &str) -> Result<EngineCheck> {
        let engine = ENGINES
            .iter()
            .copied()
            .find(|known| *known == engine)
            .ok_or(Error::NotFound)?;
        let _turn = self
            .0
            .engine_check
            .try_lock()
            .map_err(|_| Error::Conflict("Đang kiểm tra một engine khác, đợi chút nhé."))?;
        if !registered(&self.engine_listing().await?).contains(&engine) {
            return Ok(EngineCheck {
                engine: engine.into(),
                ready: false,
                detail: "Engine này chưa được khai báo trong cấu hình Studio.".into(),
                seconds: 0.0,
            });
        }
        let config = &self.0.config;
        let started = std::time::Instant::now();
        let outcome = if engine == "antigravity" {
            // Studio never sends Antigravity a raw prompt outside a case run.
            let mut command = Command::new(&config.antigravity_status);
            command.arg("--status");
            output(command, STATUS_LIMIT).await?
        } else {
            // An empty folder, so the engine sees nothing of Studio or a case.
            let scratch = config
                .data_dir
                .join("checks")
                .join(Uuid::new_v4().to_string());
            private_dir(scratch.parent().expect("checks dir"))?;
            private_dir(&scratch)?;
            let mut command = Command::new(&self.run_settings().agent_ctl);
            command
                .arg("engines")
                .arg("--engines-config")
                .arg(&config.engines_config)
                .arg("--workspace")
                .arg(&scratch)
                .arg("--test")
                .arg(engine)
                .current_dir(&scratch);
            let result = output(command, CHECK_LIMIT).await;
            let _ = std::fs::remove_dir_all(&scratch);
            result?
        };
        let seconds = (started.elapsed().as_secs_f64() * 10.0).round() / 10.0;
        let (ready, detail) = match outcome {
            None => (false, "Engine không trả lời kịp thời gian chờ.".to_owned()),
            Some((true, _)) if engine == "antigravity" => (true, "Đã đăng nhập.".to_owned()),
            Some((true, _)) => (true, "Engine đã trả lời câu thử.".to_owned()),
            Some((false, _)) if engine == "antigravity" => (
                false,
                format!(
                    "Chưa đăng nhập Antigravity cho Studio. Chạy `{}` trong terminal để đăng nhập.",
                    config.antigravity_status.display()
                ),
            ),
            Some((false, text)) => (false, self.0.redaction.mask(&reason(&text))),
        };
        Ok(EngineCheck {
            engine: engine.into(),
            ready,
            detail,
            seconds,
        })
    }
}

fn registered(listing: &str) -> Vec<&'static str> {
    let found = listing
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("• ["))
        .filter_map(|line| line.split_once("] (kind: ").map(|(id, _)| id))
        .collect::<std::collections::HashSet<_>>();
    ENGINES
        .iter()
        .copied()
        .filter(|engine| found.contains(engine))
        .collect()
}

/// The CLI ends a failed check with `Error: …`; keep that line, short.
fn reason(text: &str) -> String {
    let line = text
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| line.starts_with("Error:"))
        .or_else(|| {
            text.lines()
                .rev()
                .map(str::trim)
                .find(|line| !line.is_empty())
        })
        .unwrap_or("Engine báo lỗi mà không kèm lý do.");
    let line = line.strip_prefix("Error:").unwrap_or(line).trim();
    let mut short: String = line.chars().take(300).collect();
    if short.len() < line.len() {
        short.push('…');
    }
    format!("Engine chưa sẵn sàng: {short}")
}
