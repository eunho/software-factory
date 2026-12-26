//! The machines a person named (`$FACTORY_HOME/machines.json`) and the check
//! of each over the system's `ssh`.

use crate::state::FactoryPaths;
use crate::tickets;
use crate::util::{self, FileLock};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// One machine's whole check, without the short close after a time-out.
const CHECK_LIMIT: Duration = Duration::from_secs(25);
const CLOSE_LIMIT: Duration = Duration::from_secs(3);
/// How much of what a call wrote is read, so a noisy machine cannot fill memory.
const KEPT: u64 = 64 * 1024;
/// The same for the probe's report, which holds only its own lines and may
/// spell long tool paths as three bytes for one.
const REPORT_KEPT: u64 = 1024 * 1024;
/// The longest socket path Unix takes everywhere, and what `ssh` appends to
/// the one it is given while opening it.
const SOCKET_PATH_MAX: usize = 103;
const SOCKET_SUFFIX: usize = 17;
/// What every report line starts with; anything else the remote shell prints
/// is dropped.
const MARK: &str = "@factory@ ";
/// Where tools are installed that a non-interactive shell does not look.
const TOOL_FOLDERS: &[&str] = &[
    "\"$HOME/.cargo/bin\"",
    "\"$HOME/.local/bin\"",
    "/opt/homebrew/bin",
    "/usr/local/bin",
    "/home/linuxbrew/.linuxbrew/bin",
];
/// Where Homebrew puts what it installs, on macOS and on Linux.
const BREW_FOLDERS: &str = "/opt/homebrew/bin:/usr/local/bin:/home/linuxbrew/.linuxbrew/bin";
/// The tools reported, and whether each has a sign-in.
const TOOLS: &[(&str, bool)] = &[
    ("factory", false),
    ("tmux", false),
    ("git", false),
    ("claude", true),
    ("codex", true),
    ("gh", true),
];

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MachineFile {
    machines: BTreeMap<String, Entry>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    destination: String,
}

/// One machine as listed. A hand-edited entry that breaks the rules carries
/// the reason and never its destination.
#[derive(Debug, Clone, Serialize)]
pub struct Machine {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub destination: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
}

fn list_file(paths: &FactoryPaths) -> PathBuf {
    paths.home.join("machines.json")
}

fn load(paths: &FactoryPaths) -> Result<MachineFile> {
    let path = list_file(paths);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(MachineFile::default())
        }
        Err(error) => return Err(error).with_context(|| format!("read {}", path.display())),
    };
    // The parser's own message can quote the file, and so a password in it.
    serde_json::from_str(&text).or_else(|error| {
        bail!(
            "{} is not a machine list (line {}, column {}); it is left as it is",
            path.display(),
            error.line(),
            error.column()
        )
    })
}

/// What a destination must be before it is stored or handed to `ssh`. The
/// reason never repeats the destination.
fn valid_destination(destination: &str) -> Result<(), &'static str> {
    if destination.is_empty() {
        return Err("the destination is empty");
    }
    if destination.starts_with('-') {
        return Err("a destination cannot start with '-'");
    }
    if destination
        .chars()
        .any(|ch| ch.is_whitespace() || ch.is_control())
    {
        return Err("a destination cannot hold white space or control characters");
    }
    let uri = destination.strip_prefix("ssh://");
    if let Some((user, _)) = uri.unwrap_or(destination).rsplit_once('@') {
        // `ssh` decodes the user of an ssh:// address, so %3A is a ':' too.
        if user.contains(':') || (uri.is_some() && user.to_ascii_lowercase().contains("%3a")) {
            return Err("a destination cannot carry a password; use key login");
        }
    }
    Ok(())
}

fn described(name: &str, entry: &Entry) -> Machine {
    let problem = if util::is_safe_name(name) {
        valid_destination(&entry.destination).err()
    } else {
        Some("not a safe name")
    };
    Machine {
        name: name.escape_default().to_string(),
        destination: problem.is_none().then(|| entry.destination.clone()),
        refused: problem.map(str::to_string),
    }
}

