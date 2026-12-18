mod api;
mod auth;
mod conversation;
mod error;
mod files;
mod inputs;
mod lessons;
mod logs;
mod markdown;
mod model;
mod models;
mod process;
mod requirements;
mod review;
mod runner;
mod runs;
mod store;
mod system;
mod teams;
mod templates;
mod web;
mod workflow;

use std::{
    fs::{File, OpenOptions},
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
    sync::Arc,
    time::Duration,
};

use files::{atomic_write, secure_data_dir};
use uuid::Uuid;

pub use api::router;
pub use error::{Error, Result};
pub use runs::{RunRequest, RunStatus, RunSummary};
pub use web::with_web;
pub use workflow::{Step, Task};

#[derive(Debug)]
pub struct Config {
    pub data_dir: PathBuf,
    pub attachment_root: PathBuf,
    pub agent_ctl: PathBuf,
    pub engines_config: PathBuf,
    pub antigravity_status: PathBuf,
    pub timeout: Duration,
    /// How often a document the reviewer turns down is rewritten before the owner is asked.
    pub review_fixes: u32,
    pub port: u16,
}

#[derive(Clone)]
pub struct Studio(Arc<State>);

/// The settings of `agent-ctl` runs the owner may change while Studio runs (CN-53).
#[derive(Clone, Debug)]
pub(crate) struct RunSettings {
    pub agent_ctl: PathBuf,
    /// Time limit of one chat reply; a document step gets three times this.
    pub timeout: Duration,
}

struct State {
    config: Config,
    protected: Vec<PathBuf>,
    token: String,
    instance_id: Uuid,
    boot_id: Uuid,
    run_changes: tokio::sync::watch::Sender<u64>,
    event_changes: tokio::sync::watch::Sender<u64>,
    redaction: logs::Redaction,
    /// One engine readiness check at a time (CN-53).
    engine_check: tokio::sync::Mutex<()>,
    /// What runs use now: the start configuration, or what the owner changed since (CN-53).
    run_settings: std::sync::RwLock<RunSettings>,
    failures: auth::Failures,
    lock: File,
}

impl Drop for State {
    fn drop(&mut self) {
        // A concurrently spawning child can share the descriptor until exec.
        // Release the advisory lock when Studio closes, even in that interval.
        let _ = self.lock.unlock();
    }
}

impl Studio {
    pub fn open(mut config: Config) -> Result<Self> {
        if config.port == 0 || config.timeout < Duration::from_secs(1) {
            return Err(Error::invalid(
                "Cổng và thời gian chờ Studio phải lớn hơn 0.",
            ));
        }
        config.data_dir = secure_data_dir(&config.data_dir)?;
        config.attachment_root = config.attachment_root.canonicalize()?;
        config.agent_ctl = config.agent_ctl.canonicalize()?;
        config.engines_config = config.engines_config.canonicalize()?;
        config.antigravity_status = config.antigravity_status.canonicalize()?;
        if !config.attachment_root.is_dir()
            || [
                &config.agent_ctl,
                &config.engines_config,
                &config.antigravity_status,
            ]
            .into_iter()
            .any(|path| !path.is_file() || path.starts_with(config.data_dir.join("workspaces")))
        {
            return Err(Error::invalid("Cấu hình đường dẫn Studio không hợp lệ."));
        }

        let lock = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(config.data_dir.join("studio.lock"))?;
        lock.try_lock()
            .map_err(|_| Error::Conflict("Studio đã dùng thư mục dữ liệu này."))?;
        let token_path = config.data_dir.join("access-token");
        if !token_path.exists() {
            let token = format!("{}{}\n", Uuid::new_v4().simple(), Uuid::new_v4().simple());
            atomic_write(&token_path, token.as_bytes())?;
        }
        let token = std::fs::read_to_string(token_path)?.trim().to_owned();
        if token.len() != 64 || !token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(Error::invalid("Mã truy cập Studio không hợp lệ."));
        }

        let mut protected = vec![config.data_dir.clone(), config.engines_config.clone()];
        if let Some(home) = std::env::var_os("HOME") {
            let home = PathBuf::from(home);
            protected.extend(
                [
                    ".ssh",
                    ".gnupg",
                    ".tuzygent",
                    ".gemini",
                    ".config",
                    ".codex",
                    ".claude",
                    ".local",
                    ".password-store",
                ]
                .map(|directory| home.join(directory)),
            );
        }
        let redaction = logs::Redaction::new(&token, &config.engines_config)?;
        let boot_id =
            Uuid::parse_str(std::fs::read_to_string("/proc/sys/kernel/random/boot_id")?.trim())
                .map_err(|error| Error::Internal(error.into()))?;
        let run_settings = RunSettings {
            agent_ctl: config.agent_ctl.clone(),
            timeout: config.timeout,
        };
        let studio = Self(Arc::new(State {
            config,
            protected,
            token,
            instance_id: Uuid::new_v4(),
            boot_id,
            run_changes: tokio::sync::watch::channel(0).0,
            event_changes: tokio::sync::watch::channel(0).0,
            redaction,
            engine_check: tokio::sync::Mutex::new(()),
            run_settings: std::sync::RwLock::new(run_settings),
            failures: auth::Failures::default(),
            lock,
        }));
        studio.initialize()?;
        Ok(studio)
    }

    async fn blocking<T: Send + 'static>(
        &self,
        operation: impl FnOnce(Studio) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let studio = self.clone();
        tokio::task::spawn_blocking(move || operation(studio)).await?
    }
}
