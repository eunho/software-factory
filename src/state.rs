use crate::util::{now_iso, read_json, write_json};
use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct FactoryPaths {
    pub home: PathBuf,
}

impl FactoryPaths {
    pub fn discover() -> Result<Self> {
        Ok(Self {
            home: crate::util::factory_home()?,
        })
    }

    pub fn with_home(home: impl Into<PathBuf>) -> Self {
        Self { home: home.into() }
    }

    pub fn config_file(&self) -> PathBuf {
        self.home.join("config.json")
    }

    pub fn specs_dir(&self) -> PathBuf {
        self.home.join("specs")
    }

    pub fn user_factories_dir(&self) -> PathBuf {
        self.specs_dir().join("factories")
    }

    pub fn user_agents_dir(&self) -> PathBuf {
        self.specs_dir().join("agents")
    }

    pub fn instances_dir(&self) -> PathBuf {
        self.home.join("instances")
    }

    pub fn instance_dir(&self, name: &str) -> PathBuf {
        self.instances_dir().join(name)
    }

    pub fn instance_file(&self, name: &str) -> PathBuf {
        self.instance_dir(name).join("instance.json")
    }

    pub fn queue_file(&self, name: &str) -> PathBuf {
        self.instance_dir(name).join("queue.json")
    }

    pub fn tickets_dir(&self, name: &str) -> PathBuf {
        self.instance_dir(name).join("tickets")
    }

    pub fn packets_dir(&self, name: &str) -> PathBuf {
        self.instance_dir(name).join("packets")
    }

    pub fn skills_dir(&self) -> PathBuf {
        self.home.join("skills")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.home.join("logs")
    }

    pub fn state_dir(&self) -> PathBuf {
        self.home.join("state")
    }

    pub fn events_file(&self) -> PathBuf {
        self.home.join("events.jsonl")
    }

    pub fn daemon_pid_file(&self) -> PathBuf {
        self.state_dir().join("hub.pid")
    }

    pub fn daemon_log_file(&self) -> PathBuf {
        self.logs_dir().join("hub.log")
    }

    pub fn ensure_dirs(&self) -> Result<()> {
        for dir in [
            self.home.clone(),
            self.specs_dir(),
            self.instances_dir(),
            self.logs_dir(),
            self.state_dir(),
        ] {
            fs::create_dir_all(&dir).with_context(|| format!("create {}", dir.display()))?;
        }
        Ok(())
    }