/// Every machine, sorted by name.
pub fn list(paths: &FactoryPaths) -> Result<Vec<Machine>> {
    Ok(load(paths)?
        .machines
        .iter()
        .map(|(name, entry)| described(name, entry))
        .collect())
}

fn for_a_person() -> Result<()> {
    if tickets::by_an_agent() {
        bail!("machines are added and removed by a person; an agent can list and check them");
    }
    Ok(())
}

fn change<T>(paths: &FactoryPaths, edit: impl FnOnce(&mut MachineFile) -> Result<T>) -> Result<T> {
    for_a_person()?;
    let _lock = FileLock::acquire(
        &paths.home.join("machines.json.lock"),
        Duration::from_secs(10),
        "the machine list",
    )?;
    let mut file = load(paths)?;
    let result = edit(&mut file)?;
    util::write_json(&list_file(paths), &file)?;
    Ok(result)
}

pub fn add(paths: &FactoryPaths, name: &str, destination: &str) -> Result<()> {
    change(paths, |file| {
        // Not echoed: swapped arguments would put a destination here.
        if !util::is_safe_name(name) {
            bail!("a machine name holds lower-case letters, digits, and inner dashes only");
        }
        if let Err(reason) = valid_destination(destination) {
            bail!("{reason}");
        }
        if file.machines.contains_key(name) {
            bail!("machine '{name}' is already in the list");
        }
        let destination = destination.to_string();
        file.machines
            .insert(name.to_string(), Entry { destination });
        Ok(())
    })
}

/// A name a person gives for a stored machine. It is held to the rule before the
/// list is searched, so a key typed into the file by hand is neither checked nor
/// removed by it.
fn safe(paths: &FactoryPaths, name: &str) -> Result<()> {
    // Not echoed: it may hold anything, a line break included.
    if !util::is_safe_name(name) {
        bail!(
            "a machine name holds lower-case letters, digits, and inner dashes only; \
             correct any other in {}",
            list_file(paths).display()
        );
    }
    Ok(())
}

fn unknown(name: &str) -> anyhow::Error {
    anyhow::anyhow!("no machine '{name}'")
}

pub fn remove(paths: &FactoryPaths, name: &str) -> Result<()> {
    remove_with(paths, &Ssh::from_env(), name)
}

fn remove_with(paths: &FactoryPaths, ssh: &Ssh, name: &str) -> Result<()> {
    let entry = change(paths, |file| {
        safe(paths, name)?;
        file.machines.remove(name).ok_or_else(|| unknown(name))
    })?;
    if valid_destination(&entry.destination).is_ok() {
        ssh.close(paths, name, &entry.destination);
    }
    Ok(())
}

/// The list as text.
pub fn render_list(machines: &[Machine]) -> String {
    if machines.is_empty() {
        return "no machines (add one with `factory machine add <name> <destination>`)\n".into();
    }
    let width = machines.iter().map(|m| m.name.len()).max().unwrap_or(0);
    machines
        .iter()
        .map(|machine| {
            let what = match (&machine.destination, &machine.refused) {
                (Some(destination), _) => destination.clone(),
                (None, reason) => format!("refused: {}", reason.as_deref().unwrap_or_default()),
            };
            format!("{:width$}  {what}\n", machine.name)
        })
        .collect()
}

/// The `ssh` program and the time one machine's check may take.
struct Ssh {
    program: OsString,
    limit: Duration,
}

/// What one `ssh` call left behind. No status means it ran out of time.
struct Said {
    status: Option<std::process::ExitStatus>,
    out: String,
    err: String,
}

