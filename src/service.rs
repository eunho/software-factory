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
        // Exact where the system has it.
        if let Ok(line) = fs::read(format!("/proc/{pid}/cmdline")) {
            let words: Vec<_> = line
                .split(|byte| *byte == 0)
                .map(String::from_utf8_lossy)
                .collect();
            return is_hub_command(&words[0], words[1..].iter().map(|word| word.as_ref()));
        }
        let ps = |column: &str| {
            Command::new("ps")
                .args(["-ww", "-p", &pid.to_string(), "-o", column])
                .output()
        };
        let (Ok(program), Ok(args)) = (ps("comm="), ps("args=")) else {
            return true;
        };
        if !program.status.success() || !args.status.success() {
            return false;
        }
        is_hub_command_line(
            &String::from_utf8_lossy(&program.stdout),
            &String::from_utf8_lossy(&args.stdout),
        )
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// `program` is what `ps` calls the program. Where that is its whole path, it
/// tells which spaces of `args` belong to the path.
fn is_hub_command_line(program: &str, args: &str) -> bool {
    let (program, args) = (program.trim(), args.trim());
    let (program, rest) = match args.strip_prefix(program) {
        Some(rest) if !program.is_empty() && rest.starts_with(' ') => (program, rest),
        _ => args.split_once(char::is_whitespace).unwrap_or((args, "")),
    };
    is_hub_command(program, rest.split_whitespace())
}

fn is_hub_command<'a>(program: &str, mut words: impl Iterator<Item = &'a str>) -> bool {
    let program_name = Path::new(program).file_name();
    let ours = std::env::current_exe().ok();
    let ours = ours.as_deref().and_then(Path::file_name);
    // The subcommand (first non-flag word) must be `serve`: an argument that
    // happens to read "serve" (`factory add serve`) is not the hub.
    program_name.is_some_and(|name| name == "factory" || Some(name) == ours)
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
    /// Two random words of this one hub. Who sends it `ask` gets `answer`, so
    /// what gives `answer` at `address` is the hub that wrote the record. No
    /// other program has it: `ask` alone goes to whoever listens there.
    ask: String,
    answer: String,
}

/// The path at which a hub proves which one it is, and the header with `ask`.
pub const PROOF_PATH: &str = "/hub";
pub const PROOF_HEADER: &str = "x-factory-hub";

/// How long a hub may take to prove itself.
const PROOF_LIMIT: Duration = Duration::from_secs(2);

/// Holds the record of this hub. Its lock ends with the process, however that
/// ends, and only a locked record is looked at.
#[must_use = "the record counts only while this is held"]
#[derive(Debug)]
pub struct Announced {
    _record: fs::File,
    ask: String,
    answer: String,
}

impl Announced {
    /// What proves this hub to a command that has read its record.
    pub fn answer(&self, asked: Option<&str>) -> Option<&str> {
        asked
            .is_some_and(|asked| hub::constant_time_eq(asked.as_bytes(), self.ask.as_bytes()))
            .then_some(self.answer.as_str())
    }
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
    let write = || -> Result<Announced> {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt as _;
            options.mode(0o600);
        }
        let mut file = options.open(&draft)?;
        // A locked file cannot be read elsewhere.
        #[cfg(unix)]
        file.lock()?;
        // Without the scope of an IPv6 address, which no URL can have.
        let address = SocketAddr::new(address.ip(), address.port());
        let record = HubRecord {
            address,
            ask: crate::util::random_hex()?,
            answer: crate::util::random_hex()?,
        };
        file.write_all(serde_json::to_string(&record)?.as_bytes())?;
        fs::rename(&draft, &path)?;
        Ok(Announced {
            _record: file,
            ask: record.ask,
            answer: record.answer,
        })
    };
    write()
        .inspect_err(|_| {
            let _ = fs::remove_file(&draft);
        })
        .with_context(|| format!("write {}", path.display()))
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
    #[cfg(not(unix))]
    let held = pid_alive(pid);
    held.then_some(file)
}

/// Where the hub with process number `pid` listens. None: not known, or it is
/// the record of an earlier hub.
fn hub_address(paths: &FactoryPaths, pid: u32) -> Option<SocketAddr> {
    let record = read_record(paths, pid)?;
    proves(&record, PROOF_LIMIT).then_some(record.address)
}

