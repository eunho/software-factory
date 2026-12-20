use crate::state::{self, emit_event, load_instance, NewEvent, ResolvedDestination};
use crate::util::{is_safe_name, now_iso, read_json, write_json};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs::{self, OpenOptions};
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QueueStatus {
    Queued,
    Claimed,
    Blocked,
    Done,
    Failed,
}

impl fmt::Display for QueueStatus {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Queued => "queued",
            Self::Claimed => "claimed",
            Self::Blocked => "blocked",
            Self::Done => "done",
            Self::Failed => "failed",
        };
        formatter.write_str(text)
    }
}

impl QueueStatus {
    pub fn parse(value: &str) -> Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "queued" => Ok(Self::Queued),
            "claimed" => Ok(Self::Claimed),
            "blocked" => Ok(Self::Blocked),
            "done" => Ok(Self::Done),
            "failed" => Ok(Self::Failed),
            other => {
                bail!("unknown queue status '{other}' (queued, claimed, blocked, done, failed)")
            }
        }
    }

    pub fn is_open(self) -> bool {
        matches!(self, Self::Queued | Self::Claimed | Self::Blocked)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueueEvent {
    pub at: String,
    pub actor: String,
    pub from: String,
    pub to: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueueItem {
    pub id: String,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_file: Option<String>,
    pub destination: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    pub status: QueueStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticket: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<String>,
    #[serde(default)]
    pub context: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claimed_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked_on: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default)]
    pub history: Vec<QueueEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct QueueFile {
    #[serde(default)]
    pub next_id: u64,
    #[serde(default)]
    pub items: Vec<QueueItem>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct QueueCounts {
    pub total: usize,
    pub queued: usize,
    pub claimed: usize,
    pub blocked: usize,
    pub done: usize,
    pub failed: usize,
}

#[derive(Debug, Clone, Default)]
pub struct NewQueueItem {
    pub destination: String,
    pub summary: String,
    pub body: Option<String>,
    pub body_file: Option<String>,
    pub source: Option<String>,
    pub ticket: Option<String>,
    pub phase: Option<String>,
    pub context: Vec<String>,
}

struct QueueLock {
    path: PathBuf,
}

impl Drop for QueueLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn acquire_lock(paths: &state::FactoryPaths, instance: &str) -> Result<QueueLock> {
    let path = paths.queue_file(instance).with_extension("json.lock");
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let start = Instant::now();
    loop {
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_) => return Ok(QueueLock { path }),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                if start.elapsed() > Duration::from_secs(5) {
                    bail!("queue for instance '{instance}' is locked by another process");
                }
                thread::sleep(Duration::from_millis(25));
            }
            Err(error) => {
                return Err(error).with_context(|| format!("lock {}", path.display()));
            }
        }
    }
}

fn load_queue_unlocked(paths: &state::FactoryPaths, instance: &str) -> Result<QueueFile> {
    let path = paths.queue_file(instance);
    if !path.exists() {
        return Ok(QueueFile::default());
    }
    let mut queue: QueueFile = read_json(&path)?;
    if queue.next_id == 0 {
        queue.next_id = queue
            .items
            .iter()
            .filter_map(|item| item.id.strip_prefix("q-"))
            .filter_map(|number| number.parse::<u64>().ok())
            .max()
            .unwrap_or(0)
            + 1;
    }
    Ok(queue)
}

fn save_queue_unlocked(
    paths: &state::FactoryPaths,
    instance: &str,
    queue: &QueueFile,
) -> Result<()> {
    write_json(&paths.queue_file(instance), queue)
}

fn canonical_for(state: &state::InstanceState, address: &str) -> Result<String> {
    match state::resolve_destination(state, address)? {
        ResolvedDestination::Seat(seat) => Ok(seat.address),
        ResolvedDestination::Human => Ok(format!("human@{}", state.name)),
    }
}

