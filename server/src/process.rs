use std::{
    ffi::OsString,
    fs::{self, File},
    io,
    os::fd::{AsRawFd, OwnedFd},
    os::unix::{fs::MetadataExt, net::UnixStream},
    path::{Path, PathBuf},
    process::{ExitStatus, Stdio},
    time::{Duration, Instant},
};

use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    io::{Errno, FdFlags, fcntl_setfd},
    process::{Pid, PidfdFlags, Signal, pidfd_open, pidfd_send_signal},
};
use serde::Deserialize;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::{Child, Command},
    time::timeout,
};

/// Bubblewrap reports the host PID of the process that owns the run's PID namespace.
#[derive(Deserialize)]
struct SandboxInfo {
    #[serde(rename = "child-pid")]
    pid: i32,
}

pub(crate) struct ProcessIdentity {
    pub(crate) pid: i32,
    pub(crate) start: String,
}

impl ProcessIdentity {
    fn read(pid: i32) -> io::Result<Self> {
        let stat = fs::read_to_string(format!("/proc/{pid}/stat"))?;
        let ticks = stat
            .rsplit_once(')')
            .and_then(|(_, fields)| fields.split_whitespace().nth(19))
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Không đọc được thời điểm bắt đầu tiến trình",
                )
            })?;
        let namespace = fs::metadata(format!("/proc/{pid}/ns/pid"))?.ino();
        Ok(Self {
            pid,
            start: format!("{ticks}:{namespace}"),
        })
    }

    pub(crate) fn stop_remaining(&self) -> io::Result<()> {
        let fd = match pidfd(self.pid) {
            Ok(fd) => fd,
            Err(error) if error.raw_os_error() == Some(Errno::SRCH.raw_os_error()) => return Ok(()),
            Err(error) => return Err(error),
        };
        let current = match Self::read(self.pid) {
            Ok(current) => current,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };
        if current.start != self.start {
            return Ok(());
        }
        signal_stop(&fd)?;
        let end = Instant::now() + Duration::from_secs(8);
        loop {
            let remaining = end.saturating_duration_since(Instant::now());
            let wait = Timespec {
                tv_sec: remaining.as_secs() as i64,
                tv_nsec: remaining.subsec_nanos().into(),
            };
            match poll(&mut [PollFd::new(&fd, PollFlags::IN)], Some(&wait)) {
                Ok(0) => {
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "Lượt của lần khởi động trước vẫn chưa thoát",
                    ));
                }
                Ok(_) => return Ok(()),
                Err(Errno::INTR) => continue,
                Err(error) => return Err(error.into()),
            }
        }
    }
}

fn pidfd(raw: i32) -> io::Result<OwnedFd> {
    let pid = Pid::from_raw(raw)
        .filter(|pid| pid.as_raw_nonzero().get() > 1)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "PID sandbox không hợp lệ"))?;
    Ok(pidfd_open(pid, PidfdFlags::empty())?)
}

fn signal_stop(fd: &OwnedFd) -> io::Result<()> {
    // Killing PID 1 tears down its complete Linux PID namespace, including
    // descendants that started their own process groups or nested namespaces.
    match pidfd_send_signal(fd, Signal::KILL) {
        Ok(()) | Err(Errno::SRCH) => Ok(()),
        Err(error) => Err(error.into()),
    }
}

pub(crate) struct RunProcess {
    pub(crate) child: Child,
    pub(crate) identity: ProcessIdentity,
    pid: OwnedFd,
    gate: tokio::net::UnixStream,
}

impl RunProcess {
    pub(crate) async fn spawn(
        exe: &Path,
        args: Vec<OsString>,
        workspace: &Path,
        mounts: Vec<(File, PathBuf)>,
        antigravity_status: Option<&Path>,
        startup: Duration,
    ) -> io::Result<Self> {
        let (read_info, write_info) = UnixStream::pair()?;
        let (write_gate, read_gate) = UnixStream::pair()?;
        read_info.set_nonblocking(true)?;
        write_gate.set_nonblocking(true)?;
        let mut command = Command::new("/usr/bin/bwrap");
        // The outer namespace supervises the trusted CLI. The CLI still opens
        // its own sandbox for the engine, with only its normal scoped mounts.
        command
            .args([
                "--unshare-pid",
                "--as-pid-1",
                "--die-with-parent",
                "--bind",
                "/",
                "/",
                "--dev",
                "/dev",
                "--info-fd",
            ])
            .arg(write_info.as_raw_fd().to_string());
        for (directory, target) in &mounts {
            command
                .arg("--ro-bind-fd")
                .arg(directory.as_raw_fd().to_string())
                .arg(target);
        }
        command
            .args([
                "--",
                "/usr/bin/bash",
                "-p",
                "-c",
                r#"
            IFS= read -r go && [[ "$go" = start ]] || exit 125
            status_script=$1
            shift
            if [[ -n "$status_script" ]]; then
                /usr/bin/timeout 15s "$status_script" --status >/dev/null 2>&1 || exit 78
            fi
            exec "$@" </dev/null
        "#,
                "studio-gate",
            ])
            .arg(antigravity_status.unwrap_or_else(|| Path::new("")))
            .arg(exe)
            .args(args)
            .current_dir(workspace);
        let parent = rustix::process::getpid();
        // Only these explicitly inherited descriptors survive exec.
        unsafe {
            command.pre_exec(move || {
                rustix::process::set_parent_process_death_signal(Some(Signal::KILL))?;
                if rustix::process::getppid() != Some(parent) {
                    return Err(io::Error::from(io::ErrorKind::Interrupted));
                }
                fcntl_setfd(&write_info, FdFlags::empty())?;
                for (directory, _) in &mounts {
                    fcntl_setfd(directory, FdFlags::empty())?;
                }
                Ok(())
            });
        }
        let mut child = command
            .stdin(Stdio::from(OwnedFd::from(read_gate)))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .kill_on_drop(true)
            .spawn()?;
        drop(command);

        let ready = async {
            let mut bytes = Vec::new();
            tokio::net::UnixStream::from_std(read_info)?
                .take(4096)
                .read_to_end(&mut bytes)
                .await?;
            let info: SandboxInfo = serde_json::from_slice(&bytes)?;
            let pid = pidfd(info.pid)?;
            let identity = ProcessIdentity::read(info.pid)?;
            Ok::<_, io::Error>((identity, pid))
        };
        let ready = timeout(startup, ready).await;
        match ready {
            Ok(Ok((identity, pid))) => Ok(Self {
                child,
                identity,
                pid,
                gate: tokio::net::UnixStream::from_std(write_gate)?,
            }),
            failure => {
                // EOF also closes the startup gate, so the CLI cannot enter on failure.
                drop(write_gate);
                let _ = child.kill().await;
                match failure {
                    Ok(Err(error)) => Err(error),
                    Err(_) => Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "Không khởi động kịp sandbox",
                    )),
                    Ok(Ok(_)) => unreachable!(),
                }
            }
        }
    }

    pub(crate) async fn release(&mut self) -> io::Result<()> {
        self.gate.write_all(b"start\n").await?;
        self.gate.shutdown().await
    }

    pub(crate) async fn stop(&mut self) -> io::Result<ExitStatus> {
        signal_stop(&self.pid)?;
        self.child.wait().await
    }
}