/// Whether the hub that wrote `record` itself answers at its address. That
/// something listens there, or that the process number is in use, says nothing:
/// both can be another program's by now, even another hub's.
fn proves(record: &HubRecord, limit: Duration) -> bool {
    // Not every system connects to "all addresses".
    let ip = match record.address.ip() {
        IpAddr::V4(ip) if ip.is_unspecified() => Ipv4Addr::LOCALHOST.into(),
        IpAddr::V6(ip) if ip.is_unspecified() => Ipv6Addr::LOCALHOST.into(),
        ip => ip,
    };
    let address = SocketAddr::new(ip, record.address.port());
    let due = Instant::now() + limit;
    let ask = || -> std::io::Result<Vec<u8>> {
        // Zero is no valid limit.
        let left = || {
            due.saturating_duration_since(Instant::now())
                .max(Duration::from_millis(1))
        };
        let mut stream = TcpStream::connect_timeout(&address, left())?;
        stream.set_write_timeout(Some(left()))?;
        let head = format!(
            "GET {PROOF_PATH} HTTP/1.1\r\nHost: {address}\r\n{PROOF_HEADER}: {}\r\n\r\n",
            record.ask
        );
        stream.write_all(head.as_bytes())?;
        let mut said = Vec::new();
        let mut chunk = [0; 1024];
        while said.len() < 4096 && Instant::now() < due {
            stream.set_read_timeout(Some(left()))?;
            match stream.read(&mut chunk)? {
                0 => break,
                count => said.extend_from_slice(&chunk[..count]),
            }
        }
        Ok(said)
    };
    // The body is the answer and nothing else.
    ask().is_ok_and(|said| {
        said.strip_suffix(record.answer.as_bytes())
            .is_some_and(|head| head.ends_with(b"\r\n\r\n"))
    })
}

/// What the locked record of `pid` says, if it is whole.
fn read_record(paths: &FactoryPaths, pid: u32) -> Option<HubRecord> {
    let mut text = String::new();
    held_record(paths, pid)?.read_to_string(&mut text).ok()?;
    let mut record: HubRecord = serde_json::from_str(&text).ok()?;
    record.address = SocketAddr::new(record.address.ip(), record.address.port());
    let whole = record.ask.len() == 64 && record.answer.len() == 64 && record.ask != record.answer;
    (whole && record.address.port() != 0).then_some(record)
}