pub fn create_item(
    paths: &state::FactoryPaths,
    instance: &str,
    new_item: NewQueueItem,
) -> Result<QueueItem> {
    let instance_state = load_instance(paths, instance)?;
    let summary = new_item.summary.trim().to_string();
    if summary.is_empty() {
        bail!("queue item summary must not be empty");
    }
    let destination = canonical_for(&instance_state, &new_item.destination)?;
    if let Some(file) = &new_item.body_file {
        if !std::path::Path::new(file).exists() {
            bail!("body file '{file}' does not exist");
        }
    }
    let lock = acquire_lock(paths, instance)?;
    let mut queue = load_queue_unlocked(paths, instance)?;
    let id = format!("q-{:04}", queue.next_id.max(1));
    queue.next_id = queue.next_id.max(1) + 1;
    let now = now_iso();
    let item = QueueItem {
        id: id.clone(),
        summary,
        body: new_item.body,
        body_file: new_item.body_file,
        destination: destination.clone(),
        source: new_item.source,
        status: QueueStatus::Queued,
        ticket: new_item
            .ticket
            .map(|ticket| crate::util::normalize_ticket_id(&ticket)),
        phase: new_item.phase,
        context: new_item.context,
        claimed_by: None,
        blocked_reason: None,
        blocked_on: None,
        outcome: None,
        created_at: now.clone(),
        updated_at: now.clone(),
        history: vec![QueueEvent {
            at: now,
            actor: "factory".to_string(),
            from: "new".to_string(),
            to: "queued".to_string(),
            note: None,
        }],
    };
    queue.items.push(item.clone());
    save_queue_unlocked(paths, instance, &queue)?;
    drop(lock);
    let seat = destination
        .split('@')
        .next()
        .filter(|_| !destination.starts_with("human@"));
    emit_event(
        paths,
        NewEvent {
            event: "queue-created",
            instance: Some(instance),
            seat,
            ticket: item.ticket.as_deref(),
            queue_item: Some(&item.id),
            detail: item.phase.as_deref(),
            message: &format!("{} -> {}", item.id, item.destination),
        },
    )?;
    Ok(item)
}

pub fn load_all_items(paths: &state::FactoryPaths, instance: &str) -> Result<Vec<QueueItem>> {
    let queue = load_queue_unlocked(paths, instance)?;
    Ok(queue.items)
}

pub fn list_items(
    paths: &state::FactoryPaths,
    instance: &str,
    destination_filter: Option<&str>,
    status_filter: Option<&str>,
) -> Result<Vec<QueueItem>> {
    let instance_state = load_instance(paths, instance)?;
    let destination = match destination_filter {
        Some(filter) if !filter.trim().is_empty() => Some(canonical_for(&instance_state, filter)?),
        _ => None,
    };
    let status = match status_filter {
        Some(filter) if !filter.trim().is_empty() => Some(QueueStatus::parse(filter)?),
        _ => None,
    };
    let items = load_all_items(paths, instance)?;
    Ok(items
        .into_iter()
        .filter(|item| {
            destination
                .as_deref()
                .map(|dest| item.destination == dest)
                .unwrap_or(true)
        })
        .filter(|item| status.map(|wanted| item.status == wanted).unwrap_or(true))
        .collect())
}

pub fn get_item(paths: &state::FactoryPaths, instance: &str, id: &str) -> Result<QueueItem> {
    let queue = load_queue_unlocked(paths, instance)?;
    queue
        .items
        .into_iter()
        .find(|item| item.id == id)
        .ok_or_else(|| anyhow::anyhow!("queue item '{id}' not found in instance '{instance}'"))
}

fn actor_or_destination(item: &QueueItem, actor: Option<&str>) -> Result<String> {
    if let Some(actor) = actor.filter(|value| !value.trim().is_empty()) {
        return Ok(actor.trim().to_string());
    }
    if let Ok(seat) = std::env::var("FACTORY_SEAT") {
        if !seat.trim().is_empty() {
            return Ok(seat.trim().to_string());
        }
    }
    if item.destination.starts_with("human@") {
        bail!("a human attention item needs an explicit actor or destination");
    }
    Ok(item.destination.clone())
}

fn resolve_actor(instance_state: &state::InstanceState, actor: &str) -> Result<String> {
    if actor == "factory" || actor == "operator" || actor == "human" || actor == "system" {
        return Ok(actor.to_string());
    }
    canonical_for(instance_state, actor)
}

