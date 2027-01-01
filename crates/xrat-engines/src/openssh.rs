use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use thiserror::Error;
use xrat_support::process::{Child, Command, StartupChild, Stdio};
use xrat_support::readiness::PortWaiter;

#[derive(Debug, Error)]
pub enum OpenSshError {
    #[error("failed to prepare OpenSSH runtime files: {0}")]
    Io(#[from] std::io::Error),
    #[error("failed to spawn OpenSSH (ssh): {0}")]
    Spawn(String),
    #[error("OpenSSH process exited during startup: {0}")]
    ProcessExited(String),
    #[error("OpenSSH did not open SOCKS port {port} before startup timeout")]
    StartupTimeout { port: u16 },
    #[error(
        "SSH password authentication requires a Unix OpenSSH askpass helper; use key or agent authentication on this host"
    )]
    PasswordUnsupported,
}

#[derive(Clone)]
pub struct OpenSshConfig {
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    pub bind_host: String,
    pub bind_port: u16,
}

impl std::fmt::Debug for OpenSshConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OpenSshConfig")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("username", &self.username)
            .field("password", &self.password.as_ref().map(|_| "<redacted>"))
            .field("bind_host", &self.bind_host)
            .field("bind_port", &self.bind_port)
            .finish()
    }
}

pub fn ssh_binary_path() -> PathBuf {
    PathBuf::from(if cfg!(windows) { "ssh.exe" } else { "ssh" })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManagedOpenSshProcess {
    pub pid: u32,
    pub ready_port: u16,
    pub known_hosts_path: PathBuf,
}

pub struct OpenSshProbeProcess {
    child: Child,
    local_port: u16,
    temp_dir: Option<PathBuf>,
}

impl OpenSshProbeProcess {
    pub async fn spawn(
        config: &OpenSshConfig,
        startup_timeout: Duration,
    ) -> Result<Self, OpenSshError> {
        let temp_dir =
            std::env::temp_dir().join(format!("xrat-ssh-probe-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&temp_dir)?;
        let known_hosts = temp_dir.join("known_hosts");
        let askpass = config
            .password
            .as_ref()
            .map(|_| temp_dir.join("askpass.sh"));
        if let Some(path) = &askpass {
            write_askpass_script(path)?;
        }
        let mut command = Command::new(ssh_binary_path());
        configure_command(&mut command, config, &known_hosts, askpass.as_deref());
        let child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| OpenSshError::Spawn(error.to_string()))?;
        let mut process = Self {
            child,
            local_port: config.bind_port,
            temp_dir: Some(temp_dir),
        };
        let mut request = xrat_support::readiness::ReadinessRequest::single(
            "127.0.0.1",
            config.bind_port,
            startup_timeout,
        );
        request.child_errors = xrat_support::readiness::ChildPollErrorPolicy::Ignore;
        match xrat_support::readiness::TcpPortWaiter::default()
            .wait(&mut process.child, request)
            .await
        {
            Ok(()) => Ok(process),
            Err(xrat_support::readiness::ReadinessError::ProcessExited(_)) => {
                let stderr = process.read_stderr();
                Err(OpenSshError::ProcessExited(stderr))
            }
            Err(error) => {
                let _ = process.child.kill();
                Err(OpenSshError::StartupTimeout {
                    port: error.port().unwrap_or(config.bind_port),
                })
            }
        }
    }

    pub fn local_port(&self) -> u16 {
        self.local_port
    }

    pub fn kill(mut self) -> Result<(), std::io::Error> {
        let result = self.child.kill();
        let _ = self.child.wait();
        self.cleanup();
        result
    }

    fn read_stderr(&mut self) -> String {
        let mut output = String::new();
        if let Some(stdout) = self.child.stdout.as_mut() {
            let mut buffer = String::new();
            if stdout.read_to_string(&mut buffer).is_ok() && !buffer.trim().is_empty() {
                output.push_str(buffer.trim());
            }
        }
        if let Some(stderr) = self.child.stderr.as_mut() {
            let mut buffer = String::new();
            if stderr.read_to_string(&mut buffer).is_ok() && !buffer.trim().is_empty() {
                if !output.is_empty() {
                    output.push('\n');
                }
                output.push_str(buffer.trim());
            }
        }
        if output.trim().is_empty() {
            "OpenSSH exited without diagnostic output".to_string()
        } else {
            output
        }
    }

    fn cleanup(&mut self) {
        if let Some(path) = self.temp_dir.take() {
            let _ = fs::remove_dir_all(path);
        }
    }
}

impl Drop for OpenSshProbeProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        self.cleanup();
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn spawn_detached_with_ports(
    binary_path: &Path,
    runtime_dir: &Path,
    session_id: i64,
    config: &OpenSshConfig,
    startup_timeout: Duration,
    ports: xrat_support::readiness::RuntimeProcessPorts,
) -> Result<ManagedOpenSshProcess, OpenSshError> {
    fs::create_dir_all(runtime_dir)?;
    let known_hosts_path = runtime_dir.join(format!("session-{session_id}.ssh_known_hosts"));
    let stdout_path = runtime_dir.join(format!("session-{session_id}.ssh.out.log"));
    let stderr_path = runtime_dir.join(format!("session-{session_id}.ssh.err.log"));
    let askpass = config
        .password
        .as_ref()
        .map(|_| runtime_dir.join(format!("session-{session_id}.askpass.sh")));
    if let Some(path) = &askpass {
        write_askpass_script(path)?;
    }
    let stdout = File::create(&stdout_path)?;
    let stderr = File::create(&stderr_path)?;
    let mut command = Command::with_spawner(binary_path, ports.spawner.clone());
    configure_command(&mut command, config, &known_hosts_path, askpass.as_deref());
    let child = command
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr))
        .detached(true)
        .spawn()
        .map_err(|error| OpenSshError::Spawn(error.to_string()))?;
    let pid = child.id();
    let mut startup = StartupChild::new(child);
    let waiter = ports.waiter.as_ref();
    let request = xrat_support::readiness::ReadinessRequest::single(
        "127.0.0.1",
        config.bind_port,
        startup_timeout,
    );
    match waiter.wait(startup.child_mut(), request).await {
        Ok(()) => {
            startup.detach();
            Ok(ManagedOpenSshProcess {
                pid,
                ready_port: config.bind_port,
                known_hosts_path,
            })
        }
        Err(xrat_support::readiness::ReadinessError::ProcessExited(status)) => {
            drop(startup);
            let detail = read_stderr_tail(&stderr_path)
                .map(|tail| format!("{status}; stderr: {tail}"))
                .unwrap_or_else(|| status.to_string());
            Err(OpenSshError::ProcessExited(detail))
        }
        Err(error) => {
            drop(startup);
            Err(OpenSshError::StartupTimeout {
                port: error.port().unwrap_or(config.bind_port),
            })
        }
    }
}

