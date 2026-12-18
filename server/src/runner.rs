use std::{
    ffi::{OsStr, OsString},
    os::unix::process::ExitStatusExt,
    path::{Path, PathBuf},
    time::Duration,
};

use tokio::{
    sync::mpsc,
    time::{Instant, timeout_at},
};

use crate::{
    Studio,
    conversation::context_dir,
    error::Result,
    files::{atomic_write, open_dir, private_dir, read_text_at},
    logs::ProviderStop,
    process::RunProcess,
    runs::{RunStatus, RunWork},
};

/// A whole document takes longer to write than one chat reply.
const STEP_TIMEOUT_FACTOR: u32 = 3;

impl Studio {
    pub(crate) async fn available_engines(&self) -> Result<Vec<&'static str>> {
        Ok(self.system_info().await?.engines)
    }

    pub(crate) async fn run_cli(&self, work: RunWork) -> Result<(RunStatus, Option<i32>)> {
        let config = &self.0.config;
        let settings = self.run_settings();
        let RunWork {
            id,
            request,
            agent,
            inputs,
            context,
            lessons,
        } = work;
        let workspace = self.workspace(request.case_id);
        let output = PathBuf::from("outputs").join(id.to_string());
        let persona_dir = config.data_dir.join("runs").join(id.to_string());
        let work_dir = workspace.clone();
        let output_dir = output.clone();
        let snapshot_dir = persona_dir.clone();
        let engine = agent.engine.clone();
        let model = agent.model.clone();
        let agent_id = agent.id;
        let snapshot = context_dir(id);
        let goal_context = (!context.is_empty()).then(|| snapshot.clone());
        let mounts = self
            .blocking(move |studio| {
                open_dir(&work_dir.join("inputs"))?;
                open_dir(&work_dir.join("outputs"))?;
                std::fs::create_dir(work_dir.join(&output_dir))?;
                open_dir(&work_dir.join("conversation"))?;
                for (name, contents) in context {
                    atomic_write(&work_dir.join(&snapshot).join(name), contents.as_bytes())?;
                }
                private_dir(&snapshot_dir)?;
                atomic_write(
                    &snapshot_dir.join("profile.json"),
                    &serde_json::to_vec_pretty(&agent.persona.cli_profile(&agent, &lessons))?,
                )?;
                inputs
                    .into_iter()
                    .filter(|input| input.source.is_some())
                    .map(|input| {
                        let target = work_dir.join(input.relative_path());
                        open_dir(&target)?;
                        let source = Path::new(input.source.as_deref().expect("attachment source"));
                        Ok((studio.open_attachment(source)?, target))
                    })
                    .collect::<Result<Vec<_>>>()
            })
            .await?;

        let mut goal = format!(
            "{}\n\nGhi các tệp đầu ra sau, dùng đường dẫn tương đối tính từ workspace:\n{}",
            request.goal,
            request
                .output_files
                .iter()
                .map(|name| format!("- {}", output.join(name).display()))
                .collect::<Vec<_>>()
                .join("\n"),
        );
        if let Some(dir) = goal_context {
            goal.push_str(&format!("\n\nThư mục ảnh chụp chỉ đọc: {}", dir.display()));
        }
        let id_arg = agent_id.to_string();
        let limit = match request.task {
            Some(_) => settings.timeout * STEP_TIMEOUT_FACTOR,
            None => settings.timeout,
        };
        let timeout_arg = limit.as_secs().to_string();
        let mut args = [
            "run",
            "--agent-id",
            &id_arg,
            "--goal",
            &goal,
            "--engine",
            &engine,
            "--sandbox",
            "bubblewrap",
            "--single-step",
            "--max-retries",
            "0",
            "--readonly-path",
            "inputs",
            "--readonly-path",
            "conversation",
            "--summary-json",
            "--timeout",
            &timeout_arg,
        ]
        .map(OsString::from)
        .to_vec();
        if let Some(model) = &model {
            args.extend([OsString::from("--model"), OsString::from(model)]);
        }
        for (flag, argument) in [
            ("--workspace", &workspace),
            ("--persona-path", &persona_dir),
            ("--engines-config", &config.engines_config),
        ] {
            args.extend([OsStr::new(flag).to_owned(), argument.as_os_str().to_owned()]);
        }
        for name in &request.output_files {
            args.extend([
                OsString::from("--verify"),
                OsString::from(format!("file: {}", output.join(name).display())),
            ]);
        }

        let deadline = Instant::now() + limit;
        let mut process = match RunProcess::spawn(
            &settings.agent_ctl,
            args,
            &workspace,
            mounts,
            (engine == "antigravity").then_some(config.antigravity_status.as_path()),
            settings.timeout.min(Duration::from_secs(10)),
        )
        .await
        {
            Ok(process) => process,
            Err(error) if error.kind() == std::io::ErrorKind::TimedOut => {
                return Ok((RunStatus::TimedOut, None));
            }
            Err(error) => return Err(error.into()),
        };
        let identity = crate::process::ProcessIdentity {
            pid: process.identity.pid,
            start: process.identity.start.clone(),
        };
        match self
            .blocking(move |studio| studio.record_process(id, &identity))
            .await
        {
            Ok(true) => {}
            Ok(false) => {
                process.stop().await?;
                return Ok((RunStatus::Cancelled, None));
            }
            Err(error) => {
                process.stop().await?;
                return Err(error);
            }
        }

        let (send, receive) = mpsc::channel(128);
        let out = process.child.stdout.take().expect("piped stdout");
        let err = process.child.stderr.take().expect("piped stderr");
        let reader = self.clone();
        let stderr_sender = send.clone();
        let stdout = tokio::spawn(async move { reader.collect_log(out, "stdout", send).await });
        let reader = self.clone();
        let stderr =
            tokio::spawn(async move { reader.collect_log(err, "stderr", stderr_sender).await });
        let writer = self.clone();
        let logs = tokio::spawn(async move { writer.save_log(id, receive).await });

        let exit = match process.release().await {
            Ok(()) => tokio::select! {
                exit = timeout_at(deadline, process.child.wait()) => {
                    match exit {
                        Ok(status) => Ok(Some(status?)),
                        Err(_) => {
                            process.stop().await?;
                            Ok(None)
                        }
                    }
                }
                cancelled = self.wait_cancellation(request.case_id, id) => {
                    process.stop().await?;
                    cancelled.map(|_| None)
                }
            },
            Err(error) => {
                process.stop().await?;
                Err(error.into())
            }
        };
        let provider = stdout.await??;
        stderr.await??;
        logs.await??;
        let Some(exit) = exit? else {
            return Ok((RunStatus::TimedOut, None));
        };
        let code = exit
            .code()
            .or_else(|| exit.signal().map(|signal| 128 + signal));
        let status = match code {
            Some(0) => {
                let valid = self
                    .blocking(move |_| {
                        let dir = open_dir(&workspace)?;
                        Ok(request
                            .output_files
                            .iter()
                            .all(|name| read_text_at(&dir, &output.join(name)).is_ok()))
                    })
                    .await?;
                if valid {
                    RunStatus::Succeeded
                } else {
                    RunStatus::Failed
                }
            }
            Some(69) => match provider {
                Some(ProviderStop::Quota) => RunStatus::QuotaExhausted,
                Some(ProviderStop::Login) => RunStatus::NeedsLogin,
                _ => RunStatus::AuthOrQuota,
            },
            Some(78) if engine == "antigravity" => RunStatus::NeedsLogin,
            Some(124) => RunStatus::TimedOut,
            Some(130) => RunStatus::Interrupted,
            _ => RunStatus::Failed,
        };
        Ok((status, code))
    }
}