pub fn claim_item(
    paths: &state::FactoryPaths,
    instance: &str,
    id: &str,
    by: Option<&str>,
) -> Result<QueueItem> {
    let instance_state = load_instance(paths, instance)?;
    let lock = acquire_lock(paths, instance)?;
    let mut queue = load_queue_unlocked(paths, instance)?;
    let item = queue
        .items
        .iter_mut()
        .find(|item| item.id == id)
        .ok_or_else(|| anyhow::anyhow!("queue item '{id}' not found in instance '{instance}'"))?;
    if item.destination.starts_with("human@") {
        bail!("item '{id}' is in the human attention queue; resolve it instead of claiming it");
    }
    if !item.status.is_open() {
        bail!("item '{id}' is already {}", item.status);
    }
    if let Some(existing) = &item.claimed_by {
        let requested = by.unwrap_or(existing);
        let resolved = resolve_actor(&instance_state, requested)?;
        if &resolved == existing && item.status == QueueStatus::Claimed {
            return Ok(item.clone());
        }
        bail!("item '{id}' is already claimed by {existing}");
    }
    let actor_raw = actor_or_destination(item, by)?;
    let actor = resolve_actor(&instance_state, &actor_raw)?;
    if actor_raw != "factory" && actor_raw != "operator" && actor_raw != "system" {
        match state::resolve_destination(&instance_state, &actor_raw)? {
            ResolvedDestination::Seat(_) => {}
            ResolvedDestination::Human => bail!("a human attention item is not claimed by a seat"),
        }
    }
    let from = item.status.to_string();
    let now = now_iso();
    item.status = QueueStatus::Claimed;
    item.claimed_by = Some(actor.clone());
    item.blocked_reason = None;
    item.blocked_on = None;
    item.updated_at = now.clone();
    item.history.push(QueueEvent {
        at: now,
        actor: actor.clone(),
        from,
        to: "claimed".to_string(),
        note: None,
    });
    let result = item.clone();
    save_queue_unlocked(paths, instance, &queue)?;
    drop(lock);
    emit_event(
        paths,
        NewEvent {
            event: "queue-claimed",
            instance: Some(instance),
            seat: Some(&actor),
            ticket: result.ticket.as_deref(),
            queue_item: Some(&result.id),
            detail: result.phase.as_deref(),
            message: &format!("{} claimed by {}", result.id, actor),
        },
    )?;
    Ok(result)
}

pub fn complete_item(
    paths: &state::FactoryPaths,
    instance: &str,
    id: &str,
    outcome: Option<&str>,
    actor: Option<&str>,
) -> Result<QueueItem> {
    transition_finish(
        paths,
        instance,
        id,
        QueueStatus::Done,
        outcome,
        actor,
        "queue-done",
    )
}

pub fn fail_item(
    paths: &state::FactoryPaths,
    instance: &str,
    id: &str,
    outcome: Option<&str>,
    actor: Option<&str>,
) -> Result<QueueItem> {
    transition_finish(
        paths,
        instance,
        id,
        QueueStatus::Failed,
        outcome,
        actor,
        "queue-failed",
    )
}

fn transition_finish(
    paths: &state::FactoryPaths,
    instance: &str,
    id: &str,
    status: QueueStatus,
    outcome: Option<&str>,
    actor: Option<&str>,
    event_name: &str,
) -> Result<QueueItem> {
    let instance_state = load_instance(paths, instance)?;
    let lock = acquire_lock(paths, instance)?;
    let mut queue = load_queue_unlocked(paths, instance)?;
    let item = queue
        .items
        .iter_mut()
        .find(|item| item.id == id)
        .ok_or_else(|| anyhow::anyhow!("queue item '{id}' not found in instance '{instance}'"))?;
    if !item.status.is_open() {
        bail!("item '{id}' is already {}", item.status);
    }
    let actor_raw = actor
        .map(str::to_string)
        .or_else(|| item.claimed_by.clone())
        .or_else(|| std::env::var("FACTORY_SEAT").ok())
        .or_else(|| {
            if item.destination.starts_with("human@") {
                Some("operator".to_string())
            } else {
                Some(item.destination.clone())
            }
        })
        .ok_or_else(|| anyhow::anyhow!("no actor for queue item '{id}'"))?;
    let actor = resolve_actor(&instance_state, &actor_raw)?;
    let from = item.status.to_string();
    let now = now_iso();
    item.status = status;
    item.outcome = outcome.map(str::to_string);
    item.updated_at = now.clone();
    item.history.push(QueueEvent {
        at: now,
        actor: actor.clone(),
        from,
        to: status.to_string(),
        note: outcome.map(str::to_string),
    });
    let result = item.clone();
    save_queue_unlocked(paths, instance, &queue)?;
    drop(lock);
    emit_event(
        paths,
        NewEvent {
            event: event_name,
            instance: Some(instance),
            seat: Some(&actor),
            ticket: result.ticket.as_deref(),
            queue_item: Some(&result.id),
            detail: result.phase.as_deref(),
            message: &format!("{} {} by {}", result.id, status, actor),
        },
    )?;
    Ok(result)
}