pub fn validate_binary_with_spawner(
    binary_path: &Path,
    spawner: std::sync::Arc<dyn xrat_support::process::ProcessSpawner>,
) -> Result<(), String> {
    let mut command = Command::with_spawner(binary_path, spawner);
    command.arg("-V");
    match command.output() {
        Ok(output)
            if output.status.success()
                || String::from_utf8_lossy(&output.stderr).contains("OpenSSH") =>
        {
            Ok(())
        }
        Ok(output) => Err(format!(
            "host OpenSSH client check failed ({}); install OpenSSH or ensure `ssh` is on PATH",
            output.status
        )),
        Err(error) => Err(format!(
            "host OpenSSH client `ssh` is required for SSH profiles: {error}"
        )),
    }
}

fn configure_command(
    command: &mut Command,
    config: &OpenSshConfig,
    known_hosts_path: &Path,
    askpass: Option<&Path>,
) {
    let bind_host = if config.bind_host.is_empty() {
        "127.0.0.1".to_string()
    } else {
        config.bind_host.clone()
    };
    let bind = if bind_host.contains(':') && !bind_host.starts_with('[') {
        format!("[{bind_host}]:{}", config.bind_port)
    } else {
        format!("{bind_host}:{}", config.bind_port)
    };
    command
        .arg("-N")
        .arg("-D")
        .arg(bind)
        .arg("-p")
        .arg(config.port.to_string())
        .arg("-o")
        .arg("ExitOnForwardFailure=yes")
        .arg("-o")
        .arg("StrictHostKeyChecking=accept-new")
        .arg("-o")
        .arg(format!("UserKnownHostsFile={}", known_hosts_path.display()))
        .arg("-o")
        .arg("ServerAliveInterval=30")
        .arg("-o")
        .arg("ServerAliveCountMax=3")
        .arg("-o")
        .arg("ConnectTimeout=10");
    if let Some(askpass) = askpass {
        command
            .arg("-o")
            .arg("NumberOfPasswordPrompts=1")
            .env("SSH_ASKPASS", askpass)
            .env("SSH_ASKPASS_REQUIRE", "force")
            .env("DISPLAY", ":0")
            .env(
                "XRAT_SSH_PASSWORD",
                config.password.as_deref().unwrap_or_default(),
            );
    } else {
        command.arg("-o").arg("BatchMode=yes");
    }
    let target = match config.username.as_deref().filter(|name| !name.is_empty()) {
        Some(username) => format!("{username}@{}", config.host),
        None => config.host.clone(),
    };
    command.arg(target);
}

