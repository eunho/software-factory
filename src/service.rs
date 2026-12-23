use crate::hub;
use crate::skills;
use crate::state::{load_instance, FactoryPaths};
use anyhow::{bail, Context, Result};
use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::net::{TcpStream, ToSocketAddrs};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize)]
pub struct DaemonStatus {
    pub running: bool,
    pub pid: Option<u32>,
    pub host: String,
    pub port: u16,
    pub url: String,
    pub reachable: bool,
    pub log: String,
}

pub(crate) fn pid_alive(pid: u32) -> bool {
    #[cfg(unix)]
    {
        Command::new("kill")
            .args(["-0", &pid.to_string()])
            .output()
            .map(|output| output.status.success())
            .unwrap_or(false)
    }
    #[cfg(windows)]
    {
        let output = Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .output();
        output
            .map(|out| String::from_utf8_lossy(&out.stdout).contains(&pid.to_string()))
            .unwrap_or(false)
    }
}

/// Whether `pid` is a live `factory serve` process. A pid file can outlive its
/// hub (crash, reboot), and the pid can then belong to an unrelated process:
/// counting it as the hub would block `daemon start`, and `daemon stop` would
/// signal a stranger. Where `ps` is unavailable, liveness alone decides.
fn pid_is_hub(pid: u32) -> bool {
    if !pid_alive(pid) {
        return false;
    }
    #[cfg(unix)]
    {
        let Ok(output) = Command::new("ps")
            .args(["-p", &pid.to_string(), "-o", "args="])
            .output()
        else {
            return true;
        };
        if !output.status.success() {
            return false;
        }
        is_hub_command_line(&String::from_utf8_lossy(&output.stdout))
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn is_hub_command_line(args: &str) -> bool {
    let mut words = args.split_whitespace();
    let program = words.next().unwrap_or("");
    let program_name = std::path::Path::new(program)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ours = std::env::current_exe().ok().and_then(|exe| {
        exe.file_name()
            .map(|name| name.to_string_lossy().into_owned())
    });
    // The subcommand (first non-flag word) must be `serve`: an argument that
    // happens to read "serve" (`factory add serve`) is not the hub.
    (program_name == "factory" || Some(&program_name) == ours.as_ref())
        && words.find(|word| !word.starts_with('-')) == Some("serve")
}

fn read_pid(paths: &FactoryPaths) -> Option<u32> {
    fs::read_to_string(paths.daemon_pid_file())
        .ok()
        .and_then(|text| text.trim().parse::<u32>().ok())
}

fn hub_reachable(host: &str, port: u16) -> bool {
    let target = format!("{host}:{port}");
    let Ok(mut addrs) = target.to_socket_addrs() else {
        return false;
    };
    let Some(addr) = addrs.next() else {
        return false;
    };
    TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_ok()
}

pub fn daemon_status(paths: &FactoryPaths) -> Result<DaemonStatus> {
    let config = paths.load_config()?;
    let pid = read_pid(paths);
    let alive = pid.map(pid_is_hub).unwrap_or(false);
    let reachable = hub_reachable(&config.daemon.host, config.daemon.port);
    Ok(DaemonStatus {
        running: alive,
        pid: if alive { pid } else { None },
        host: config.daemon.host.clone(),
        port: config.daemon.port,
        url: format!("http://{}:{}/", config.daemon.host, config.daemon.port),
        reachable,
        log: paths.daemon_log_file().display().to_string(),
    })
}

pub fn daemon_start(paths: &FactoryPaths) -> Result<DaemonStatus> {
    paths.ensure_dirs()?;
    skills::ensure_installed(paths, false)?;
    let current = daemon_status(paths)?;
    if current.running {
        return Ok(current);
    }
    let exe = std::env::current_exe().context("locate factory binary")?;
    let log_path = paths.daemon_log_file();
    if let Some(parent) = log_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .with_context(|| format!("open {}", log_path.display()))?;
    let log_err = log.try_clone()?;
    let mut child = Command::new(&exe)
        .arg("serve")
        .stdin(Stdio::null())
        .stdout(Stdio::from(log))
        .stderr(Stdio::from(log_err))
        .spawn()
        .with_context(|| format!("start {}", exe.display()))?;
    let pid = child.id();
    fs::write(paths.daemon_pid_file(), format!("{pid}\n"))?;
    let wait_until = Instant::now() + Duration::from_secs(6);
    let mut last_error = String::new();
    while Instant::now() < wait_until {
        if let Ok(Some(status)) = child.try_wait() {
            let _ = fs::remove_file(paths.daemon_pid_file());
            let tail = tail_file(&log_path, 12);
            bail!(
                "hub exited during start ({status}). Log {}{}",
                log_path.display(),
                if tail.is_empty() {
                    String::new()
                } else {
                    format!(":\n{tail}")
                }
            );
        }
        let status = daemon_status(paths)?;
        if status.reachable {
            return Ok(status);
        }
        last_error = format!("hub did not answer on {}", status.url);
        thread::sleep(Duration::from_millis(150));
    }
    let _ = child.kill();
    let _ = fs::remove_file(paths.daemon_pid_file());
    let tail = tail_file(&log_path, 12);
    bail!(
        "{last_error}. See {}{}",
        log_path.display(),
        if tail.is_empty() {
            String::new()
        } else {
            format!(":\n{tail}")
        }
    )
}

fn tail_file(path: &std::path::Path, lines: usize) -> String {
    let text = fs::read_to_string(path).unwrap_or_default();
    let all: Vec<_> = text.lines().collect();
    let start = all.len().saturating_sub(lines);
    all[start..].join("\n")
}

pub fn daemon_stop(paths: &FactoryPaths) -> Result<DaemonStatus> {
    let pid = read_pid(paths);
    let Some(pid) = pid else {
        return daemon_status(paths).map(|status| DaemonStatus {
            running: false,
            pid: None,
            ..status
        });
    };
    if pid_is_hub(pid) {
        #[cfg(unix)]
        {
            let _ = Command::new("kill")
                .args(["-TERM", &pid.to_string()])
                .status();
        }
        #[cfg(windows)]
        {
            let _ = Command::new("taskkill")
                .args(["/PID", &pid.to_string(), "/T", "/F"])
                .status();
        }
        let wait_until = Instant::now() + Duration::from_secs(3);
        while Instant::now() < wait_until && pid_alive(pid) {
            thread::sleep(Duration::from_millis(100));
        }
        if pid_is_hub(pid) {
            #[cfg(unix)]
            {
                let _ = Command::new("kill")
                    .args(["-KILL", &pid.to_string()])
                    .status();
            }
            #[cfg(windows)]
            {
                let _ = Command::new("taskkill")
                    .args(["/PID", &pid.to_string(), "/T", "/F"])
                    .status();
            }
        }
    }
    let _ = fs::remove_file(paths.daemon_pid_file());
    daemon_status(paths)
}

#[derive(Debug, Clone, Serialize)]
pub struct DaemonStartReport {
    pub status: DaemonStatus,
    pub instances: usize,
}

pub fn instance_count(paths: &FactoryPaths) -> usize {
    crate::state::list_instances(paths)
        .map(|list| list.len())
        .unwrap_or(0)
}

pub fn describe_instance(paths: &FactoryPaths, name: &str) -> Result<String> {
    let state = load_instance(paths, name)?;
    Ok(format!(
        "{} ({}) in {}: {} seats",
        state.name,
        state.status,
        state.cwd,
        state.seats.len()
    ))
}

pub fn run_once_tick(paths: &FactoryPaths) -> Result<hub::TickReport> {
    hub::tick_all(paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hub_command_line_is_recognized() {
        assert!(is_hub_command_line("/Users/me/.cargo/bin/factory serve"));
        assert!(is_hub_command_line("factory serve --port 4791"));
        assert!(!is_hub_command_line("/usr/bin/vim notes.txt"));
        assert!(!is_hub_command_line("factory status"));
        assert!(!is_hub_command_line("factory add serve"));
        assert!(!is_hub_command_line(
            "/usr/local/bin/factory queue create --summary serve"
        ));
        assert!(is_hub_command_line("factory --json serve"));
        assert!(!is_hub_command_line("/bin/sh -c serve"));
        assert!(!is_hub_command_line(""));
    }

    #[cfg(unix)]
    #[test]
    fn a_reused_pid_is_not_the_hub() {
        // This test process is alive but is not `factory serve`.
        assert!(pid_alive(std::process::id()));
        assert!(!pid_is_hub(std::process::id()));
    }
}
