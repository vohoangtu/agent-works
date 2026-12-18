use std::{path::Path, sync::OnceLock, time::Duration};

use regex::Regex;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::{
    Studio,
    error::{Error, Result},
};

const LINE_LIMIT: usize = 8192;
const LOG_LIMIT: usize = 256 * 1024;
const MAX_RECORDS: i64 = 4000;
pub(crate) const PAGE_SIZE: usize = 128;

pub(crate) struct Redaction {
    literals: Vec<String>,
}

#[derive(Default, Deserialize)]
struct SecretConfig {
    #[serde(default)]
    security: Security,
}

#[derive(Default, Deserialize)]
struct Security {
    #[serde(default)]
    redact_secrets: Vec<String>,
}

impl Redaction {
    pub(crate) fn new(token: &str, studio_config: &Path) -> Result<Self> {
        let mut literals = vec![token.to_owned()];
        if let Some(home) = std::env::var_os("HOME") {
            let global = std::path::PathBuf::from(home).join(".tuzygent/engines.toml");
            if let Ok(content) = std::fs::read_to_string(global)
                && let Ok(config) = toml::from_str::<SecretConfig>(&content)
            {
                literals.extend(config.security.redact_secrets);
            }
        }
        let config: SecretConfig = toml::from_str(&std::fs::read_to_string(studio_config)?)
            .map_err(|_| Error::invalid("Cấu hình engine Studio không phải TOML hợp lệ."))?;
        literals.extend(config.security.redact_secrets);
        literals.extend(std::env::vars_os().filter_map(|(name, value)| {
            let name = name.to_str()?.to_ascii_uppercase();
            let secret = [
                "_KEY",
                "TOKEN",
                "PASSWORD",
                "SECRET",
                "PASSPHRASE",
                "AUTHORIZATION",
            ]
            .iter()
            .any(|part| name.contains(part));
            secret.then(|| value.into_string().ok()).flatten()
        }));
        let mut literals = literals
            .iter()
            .flat_map(|secret| secret.lines())
            .filter(|part| !part.trim().is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>();
        literals.sort_unstable_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
        literals.dedup();
        Ok(Self { literals })
    }

    pub(crate) fn mask(&self, message: &str) -> String {
        static ANSI: OnceLock<Regex> = OnceLock::new();
        static CREDENTIAL: OnceLock<Regex> = OnceLock::new();
        static KEY_SHAPES: OnceLock<Regex> = OnceLock::new();
        let ansi = ANSI.get_or_init(|| Regex::new(r"\x1b\[[0-?]*[ -/]*[@-~]").expect("ANSI regex"));
        let credential = CREDENTIAL.get_or_init(|| Regex::new(
            r#"(?i)(?:["']?(?:[\w.-]*(?:api[-_]?key|private[-_]?key|access[-_]?token|refresh[-_]?token|password|passphrase|secret|token)|authorization)["']?\s*[:=]\s*|bearer\s+)(?:"[^"]*"|'[^']*'|(?:bearer\s+)?[^\s,;]+)"#
        ).expect("credential regex"));
        let key_shapes = KEY_SHAPES.get_or_init(|| Regex::new(
            r"(?i)\b(?:sk-[\w-]{12,}|AIza[\w-]{20,}|gh[pousr]_[\w]{15,}|github_pat_[\w]{16,}|xox[baprs]-[\w-]{12,})\b"
        ).expect("key regex"));
        let mut clean: String = ansi
            .replace_all(message, "")
            .chars()
            .filter(|ch| !ch.is_control() || *ch == '\t')
            .collect();
        for literal in &self.literals {
            if clean.contains(literal) {
                clean = clean.replace(literal, "[đã che]");
            }
        }
        key_shapes
            .replace_all(&credential.replace_all(&clean, "[đã che]"), "[đã che]")
            .into_owned()
    }

    /// Masks secrets in text shown to the owner (documents, chat, previews).
    /// Unlike [`Self::mask`] it keeps line breaks and ordinary prose: it hides
    /// known secret values, well-known key shapes and the value of a
    /// `password: …` style assignment only when that value looks like a key.
    pub(crate) fn mask_text(&self, text: &str) -> String {
        static ASSIGNMENT: OnceLock<Regex> = OnceLock::new();
        static KEY_SHAPES: OnceLock<Regex> = OnceLock::new();
        let assignment = ASSIGNMENT.get_or_init(|| Regex::new(
            r#"(?i)((?:[\w.-]*(?:api[-_]?key|private[-_]?key|access[-_]?token|refresh[-_]?token|password|passphrase|secret|token)|authorization)["']?\s*[:=]\s*["']?|bearer\s+)([^\s"',;`]+)"#
        ).expect("assignment regex"));
        let key_shapes = KEY_SHAPES.get_or_init(|| Regex::new(
            r"(?i)\b(?:sk-[\w-]{12,}|AIza[\w-]{20,}|gh[pousr]_[\w]{15,}|github_pat_[\w]{16,}|xox[baprs]-[\w-]{12,})\b"
        ).expect("key regex"));
        let mut clean = text.to_owned();
        // Short values (e.g. `MY_TOKEN=1`) would mangle normal words.
        for literal in self
            .literals
            .iter()
            .filter(|value| value.chars().count() >= 8)
        {
            if clean.contains(literal.as_str()) {
                clean = clean.replace(literal.as_str(), "[đã che]");
            }
        }
        let clean = key_shapes.replace_all(&clean, "[đã che]");
        assignment
            .replace_all(&clean, |found: &regex::Captures| {
                let value = &found[2];
                let looks_like_key = value.chars().count() >= 8
                    && value.chars().any(|ch| ch.is_ascii_digit())
                    && value.chars().all(|ch| ch.is_ascii_graphic());
                if looks_like_key {
                    format!("{}[đã che]", &found[1])
                } else {
                    found[0].to_owned()
                }
            })
            .into_owned()
    }

    /// Applies [`Self::mask_text`] to every string inside a JSON response.
    pub(crate) fn mask_json(&self, value: &mut serde_json::Value) {
        match value {
            serde_json::Value::String(text) => {
                let masked = self.mask_text(text);
                if masked != *text {
                    *text = masked;
                }
            }
            serde_json::Value::Array(items) => {
                items.iter_mut().for_each(|item| self.mask_json(item))
            }
            serde_json::Value::Object(map) => {
                map.values_mut().for_each(|item| self.mask_json(item))
            }
            _ => {}
        }
    }
}

pub(crate) struct LogLine {
    stream: &'static str,
    text: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct LogItem {
    pub(crate) seq: i64,
    stream: String,
    text: String,
}

#[derive(Deserialize)]
struct CliSummary {
    status: String,
    exit_code: i32,
    error: Option<String>,
}

#[derive(Clone, Copy)]
pub(crate) enum ProviderStop {
    Quota,
    Login,
    Unknown,
}

fn provider_stop(summary: CliSummary) -> Option<ProviderStop> {
    if summary.exit_code != 69 || summary.status != "auth_or_quota" {
        return None;
    }
    let message = summary.error.unwrap_or_default().to_lowercase();
    let includes = |markers: &[&str]| markers.iter().any(|marker| message.contains(marker));
    Some(
        if includes(&[
            "not signed in",
            "sign in",
            "log in",
            "login required",
            "not logged in",
            "unauthorized",
            "invalid api key",
            "invalid_api_key",
            "http 401",
            "status 401",
            "403 forbidden",
        ]) {
            ProviderStop::Login
        } else if includes(&[
            "quota",
            "rate limit",
            "rate_limit",
            "resource_exhausted",
            "429",
            "usage limit",
            "hit your limit",
            "out of credits",
            "credit balance",
            "capacity exhausted",
        ]) {
            ProviderStop::Quota
        } else {
            ProviderStop::Unknown
        },
    )
}

impl Studio {
    pub(crate) async fn collect_log(
        &self,
        source: impl AsyncRead + Unpin,
        stream: &'static str,
        send: mpsc::Sender<LogLine>,
    ) -> std::io::Result<Option<ProviderStop>> {
        let mut reader = BufReader::new(source);
        let mut bytes = Vec::new();
        let mut oversized = false;
        let mut provider = None;
        let mut private_key = false;
        loop {
            let buffer = reader.fill_buf().await?;
            let eof = buffer.is_empty();
            let newline = buffer.iter().position(|byte| *byte == b'\n');
            let count = newline.unwrap_or(buffer.len());
            if bytes.len() + count > LINE_LIMIT {
                oversized = true;
            }
            if !oversized {
                bytes.extend_from_slice(&buffer[..count]);
            }
            reader.consume(count + usize::from(newline.is_some()));
            if eof || newline.is_some() {
                if oversized {
                    let _ = send
                        .send(LogLine {
                            stream: "studio",
                            text: "Đã bỏ một dòng log vượt giới hạn.".into(),
                        })
                        .await;
                } else if !bytes.is_empty() {
                    let text = String::from_utf8_lossy(&bytes);
                    if stream == "stdout"
                        && let Some(summary) = text.strip_prefix("TUZYGENT_RUN_SUMMARY ")
                    {
                        provider = serde_json::from_str(summary).ok().and_then(provider_stop);
                        // The summary contains provider diagnostics and is for Studio only.
                        bytes.clear();
                        if eof {
                            break;
                        }
                        continue;
                    }
                    let clean = if text.contains("-----BEGIN ") && text.contains("PRIVATE KEY-----")
                    {
                        private_key = !text.contains("-----END ");
                        Some("[đã che khóa riêng]".to_owned())
                    } else if private_key {
                        private_key =
                            !(text.contains("-----END ") && text.contains("PRIVATE KEY-----"));
                        None
                    } else {
                        Some(self.0.redaction.mask(&text))
                    };
                    if let Some(text) = clean {
                        let _ = send.send(LogLine { stream, text }).await;
                    }
                }
                bytes.clear();
                oversized = false;
            }
            if eof {
                break;
            }
        }
        Ok(provider)
    }

