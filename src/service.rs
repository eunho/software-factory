use crate::hub;
use crate::skills;
use crate::state::{load_instance, FactoryPaths};
use crate::util::FileLock;
use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// How long a start may take until the hub listens.
const START_LIMIT: Duration = Duration::from_secs(6);

#[derive(Debug, Clone, Serialize)]
pub struct DaemonStatus {
    pub running: bool,
    pub pid: Option<u32>,
    /// The settings, which can differ from where the hub listens.
    pub host: String,
    pub port: u16,
    /// Where the hub's own socket listens, when that is known. Without a
    /// daemon, that of a hub run by hand where the settings want one.
    pub address: Option<SocketAddr>,
    /// Of `address`, or of the settings without one.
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

/// What a hub writes to `state/hubs/<pid>.json`. JSON, since a cut
/// `127.0.0.1:479` would be a valid address too.
#[derive(Serialize, Deserialize)]
struct HubRecord {
    address: SocketAddr,
    /// The command line of the hub, as `command_line` gives it.
    command: Option<String>,
}

/// The command line of the running process `pid`. None: it has ended, waited
/// for or not, or there is no `ps`.
fn command_line(pid: u32) -> Option<String> {
    let output = Command::new("ps")
        .args(["-ww", "-p", &pid.to_string(), "-o", "stat=,args="])
        // The same text for the hub and for every reader.
        .env("LC_ALL", "C")
        .output()
        .ok()
        .filter(|output| output.status.success())?;
    let text = String::from_utf8_lossy(&output.stdout);
    let (state, command) = text.trim().split_once(char::is_whitespace)?;
    (!state.starts_with('Z')).then(|| command.trim().to_string())
}

/// Holds the record of this hub. Its lock ends with the process, however that
/// ends, and only a locked record is looked at.
#[must_use = "the record counts only while this is held"]
pub struct Announced {
    _record: fs::File,
}

fn record_file(paths: &FactoryPaths, pid: u32) -> PathBuf {
    paths.hub_records_dir().join(format!("{pid}.json"))
}

/// Tell the commands of this home where this process listens.
pub fn announce(paths: &FactoryPaths, address: SocketAddr) -> Result<Announced> {
    let dir = paths.hub_records_dir();
    fs::create_dir_all(&dir).with_context(|| format!("create {}", dir.display()))?;
    let own = std::process::id();
    for pid in recorded_hubs(paths) {
        if pid != own && held_record(paths, pid).is_none() {
            let _ = fs::remove_file(record_file(paths, pid));
        }
    }
    let path = record_file(paths, own);
    // Locked before it has its name, so no one sees it without its lock, nor
    // an old address under a new one.
    let draft = crate::util::temp_sibling(&path);
    let write = || -> Result<fs::File> {
        let mut file = fs::File::create_new(&draft)?;
        file.lock()?;
        // Without the scope of an IPv6 address, which no URL can have.
        let address = SocketAddr::new(address.ip(), address.port());
        let command = command_line(own);
        file.write_all(serde_json::to_string(&HubRecord { address, command })?.as_bytes())?;
        fs::rename(&draft, &path)?;
        Ok(file)
    };
    let file = write()
        .inspect_err(|_| {
            let _ = fs::remove_file(&draft);
        })
        .with_context(|| format!("write {}", path.display()))?;
    Ok(Announced { _record: file })
}

/// The process numbers that have a record, trusted or not.
fn recorded_hubs(paths: &FactoryPaths) -> Vec<u32> {
    let mut pids: Vec<u32> = fs::read_dir(paths.hub_records_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            name.strip_suffix(".json")?.parse().ok()
        })
        .collect();
    pids.sort_unstable();
    pids
}

/// The record of `pid`, open, while it is locked. The lock can outlive the hub:
/// a program it was just starting has it too, until that is loaded.
fn held_record(paths: &FactoryPaths, pid: u32) -> Option<fs::File> {
    let file = fs::File::open(record_file(paths, pid)).ok()?;
    // Shared: two readers that each tried for the whole lock would take one
    // another for a living hub.
    #[cfg(unix)]
    let held = matches!(file.try_lock_shared(), Err(fs::TryLockError::WouldBlock));
    // A locked file cannot be read there.
    #[cfg(not(unix))]
    let held = pid_alive(pid);
    held.then_some(file)
}

/// Where the hub with process number `pid` listens. None: not known, or it is
/// the record of an earlier hub.
fn hub_address(paths: &FactoryPaths, pid: u32) -> Option<SocketAddr> {
    let record = read_record(paths, pid)?;
    // In this order: a hub has its address as long as it runs, so when it still
    // runs after the answer, no one else gave that answer.
    (accepts(record.address) && wrote(&record, pid)).then_some(record.address)
}