#[cfg(unix)]
fn write_askpass_script(path: &Path) -> Result<(), OpenSshError> {
    use std::os::unix::fs::PermissionsExt;
    let mut file = File::create(path)?;
    file.write_all(b"#!/bin/sh\nprintf '%s\\n' \"$XRAT_SSH_PASSWORD\"\n")?;
    file.flush()?;
    let mut permissions = file.metadata()?.permissions();
    permissions.set_mode(0o700);
    fs::set_permissions(path, permissions)?;
    Ok(())
}

#[cfg(not(unix))]
fn write_askpass_script(_path: &Path) -> Result<(), OpenSshError> {
    Err(OpenSshError::PasswordUnsupported)
}

fn read_stderr_tail(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let mut output = String::new();
    file.read_to_string(&mut output).ok()?;
    let output = output.trim();
    if output.is_empty() {
        return None;
    }
    let mut lines: Vec<&str> = output.lines().rev().take(6).collect();
    lines.reverse();
    Some(lines.join(" | "))
}

trait ReadinessErrorPort {
    fn port(&self) -> Option<u16>;
}

impl ReadinessErrorPort for xrat_support::readiness::ReadinessError {
    fn port(&self) -> Option<u16> {
        match self {
            xrat_support::readiness::ReadinessError::Timeout { port } => Some(*port),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_uses_native_ssh_dynamic_forwarding_without_exposing_password() {
        let config = OpenSshConfig {
            host: "ssh.example".into(),
            port: 2222,
            username: Some("alice".into()),
            password: Some("top-secret".into()),
            bind_host: "127.0.0.1".into(),
            bind_port: 1080,
        };
        let mut command = Command::new("ssh");
        configure_command(
            &mut command,
            &config,
            Path::new("/tmp/known_hosts"),
            Some(Path::new("/tmp/askpass.sh")),
        );
        let args = command
            .spec
            .args
            .iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect::<Vec<_>>();
        assert!(args.iter().any(|arg| arg == "-N"));
        assert!(args.iter().any(|arg| arg == "-D"));
        assert!(args.iter().any(|arg| arg == "127.0.0.1:1080"));
        assert!(args.iter().any(|arg| arg == "alice@ssh.example"));
        assert!(!args.iter().any(|arg| arg.contains("top-secret")));
        let env = command
            .spec
            .env
            .iter()
            .map(|(key, value)| {
                (
                    key.to_string_lossy().into_owned(),
                    value.to_string_lossy().into_owned(),
                )
            })
            .collect::<Vec<_>>();
        assert!(env.iter().any(|(key, _)| key == "SSH_ASKPASS"));
        assert!(
            !format!("{config:?}").contains("top-secret"),
            "debug output must redact the SSH password"
        );
    }
}