pub fn block_item(
    paths: &state::FactoryPaths,
    instance: &str,
    id: &str,
    reason: Option<&str>,
    blocked_on: Option<&str>,
    actor: Option<&str>,
) -> Result<QueueItem> {
    let instance_state = load_instance(paths, instance)?;
    let lock = acquire_lock(paths, instance)?;
    let mut queue = load_queue_unlocked(paths, instance)?;
    let item = queue
        .items
        .iter_mut()
        .find(|item| item.id == id)
        .ok_or_else(|| anyhow::anyhow!("queue item '{id}' not found in instance '{instance}'"))?;
    if !item.status.is_open() {
        bail!("item '{id}' is already {}", item.status);
    }
    let actor_raw = actor_or_destination(item, actor)?;
    let actor = resolve_actor(&instance_state, &actor_raw)?;
    let from = item.status.to_string();
    let now = now_iso();
    item.status = QueueStatus::Blocked;
    item.blocked_reason = reason.map(str::to_string);
    item.blocked_on = blocked_on.map(str::to_string);
    item.updated_at = now.clone();
    item.history.push(QueueEvent {
        at: now,
        actor: actor.clone(),
        from,
        to: "blocked".to_string(),
        note: reason.map(str::to_string),
    });
    let result = item.clone();
    save_queue_unlocked(paths, instance, &queue)?;
    drop(lock);
    emit_event(
        paths,
        NewEvent {
            event: "queue-blocked",
            instance: Some(instance),
            seat: Some(&actor),
            ticket: result.ticket.as_deref(),
            queue_item: Some(&result.id),
            detail: result.phase.as_deref(),
            message: &format!("{} blocked", result.id),
        },
    )?;
    Ok(result)
}

pub fn handoff_item(
    paths: &state::FactoryPaths,
    instance: &str,
    id: &str,
    to: &str,
    note: Option<&str>,
    actor: Option<&str>,
) -> Result<QueueItem> {
    let instance_state = load_instance(paths, instance)?;
    let destination = canonical_for(&instance_state, to)?;
    let lock = acquire_lock(paths, instance)?;
    let mut queue = load_queue_unlocked(paths, instance)?;
    let item = queue
        .items
        .iter_mut()
        .find(|item| item.id == id)
        .ok_or_else(|| anyhow::anyhow!("queue item '{id}' not found in instance '{instance}'"))?;
    if !item.status.is_open() {
        bail!("item '{id}' is already {}", item.status);
    }
    let actor_raw = actor
        .map(str::to_string)
        .or_else(|| item.claimed_by.clone())
        .or_else(|| std::env::var("FACTORY_SEAT").ok())
        .unwrap_or_else(|| "factory".to_string());
    let actor = resolve_actor(&instance_state, &actor_raw)?;
    let from = item.status.to_string();
    let now = now_iso();
    item.destination = destination.clone();
    item.status = QueueStatus::Queued;
    item.claimed_by = None;
    item.blocked_reason = None;
    item.blocked_on = None;
    item.updated_at = now.clone();
    item.history.push(QueueEvent {
        at: now,
        actor: actor.clone(),
        from,
        to: "queued".to_string(),
        note: note.map(str::to_string),
    });
    let result = item.clone();
    save_queue_unlocked(paths, instance, &queue)?;
    drop(lock);
    emit_event(
        paths,
        NewEvent {
            event: "queue-handoff",
            instance: Some(instance),
            seat: Some(&destination),
            ticket: result.ticket.as_deref(),
            queue_item: Some(&result.id),
            detail: result.phase.as_deref(),
            message: &format!("{} -> {}", result.id, destination),
        },
    )?;
    Ok(result)
}

