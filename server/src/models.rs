//! CN-54: the models the owner can pick for an agent, per registered engine.
//!
//! Claude Code takes its own aliases (`claude --help`), which always point at the newest model
//! of each family. Codex keeps the models of the signed-in account in `models_cache.json`;
//! only its listed ones are offered. Antigravity can only list models once it is signed in
//! inside its sandbox, so it offers none here; the owner can still type a name.

use std::path::PathBuf;

use serde::Serialize;
use serde_json::Value;

use crate::{Studio, error::Result, model::clean_model};

/// The cache is a few hundred kilobytes; anything far bigger is not what we expect.
const CACHE_LIMIT: u64 = 4 * 1024 * 1024;
const MAX_MODELS: usize = 30;

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct ModelChoice {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct EngineModels {
    pub engine: &'static str,
    pub models: Vec<ModelChoice>,
}

const CLAUDE: &[(&str, &str)] = &[
    ("fable", "Fable (mới nhất)"),
    ("opus", "Opus"),
    ("sonnet", "Sonnet"),
    ("haiku", "Haiku (nhanh)"),
];

fn claude() -> Vec<ModelChoice> {
    CLAUDE
        .iter()
        .map(|(id, label)| ModelChoice {
            id: (*id).into(),
            label: (*label).into(),
        })
        .collect()
}

fn codex_cache() -> Option<PathBuf> {
    let home = std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".codex")))?;
    Some(home.join("models_cache.json"))
}

/// Listed models of Codex's cache, best first; only the name and label are read.
fn codex_models(cache: &str) -> Vec<ModelChoice> {
    let Ok(cache) = serde_json::from_str::<Value>(cache) else {
        return Vec::new();
    };
    let mut models: Vec<(i64, ModelChoice)> = cache
        .get("models")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|model| model.get("visibility").and_then(Value::as_str) == Some("list"))
        .filter_map(|model| {
            let id = clean_model(Some(model.get("slug")?.as_str()?.to_owned())).ok()??;
            let label = model
                .get("display_name")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|label| !label.is_empty() && label.chars().count() <= 80)
                .unwrap_or(&id)
                .to_owned();
            let priority = model
                .get("priority")
                .and_then(Value::as_i64)
                .unwrap_or(i64::MAX);
            Some((priority, ModelChoice { id, label }))
        })
        .collect();
    models.sort_by_key(|(priority, _)| *priority);
    let mut seen = std::collections::HashSet::new();
    models
        .into_iter()
        .map(|(_, model)| model)
        .filter(|model| seen.insert(model.id.clone()))
        .take(MAX_MODELS)
        .collect()
}

fn read_codex() -> Vec<ModelChoice> {
    let Some(path) = codex_cache() else {
        return Vec::new();
    };
    match std::fs::metadata(&path) {
        Ok(meta) if meta.is_file() && meta.len() <= CACHE_LIMIT => std::fs::read_to_string(&path)
            .map(|cache| codex_models(&cache))
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

impl Studio {
    pub(crate) async fn engine_models(&self) -> Result<Vec<EngineModels>> {
        let engines = self.available_engines().await?;
        let codex = if engines.contains(&"codex") {
            tokio::task::spawn_blocking(read_codex)
                .await
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let mut codex = Some(codex);
        Ok(engines
            .into_iter()
            .map(|engine| EngineModels {
                engine,
                models: match engine {
                    "claude" => claude(),
                    "codex" => codex.take().unwrap_or_default(),
                    _ => Vec::new(),
                },
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codex_lists_only_shown_models_best_first() {
        let cache = r#"{"identity":"secret","models":[
            {"slug":"b-model","display_name":"B","visibility":"list","priority":2},
            {"slug":"hidden","display_name":"H","visibility":"hide","priority":0},
            {"slug":"a-model","display_name":" ","visibility":"list","priority":1},
            {"slug":"--evil","display_name":"E","visibility":"list","priority":3},
            {"slug":"b-model","display_name":"B again","visibility":"list","priority":4}
        ]}"#;
        assert_eq!(
            codex_models(cache),
            vec![
                ModelChoice {
                    id: "a-model".into(),
                    label: "a-model".into()
                },
                ModelChoice {
                    id: "b-model".into(),
                    label: "B".into()
                },
            ]
        );
        assert!(codex_models("not json").is_empty());
    }

    #[test]
    fn claude_aliases_are_plain_model_names() {
        for model in claude() {
            assert_eq!(clean_model(Some(model.id.clone())).unwrap(), Some(model.id));
        }
    }
}