/// Whether the hub that wrote `record` still runs as `pid`.
fn wrote(record: &HubRecord, pid: u32) -> bool {
    match &record.command {
        Some(command) => command_line(pid).as_ref() == Some(command),
        None => pid_is_hub(pid),
    }
}

/// Whether something listens at the bound address `address`.
fn accepts(address: SocketAddr) -> bool {
    // Not every system connects to "all addresses".
    let ip = match address.ip() {
        IpAddr::V4(ip) if ip.is_unspecified() => Ipv4Addr::LOCALHOST.into(),
        IpAddr::V6(ip) if ip.is_unspecified() => Ipv6Addr::LOCALHOST.into(),
        ip => ip,
    };
    answers((ip, address.port()))
}

/// What the locked record of `pid` says, if it is whole.
fn read_record(paths: &FactoryPaths, pid: u32) -> Option<HubRecord> {
    let mut text = String::new();
    held_record(paths, pid)?.read_to_string(&mut text).ok()?;
    let mut record: HubRecord = serde_json::from_str(&text).ok()?;
    record.address = SocketAddr::new(record.address.ip(), record.address.port());
    (record.address.port() != 0).then_some(record)
}

/// Where a hub run by hand listens, if that is where the settings want one.
fn hub_by_hand(paths: &FactoryPaths, host: &str, port: u16) -> Option<SocketAddr> {
    let listening: Vec<_> = recorded_hubs(paths)
        .into_iter()
        .filter_map(|pid| hub_address(paths, pid))
        .filter(|address| address.port() == port)
        .collect();
    if listening.is_empty() {
        return None;
    }
    (host, port)
        .to_socket_addrs()
        .ok()?
        .find_map(|wanted| listening.iter().find(|address| address.ip() == wanted.ip()))
        .copied()
}