pub fn open_item_for(
    paths: &state::FactoryPaths,
    instance: &str,
    ticket: Option<&str>,
    phase: Option<&str>,
) -> Result<Option<QueueItem>> {
    let Some(ticket) = ticket else {
        return Ok(None);
    };
    let wanted_ticket = crate::util::normalize_ticket_id(ticket);
    let items = load_all_items(paths, instance)?;
    Ok(items.into_iter().find(|item| {
        item.status.is_open()
            && item.ticket.as_deref() == Some(wanted_ticket.as_str())
            && phase
                .map(|wanted| item.phase.as_deref() == Some(wanted))
                .unwrap_or(true)
    }))
}

pub fn open_human_item_for_ticket(
    paths: &state::FactoryPaths,
    instance: &str,
    ticket: &str,
) -> Result<Option<QueueItem>> {
    let wanted_ticket = crate::util::normalize_ticket_id(ticket);
    let items = load_all_items(paths, instance)?;
    Ok(items.into_iter().find(|item| {
        item.status.is_open()
            && item.destination.starts_with("human@")
            && item.ticket.as_deref() == Some(wanted_ticket.as_str())
    }))
}

pub fn resolve_human_items_for_ticket(
    paths: &state::FactoryPaths,
    instance: &str,
    ticket: &str,
    outcome: &str,
) -> Result<usize> {
    let wanted_ticket = crate::util::normalize_ticket_id(ticket);
    let mut resolved = 0;
    let ids: Vec<String> = load_all_items(paths, instance)?
        .into_iter()
        .filter(|item| {
            item.status.is_open()
                && item.destination.starts_with("human@")
                && item.ticket.as_deref() == Some(wanted_ticket.as_str())
        })
        .map(|item| item.id)
        .collect();
    for id in ids {
        if complete_item(paths, instance, &id, Some(outcome), Some("operator")).is_ok() {
            resolved += 1;
        }
    }
    Ok(resolved)
}

pub fn transitions(item: &QueueItem) -> &[QueueEvent] {
    &item.history
}

pub fn counts(items: &[QueueItem]) -> QueueCounts {
    let mut counts = QueueCounts {
        total: items.len(),
        ..QueueCounts::default()
    };
    for item in items {
        match item.status {
            QueueStatus::Queued => counts.queued += 1,
            QueueStatus::Claimed => counts.claimed += 1,
            QueueStatus::Blocked => counts.blocked += 1,
            QueueStatus::Done => counts.done += 1,
            QueueStatus::Failed => counts.failed += 1,
        }
    }
    counts
}

pub fn queue_counts(paths: &state::FactoryPaths, instance: &str) -> Result<QueueCounts> {
    Ok(counts(&load_all_items(paths, instance)?))
}