    pub fn load_config(&self) -> Result<UserConfig> {
        let path = self.config_file();
        // An unreadable directory is an error, not a missing file.
        if !path
            .try_exists()
            .with_context(|| format!("look for {}", path.display()))?
        {
            return Ok(UserConfig::default());
        }
        read_json(&path)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct UserConfig {
    pub daemon: DaemonConfig,
    pub isolation: IsolationConfig,
}

/// How agents and the gate are contained. `wrapper` is a command prefix
/// (for example `["sudo", "-u", "factory-agent", "--"]`, a container runner,
/// or a sandbox tool) put in front of every seat, per-run session, and gate
/// command. Empty: they run as the factory's own user. `doctor` warns when
/// YOLO is on with no wrapper.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct IsolationConfig {
    pub wrapper: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DaemonConfig {
    pub host: String,
    pub port: u16,
    pub token: Option<String>,
    pub poll_seconds: u64,
}

impl Default for DaemonConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 4790,
            token: None,
            poll_seconds: 15,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstanceState {
    pub name: String,
    pub spec_name: String,
    #[serde(default)]
    pub spec_ref: String,
    pub cwd: String,
    pub host: String,
    pub created_at: String,
    pub updated_at: String,
    pub status: String,
    #[serde(default)]
    pub culture_path: Option<String>,
    #[serde(default)]
    pub seats: Vec<SeatState>,
    #[serde(default)]
    pub paused: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeatState {
    pub address: String,
    pub pod: String,
    pub member: String,
    pub role: String,
    pub runtime: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    #[serde(default)]
    pub policy: Option<String>,
    pub cwd: String,
    pub session: String,
    pub startup_path: String,
    #[serde(default)]
    pub skills: Vec<String>,
    pub status: String,
    /// Set for a `per-run` seat: the dispatcher starts one session per queue
    /// item from it, and the seat has no persistent session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_template: Option<crate::agent::RunTemplate>,
    /// Set for an `on-demand` seat: the command that starts its session once
    /// there is work for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch: Option<String>,
    /// The queue item an `on-demand` seat was last started for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_for: Option<String>,
    /// The harness's session an `on-demand` seat was last started with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<AgentSession>,
}

/// What tells the session file of a harness (see `limits`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentSession {
    pub runtime: String,
    /// Codex cannot be given one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub started_at: chrono::DateTime<chrono::Utc>,
}

pub fn load_instance(paths: &FactoryPaths, name: &str) -> Result<InstanceState> {
    let path = paths.instance_file(name);
    if !path.exists() {
        bail!(
            "factory instance '{name}' is not known; run `factory up` first or check `factory ps`"
        );
    }
    read_json(&path)
}

pub fn save_instance(paths: &FactoryPaths, state: &InstanceState) -> Result<()> {
    let mut copy = state.clone();
    copy.updated_at = now_iso();
    write_json(&paths.instance_file(&state.name), &copy)
}

/// Every readable instance, plus one error line per unreadable record. The
/// dispatcher uses this so one damaged `instance.json` does not stop routing
/// for every other instance; `list_instances` stays strict for commands.
pub fn list_instances_lenient(paths: &FactoryPaths) -> (Vec<InstanceState>, Vec<String>) {
    let dir = paths.instances_dir();
    let Ok(entries) = fs::read_dir(&dir) else {
        return (Vec::new(), Vec::new());
    };
    let mut states = Vec::new();
    let mut errors = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path().join("instance.json");
        if path.exists() {
            match read_json::<InstanceState>(&path) {
                Ok(state) => states.push(state),
                Err(error) => errors.push(format!("{error:#}")),
            }
        }
    }
    states.sort_by(|left, right| left.name.cmp(&right.name));
    (states, errors)
}

pub fn list_instances(paths: &FactoryPaths) -> Result<Vec<InstanceState>> {
    let dir = paths.instances_dir();
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut states = Vec::new();
    for entry in fs::read_dir(&dir).with_context(|| format!("read {}", dir.display()))? {
        let entry = entry?;
        let path = entry.path().join("instance.json");
        if path.exists() {
            states.push(read_json::<InstanceState>(&path)?);
        }
    }
    states.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(states)
}

pub fn resolve_instance(paths: &FactoryPaths, explicit: Option<&str>) -> Result<String> {
    if let Some(name) = explicit {
        if !name.trim().is_empty() {
            if !paths.instance_file(name).exists() {
                bail!("factory instance '{name}' is not known");
            }
            return Ok(name.to_string());
        }
    }
    if let Ok(name) = std::env::var("FACTORY_INSTANCE") {
        if !name.trim().is_empty() {
            if !paths.instance_file(&name).exists() {
                bail!("FACTORY_INSTANCE names unknown instance '{name}'");
            }
            return Ok(name);
        }
    }
    let states = list_instances(paths)?;
    match states.as_slice() {
        [only] => Ok(only.name.clone()),
        [] => bail!("no factory instance is known; run `factory up` first"),
        many => {
            let names: Vec<_> = many.iter().map(|state| state.name.as_str()).collect();
            bail!(
                "several factory instances exist ({}); choose one with --instance or FACTORY_INSTANCE",
                names.join(", ")
            )
        }
    }
}

pub fn canonical_address(pod: &str, member: &str, instance: &str) -> String {
    format!("{pod}-{member}@{instance}")
}

#[derive(Debug, Clone)]
pub enum ResolvedDestination {
    Seat(Box<SeatState>),
    Human,
}

impl ResolvedDestination {
    pub fn address(&self) -> String {
        match self {
            Self::Seat(seat) => seat.address.clone(),
            Self::Human => "human".to_string(),
        }
    }
}

pub fn resolve_destination(state: &InstanceState, address: &str) -> Result<ResolvedDestination> {
    let raw = address.trim();
    if raw.is_empty() {
        bail!("empty seat address");
    }
    let (local_raw, domain) = match raw.split_once('@') {
        Some((local, domain)) => (local, Some(domain)),
        None => (raw, None),
    };
    if let Some(domain) = domain {
        if domain != state.name {
            bail!(
                "address '{raw}' belongs to instance '{domain}', not '{}'",
                state.name
            );
        }
    }
    let local = local_raw.trim();
    if local == "human" {
        return Ok(ResolvedDestination::Human);
    }
    if local.is_empty() {
        bail!("address '{raw}' has no seat name");
    }
    let dot_form = local.replace('.', "-");

    if let Some(seat) = state.seats.iter().find(|seat| {
        seat.address == raw
            || seat.address == format!("{local}@{}", state.name)
            || seat.address == format!("{dot_form}@{}", state.name)
            || format!("{}-{}", seat.pod, seat.member) == local
            || format!("{}-{}", seat.pod, seat.member) == dot_form
    }) {
        return Ok(ResolvedDestination::Seat(Box::new(seat.clone())));
    }

    let by_member: Vec<_> = state
        .seats
        .iter()
        .filter(|seat| seat.member == local || seat.role == local)
        .cloned()
        .collect();
    if by_member.len() == 1 {
        return Ok(ResolvedDestination::Seat(Box::new(by_member[0].clone())));
    }
    if by_member.len() > 1 {
        let names: Vec<_> = by_member.iter().map(|seat| seat.address.clone()).collect();
        bail!("seat name '{local}' is ambiguous ({})", names.join(", "));
    }

    let available: Vec<_> = state
        .seats
        .iter()
        .map(|seat| seat.address.clone())
        .collect();
    bail!(
        "unknown seat '{raw}' in instance '{}'; available seats: {}",
        state.name,
        available.join(", ")
    )
}

pub fn seat_for_role(state: &InstanceState, role: &str) -> Result<SeatState> {
    let wanted = if role == "human" || role == "answer" {
        "lead"
    } else {
        role
    };
    let matches: Vec<_> = state
        .seats
        .iter()
        .filter(|seat| seat.role == wanted || seat.member == wanted)
        .cloned()
        .collect();
    match matches.as_slice() {
        [one] => Ok(one.clone()),
        [] => {
            if role == "human" || role == "answer" {
                state
                    .seats
                    .first()
                    .cloned()
                    .ok_or_else(|| anyhow!("instance '{}' has no seats", state.name))
            } else {
                bail!("instance '{}' has no seat for role '{role}'", state.name)
            }
        }
        many => bail!(
            "instance '{}' has {} seats for role '{role}'; use a full address",
            state.name,
            many.len()
        ),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventRecord {
    pub at: String,
    pub host: String,
    pub event: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticket: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue_item: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    pub message: String,
}

#[derive(Debug, Default)]
pub struct NewEvent<'a> {
    pub event: &'a str,
    pub instance: Option<&'a str>,
    pub seat: Option<&'a str>,
    pub ticket: Option<&'a str>,
    pub queue_item: Option<&'a str>,
    pub detail: Option<&'a str>,
    pub message: &'a str,
}

/// Hold an instance's lifecycle lock: `up` and `down` read, change, and
/// write `instance.json` across many steps, and must not interleave.
pub fn lock_lifecycle(paths: &FactoryPaths, name: &str) -> Result<crate::util::FileLock> {
    let dir = paths.instance_dir(name);
    fs::create_dir_all(&dir)?;
    crate::util::FileLock::acquire(
        &dir.join("lifecycle.lock"),
        std::time::Duration::from_secs(2),
        &format!("instance '{name}' (another `up` or `down` is running)"),
    )
}

/// The repository `dir` is in, as one identity (the directory itself when it
/// is in none): the main checkout, also for its linked worktrees, which share
/// its branches.
pub fn repo_identity(dir: &Path) -> PathBuf {
    let common = crate::branch::git_output(
        dir,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )
    .map(|out| PathBuf::from(String::from_utf8_lossy(&out).trim()));
    common
        .map(|common| match common.parent() {
            Some(checkout) if common.ends_with(".git") => checkout.to_path_buf(),
            _ => common,
        })
        .and_then(|root| root.canonicalize().ok())
        .or_else(|| dir.canonicalize().ok())
        .unwrap_or_else(|| dir.to_path_buf())
}

/// A lock per repository, shared by every instance name, so two `up`s for
/// one repository cannot both pass the "already running" check.
pub fn lock_repository(
    paths: &FactoryPaths,
    repo: &Path,
    wait: std::time::Duration,
) -> Result<crate::util::FileLock> {
    let dir = paths.state_dir().join("repos");
    fs::create_dir_all(&dir)?;
    let key = crate::util::hash_str(&repo.display().to_string());
    crate::util::FileLock::acquire(
        &dir.join(format!("{key}.lock")),
        wait,
        &format!(
            "repository {} (another `up` or `add` is working there)",
            repo.display()
        ),
    )
}

/// A live instance other than `except` that owns `repo` (a `repo_identity`):
/// it runs there, or has an open ticket there.
/// An instance or ticket that cannot be read could be the owner: an error.
pub fn instance_owning(
    paths: &FactoryPaths,
    repo: &Path,
    except: &str,
) -> Result<Option<InstanceState>> {
    let (others, unreadable) = list_instances_lenient(paths);
    for other in others {
        let live = matches!(
            other.status.as_str(),
            "running" | "degraded" | "starting" | "stopping"
        );
        if other.name != except
            && live
            && (repo_identity(Path::new(&other.cwd)) == repo
                || open_ticket_repos(paths, &other.name)?.contains(repo))
        {
            return Ok(Some(other));
        }
    }
    if let Some(error) = unreadable.first() {
        bail!(
            "cannot tell who works in {}: an instance record is unreadable: {error}",
            repo.display()
        );
    }
    Ok(None)
}

/// The repositories an instance has open tickets in.
pub fn open_ticket_repos(
    paths: &FactoryPaths,
    instance: &str,
) -> Result<std::collections::BTreeSet<PathBuf>> {
    let checkouts: std::collections::BTreeSet<String> =
        crate::tickets::list_tickets(paths, instance)
            .with_context(|| format!("read the tickets of '{instance}'"))?
            .into_iter()
            .filter(|ticket| !matches!(ticket.state.as_str(), "done" | "wontfix"))
            .map(|ticket| ticket.repo)
            .collect();
    Ok(checkouts
        .iter()
        .map(|repo| repo_identity(Path::new(repo)))
        .collect())
}

pub fn emit_event(paths: &FactoryPaths, new_event: NewEvent<'_>) -> Result<()> {
    fs::create_dir_all(paths.home())?;
    let path = paths.events_file();
    // Rotation renames the file; two writers rotating at once would drop
    // the other's lines. The lock covers the size check, rename, and append.
    let _lock = crate::util::FileLock::acquire(
        &paths.home.join("events.jsonl.lock"),
        std::time::Duration::from_secs(5),
        "event log",
    )?;
    if let Ok(meta) = fs::metadata(&path) {
        if meta.len() > 5 * 1024 * 1024 {
            let rotated = paths.home.join("events.1.jsonl");
            let _ = fs::remove_file(&rotated);
            let _ = fs::rename(&path, &rotated);
        }
    }
    let record = EventRecord {
        at: now_iso(),
        host: crate::util::hostname(),
        event: new_event.event.to_string(),
        instance: new_event.instance.map(str::to_string),
        seat: new_event.seat.map(str::to_string),
        ticket: new_event.ticket.map(str::to_string),
        queue_item: new_event.queue_item.map(str::to_string),
        detail: new_event.detail.map(str::to_string),
        message: new_event.message.to_string(),
    };
    let mut line = serde_json::to_string(&record)?;
    line.push('\n');
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .with_context(|| format!("open {}", path.display()))?;
    file.write_all(line.as_bytes())?;
    Ok(())
}

pub fn read_events(paths: &FactoryPaths, limit: usize) -> Result<Vec<EventRecord>> {
    let path = paths.events_file();
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    let mut events: Vec<EventRecord> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    if events.len() > limit {
        events = events.split_off(events.len() - limit);
    }
    Ok(events)
}

pub fn current_host() -> String {
    crate::util::hostname()
}

pub fn state_dir_for(paths: &FactoryPaths, instance: &str) -> PathBuf {
    paths.instance_dir(instance)
}

pub fn discover_ticket_repo_from_cwd(start: &Path) -> Option<PathBuf> {
    crate::util::git_root(start)
}

impl FactoryPaths {
    fn home(&self) -> &Path {
        &self.home
    }
}