/// Where a hub run by hand listens, if that is where the settings want one.
fn hub_by_hand(paths: &FactoryPaths, host: &str, port: u16) -> Option<SocketAddr> {
    let listening: Vec<_> = recorded_hubs(paths)
        .into_iter()
        .filter_map(|pid| read_record(paths, pid))
        .filter(|record| record.address.port() == port && proves(record, PROOF_LIMIT))
        .map(|record| record.address)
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
        let left = wait_until.saturating_duration_since(Instant::now());
        if read_record(paths, child.id())
            .is_some_and(|record| proves(&record, left.min(PROOF_LIMIT)))
        {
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
        for (program, args, hub) in [
            ("/me/bin/factory", "/me/bin/factory serve", true),
            // Some systems give the bare name.
            ("factory", "/me/bin/factory serve", true),
            ("factory", "factory serve --port 4791", true),
            ("factory", "factory --json serve", true),
            ("/Two Words/factory", "/Two Words/factory serve", true),
            (
                "/Two Words/factory",
                "/Two Words/factory --json serve",
                true,
            ),
            ("/a serve/factory", "/a serve/factory status", false),
            ("/usr/bin/vim", "/usr/bin/vim notes.txt", false),
            ("vim", "vim /Two Words/factory serve", false),
            ("factory", "factory status", false),
            ("factory", "factory add serve", false),
            (
                "/b/factory",
                "/b/factory queue create --summary serve",
                false,
            ),
            ("/bin/sh", "/bin/sh -c serve", false),
            ("/bin/sh", "/bin/sh -c /b/factory serve", false),
            ("", "", false),
        ] {
            assert_eq!(is_hub_command_line(program, args), hub, "{program}: {args}");
        }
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

    /// The record of `address`, as a hub writes it.
    #[cfg(unix)]
    fn record(address: SocketAddr) -> String {
        serde_json::to_string(&HubRecord {
            address,
            ask: "a".repeat(64),
            answer: "b".repeat(64),
        })
        .unwrap()
    }

    /// The lock and a listener are there; only the answer tells.
    #[cfg(unix)]
    #[test]
    fn a_locked_record_counts_only_when_its_writer_answers() {
        let paths = home("writer");
        let _held = hold(&paths, 7, "");
        for (said, counts) in [
            (format!("HTTP/1.1 200 OK\r\n\r\n{}", "b".repeat(64)), true),
            // What it was asked, a cut answer, one with more, and none.
            (format!("HTTP/1.1 200 OK\r\n\r\n{}", "a".repeat(64)), false),
            (format!("HTTP/1.1 200 OK\r\n\r\n{}", "b".repeat(63)), false),
            (format!("HTTP/1.1 200 OK\r\n\r\n{}", "b".repeat(65)), false),
            (String::new(), false),
        ] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            fs::write(
                record_file(&paths, 7),
                record(listener.local_addr().unwrap()),
            )
            .unwrap();
            thread::scope(|scope| {
                scope.spawn(|| {
                    let (mut stream, _) = listener.accept().unwrap();
                    let mut asked = [0; 1024];
                    let count = stream.read(&mut asked).unwrap();
                    let asked = String::from_utf8_lossy(&asked[..count]).into_owned();
                    assert!(asked.contains(&"a".repeat(64)));
                    // Whoever listens never learns what the hub would say.
                    assert!(!asked.contains(&"b".repeat(64)));
                    stream.write_all(said.as_bytes()).unwrap();
                });
                assert_eq!(hub_address(&paths, 7).is_some(), counts, "{said}");
            });
        }
        // One that takes the connection and stays silent is not waited for.
        let silent = TcpListener::bind("127.0.0.1:0").unwrap();
        fs::write(record_file(&paths, 7), record(silent.local_addr().unwrap())).unwrap();
        let started = Instant::now();
        assert_eq!(hub_address(&paths, 7), None);
        assert!(started.elapsed() < PROOF_LIMIT + Duration::from_secs(5));
        fs::remove_dir_all(&paths.home).unwrap();
    }

    #[test]
    fn a_hub_proves_itself_only_to_who_read_its_record() {
        let paths = home("proof");
        let first = announce(&paths, "127.0.0.1:4790".parse().unwrap()).unwrap();
        let asked = read_record(&paths, std::process::id()).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let file = fs::metadata(record_file(&paths, std::process::id())).unwrap();
            assert_eq!(file.permissions().mode() & 0o777, 0o600);
        }
        assert_eq!(first.answer(Some(&asked.ask)), Some(asked.answer.as_str()));
        for wrong in [None, Some(""), Some(asked.answer.as_str())] {
            assert_eq!(first.answer(wrong), None);
        }
        // The next hub is another one.
        let next = announce(&paths, "127.0.0.1:4790".parse().unwrap()).unwrap();
        assert_eq!(next.answer(Some(&asked.ask)), None);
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
            let hub = hub::answer_at(listener, &paths, held, 1);
            assert_eq!(hub_address(&paths, own), Some(address));
            // Held, and this process runs, but it answers no more.
            let held = hub.join().unwrap();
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
        let whole = record("127.0.0.1:4790".parse().unwrap());
        let held = hold(&paths, 7, &whole);
        assert!(read_record(&paths, 7).is_some());
        drop(held);
        for length in 0..whole.len() {
            let _held = hold(&paths, 7, &whole[..length]);
            assert!(read_record(&paths, 7).is_none(), "{}", &whole[..length]);
        }
        for text in [
            whole.replace("127.0.0.1", "localhost"),
            whole.replace(":4790", ":0"),
            whole.replace(":4790", ""),
            whole.replace("\"127.0.0.1:4790\"", "null"),
            // Nothing that only the hub knows.
            whole.replace(&"b".repeat(64), ""),
            whole.replace('b', "a"),
            r#"{"address":"127.0.0.1:4790"}"#.to_string(),
            "127.0.0.1:4790".to_string(),
        ] {
            assert_ne!(text, whole);
            let _held = hold(&paths, 7, &text);
            assert!(read_record(&paths, 7).is_none(), "{text}");
        }
        assert!(read_record(&paths, 8).is_none());
        fs::remove_dir_all(&paths.home).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn readers_at_once_never_trust_the_record_of_an_ended_hub() {
        let paths = home("readers");
        drop(hold(&paths, 7, &record("127.0.0.1:4790".parse().unwrap())));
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
        let _living = hold(&paths, 8, &record("127.0.0.1:4791".parse().unwrap()));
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