pub fn validate_instance_name(name: &str) -> Result<()> {
    if !is_safe_name(name) {
        bail!("instance name '{name}' must use lowercase letters, digits, and dashes");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{FactoryPaths, InstanceState, SeatState};
    use std::fs;

    fn fixture(tag: &str) -> (FactoryPaths, String, String) {
        let home = std::env::temp_dir().join(format!(
            "sdlc-factory-queue-{tag}-{}-{}",
            std::process::id(),
            crate::util::now_iso().replace(':', "-")
        ));
        let paths = FactoryPaths::with_home(&home);
        let name = "demo".to_string();
        fs::create_dir_all(paths.instance_dir(&name)).unwrap();
        let state = InstanceState {
            name: name.clone(),
            spec_name: "sdlc-factory".to_string(),
            spec_ref: "builtin:sdlc-factory".to_string(),
            cwd: home.display().to_string(),
            host: "test-host".to_string(),
            created_at: now_iso(),
            updated_at: now_iso(),
            status: "running".to_string(),
            culture_path: None,
            paused: false,
            seats: vec![
                seat("delivery", "build", "build", &name),
                seat("assurance", "review", "review", &name),
            ],
        };
        write_json(&paths.instance_file(&name), &state).unwrap();
        (paths, name, home.display().to_string())
    }

    fn seat(pod: &str, member: &str, role: &str, instance: &str) -> SeatState {
        SeatState {
            address: format!("{pod}-{member}@{instance}"),
            pod: pod.to_string(),
            member: member.to_string(),
            role: role.to_string(),
            runtime: "claude-code".to_string(),
            model: None,
            policy: None,
            cwd: ".".to_string(),
            session: format!("factory-{instance}-{pod}-{member}"),
            startup_path: "startup.md".to_string(),
            skills: vec![],
            status: "running".to_string(),
        }
    }

    #[test]
    fn item_lifecycle_claim_handoff_complete() {
        let (paths, instance, _) = fixture("life");
        let item = create_item(
            &paths,
            &instance,
            NewQueueItem {
                destination: "delivery-build".to_string(),
                summary: "T-1 build".to_string(),
                body: Some("packet points to files".to_string()),
                ticket: Some("T-1".to_string()),
                phase: Some("build".to_string()),
                ..NewQueueItem::default()
            },
        )
        .unwrap();
        assert_eq!(item.id, "q-0001");
        assert_eq!(item.destination, "delivery-build@demo");
        assert_eq!(item.status, QueueStatus::Queued);

        let claimed = claim_item(&paths, &instance, &item.id, Some("delivery-build")).unwrap();
        assert_eq!(claimed.status, QueueStatus::Claimed);
        assert_eq!(claimed.claimed_by.as_deref(), Some("delivery-build@demo"));
        assert!(claim_item(&paths, &instance, &item.id, Some("assurance-review")).is_err());

        let handed = handoff_item(
            &paths,
            &instance,
            &item.id,
            "assurance-review",
            Some("ready"),
            None,
        )
        .unwrap();
        assert_eq!(handed.destination, "assurance-review@demo");
        assert_eq!(handed.status, QueueStatus::Queued);
        assert!(handed.claimed_by.is_none());

        let claimed2 = claim_item(&paths, &instance, &item.id, Some("assurance-review")).unwrap();
        assert_eq!(
            claimed2.claimed_by.as_deref(),
            Some("assurance-review@demo")
        );
        let done = complete_item(&paths, &instance, &item.id, Some("done"), None).unwrap();
        assert_eq!(done.status, QueueStatus::Done);
        assert_eq!(done.history.len(), 5);
    }

    #[test]
    fn human_item_is_resolved_not_claimed() {
        let (paths, instance, _) = fixture("human");
        let item = create_item(
            &paths,
            &instance,
            NewQueueItem {
                destination: "human".to_string(),
                summary: "T-2 needs a decision".to_string(),
                ticket: Some("t-2".to_string()),
                ..NewQueueItem::default()
            },
        )
        .unwrap();
        assert_eq!(item.destination, "human@demo");
        assert!(claim_item(&paths, &instance, &item.id, Some("delivery-build")).is_err());
        let resolved =
            resolve_human_items_for_ticket(&paths, &instance, "T-2", "answered").unwrap();
        assert_eq!(resolved, 1);
        assert_eq!(
            get_item(&paths, &instance, &item.id).unwrap().status,
            QueueStatus::Done
        );
    }

    #[test]
    fn events_do_not_repeat_item_body() {
        let (paths, instance, _) = fixture("events");
        let secret_text = "ISSUE TEXT SHOULD NEVER BE IN EVENT";
        create_item(
            &paths,
            &instance,
            NewQueueItem {
                destination: "delivery-build".to_string(),
                summary: "T-3 build".to_string(),
                body: Some(secret_text.to_string()),
                ticket: Some("t-3".to_string()),
                phase: Some("build".to_string()),
                ..NewQueueItem::default()
            },
        )
        .unwrap();
        let events = state::read_events(&paths, 10).unwrap();
        let joined = serde_json::to_string(&events).unwrap();
        assert!(!joined.contains(secret_text));
        assert!(
            !joined.contains("T-3 build"),
            "summary should not be copied into events"
        );
    }

    #[test]
    fn unknown_destination_is_rejected() {
        let (paths, instance, _) = fixture("unknown");
        let error = create_item(
            &paths,
            &instance,
            NewQueueItem {
                destination: "nobody".to_string(),
                summary: "x".to_string(),
                ..NewQueueItem::default()
            },
        )
        .unwrap_err();
        assert!(error.to_string().contains("unknown seat"));
    }
}