    pub(crate) async fn save_log(&self, id: Uuid, mut rx: mpsc::Receiver<LogLine>) -> Result<()> {
        let mut seq = 0;
        let mut size = 0;
        let mut capped = false;
        let mut pending = Vec::new();
        while rx.recv_many(&mut pending, 64).await > 0 {
            if capped {
                pending.clear();
                continue;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
            while pending.len() < 64 {
                match rx.try_recv() {
                    Ok(line) => pending.push(line),
                    Err(_) => break,
                }
            }
            let mut batch = Vec::new();
            for line in pending.drain(..) {
                seq += 1;
                size += line.text.len();
                if size > LOG_LIMIT || seq > MAX_RECORDS {
                    batch.push((
                        seq,
                        LogLine {
                            stream: "studio",
                            text: "Đã đạt giới hạn log của lượt chạy.".into(),
                        },
                    ));
                    capped = true;
                    break;
                }
                batch.push((seq, line));
            }
            self.blocking(move |studio| {
                let mut db = studio.db()?;
                let txn = db.transaction()?;
                {
                    let mut stmt = txn.prepare("INSERT INTO run_logs VALUES (?1, ?2, ?3, ?4)")?;
                    for (seq, line) in batch {
                        stmt.execute(params![id, seq, line.stream, line.text])?;
                    }
                }
                txn.commit()?;
                Ok(())
            })
            .await?;
            self.notify_events();
        }
        Ok(())
    }
}

pub(crate) fn read_logs(db: &Connection, run_id: Uuid, after: i64) -> Result<Vec<LogItem>> {
    let mut stmt = db.prepare(
        "SELECT seq, stream, text FROM run_logs WHERE run_id = ?1 AND seq > ?2 ORDER BY seq LIMIT ?3",
    )?;
    let rows = stmt.query_map(params![run_id, after, PAGE_SIZE], |row| {
        Ok(LogItem {
            seq: row.get(0)?,
            stream: row.get(1)?,
            text: row.get(2)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

#[cfg(test)]
mod tests {
    use super::Redaction;

    fn redaction() -> Redaction {
        Redaction {
            literals: vec!["studio-access-token-123".into(), "abc".into()],
        }
    }

    #[test]
    fn display_masking_keeps_prose_and_lines() {
        let text = "# Kế hoạch\n\nMã: studio-access-token-123\npassword: hunter2024\nkhóa sk-abcdefghijklmnop12\nToken: được cấp khi đăng nhập\nabc vẫn giữ nguyên";
        let masked = redaction().mask_text(text);
        assert_eq!(
            masked,
            "# Kế hoạch\n\nMã: [đã che]\npassword: [đã che]\nkhóa [đã che]\nToken: được cấp khi đăng nhập\nabc vẫn giữ nguyên"
        );
    }

    #[test]
    fn json_masking_reaches_nested_strings() {
        let mut value = serde_json::json!({
            "id": "6f0d1a3e-0000-4000-8000-000000000000",
            "items": [{ "content": "Authorization: Bearer ghp_abcdefghijklmnopqrstu1" }]
        });
        redaction().mask_json(&mut value);
        assert_eq!(value["id"], "6f0d1a3e-0000-4000-8000-000000000000");
        assert_eq!(
            value["items"][0]["content"],
            "Authorization: Bearer [đã che]"
        );
    }
}