/// The shared connection's socket for a machine, or why there is none.
fn socket(paths: &FactoryPaths, name: &str, destination: &str) -> Result<PathBuf, &'static str> {
    if !cfg!(unix) {
        return Err("this system has no sockets for it");
    }
    let folder = paths.home.join("ssh");
    let path = folder.join(util::hash_str(&format!("{name}\n{destination}")));
    let Some(text) = path.to_str() else {
        return Err("FACTORY_HOME is not UTF-8");
    };
    if text.len() + SOCKET_SUFFIX > SOCKET_PATH_MAX {
        return Err("FACTORY_HOME is too long for a socket path");
    }
    // `ssh` expands ${VARIABLE} in a socket path and has no escape for it.
    if text.contains("${") {
        return Err("FACTORY_HOME holds '${'");
    }
    private_folder(&folder).map_err(|_| "the socket folder cannot be made private")?;
    Ok(path)
}

fn private_folder(folder: &Path) -> std::io::Result<()> {
    fs::create_dir_all(folder)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(folder, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

impl Ssh {
    fn from_env() -> Self {
        Self {
            program: std::env::var_os("FACTORY_SSH_BIN")
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| "ssh".into()),
            limit: CHECK_LIMIT,
        }
    }

    /// `ssh` with the options every call carries, the sharing ones included.
    fn command(&self, socket: Option<&Path>) -> Command {
        let mut command = Command::new(&self.program);
        command.args(["-T", "-a", "-x"]);
        for option in [
            "BatchMode=yes",
            "ConnectTimeout=10",
            "StrictHostKeyChecking=yes",
            "ForwardAgent=no",
            "ForwardX11=no",
            "ClearAllForwardings=yes",
            "PermitLocalCommand=no",
            "RemoteCommand=none",
            "ServerAliveInterval=5",
            "ServerAliveCountMax=2",
        ] {
            command.args(["-o", option]);
        }
        match socket.and_then(Path::to_str) {
            // `%` starts a token in a socket path.
            Some(path) => command
                .args(["-o", "ControlMaster=auto", "-o", "ControlPersist=300"])
                .arg("-S")
                .arg(path.replace('%', "%%")),
            None => command.args(["-o", "ControlMaster=no", "-S", "none"]),
        };
        command
    }

    /// End the machine's shared connection and drop its socket.
    fn close(&self, paths: &FactoryPaths, name: &str, destination: &str) {
        let Ok(socket) = socket(paths, name, destination) else {
            return;
        };
        let mut command = self.command(Some(&socket));
        command.args(["-O", "exit", "--", destination]);
        // Nothing to close is the usual failure.
        let _ = within(command, "", CLOSE_LIMIT, KEPT);
        let _ = fs::remove_file(&socket);
    }
}

/// Run `command` with `input` on its standard input, never the person's, and
/// kill it at the limit. Files, not pipes: a shared connection that stays open
/// keeps a pipe open with it. `keep` bounds what is read of standard output.
fn within(mut command: Command, input: &str, limit: Duration, keep: u64) -> Result<Said> {
    // Machines are checked at once, so the clock alone may not tell them apart.
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let next = NEXT.fetch_add(1, Ordering::Relaxed);
    let scratch = util::temp_sibling(&std::env::temp_dir().join(format!("factory-ssh-{next}")));
    let mut folder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt as _;
        folder.mode(0o700);
    }
    folder.create(&scratch)?;
    let result = (|| {
        let (input_path, out_path, err_path) =
            (scratch.join("in"), scratch.join("out"), scratch.join("err"));
        fs::write(&input_path, input)?;
        let mut child = command
            .stdin(Stdio::from(fs::File::open(&input_path)?))
            .stdout(fs::File::create(&out_path)?)
            .stderr(fs::File::create(&err_path)?)
            .spawn()
            .context("run ssh")?;
        let started = Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait()? {
                break Some(status);
            }
            if started.elapsed() > limit {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        let read = |path: &Path, keep: u64| -> Result<String> {
            let mut bytes = Vec::new();
            fs::File::open(path)?.take(keep).read_to_end(&mut bytes)?;
            Ok(String::from_utf8_lossy(&bytes).into_owned())
        };
        Ok(Said {
            status,
            out: read(&out_path, keep)?,
            err: read(&err_path, KEPT)?,
        })
    })();
    let _ = fs::remove_dir_all(&scratch);
    result
}

/// The script `sh -s` runs on the other machine. It asks each tool in the
/// person's login shell, for their `PATH`, and in plain `sh` when that shell
/// cannot run it. What a sign-in status prints is thrown away there.
fn probe_script(folders: &[&str]) -> String {
    let folders = folders.join(":");
    let asked: String = TOOLS
        .iter()
        .map(|(tool, sign_in)| match (*tool, *sign_in) {
            ("claude", _) => "auth claude auth status\n".to_string(),
            ("codex", _) => "auth codex login status\n".to_string(),
            (_, true) => format!("auth {tool} auth status\n"),
            (_, false) => {
                let flag = if *tool == "tmux" { "-V" } else { "--version" };
                format!("version {tool} {flag}\n")
            }
        })
        .collect();
    format!(
        r#"probe() {{
cat <<'FACTORY_PROBE'
PATH="$PATH":{folders}
say() {{ printf '{MARK}%s\n' "$*"; }}
plain() (LC_ALL=C; case $1 in *[![:print:]]*) exit 1 ;; esac)
tool() {{
  found=$(command -v "$1" 2>/dev/null) || return 1
  case $found in /*) ;; *) return 1 ;; esac
  # A path that is not plain text goes as its bytes, so that none is lost.
  if plain "$found"; then
    say "tool $1 $found"
  else
    say "bytes $1" $(printf %s "$found" | od -An -v -tx1)
  fi
}}
version() {{
  tool "$1" || return 0
  say "version $1 $("$@" </dev/null 2>/dev/null | head -n 1)"
}}
auth() {{
  tool "$1" || return 0
  name=$1
  shift
  state=unknown
  if "$name" "$@" --help </dev/null 2>&1 | grep -q "$*"; then
    "$name" "$@" </dev/null >/dev/null 2>&1
    case $? in 0) state=yes ;; 1) state=no ;; esac
  fi
  say "auth $name $state"
}}
echo
say "os $(uname -s </dev/null 2>/dev/null)"
for manager in brew apt-get dnf yum apk pacman zypper pkg; do
  tool "$manager" && {{ say "pm $manager"; break; }}
done
tool sudo
tool doas
tool cargo
tool npm
{asked}say end
FACTORY_PROBE
}}
report=$(probe | "${{SHELL:-sh}}" -lc 'exec sh -s' 2>/dev/null)
case $report in
  *'{MARK}end'*) ;;
  *) report=$(probe | sh -s 2>/dev/null) ;;
esac
printf '%s\n' "$report" | grep '^{MARK}'
"#
    )
}

/// Text from the other machine, fit to print.
fn cleaned(text: &str, max: usize) -> String {
    let kept: String = text.chars().filter(|ch| !ch.is_control()).collect();
    util::truncate_chars(kept.trim(), max)
}

#[derive(Debug, Default)]
struct Probe {
    os: String,
    manager: Option<String>,
    /// Where each tool is, byte for byte: a fix command is built from it.
    found: BTreeMap<String, Vec<u8>>,
    versions: BTreeMap<String, String>,
    sign_ins: BTreeMap<String, &'static str>,
}

/// The report in `out`, if it is whole.
fn parse(out: &str) -> Option<Probe> {
    let mut probe = Probe::default();
    for line in out.lines().filter_map(|line| line.strip_prefix(MARK)) {
        let (key, rest) = line.split_once(' ').unwrap_or((line, ""));
        let (name, value) = rest.split_once(' ').unwrap_or((rest, ""));
        match key {
            "os" => probe.os = cleaned(rest, 40),
            "pm" => probe.manager = Some(cleaned(rest, 20)),
            "tool" => {
                probe
                    .found
                    .insert(name.to_string(), value.as_bytes().to_vec());
            }
            "bytes" => {
                // Unreadable bytes leave the tool found and its folder unknown.
                let path = value
                    .split_whitespace()
                    .map(|byte| u8::from_str_radix(byte, 16))
                    .collect::<Result<_, _>>()
                    .unwrap_or_default();
                probe.found.insert(name.to_string(), path);
            }
            "version" => {
                probe.versions.insert(name.to_string(), cleaned(value, 80));
            }
            "auth" => {
                let state = match value {
                    "yes" => "yes",
                    "no" => "no",
                    _ => "unknown",
                };
                probe.sign_ins.insert(name.to_string(), state);
            }
            "end" => return Some(probe),
            _ => {}
        }
    }
    None
}

#[derive(Debug, Serialize)]
pub struct Tool {
    pub name: &'static str,
    pub installed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signed_in: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fix: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct MachineReport {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub destination: Option<String>,
    /// Reachable and nothing missing.
    pub ok: bool,
    pub reachable: bool,
    pub state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fix: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<Tool>,
}

#[derive(Debug, Serialize)]
pub struct CheckReport {
    pub ok: bool,
    pub machines: Vec<MachineReport>,
    /// Why connections are not shared, when they are not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// A command for the person to run on the other machine, in a terminal there.
/// `program` is where the probe found what it starts with: a non-interactive
/// shell may not have that folder on its `PATH`.
fn remote(destination: &str, program: Option<&Vec<u8>>, command: &str) -> String {
    let folder = program
        .and_then(|path| path.rsplitn(2, |&byte| byte == b'/').nth(1))
        .filter(|folder| !folder.is_empty());
    let command = match folder {
        None => command.to_string(),
        Some(folder) => match std::str::from_utf8(folder) {
            Ok(text) if text.bytes().all(|byte| matches!(byte, b' '..=b'~')) => {
                // What a double-quoted word would still read goes in single quotes.
                if text.contains(['"', '$', '\\', '`']) {
                    let text = util::shell_quote(text);
                    format!("env PATH={text}:\"$PATH\" {command}")
                } else {
                    format!("env PATH=\"{text}:$PATH\" {command}")
                }
            }
            _ => spelled(folder, command),
        },
    };
    format!(
        "ssh -t {} {}",
        util::shell_quote(destination),
        util::shell_quote(&command)
    )
}

/// `command` with a folder that cannot be printed as it is: `printf` there
/// writes it back byte for byte from plain text. The `:` keeps a last line
/// break from being dropped by `$(...)`, and `sh` reads it whatever the login
/// shell is.
fn spelled(folder: &[u8], command: &str) -> String {
    let format: String = folder
        .iter()
        .map(|&byte| match byte {
            b'%' => "%%".to_string(),
            // What double quotes, or a quote around them, would not leave be.
            b'\\' | b'\'' | b'"' | b'$' | b'`' => format!("\\{byte:03o}"),
            b' '..=b'~' => char::from(byte).to_string(),
            _ => format!("\\{byte:03o}"),
        })
        .collect();
    let script =
        format!("folder=$(printf \"{format}:\") && exec env PATH=\"$folder$PATH\" {command}");
    format!("sh -c {}", util::shell_quote(&script))
}

/// `command` run as the administrator. `su` runs it unasked for root.
fn as_root(probe: &Probe, command: &str) -> String {
    match ["sudo", "doas"]
        .into_iter()
        .find(|name| probe.found.contains_key(*name))
    {
        Some(name) => format!("{name} {command}"),
        None => format!("su -c {}", util::shell_quote(command)),
    }
}

/// The fix for a tool that a system's package manager carries. Without one the
/// probe knows, Homebrew is installed first: it runs on macOS and Linux.
fn package_fix(destination: &str, tool: &str, probe: &Probe) -> String {
    // GitHub's CLI as its install instructions name it for each manager.
    const RPM_REPO: &str = "https://cli.github.com/packages/rpm/gh-cli.repo";
    let steps = match (probe.manager.as_deref(), tool) {
        (Some("brew"), _) => {
            let command = format!("brew install {tool}");
            return remote(destination, probe.found.get("brew"), &command);
        }
        (Some("apk"), "gh") => vec!["apk add github-cli".to_string()],
        (Some("apk"), _) => vec![format!("apk add {tool}")],
        (Some("pacman"), "gh") => vec!["pacman -S github-cli".to_string()],
        (Some("pacman"), _) => vec![format!("pacman -S {tool}")],
        (Some("yum"), "gh") => vec![
            "yum install yum-utils".to_string(),
            format!("yum-config-manager --add-repo {RPM_REPO}"),
            "yum install gh".to_string(),
        ],
        (Some("zypper"), "gh") => vec![
            format!("zypper addrepo {RPM_REPO}"),
            "zypper ref".to_string(),
            "zypper install gh".to_string(),
        ],
        (Some(manager @ ("apt-get" | "dnf" | "yum" | "zypper" | "pkg")), _) => {
            vec![format!("{manager} install {tool}")]
        }
        _ => {
            let command = format!(
                "/bin/bash -c \"$(curl -fsSL \
                 https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)\" \
                 && env PATH=\"{BREW_FOLDERS}:$PATH\" brew install {tool}"
            );
            return remote(destination, None, &command);
        }
    };
    let steps: Vec<String> = steps.iter().map(|step| as_root(probe, step)).collect();
    remote(destination, None, &steps.join(" && "))
}

fn install_fix(destination: &str, tool: &str, probe: &Probe) -> String {
    let found = |name: &str| probe.found.get(name);
    match tool {
        "factory" => {
            let install = "install --locked --git https://github.com/eunho/software-factory";
            match found("cargo") {
                Some(cargo) => remote(destination, Some(cargo), &format!("cargo {install}")),
                None => remote(
                    destination,
                    None,
                    &format!(
                        "curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh \
                         && \"$HOME/.cargo/bin/cargo\" {install}"
                    ),
                ),
            }
        }
        "claude" => remote(
            destination,
            None,
            "curl -fsSL https://claude.ai/install.sh | bash",
        ),
        "codex" => match found("npm") {
            Some(npm) => remote(destination, Some(npm), "npm install -g @openai/codex"),
            None => remote(
                destination,
                None,
                "curl -fsSL https://chatgpt.com/codex/install.sh | sh",
            ),
        },
        _ => package_fix(destination, tool, probe),
    }
}

fn sign_in_fix(destination: &str, tool: &str, probe: &Probe) -> String {
    let command = match tool {
        "claude" => "claude auth login",
        "codex" => "codex login --device-auth",
        _ => "gh auth login",
    };
    remote(destination, probe.found.get(tool), command)
}

fn tools(destination: &str, probe: &Probe) -> Vec<Tool> {
    TOOLS
        .iter()
        .map(|&(name, has_sign_in)| {
            let installed = probe.found.contains_key(name);
            let signed_in = (installed && has_sign_in)
                .then(|| probe.sign_ins.get(name).copied().unwrap_or("unknown"));
            let fix = if !installed {
                Some(install_fix(destination, name, probe))
            } else if signed_in == Some("no") {
                Some(sign_in_fix(destination, name, probe))
            } else {
                None
            };
            Tool {
                name,
                installed,
                version: probe.versions.get(name).cloned(),
                signed_in,
                fix,
            }
        })
        .collect()
}

fn failed(
    report: &mut MachineReport,
    state: &'static str,
    problem: impl Into<String>,
    fix: Option<String>,
) {
    report.state = state;
    report.problem = Some(problem.into());
    report.fix = fix;
}

/// Why `ssh` itself failed (exit 255), from what it wrote.
fn not_connected(report: &mut MachineReport, destination: &str, err: &str) {
    let quoted = util::shell_quote(destination);
    if err.contains("REMOTE HOST IDENTIFICATION HAS CHANGED") {
        failed(
            report,
            "changed-host-key",
            "the host key has changed",
            Some(format!(
                "verify the machine with whoever runs it before removing the old entry \
                 from known_hosts (`ssh {quoted}` names the line)"
            )),
        );
    } else if err.contains("Host key verification failed") || err.contains("host key is known for")
    {
        failed(
            report,
            "unknown-host-key",
            "unknown host key",
            Some(format!(
                "run `ssh {quoted}` yourself, compare the fingerprint, then answer yes"
            )),
        );
    } else if err.contains("Permission denied (")
        || err.contains("Too many authentication failures")
    {
        failed(
            report,
            "login-refused",
            "the sign-in was refused",
            Some(format!(
                "set up key login for {quoted} (for example `ssh-copy-id {quoted}`); \
                 a key with a passphrase must be in your ssh agent"
            )),
        );
    } else {
        let reason = err
            .lines()
            .map(|line| cleaned(line, 200))
            .find(|line| {
                !line.is_empty() && !line.starts_with("Warning:") && !line.starts_with("**")
            })
            .unwrap_or_else(|| "ssh failed and said nothing".to_string());
        failed(
            report,
            "unreachable",
            format!("unreachable: {reason}"),
            None,
        );
    }
}

fn check_one(
    paths: &FactoryPaths,
    ssh: &Ssh,
    machine: &Machine,
    socket: Option<&Path>,
    script: &str,
) -> MachineReport {
    let mut report = MachineReport {
        name: machine.name.clone(),
        destination: machine.destination.clone(),
        ok: false,
        reachable: false,
        state: "unreachable",
        problem: None,
        fix: None,
        tools: Vec::new(),
    };
    let Some(destination) = &machine.destination else {
        let reason = machine.refused.as_deref().unwrap_or_default();
        // `remove` takes only a safe name.
        let fix = if util::is_safe_name(&machine.name) {
            format!(
                "run `factory machine remove {}`, then add it again",
                machine.name
            )
        } else {
            format!("correct its name in {}", list_file(paths).display())
        };
        failed(
            &mut report,
            "refused",
            format!("refused: {reason}"),
            Some(fix),
        );
        return report;
    };
    let started = Instant::now();
    let call = |words: &[&str], input: &str, keep: u64| {
        let mut command = ssh.command(socket);
        command
            .args(words)
            .args(["--", destination.as_str(), "sh -s"]);
        let left = ssh.limit.saturating_sub(started.elapsed());
        within(command, input, left, keep)
    };
    let silent = format!("unreachable: no answer within {} s", ssh.limit.as_secs());
    // A jump is made by a second `ssh` that these options do not reach, so it
    // could prompt. `-G` prints the settings and connects nowhere. All of them
    // are read: the jump may come after any number of other lines.
    let settings = match call(&["-G"], "", u64::MAX) {
        Ok(settings) => settings,
        Err(error) => {
            failed(&mut report, "unreachable", format!("{error:#}"), None);
            return report;
        }
    };
    match settings.status {
        Some(status) if status.success() => {}
        Some(_) => {
            not_connected(&mut report, destination, &settings.err);
            return report;
        }
        None => {
            // As below: an earlier check's connection may still be open.
            ssh.close(paths, &machine.name, destination);
            failed(&mut report, "unreachable", silent, None);
            return report;
        }
    }
    if settings
        .out
        .lines()
        .any(|line| line.starts_with("proxyjump "))
    {
        failed(
            &mut report,
            "jump-host",
            "refused: your ssh settings reach it through a jump host (ProxyJump), \
             which is not supported",
            Some(
                "name a destination that `ssh` reaches directly, or set `ProxyJump none` \
                 for it in your ssh config if it can be reached that way"
                    .to_string(),
            ),
        );
        return report;
    }
    let said = match call(&[], script, REPORT_KEPT) {
        Ok(said) => said,
        Err(error) => {
            failed(&mut report, "unreachable", format!("{error:#}"), None);
            return report;
        }
    };
    let Some(status) = said.status else {
        // A dead shared connection would hold up the next check as well.
        ssh.close(paths, &machine.name, destination);
        failed(&mut report, "unreachable", silent, None);
        return report;
    };
    if let Some(probe) = parse(&said.out) {
        report.reachable = true;
        report.tools = tools(destination, &probe);
        report.ok = report
            .tools
            .iter()
            .all(|tool| tool.installed && tool.signed_in != Some("no"));
        report.state = if report.ok { "ready" } else { "incomplete" };
    } else if status.code() == Some(255) {
        not_connected(&mut report, destination, &said.err);
    } else if status.code().is_some() {
        report.reachable = true;
        failed(
            &mut report,
            "not-checkable",
            "reachable, but not checkable: it did not run the check (is there a POSIX sh?)",
            None,
        );
    } else {
        failed(
            &mut report,
            "unreachable",
            "unreachable: ssh was stopped",
            None,
        );
    }
    report
}

fn check_with(paths: &FactoryPaths, ssh: &Ssh, only: Option<&str>) -> Result<CheckReport> {
    if let Some(name) = only {
        safe(paths, name)?;
    }
    let mut machines = list(paths)?;
    if let Some(name) = only {
        machines.retain(|machine| machine.name == name);
        if machines.is_empty() {
            return Err(unknown(name));
        }
    }
    let mut note = None;
    let sockets: Vec<Option<PathBuf>> = machines
        .iter()
        .map(|machine| {
            let destination = machine.destination.as_deref()?;
            socket(paths, &machine.name, destination)
                .map_err(|why| note = Some(format!("connections are not shared: {why}")))
                .ok()
        })
        .collect();
    let script = probe_script(TOOL_FOLDERS);
    let machines: Vec<MachineReport> = std::thread::scope(|scope| {
        let running: Vec<_> = machines
            .iter()
            .zip(&sockets)
            .map(|(machine, socket)| {
                let script = &script;
                scope.spawn(move || check_one(paths, ssh, machine, socket.as_deref(), script))
            })
            .collect();
        running
            .into_iter()
            .map(|one| one.join().expect("a check panicked"))
            .collect()
    });
    Ok(CheckReport {
        ok: machines.iter().all(|machine| machine.ok),
        machines,
        note,
    })
}

/// Check every machine, or the one named, all at once.
pub fn check(paths: &FactoryPaths, only: Option<&str>) -> Result<CheckReport> {
    check_with(paths, &Ssh::from_env(), only)
}

/// The check as text.
pub fn render_check(report: &CheckReport) -> String {
    if report.machines.is_empty() {
        return render_list(&[]);
    }
    let mut text = String::new();
    for machine in &report.machines {
        let destination = machine.destination.as_deref().unwrap_or("-");
        let state = machine.problem.as_deref().unwrap_or(machine.state);
        text += &format!("{}  {destination}  {state}\n", machine.name);
        if let Some(fix) = &machine.fix {
            text += &format!("  fix: {fix}\n");
        }
        for tool in &machine.tools {
            let what = match (tool.installed, tool.signed_in, &tool.version) {
                (false, ..) => "missing".to_string(),
                (true, Some(signed_in), _) => format!("installed, signed in: {signed_in}"),
                (true, None, Some(version)) if !version.is_empty() => version.clone(),
                (true, None, _) => "installed, version unknown".to_string(),
            };
            text += &format!("  {:7}  {what}\n", tool.name);
            if let Some(fix) = &tool.fix {
                text += &format!("    fix: {fix}\n");
            }
        }
    }
    text
}

#[cfg(all(test, unix))]
#[path = "../tests/support/machines.rs"]
mod tests;