/// `host:port` of the settings, as a URL has it.
fn settings_address(host: &str, port: u16) -> String {
    if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

fn answers(address: impl ToSocketAddrs) -> bool {
    address
        .to_socket_addrs()
        .ok()
        .and_then(|mut all| all.next())
        .is_some_and(|address| {
            TcpStream::connect_timeout(&address, Duration::from_millis(300)).is_ok()
        })
}

pub fn daemon_status(paths: &FactoryPaths) -> Result<DaemonStatus> {
    let config = paths.load_config()?;
    let pid = read_pid(paths).filter(|pid| pid_is_hub(*pid));
    let address = match pid {
        Some(pid) => hub_address(paths, pid),
        None => hub_by_hand(paths, &config.daemon.host, config.daemon.port),
    };
    let shown = address.map_or_else(
        || settings_address(&config.daemon.host, config.daemon.port),
        |address| address.to_string(),
    );
    Ok(DaemonStatus {
        running: pid.is_some(),
        pid,
        host: config.daemon.host,
        port: config.daemon.port,
        address,
        url: format!("http://{shown}/"),
        reachable: answers(shown.as_str()),
        log: paths.daemon_log_file().display().to_string(),
    })
}

/// Make sure a hub listens, and tell where.
pub fn daemon_start(paths: &FactoryPaths) -> Result<DaemonStatus> {
    paths.ensure_dirs()?;
    skills::ensure_installed(paths, false)?;
    let current = daemon_status(paths)?;
    if current.address.is_some() {
        return Ok(current);
    }
    // One start at a time: a second hub cannot listen, and its start would
    // take away the `hub.pid` of the first.
    let _starting = FileLock::acquire(
        &paths.state_dir().join("hub-start.lock"),
        START_LIMIT + Duration::from_secs(4),
        "the start of the hub",
    )?;
    let current = daemon_status(paths)?;
    if current.running || current.address.is_some() {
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
    // An earlier hub can have logged the address that another program has now.
    let logged = log.metadata()?.len();
    let log_err = log.try_clone()?;
    let mut child = Command::new(&exe)
        .arg("serve")
        .stdin(Stdio::null())
        .stdout(Stdio::from(log))
        .stderr(Stdio::from(log_err))
        .spawn()
        .with_context(|| format!("start {}", exe.display()))?;
    let listens = fs::write(paths.daemon_pid_file(), format!("{}\n", child.id()))
        .with_context(|| format!("write {}", paths.daemon_pid_file().display()))
        .and_then(|()| await_start(paths, &mut child));
    let Err(error) = listens else {
        return daemon_status(paths);
    };
    // Nobody could stop a hub that is not in `hub.pid`.
    let _ = child.kill();
    let _ = child.wait();
    let _ = fs::remove_file(paths.daemon_pid_file());
    // One run by hand can have been faster.
    let current = daemon_status(paths)?;
    if current.address.is_some() {
        return Ok(current);
    }
    let tail = tail_file(&log_path, logged, 12);
    bail!(
        "{error:#}. Log {}{}",
        log_path.display(),
        if tail.is_empty() {
            String::new()
        } else {
            format!(":\n{tail}")
        }
    )
}

/// Wait until `child` itself listens. That its port answers says nothing:
/// another program can have it.
fn await_start(paths: &FactoryPaths, child: &mut Child) -> Result<()> {
    let wait_until = Instant::now() + START_LIMIT;
    while Instant::now() < wait_until {
        if let Some(status) = child.try_wait()? {
            bail!("hub exited during start ({status})");
        }
        if hub_address(paths, child.id()).is_some() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(50));
    }
    Err(anyhow!(
        "hub did not listen within {} seconds",
        START_LIMIT.as_secs()
    ))
}

/// Where the hub listens, which `daemon_start` made sure of. A daemon that is
/// only just starting is waited for. The page key goes to this address, so the
/// settings are never taken instead.
pub fn listening_address(paths: &FactoryPaths) -> Result<SocketAddr> {
    let mut status = daemon_start(paths)?;
    let wait_until = Instant::now() + START_LIMIT;
    loop {
        if let Some(address) = status.address {
            return Ok(address);
        }
        if !status.running {
            bail!("the hub ended before it listened. Log {}", status.log);
        }
        if Instant::now() >= wait_until {
            bail!(
                "the running hub does not say where it listens, so nothing was opened; restart it: run `factory daemon stop`, then `factory open`"
            );
        }
        thread::sleep(Duration::from_millis(150));
        status = daemon_status(paths)?;
    }
}

/// The last `lines` of what was written to `path` after its first `skip` bytes.
fn tail_file(path: &Path, skip: u64, lines: usize) -> String {
    let mut bytes = Vec::new();
    let _ = fs::File::open(path).and_then(|mut file| {
        file.seek(SeekFrom::Start(skip))?;
        file.read_to_end(&mut bytes)
    });
    let text = String::from_utf8_lossy(&bytes);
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
    use std::net::TcpListener;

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

    fn home(tag: &str) -> FactoryPaths {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let home = std::env::temp_dir().join(format!("fsvc-{tag}-{}-{nanos}", std::process::id()));
        let paths = FactoryPaths { home };
        paths.ensure_dirs().unwrap();
        paths
    }

    /// A program that another test starts right now has the lock too, until it
    /// is loaded.
    #[cfg(unix)]
    fn released(paths: &FactoryPaths, pid: u32) {
        let started = Instant::now();
        while held_record(paths, pid).is_some() {
            assert!(started.elapsed() < Duration::from_secs(20), "still held");
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// Such a program has the socket too.
    #[cfg(unix)]
    fn unanswered(address: SocketAddr) {
        let started = Instant::now();
        while accepts(address) {
            assert!(started.elapsed() < Duration::from_secs(20), "still open");
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// The lock and an answer are there; only the process tells.
    #[cfg(unix)]
    #[test]
    fn a_locked_record_counts_only_while_its_writer_runs() {
        let paths = home("writer");
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let mut writer = Command::new("sleep").arg("120").spawn().unwrap();
        let pid = writer.id();
        // Until the program is loaded, its command line is that of this test.
        let started = Instant::now();
        while command_line(pid).as_deref() != Some("sleep 120") {
            assert!(started.elapsed() < Duration::from_secs(20), "not loaded");
            thread::sleep(Duration::from_millis(5));
        }
        let text = |command: Option<&str>| {
            serde_json::to_string(&HubRecord {
                address,
                command: command.map(str::to_string),
            })
            .unwrap()
        };
        // Another program has the number of the hub now.
        for command in [Some("factory serve"), None] {
            let _held = hold(&paths, pid, &text(command));
            assert_eq!(hub_address(&paths, pid), None);
        }
        let _held = hold(&paths, pid, &text(Some("sleep 120")));
        assert_eq!(hub_address(&paths, pid), Some(address));
        writer.kill().unwrap();
        // Ended, but not waited for: `kill -0` still finds it.
        let started = Instant::now();
        while hub_address(&paths, pid).is_some() {
            assert!(started.elapsed() < Duration::from_secs(20), "still trusted");
            thread::sleep(Duration::from_millis(5));
        }
        assert!(pid_alive(pid));
        writer.wait().unwrap();
        assert_eq!(hub_address(&paths, pid), None);
        assert!(held_record(&paths, pid).is_some());
        fs::remove_dir_all(&paths.home).unwrap();
    }

    #[test]
    fn the_record_of_a_hub_counts_until_it_ends() {
        let paths = home("record");
        let own = std::process::id();
        for ip in ["127.0.0.1", "::1", "0.0.0.0", "::"] {
            let Ok(listener) = TcpListener::bind((ip, 0)) else {
                assert!(ip.contains(':'), "{ip}");
                continue;
            };
            let address = listener.local_addr().unwrap();
            let held = announce(&paths, address).unwrap();
            assert_eq!(hub_address(&paths, own), Some(address));
            // Held, and this process runs, but it listens no more.
            drop(listener);
            #[cfg(unix)]
            unanswered(address);
            #[cfg(unix)]
            assert_eq!(hub_address(&paths, own), None);
            drop(held);
            #[cfg(unix)]
            released(&paths, own);
        }
        // A scope is not valid in a URL.
        let scoped = std::net::SocketAddrV6::new("fe80::1".parse().unwrap(), 80, 0, 4);
        let _held = announce(&paths, scoped.into()).unwrap();
        let found = read_record(&paths, own).unwrap();
        assert_eq!(found.address.to_string(), "[fe80::1]:80");
        fs::remove_dir_all(&paths.home).unwrap();
    }

    /// A record of `pid` with `text`, held as a hub holds it.
    #[cfg(unix)]
    fn hold(paths: &FactoryPaths, pid: u32, text: &str) -> fs::File {
        fs::create_dir_all(paths.hub_records_dir()).unwrap();
        fs::write(record_file(paths, pid), text).unwrap();
        let file = fs::File::open(record_file(paths, pid)).unwrap();
        file.lock().unwrap();
        file
    }

    #[cfg(unix)]
    #[test]
    fn a_record_that_is_not_whole_is_no_address() {
        let paths = home("cut");
        let whole = r#"{"address":"127.0.0.1:4790","command":"factory serve"}"#;
        let held = hold(&paths, 7, whole);
        assert!(read_record(&paths, 7).is_some());
        drop(held);
        for length in 0..whole.len() {
            let _held = hold(&paths, 7, &whole[..length]);
            assert!(read_record(&paths, 7).is_none(), "{}", &whole[..length]);
        }
        for text in [
            r#"{"address":"localhost:4790"}"#,
            r#"{"address":"127.0.0.1:0"}"#,
            r#"{"address":"127.0.0.1"}"#,
            r#"{"address":null}"#,
            "127.0.0.1:4790",
        ] {
            let _held = hold(&paths, 7, text);
            assert!(read_record(&paths, 7).is_none(), "{text}");
        }
        assert!(read_record(&paths, 8).is_none());
        fs::remove_dir_all(&paths.home).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn readers_at_once_never_trust_the_record_of_an_ended_hub() {
        let paths = home("readers");
        drop(hold(&paths, 7, r#"{"address":"127.0.0.1:4790"}"#));
        released(&paths, 7);
        thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    for _ in 0..500 {
                        assert!(read_record(&paths, 7).is_none());
                    }
                });
            }
        });
        // The next hub takes it away, and keeps that of a living one.
        let _living = hold(&paths, 8, r#"{"address":"127.0.0.1:4791"}"#);
        let _own = announce(&paths, "127.0.0.1:4792".parse().unwrap()).unwrap();
        let mut left = vec![8, std::process::id()];
        left.sort_unstable();
        assert_eq!(recorded_hubs(&paths), left);
        fs::remove_dir_all(&paths.home).unwrap();
    }

    #[test]
    fn the_address_of_the_settings_has_brackets_once() {
        for (host, shown) in [
            ("::1", "[::1]:80"),
            ("[::1]", "[::1]:80"),
            ("localhost", "localhost:80"),
            ("127.0.0.1", "127.0.0.1:80"),
        ] {
            assert_eq!(settings_address(host, 80), shown);
        }
    }

    #[test]
    fn the_tail_leaves_out_what_was_logged_before() {
        let paths = home("tail");
        let log = paths.daemon_log_file();
        fs::write(&log, "old\n").unwrap();
        assert_eq!(tail_file(&log, 4, 12), "");
        fs::write(&log, "old\na\nb\nc\n").unwrap();
        assert_eq!(tail_file(&log, 4, 12), "a\nb\nc");
        assert_eq!(tail_file(&log, 4, 2), "b\nc");
        fs::remove_dir_all(&paths.home).unwrap();
    }
}
