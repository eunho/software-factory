use crate::errors::{Kind, SessionError};
use crate::questions::{step, Asked, Why};
use crate::state::{self, emit_event, load_instance, NewEvent, ResolvedDestination};
use crate::util::{is_safe_name, now_iso, read_json, write_json, FileLock};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs;
use std::time::Duration;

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
    /// The router decision that created this item. Replaying the same
    /// decision (a crash between the queue write and the ticket save) finds
    /// this item instead of creating a second one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dedup_key: Option<String>,
    /// The ticket's answer count the item's packet delivered. A run of this
    /// item has seen those answers, not ones recorded after the packet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers_delivered: Option<u32>,
    /// What the packet was written for (`sdlc::basis`): admission refuses the
    /// item when the ticket has moved on, even within the same phase.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basis: Option<String>,
    /// The branch head the packet was written at (with a `basis`; `None`: no
    /// branch yet). A run of this item starts from it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<String>,
    /// The question is whether to merge this commit. Only `approve-merge`
    /// approves it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merge: Option<String>,
    /// The run that holds the claim (`runs::Run`), if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// How many times the watchdog took this item back from a dead or silent
    /// run.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub retries: u32,
    /// The claims before a person handed this item back after errors: their runs
    /// no longer say what comes next.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub settled_claims: u32,
}

fn is_zero(value: &u32) -> bool {
    *value == 0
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
    pub dedup_key: Option<String>,
    pub answers_delivered: Option<u32>,
    pub basis: Option<String>,
    pub head: Option<String>,
    pub merge: Option<String>,
    /// For an item that waits for a person: why. Kept in the question's own
    /// file, never on the item, which every queue output prints.
    pub asked: Option<Asked>,
}

fn acquire_lock(paths: &state::FactoryPaths, instance: &str) -> Result<FileLock> {
    let path = paths.queue_file(instance).with_extension("json.lock");
    FileLock::acquire(
        &path,
        Duration::from_secs(5),
        &format!("queue for instance '{instance}'"),
    )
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
    create_item_once(paths, instance, new_item).map(|(item, _)| item)
}

/// Create an item, or return the item an earlier identical decision created
/// (same `dedup_key`, any status). The flag is true when the item is new.
pub fn create_item_once(
    paths: &state::FactoryPaths,
    instance: &str,
    new_item: NewQueueItem,
) -> Result<(QueueItem, bool)> {
    let instance_state = load_instance(paths, instance)?;
    let summary = new_item.summary.trim().to_string();
    if summary.is_empty() {
        bail!("queue item summary must not be empty");
    }
    // Metadata is typed: summaries are one short line (they reach the board
    // and events), phases are the cycle's own, tickets are ids.
    if summary.contains(['\n', '\r']) || summary.chars().count() > 200 {
        bail!("queue item summary must be one line of at most 200 characters; put details in --body-file");
    }
    if let Some(phase) = new_item.phase.as_deref() {
        if !(crate::sdlc::PHASES.contains(&phase) || matches!(phase, "triage" | "answer")) {
            bail!(
                "unknown phase '{phase}' (use triage, answer, or one of: {})",
                crate::sdlc::PHASES.join(", ")
            );
        }
    }
    if let Some(ticket) = new_item.ticket.as_deref() {
        if !crate::util::is_safe_name(&crate::util::normalize_ticket_id(ticket)) {
            bail!("invalid ticket id '{ticket}'");
        }
    }
    let destination = canonical_for(&instance_state, &new_item.destination)?;
    if let Some(ticket) = new_item
        .ticket
        .as_deref()
        .filter(|_| !destination.starts_with("human@"))
    {
        if let Some(why) = crate::tickets::not_approved(paths, instance, ticket) {
            bail!("{why}");
        }
    }
    if let Some(file) = &new_item.body_file {
        if !std::path::Path::new(file).exists() {
            bail!("body file '{file}' does not exist");
        }
    }
    let lock = acquire_lock(paths, instance)?;
    let mut queue = load_queue_unlocked(paths, instance)?;
    if let Some(key) = new_item.dedup_key.as_deref() {
        // A key names one decision for one ticket and destination; an item
        // for another ticket or seat is never a replay of this one.
        let wanted_ticket = new_item
            .ticket
            .as_deref()
            .map(crate::util::normalize_ticket_id);
        // A withdrawn item never ran: it is no replay of a finished
        // dispatch, so the decision is queued again.
        if let Some(existing) = queue.items.iter().find(|item| {
            item.dedup_key.as_deref() == Some(key)
                && item.ticket == wanted_ticket
                && item.destination == destination
                && !item
                    .outcome
                    .as_deref()
                    .is_some_and(|outcome| outcome.starts_with("withdrawn:"))
        }) {
            return Ok((existing.clone(), false));
        }
    }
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
        dedup_key: new_item.dedup_key,
        answers_delivered: new_item.answers_delivered,
        basis: new_item.basis,
        head: new_item.head,
        merge: new_item.merge,
        run: None,
        retries: 0,
        settled_claims: 0,
    };
    queue.items.push(item.clone());
    if destination.starts_with("human@") {
        crate::questions::begin(paths, instance, &id, new_item.asked.unwrap_or_default())?;
    }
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
    Ok((item, true))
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
    if let Some(item) = queue.items.into_iter().find(|item| item.id == id) {
        return Ok(item);
    }
    archived_items(paths, instance)
        .into_iter()
        .rev()
        .find(|item| item.id == id)
        .ok_or_else(|| anyhow::anyhow!("queue item '{id}' not found in instance '{instance}'"))
}

fn archive_file(paths: &state::FactoryPaths, instance: &str) -> std::path::PathBuf {
    paths
        .queue_file(instance)
        .with_file_name("queue-archive.jsonl")
}

/// Items moved out of `queue.json` by `archive_closed`, oldest first.
/// Archived items, latest copy per id (a retried archive may repeat one).
pub fn archived_items(paths: &state::FactoryPaths, instance: &str) -> Vec<QueueItem> {
    let mut items: Vec<QueueItem> = Vec::new();
    for item in fs::read_to_string(archive_file(paths, instance))
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str::<QueueItem>(line).ok())
    {
        match items.iter_mut().find(|known| known.id == item.id) {
            Some(known) => *known = item,
            None => items.push(item),
        }
    }
    items
}

/// Cut an unterminated last line (a torn append) off the archive, so the
/// next append starts on a line of its own. Caller holds the queue lock.
fn repair_archive_tail(path: &std::path::Path) -> Result<()> {
    let Ok(bytes) = fs::read(path) else {
        return Ok(());
    };
    if bytes.is_empty() || bytes.ends_with(b"\n") {
        return Ok(());
    }
    let keep = bytes
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |at| at + 1);
    let file = fs::OpenOptions::new().write(true).open(path)?;
    file.set_len(keep as u64)?;
    file.sync_all()?;
    Ok(())
}

/// Move items closed more than `days` ago from `queue.json` to
/// `queue-archive.jsonl`, so the live file stays small. Recent closed items
/// stay: a replayed dispatch finds its item by `dedup_key` among them.
/// Returns how many items moved.
pub fn archive_closed(paths: &state::FactoryPaths, instance: &str, days: i64) -> Result<usize> {
    let cutoff = chrono::Utc::now() - chrono::Duration::days(days);
    let lock = acquire_lock(paths, instance)?;
    let mut queue = load_queue_unlocked(paths, instance)?;
    let (old, keep): (Vec<QueueItem>, Vec<QueueItem>) = queue.items.into_iter().partition(|item| {
        !item.status.is_open()
            && chrono::DateTime::parse_from_rfc3339(&item.updated_at)
                .is_ok_and(|updated| updated < cutoff)
    });
    queue.items = keep;
    if old.is_empty() {
        return Ok(0);
    }
    // Append first: a crash before the queue write leaves a duplicate in the
    // archive, never a lost item.
    let mut lines = String::new();
    for item in &old {
        lines.push_str(&serde_json::to_string(item)?);
        lines.push('\n');
    }
    let archive = archive_file(paths, instance);
    repair_archive_tail(&archive)?;
    {
        use std::io::Write as _;
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&archive)?;
        file.write_all(lines.as_bytes())?;
        file.sync_all()?;
    }
    // Verify the batch landed before dropping the items from the queue.
    let archived = archived_items(paths, instance);
    if let Some(missing) = old
        .iter()
        .find(|item| !archived.iter().any(|known| known.id == item.id))
    {
        bail!(
            "archive write did not persist {}; the queue keeps it",
            missing.id
        );
    }
    save_queue_unlocked(paths, instance, &queue)?;
    drop(lock);
    Ok(old.len())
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

fn seat_env() -> Option<String> {
    std::env::var("FACTORY_SEAT")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn is_seat_actor(actor: &str) -> bool {
    !matches!(actor, "factory" | "operator" | "human" | "system")
}

/// The calling seat's canonical address, when the call comes from a seat
/// process (`FACTORY_SEAT` set).
pub(crate) fn calling_seat(instance_state: &state::InstanceState) -> Result<Option<String>> {
    match seat_env() {
        Some(seat) => canonical_for(instance_state, &seat)
            .map(Some)
            .with_context(|| format!("FACTORY_SEAT '{seat}' is not a seat of this instance")),
        None => Ok(None),
    }
}

/// A seat process acts only as itself: never as the factory, the operator,
/// a person, or another seat.
fn check_seat_actor(calling: Option<&str>, actor: &str) -> Result<()> {
    if let Some(seat) = calling {
        if actor != seat {
            bail!("seat {seat} cannot act as '{actor}'; a seat acts only as itself");
        }
    }
    Ok(())
}

/// Custody rules for closing, blocking, or handing off an item.
///
/// - A per-run process (`FACTORY_RUN` set) may act only while its run is the
///   item's current run: a run the watchdog took back is fenced out.
/// - A seat process (`FACTORY_SEAT` set) acts only as itself and never
///   closes a person's attention item.
/// - A seat that acts on a work item must hold its claim. `checked` is true
///   when the actor was named (`--actor`) or the call comes from a seat.
fn check_custody(
    item: &QueueItem,
    actor: &str,
    checked: bool,
    calling: Option<&str>,
) -> Result<()> {
    if let Ok(run) = std::env::var("FACTORY_RUN") {
        if !run.is_empty() && item.run.as_deref() != Some(run.as_str()) {
            bail!(
                "run '{run}' no longer holds item '{}'; it was taken back: stop work on it",
                item.id
            );
        }
    }
    check_seat_actor(calling, actor)?;
    // A seat closes a work item only by presenting the run it holds, so a
    // task whose claim was taken back (even by the same seat, for a new run)
    // cannot close the replacement's item.
    if calling.is_some()
        && !item.destination.starts_with("human@")
        && std::env::var("FACTORY_RUN").map_or(true, |run| run.trim().is_empty())
    {
        bail!(
            "a seat names the run it holds: pass `--run <run>` with the run `factory queue claim` gave you"
        );
    }
    if item.destination.starts_with("human@") {
        if calling.is_some() {
            bail!(
                "item '{}' waits on a person; a seat records the decision with `factory answer --factory` instead",
                item.id
            );
        }
        return Ok(());
    }
    if checked && is_seat_actor(actor) {
        match item.claimed_by.as_deref() {
            Some(holder) if holder == actor => {}
            Some(holder) => bail!("item '{}' is held by {holder}, not {actor}", item.id),
            None => bail!(
                "item '{}' is not claimed; claim it with `factory queue claim {} --by {actor}` first",
                item.id,
                item.id
            ),
        }
    }
    Ok(())
}

fn resolve_actor(instance_state: &state::InstanceState, actor: &str) -> Result<String> {
    if actor == "factory" || actor == "operator" || actor == "human" || actor == "system" {
        return Ok(actor.to_string());
    }
    canonical_for(instance_state, actor)
}

// Both claim paths check the same queue snapshot under the write lock.
fn another_phase(
    paths: &state::FactoryPaths,
    instance: &str,
    items: &[QueueItem],
    item: &QueueItem,
) -> bool {
    let Some(ticket) = item.ticket.as_deref() else {
        return false;
    };
    item.phase.is_some()
        && items.iter().any(|other| {
            other.status == QueueStatus::Claimed
                && other.ticket == item.ticket
                && other.phase.is_some()
                && other.phase != item.phase
        })
        && !crate::tickets::is_external(paths, instance, ticket)
}

pub fn claim_item(
    paths: &state::FactoryPaths,
    instance: &str,
    id: &str,
    by: Option<&str>,
) -> Result<QueueItem> {
    // Ticket lock before queue lock, as in `advance`.
    let item = get_item(paths, instance, id)?;
    let ticket_lock = match item.ticket.as_deref() {
        Some(ticket) if crate::sdlc::needs_admission(&item) => {
            let lock = crate::tickets::lock_ticket(paths, instance, ticket)?;
            if let Some(why) = crate::sdlc::not_admitted(paths, instance, &item)? {
                bail!("{why}; run `factory advance {ticket}` and claim what it queues");
            }
            if let Some(run) = crate::runs::still_running(paths, instance, &item) {
                bail!(
                    "the session of {run} is still running on {ticket}; try again once it stopped"
                );
            }
            crate::sdlc::refresh_attempts(paths, instance, &item);
            Some(lock)
        }
        _ => None,
    };
    let claimed = claim_item_with(paths, instance, id, by, None, ticket_lock.is_some())?;
    // Not held while the checkout updates.
    drop(ticket_lock);
    // A triage run starts here, unless this repeats the claim it holds.
    if item.status != QueueStatus::Claimed && crate::checkout::starts_triage(&claimed) {
        crate::checkout::before_triage(paths, instance, &claimed);
        return get_item(paths, instance, id);
    }
    Ok(claimed)
}

/// Point an item at another packet file.
pub(crate) fn set_body_file(
    paths: &state::FactoryPaths,
    instance: &str,
    id: &str,
    file: &std::path::Path,
) -> Result<()> {
    let _lock = acquire_lock(paths, instance)?;
    let mut queue = load_queue_unlocked(paths, instance)?;
    let item = queue
        .items
        .iter_mut()
        .find(|item| item.id == id)
        .ok_or_else(|| anyhow::anyhow!("queue item '{id}' not found in instance '{instance}'"))?;
    item.body_file = Some(file.display().to_string());
    item.updated_at = now_iso();
    save_queue_unlocked(paths, instance, &queue)
}

/// Claim for a per-run session the dispatcher is about to start: the run
/// record names that session, so the watchdog can check and stop it.
fn claim_item_with(
    paths: &state::FactoryPaths,
    instance: &str,
    id: &str,
    by: Option<&str>,
    per_run_session: Option<&str>,
    admitted: bool,
) -> Result<QueueItem> {
    // The instance status is read under the queue lock: `down` publishes
    // `stopping` and then checks claims under the same lock, so no claim
    // lands after that check.
    let lock = acquire_lock(paths, instance)?;
    let instance_state = load_instance(paths, instance)?;
    let mut queue = load_queue_unlocked(paths, instance)?;
    let index = queue
        .items
        .iter()
        .position(|item| item.id == id)
        .ok_or_else(|| anyhow::anyhow!("queue item '{id}' not found in instance '{instance}'"))?;
    let item = &queue.items[index];
    if item.destination.starts_with("human@") {
        bail!("item '{id}' is in the human attention queue; resolve it instead of claiming it");
    }
    if matches!(instance_state.status.as_str(), "stopping" | "stopped") {
        bail!(
            "instance '{instance}' is {}; no new claims (run `factory up` to restart it)",
            instance_state.status
        );
    }
    if !item.status.is_open() {
        bail!("item '{id}' is already {}", item.status);
    }
    let calling = calling_seat(&instance_state)?;
    // A per-run process works only on the item it was started for.
    if per_run_session.is_none() {
        if let Some(own) = std::env::var("FACTORY_RUN")
            .ok()
            .filter(|run| !run.trim().is_empty())
        {
            if item.status == QueueStatus::Claimed && item.run.as_deref() == Some(own.as_str()) {
                return Ok(item.clone());
            }
            bail!("run '{own}' works only on the item it was started for; it claims nothing else");
        }
    }
    if let Some(existing) = &item.claimed_by {
        let requested = by.or(calling.as_deref()).unwrap_or(existing);
        let resolved = resolve_actor(&instance_state, requested)?;
        if &resolved != existing {
            bail!("item '{id}' is already claimed by {existing}");
        }
        check_seat_actor(calling.as_deref(), &resolved)?;
        if item.status == QueueStatus::Claimed {
            return Ok(item.clone());
        }
        // The same claimant resumes its own blocked item.
    }
    if let Some(why) = item
        .ticket
        .as_deref()
        .and_then(|ticket| crate::tickets::not_approved(paths, instance, ticket))
    {
        bail!("{why}");
    }
    // It was claimed when admission looked, and is not any more: a new run
    // needs the admission this call skipped.
    if !admitted && crate::sdlc::needs_admission(item) {
        bail!("item '{id}' changed while it was being claimed; run this again");
    }
    let actor_raw = actor_or_destination(item, by)?;
    let actor = resolve_actor(&instance_state, &actor_raw)?;
    check_seat_actor(calling.as_deref(), &actor)?;
    if actor_raw != "factory" && actor_raw != "operator" && actor_raw != "system" {
        match state::resolve_destination(&instance_state, &actor_raw)? {
            ResolvedDestination::Seat(_) => {}
            ResolvedDestination::Human => bail!("a human attention item is not claimed by a seat"),
        }
        // Only the seat the item is addressed to claims it; a handoff moves
        // the destination first.
        if actor != item.destination {
            bail!(
                "item '{id}' is addressed to {}, not {actor}",
                item.destination
            );
        }
    }
    if another_phase(paths, instance, &queue.items, item) {
        bail!("another phase of the ticket is running");
    }
    let item = &mut queue.items[index];
    let from = item.status.to_string();
    let now = now_iso();
    item.run = Some(crate::runs::next_run_id(item));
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
    // The run record is written before the claim is visible, under the same
    // lock: no finish can see a claim without its run.
    crate::runs::begin(
        paths,
        instance,
        &result,
        per_run_session.map(str::to_string),
    )?;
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

/// The queue lock, for callers that must change a run record in step with
/// the queue (heartbeats).
pub(crate) fn lock_queue(paths: &state::FactoryPaths, instance: &str) -> Result<FileLock> {
    acquire_lock(paths, instance)
}

/// Reserve a queued item for one new per-run session, atomically: only if
/// it is still `queued` for `seat`, the seat holds fewer than `capacity`
/// claims, and the instance admits work. The run and its session name are
/// written under the queue lock; the session is started from that record.
/// `None`: another dispatcher got it first, there is no room, or the harness
/// is paused at a usage limit; the caller must not start anything.
pub fn reserve_for_run(
    paths: &state::FactoryPaths,
    instance: &str,
    id: &str,
    seat: &str,
    capacity: u32,
) -> Result<Option<(QueueItem, crate::runs::Run)>> {
    let lock = acquire_lock(paths, instance)?;
    let instance_state = load_instance(paths, instance)?;
    if matches!(instance_state.status.as_str(), "stopping" | "stopped") || instance_state.paused {
        return Ok(None);
    }
    let mut queue = load_queue_unlocked(paths, instance)?;
    let busy = queue
        .items
        .iter()
        .filter(|item| {
            item.status == QueueStatus::Claimed && item.claimed_by.as_deref() == Some(seat)
        })
        .count() as u32;
    if busy >= capacity {
        return Ok(None);
    }
    let Some(index) = queue.items.iter().position(|item| item.id == id) else {
        return Ok(None);
    };
    let item = &queue.items[index];
    if item.status != QueueStatus::Queued || item.destination != seat {
        return Ok(None);
    }
    if item
        .ticket
        .as_deref()
        .is_some_and(|ticket| crate::tickets::not_approved(paths, instance, ticket).is_some())
    {
        return Ok(None);
    }
    if another_phase(paths, instance, &queue.items, item) {
        // A manually filed judge without an eligible harness still needs
        // escalation. Propagate that error without starting a second run.
        if let Some(known) = instance_state.seats.iter().find(|s| s.address == seat) {
            crate::runs::next_step(paths, instance, item, known)?;
        }
        return Ok(None);
    }
    let item = &mut queue.items[index];
    let run = crate::runs::next_run_id(item);
    let session = crate::runner::run_session_name(instance, &run);
    let now = now_iso();
    item.run = Some(run.clone());
    item.status = QueueStatus::Claimed;
    item.claimed_by = Some(seat.to_string());
    item.updated_at = now.clone();
    item.history.push(QueueEvent {
        at: now,
        actor: "factory".to_string(),
        from: "queued".to_string(),
        to: "claimed".to_string(),
        note: Some(format!("reserved for run {run}")),
    });
    let result = item.clone();
    let Some(started) = crate::runs::begin(paths, instance, &result, Some(session))? else {
        return Ok(None);
    };
    save_queue_unlocked(paths, instance, &queue)?;
    drop(lock);
    let logged = emit_event(
        paths,
        NewEvent {
            event: "queue-claimed",
            instance: Some(instance),
            seat: Some(seat),
            ticket: result.ticket.as_deref(),
            queue_item: Some(&result.id),
            detail: result.phase.as_deref(),
            message: &format!("{} reserved for run {run}", result.id),
        },
    );
    if let Err(error) = logged {
        // The caller starts nothing on an error, so the claim is given back
        // here: left alone, it would look like a session that was lost.
        return Err(match release_launch(paths, instance, id, &run) {
            Ok(_) => error,
            Err(kept) => error.context(format!("run {run} was not given back: {kept:#}")),
        });
    }
    Ok(Some((result, started)))
}

/// The note in an item's history for a run whose session never started.
pub(crate) fn did_not_start(run: &str) -> String {
    format!("run {run} did not start")
}

/// The note for a run that stopped at a usage limit of its harness.
fn reached_a_limit(run: &str) -> String {
    format!("run {run} stopped at a usage limit")
}

/// The note for a run whose session ended with another error. It never says
/// which: the next agent reads it.
fn ended_with_an_error(run: &str) -> String {
    format!("run {run} ended with an error")
}

pub(crate) fn released_after_error(item: &QueueItem) -> bool {
    let run = format!("{}-r{}", item.id, crate::runs::claims(&item.history));
    let note = ended_with_an_error(&run);
    item.history.iter().any(|event| gives_back(event, &note))
}

/// Whether `event` is the factory giving an item back with this note. The note
/// alone proves nothing: a caller may close an item with the same words.
fn gives_back(event: &QueueEvent, note: &str) -> bool {
    event.actor == "factory"
        && event.from == "claimed"
        && event.to == "queued"
        && event.note.as_deref() == Some(note)
}

/// Whether `event` is the factory giving `run` back (`release_launch`).
pub(crate) fn is_release(event: &QueueEvent, run: &str) -> bool {
    gives_back(event, &did_not_start(run))
}

/// Give back an item whose per-run session could not start. Only while
/// `run` still holds it; does not count as a take-back.
pub fn release_launch(
    paths: &state::FactoryPaths,
    instance: &str,
    id: &str,
    run: &str,
) -> Result<bool> {
    let given = give_back(
        paths,
        instance,
        id,
        run,
        did_not_start(run),
        "launch-failed",
        None,
    )?;
    Ok(given.is_some())
}

/// Give back an item whose run stopped at a usage limit of its harness. Only
/// while `run` still holds it; no take-back and no failed start.
pub fn release_limited(
    paths: &state::FactoryPaths,
    instance: &str,
    id: &str,
    run: &str,
) -> Result<bool> {
    let given = give_back(
        paths,
        instance,
        id,
        run,
        reached_a_limit(run),
        "usage-limit",
        None,
    )?;
    let Some(item) = given else {
        return Ok(false);
    };
    let _ = emit_event(
        paths,
        NewEvent {
            event: "run-limited",
            instance: Some(instance),
            seat: Some(&item.destination),
            ticket: item.ticket.as_deref(),
            queue_item: Some(&item.id),
            detail: item.phase.as_deref(),
            message: &format!("{} waits again: {}", item.id, reached_a_limit(run)),
        },
    );
    Ok(true)
}

/// Give back an item whose run's session ended with an error that is no usage
/// limit. Only while `run` still holds it. An error that the work may have
/// caused counts like a take-back.
pub(crate) fn release_failed(
    paths: &state::FactoryPaths,
    instance: &str,
    id: &str,
    run: &str,
    error: &SessionError,
) -> Result<bool> {
    let note = ended_with_an_error(run);
    let given = give_back(
        paths,
        instance,
        id,
        run,
        note.clone(),
        "session-error",
        Some(error),
    )?;
    let Some(item) = given else {
        return Ok(false);
    };
    let _ = emit_event(
        paths,
        NewEvent {
            event: "run-failed",
            instance: Some(instance),
            seat: Some(&item.destination),
            ticket: item.ticket.as_deref(),
            queue_item: Some(&item.id),
            detail: item.phase.as_deref(),
            message: &format!("{} waits again: {note}", item.id),
        },
    );
    Ok(true)
}

/// Queue a claimed item again, only while `run` still holds it, and end the
/// run with `outcome`. An `error` is on the run's record first, so a crash in
/// between does not lose it.
fn give_back(
    paths: &state::FactoryPaths,
    instance: &str,
    id: &str,
    run: &str,
    note: String,
    outcome: &str,
    error: Option<&SessionError>,
) -> Result<Option<QueueItem>> {
    let _lock = acquire_lock(paths, instance)?;
    let mut queue = load_queue_unlocked(paths, instance)?;
    let Some(item) = queue.items.iter_mut().find(|item| item.id == id) else {
        return Ok(None);
    };
    if item.status != QueueStatus::Claimed || item.run.as_deref() != Some(run) {
        return Ok(None);
    }
    if let Some(error) = error {
        let mut record = crate::runs::load(paths, instance, run)?;
        record.error = Some(error.clone());
        crate::runs::save(paths, instance, &record)?;
        if error.kind == Kind::Other {
            item.retries += 1;
        }
    }
    let now = now_iso();
    item.status = QueueStatus::Queued;
    item.claimed_by = None;
    item.run = None;
    item.updated_at = now.clone();
    item.history.push(QueueEvent {
        at: now,
        actor: "factory".to_string(),
        from: "claimed".to_string(),
        to: "queued".to_string(),
        note: Some(note),
    });
    let result = item.clone();
    save_queue_unlocked(paths, instance, &queue)?;
    crate::runs::end(paths, instance, run, outcome)?;
    Ok(Some(result))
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
    finish_if(
        paths,
        instance,
        id,
        None,
        status,
        outcome,
        actor,
        event_name,
        Authority::Caller,
    )?
    .ok_or_else(|| anyhow::anyhow!("queue item '{id}' changed while closing"))
}

/// Close a blocked item, but only if it is still blocked when the queue lock
/// is held. The router uses this to supersede a blocked phase item after an
/// answer: a seat that reclaimed or handed the item off in the meantime keeps
/// it. Returns `None` when the item is no longer blocked.
pub fn complete_if_blocked(
    paths: &state::FactoryPaths,
    instance: &str,
    id: &str,
    outcome: Option<&str>,
    actor: Option<&str>,
) -> Result<Option<QueueItem>> {
    finish_if(
        paths,
        instance,
        id,
        Some(QueueStatus::Blocked),
        QueueStatus::Done,
        outcome,
        actor.or(Some("factory")),
        "queue-done",
        Authority::Factory,
    )
}

/// Who a close acts for. `Caller`: the process that ran the command, with
/// every custody rule. `Factory`: the router or the answer flow closing an
/// item on its own decision (a superseded block, a person's answer); that
/// holds whichever seat's command triggered it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Authority {
    Caller,
    Factory,
}

#[allow(clippy::too_many_arguments)]
fn finish_if(
    paths: &state::FactoryPaths,
    instance: &str,
    id: &str,
    only_if: Option<QueueStatus>,
    status: QueueStatus,
    outcome: Option<&str>,
    actor: Option<&str>,
    event_name: &str,
    authority: Authority,
) -> Result<Option<QueueItem>> {
    let instance_state = load_instance(paths, instance)?;
    // An agent's completion is checked while its run is still open, so a
    // result the router cannot follow can be corrected.
    let refusal = if status == QueueStatus::Done && authority == Authority::Caller {
        crate::sdlc::completion_refusal(paths, instance, &get_item(paths, instance, id)?)
    } else {
        None
    };
    // What a judge reported, read while it still holds the item (and before
    // the lock: this fetches).
    let reported = match status {
        QueueStatus::Done => {
            crate::sdlc::judged_result(paths, instance, &get_item(paths, instance, id)?)?
        }
        _ => None,
    };
    let lock = acquire_lock(paths, instance)?;
    let mut queue = load_queue_unlocked(paths, instance)?;
    let item = queue
        .items
        .iter_mut()
        .find(|item| item.id == id)
        .ok_or_else(|| anyhow::anyhow!("queue item '{id}' not found in instance '{instance}'"))?;
    if only_if.is_some_and(|wanted| item.status != wanted) {
        return Ok(None);
    }
    if !item.status.is_open() {
        bail!("item '{id}' is already {}", item.status);
    }
    let checked = actor.is_some() || seat_env().is_some();
    let actor_raw = actor
        .map(str::to_string)
        .or_else(seat_env)
        .or_else(|| item.claimed_by.clone())
        .or_else(|| {
            if item.destination.starts_with("human@") {
                Some("operator".to_string())
            } else {
                Some(item.destination.clone())
            }
        })
        .ok_or_else(|| anyhow::anyhow!("no actor for queue item '{id}'"))?;
    let actor = resolve_actor(&instance_state, &actor_raw)?;
    if authority == Authority::Caller {
        check_custody(
            item,
            &actor,
            checked,
            calling_seat(&instance_state)?.as_deref(),
        )?;
    }
    // After custody, so a run that was taken back hears that and no more.
    if let Some(refusal) = refusal {
        bail!(refusal);
    }
    let ended_run = item.run.take();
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
    if let Some(run) = ended_run {
        crate::runs::end_with(paths, instance, &run, &status.to_string(), reported)?;
    }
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
    Ok(Some(result))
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
    let checked = actor.is_some() || seat_env().is_some();
    let actor_raw = actor_or_destination(item, actor)?;
    let actor = resolve_actor(&instance_state, &actor_raw)?;
    check_custody(
        item,
        &actor,
        checked,
        calling_seat(&instance_state)?.as_deref(),
    )?;
    let ended_run = item.run.take();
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
    if let Some(run) = ended_run {
        crate::runs::end(paths, instance, &run, "blocked")?;
    }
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
    let checked = actor.is_some() || seat_env().is_some();
    let actor_raw = actor
        .map(str::to_string)
        .or_else(seat_env)
        .or_else(|| item.claimed_by.clone())
        .unwrap_or_else(|| "factory".to_string());
    let actor = resolve_actor(&instance_state, &actor_raw)?;
    check_custody(
        item,
        &actor,
        checked,
        calling_seat(&instance_state)?.as_deref(),
    )?;
    // Another role would work the phase without being its seat, and its
    // result would not count.
    if let Some(phase) = item
        .phase
        .clone()
        .filter(|_| crate::sdlc::routed_phase(item) && !destination.starts_with("human@"))
    {
        let fits = instance_state.seats.iter().any(|seat| {
            seat.address == destination && (seat.role == phase || seat.member == phase)
        });
        if !fits {
            bail!("{destination} is not a {phase} seat; create a new item for other work");
        }
    }
    if destination.starts_with("human@") {
        crate::questions::begin(
            paths,
            instance,
            id,
            Asked {
                // Without a name, a person did it at a terminal.
                why: if checked && is_seat_actor(&actor) {
                    Why::HandedOver {
                        seat: actor.clone(),
                    }
                } else {
                    Why::Other
                },
                body: note.map(str::to_string),
                ..Asked::default()
            },
        )?;
    }
    // A person who hands work back after errors has dealt with them.
    let handed_back = item.destination.starts_with("human@") && !destination.starts_with("human@");
    if handed_back && crate::runs::erred_without_a_ticket(paths, instance, item) {
        item.retries = 0;
        // Not by time, which is in whole seconds: a run may start in this one.
        item.settled_claims = crate::runs::claims(&item.history);
    }
    let ended_run = item.run.take();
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
    if let Some(run) = ended_run {
        crate::runs::end(paths, instance, &run, "handoff")?;
    }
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

/// Take a claimed item back from a run that went silent or whose session
/// died: back to `queued` for the same destination, or to the human queue
/// once it was taken back `max_retries` times. Only when `run` still holds
/// it under the queue lock, so a run that finished meanwhile keeps its result.
pub fn take_back(
    paths: &state::FactoryPaths,
    instance: &str,
    id: &str,
    run: &str,
    why: &str,
    max_retries: u32,
    stale_minutes: Option<i64>,
) -> Result<Option<QueueItem>> {
    let lock = acquire_lock(paths, instance)?;
    let mut queue = load_queue_unlocked(paths, instance)?;
    let Some(item) = queue.items.iter_mut().find(|item| item.id == id) else {
        return Ok(None);
    };
    if item.status != QueueStatus::Claimed || item.run.as_deref() != Some(run) {
        return Ok(None);
    }
    // Re-check the lease under the lock: a heartbeat that landed after the
    // watchdog's snapshot keeps the run.
    if let Some(stale) = stale_minutes {
        let fresh = crate::runs::load(paths, instance, run)
            .ok()
            .and_then(|record| record.last_seen())
            .is_some_and(|seen| (chrono::Utc::now() - seen).num_minutes() < stale);
        if fresh {
            return Ok(None);
        }
    }
    let now = now_iso();
    item.retries += 1;
    item.run = None;
    item.claimed_by = None;
    // The budget is checked here, under the lock, because the item would be
    // reserved again before the router sees it. This run is included.
    let attempts = crate::runs::tries_used(paths, instance, item);
    let to_human = attempts >= max_retries.max(1);
    let errors = to_human
        .then(|| crate::runs::errors_before(paths, instance, item, run))
        .flatten();
    let note = if let Some(why) = &errors {
        // Not every one of them was taken back.
        why.sentence_for(
            item.ticket.as_deref(),
            item.ticket
                .as_deref()
                .is_none_or(|t| crate::tickets::is_external(paths, instance, t)),
        )
    } else if to_human {
        crate::runs::with_tried(
            format!("stalled: taken back {} times ({why})", item.retries),
            crate::runs::tried_for(paths, instance, item, Some(run)),
        )
    } else {
        format!("taken back from {run}: {why}; the next claim is a takeover")
    };
    if to_human {
        crate::questions::begin(
            paths,
            instance,
            id,
            Asked {
                why: errors.unwrap_or_else(|| Why::TakenBack {
                    step: step(item.phase.as_deref().unwrap_or_default()),
                    times: item.retries,
                }),
                ..Asked::default()
            },
        )?;
        item.destination = format!("human@{instance}");
        item.blocked_reason = Some(note.clone());
    }
    item.status = QueueStatus::Queued;
    item.updated_at = now.clone();
    item.history.push(QueueEvent {
        at: now,
        actor: "factory".to_string(),
        from: "claimed".to_string(),
        to: "queued".to_string(),
        note: Some(note),
    });
    let result = item.clone();
    save_queue_unlocked(paths, instance, &queue)?;
    crate::runs::end(paths, instance, run, "stalled")?;
    drop(lock);
    emit_event(
        paths,
        NewEvent {
            event: if to_human {
                "needs-you"
            } else {
                "run-taken-back"
            },
            instance: Some(instance),
            seat: Some(&result.destination),
            ticket: result.ticket.as_deref(),
            queue_item: Some(&result.id),
            detail: Some(if to_human { "stalled" } else { "takeover" }),
            message: &format!(
                "{} taken back from {run} ({} retries)",
                result.id, result.retries
            ),
        },
    )?;
    Ok(Some(result))
}

/// Note prefix of an item queued again because what it waited for is over.
pub const WOKEN: &str = "woken: ";

/// Queue a blocked item again (`to_human`: for a person instead, and why),
/// only while it is still blocked.
pub fn unblock(
    paths: &state::FactoryPaths,
    instance: &str,
    id: &str,
    note: &str,
    to_human: Option<Why>,
) -> Result<Option<QueueItem>> {
    let lock = acquire_lock(paths, instance)?;
    let mut queue = load_queue_unlocked(paths, instance)?;
    let Some(item) = queue
        .items
        .iter_mut()
        .find(|item| item.id == id && item.status == QueueStatus::Blocked)
    else {
        return Ok(None);
    };
    let now = now_iso();
    let asks = to_human.is_some();
    item.status = QueueStatus::Queued;
    item.claimed_by = None;
    if let Some(why) = to_human {
        let asked = Asked {
            why,
            ..Asked::default()
        };
        crate::questions::begin(paths, instance, id, asked)?;
        item.destination = format!("human@{instance}");
    } else {
        item.blocked_reason = None;
        item.blocked_on = None;
    }
    item.updated_at = now.clone();
    item.history.push(QueueEvent {
        at: now,
        actor: "factory".to_string(),
        from: "blocked".to_string(),
        to: "queued".to_string(),
        note: Some(note.to_string()),
    });
    let result = item.clone();
    save_queue_unlocked(paths, instance, &queue)?;
    drop(lock);
    emit_event(
        paths,
        NewEvent {
            event: if asks { "needs-you" } else { "queue-woken" },
            instance: Some(instance),
            seat: Some(&result.destination),
            ticket: result.ticket.as_deref(),
            queue_item: Some(&result.id),
            detail: result.phase.as_deref(),
            message: &format!("{} {note}", result.id),
        },
    )?;
    Ok(Some(result))
}

/// Send a queued item to a person instead of its seat, after errors that no
/// ticket can hold. Only while nobody holds it.
pub(crate) fn ask_instead(
    paths: &state::FactoryPaths,
    instance: &str,
    id: &str,
    why: Why,
) -> Result<bool> {
    let lock = acquire_lock(paths, instance)?;
    let mut queue = load_queue_unlocked(paths, instance)?;
    let Some(item) = queue.items.iter_mut().find(|item| {
        item.id == id
            && item.status == QueueStatus::Queued
            && !item.destination.starts_with("human@")
    }) else {
        return Ok(false);
    };
    let note = why.sentence_for(item.ticket.as_deref(), true);
    let asked = Asked {
        why,
        ..Asked::default()
    };
    crate::questions::begin(paths, instance, id, asked)?;
    let now = now_iso();
    item.destination = format!("human@{instance}");
    item.blocked_reason = Some(note.clone());
    item.updated_at = now.clone();
    item.history.push(QueueEvent {
        at: now,
        actor: "factory".to_string(),
        from: "queued".to_string(),
        to: "queued".to_string(),
        note: Some(note),
    });
    let result = item.clone();
    save_queue_unlocked(paths, instance, &queue)?;
    drop(lock);
    emit_event(
        paths,
        NewEvent {
            event: "needs-you",
            instance: Some(instance),
            seat: Some(&result.destination),
            ticket: result.ticket.as_deref(),
            queue_item: Some(&result.id),
            detail: Some("session-error"),
            message: &format!("{} needs a person after errors", result.id),
        },
    )?;
    Ok(true)
}

/// End open runs that hold no claim: the factory died between saving the
/// queue and ending (or starting) the run. Left open, such a run looks alive
/// to the router forever. A run the factory gave back never started, whatever
/// became of its item since.
pub fn close_orphan_runs(paths: &state::FactoryPaths, instance: &str) -> Result<Vec<String>> {
    let _lock = acquire_lock(paths, instance)?;
    let queue = load_queue_unlocked(paths, instance)?;
    let mut closed = Vec::new();
    for run in crate::runs::list(paths, instance)
        .into_iter()
        .filter(crate::runs::Run::is_open)
    {
        let archived;
        let item = match queue.items.iter().find(|item| item.id == run.item) {
            None => {
                archived = archived_items(paths, instance);
                archived.iter().find(|item| item.id == run.item)
            }
            queued => queued,
        };
        let released =
            |item: &QueueItem| item.history.iter().any(|event| is_release(event, &run.id));
        let given_back =
            |item: &QueueItem, note: &str| item.history.iter().any(|event| gives_back(event, note));
        let limited = |item: &QueueItem| given_back(item, &reached_a_limit(&run.id));
        let erred = |item: &QueueItem| given_back(item, &ended_with_an_error(&run.id));
        let outcome = match item {
            Some(item) if released(item) => "launch-failed",
            Some(item) if limited(item) => "usage-limit",
            Some(item) if erred(item) => "session-error",
            Some(item) if item.run.as_deref() == Some(run.id.as_str()) => continue,
            // Its claim was never saved: no session was started for it.
            Some(item) if crate::runs::next_run_id(item) == run.id => "launch-failed",
            Some(item) if item.status == QueueStatus::Queued => "stalled",
            Some(item) if item.status == QueueStatus::Claimed => "stalled",
            Some(item) => match item.status {
                QueueStatus::Blocked => "blocked",
                QueueStatus::Failed => "failed",
                _ => "done",
            },
            None => "done",
        };
        crate::runs::end(paths, instance, &run.id, outcome)?;
        closed.push(run.id);
    }
    Ok(closed)
}

/// Withdraw a ticket's queued (unclaimed) work items that the current route
/// no longer wants: every item except one of `keep_phase` whose dedup key is
/// `keep_key`. Claimed and blocked items keep their custody. Returns the
/// withdrawn ids.
pub fn withdraw_stale_for_ticket(
    paths: &state::FactoryPaths,
    instance: &str,
    ticket: &str,
    keep_phase: Option<&str>,
    keep_key: Option<&str>,
    why: &str,
) -> Result<Vec<String>> {
    let wanted_ticket = crate::util::normalize_ticket_id(ticket);
    let lock = acquire_lock(paths, instance)?;
    let mut queue = load_queue_unlocked(paths, instance)?;
    let now = now_iso();
    let mut withdrawn = Vec::new();
    for item in queue.items.iter_mut().filter(|item| {
        item.status == QueueStatus::Queued
            && item.ticket.as_deref() == Some(wanted_ticket.as_str())
            && !item.destination.starts_with("human@")
            // Keep fresh intake on a phase route. An error retry follows the router.
            && (keep_phase.is_none()
                || item.phase.as_deref() != Some("triage")
                || crate::sdlc::routed_triage(item))
    }) {
        let wanted = keep_phase.is_some()
            && item.phase.as_deref() == keep_phase
            && (keep_key.is_none() || item.dedup_key.as_deref() == keep_key);
        if wanted {
            continue;
        }
        item.status = QueueStatus::Done;
        item.outcome = Some(format!("withdrawn: {why}"));
        item.updated_at = now.clone();
        item.history.push(QueueEvent {
            at: now.clone(),
            actor: "factory".to_string(),
            from: "queued".to_string(),
            to: "done".to_string(),
            note: Some(format!("withdrawn: {why}")),
        });
        withdrawn.push(item.id.clone());
    }
    if !withdrawn.is_empty() {
        save_queue_unlocked(paths, instance, &queue)?;
    }
    drop(lock);
    for id in &withdrawn {
        let _ = emit_event(
            paths,
            NewEvent {
                event: "queue-withdrawn",
                instance: Some(instance),
                ticket: Some(&wanted_ticket),
                queue_item: Some(id),
                message: &format!("{id} withdrawn: {why}"),
                ..NewEvent::default()
            },
        );
    }
    Ok(withdrawn)
}

/// A work item of the ticket that a seat holds now, in a phase other than
/// `phase`: the router waits for it rather than start a second phase.
pub fn claimed_elsewhere(
    paths: &state::FactoryPaths,
    instance: &str,
    ticket: &str,
    phase: &str,
) -> Result<Option<QueueItem>> {
    let wanted_ticket = crate::util::normalize_ticket_id(ticket);
    Ok(load_all_items(paths, instance)?.into_iter().find(|item| {
        item.status == QueueStatus::Claimed
            && item.ticket.as_deref() == Some(wanted_ticket.as_str())
            && !item.destination.starts_with("human@")
            && item.phase.as_deref() != Some(phase)
    }))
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

/// The router's own open question to a person about a ticket.
pub fn open_brief(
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
            && item.source.as_deref() == Some(crate::sdlc::ROUTER_SOURCE)
    }))
}

/// The ids of the open questions to a person about a ticket.
pub fn open_human_items(
    paths: &state::FactoryPaths,
    instance: &str,
    ticket: &str,
) -> Result<Vec<String>> {
    let wanted_ticket = crate::util::normalize_ticket_id(ticket);
    Ok(load_all_items(paths, instance)?
        .into_iter()
        .filter(|item| {
            item.status.is_open()
                && item.destination.starts_with("human@")
                && item.ticket.as_deref() == Some(wanted_ticket.as_str())
        })
        .map(|item| item.id)
        .collect())
}

/// Close exactly these questions; one that is closed already is fine.
pub fn close_human_items(
    paths: &state::FactoryPaths,
    instance: &str,
    ids: &[String],
    outcome: &str,
    actor: &str,
) -> Result<usize> {
    let mut closed = 0;
    for id in ids {
        if !get_item(paths, instance, id)
            .is_ok_and(|item| item.status.is_open() && item.destination.starts_with("human@"))
        {
            continue;
        }
        // The answer flow and the router close these on their own authority:
        // a seat recording `factory answer --factory` does not need custody
        // of the person's item.
        if finish_if(
            paths,
            instance,
            id,
            None,
            QueueStatus::Done,
            Some(outcome),
            Some(actor),
            "queue-done",
            Authority::Factory,
        )?
        .is_some()
        {
            closed += 1;
        }
    }
    Ok(closed)
}

pub fn resolve_human_items_for_ticket(
    paths: &state::FactoryPaths,
    instance: &str,
    ticket: &str,
    outcome: &str,
    actor: &str,
) -> Result<usize> {
    let ids = open_human_items(paths, instance, ticket)?;
    close_human_items(paths, instance, &ids, outcome, actor)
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
    use std::time::Instant;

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
            effort: None,
            policy: None,
            cwd: ".".to_string(),
            session: format!("factory-{instance}-{pod}-{member}"),
            startup_path: "startup.md".to_string(),
            skills: vec![],
            status: "running".to_string(),
            run_template: None,
            launch: None,
            started_for: None,
            agent: None,
        }
    }

    #[test]
    fn a_claim_and_a_reservation_both_wait_for_another_phase() {
        let (paths, instance, _) = fixture("phase-lock");
        // Review is eligible, so only the active build should hold it back.
        let mut state = load_instance(&paths, &instance).unwrap();
        state.seats[1].runtime = "codex".into();
        write_json(&paths.instance_file(&instance), &state).unwrap();
        fs::create_dir_all(paths.tickets_dir(&instance)).unwrap();
        fs::write(paths.tickets_dir(&instance).join("t-1.json"), "{}").unwrap();
        let file = |destination: &str, phase: &str| {
            create_item(
                &paths,
                &instance,
                NewQueueItem {
                    destination: destination.into(),
                    summary: phase.into(),
                    ticket: Some("T-1".into()),
                    phase: Some(phase.into()),
                    ..NewQueueItem::default()
                },
            )
            .unwrap()
        };
        let first = file("delivery-build", "build");
        let next = file("assurance-review", "review");
        claim_item(&paths, &instance, &first.id, Some(&first.destination)).unwrap();
        let error = claim_item(&paths, &instance, &next.id, Some(&next.destination)).unwrap_err();
        assert!(error.to_string().contains("another phase"));
        assert!(
            reserve_for_run(&paths, &instance, &next.id, &next.destination, 1)
                .unwrap()
                .is_none()
        );
        assert_eq!(
            get_item(&paths, &instance, &next.id).unwrap().status,
            QueueStatus::Queued
        );
        complete_item(&paths, &instance, &first.id, None, Some(&first.destination)).unwrap();
        assert!(
            reserve_for_run(&paths, &instance, &next.id, &next.destination, 1)
                .unwrap()
                .is_some()
        );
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
            resolve_human_items_for_ticket(&paths, &instance, "T-2", "answered", "operator")
                .unwrap();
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
    fn a_lock_file_left_by_a_dead_process_does_not_block() {
        let (paths, instance, _) = fixture("stale-lock");
        let lock = paths.queue_file(&instance).with_extension("json.lock");
        fs::create_dir_all(lock.parent().unwrap()).unwrap();
        fs::write(&lock, "12345\n").unwrap();
        let started = Instant::now();
        drop(acquire_lock(&paths, &instance).unwrap());
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn the_claimant_can_resume_its_blocked_item_and_others_cannot() {
        let (paths, instance, _) = fixture("resume");
        let destination = format!("delivery-build@{instance}");
        let item = create_item(
            &paths,
            &instance,
            NewQueueItem {
                destination: destination.clone(),
                summary: "Work".to_string(),
                ..NewQueueItem::default()
            },
        )
        .unwrap();
        claim_item(&paths, &instance, &item.id, Some(&destination)).unwrap();
        block_item(&paths, &instance, &item.id, Some("waiting"), None, None).unwrap();
        let resumed = claim_item(&paths, &instance, &item.id, Some(&destination)).unwrap();
        assert_eq!(resumed.status, QueueStatus::Claimed);
        assert!(resumed.blocked_reason.is_none());
        block_item(&paths, &instance, &item.id, Some("again"), None, None).unwrap();
        let other = format!("assurance-review@{instance}");
        assert!(claim_item(&paths, &instance, &item.id, Some(&other)).is_err());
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

    fn build_item(paths: &FactoryPaths, instance: &str, summary: &str) -> QueueItem {
        create_item(
            paths,
            instance,
            NewQueueItem {
                destination: "delivery-build".to_string(),
                summary: summary.to_string(),
                phase: Some("build".to_string()),
                ..NewQueueItem::default()
            },
        )
        .unwrap()
    }

    #[test]
    fn two_dispatchers_reserving_the_same_item_start_one_run() {
        let (paths, instance, _) = fixture("reserve-race");
        let item = build_item(&paths, &instance, "one item");
        let winners: Vec<Option<(QueueItem, crate::runs::Run)>> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..4)
                .map(|_| {
                    scope.spawn(|| {
                        reserve_for_run(&paths, &instance, &item.id, "delivery-build@demo", 4)
                            .unwrap()
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let won: Vec<_> = winners.into_iter().flatten().collect();
        assert_eq!(won.len(), 1, "exactly one reservation wins");
        let (claimed, run) = &won[0];
        let session = run.session.as_deref().unwrap();
        assert_eq!(claimed.run.as_deref(), Some("q-0001-r1"));
        assert!(
            session.ends_with("q-0001-r1"),
            "session is named by the run"
        );
        assert_eq!(crate::runs::list(&paths, &instance).len(), 1);
    }

    #[test]
    fn reservation_respects_capacity_and_destination() {
        let (paths, instance, _) = fixture("reserve-cap");
        let first = build_item(&paths, &instance, "first");
        let second = build_item(&paths, &instance, "second");
        assert!(
            reserve_for_run(&paths, &instance, &first.id, "assurance-review@demo", 1)
                .unwrap()
                .is_none(),
            "a seat cannot reserve another seat's item"
        );
        assert!(
            reserve_for_run(&paths, &instance, &first.id, "delivery-build@demo", 1)
                .unwrap()
                .is_some()
        );
        assert!(
            reserve_for_run(&paths, &instance, &second.id, "delivery-build@demo", 1)
                .unwrap()
                .is_none(),
            "capacity 1 is full"
        );
    }

    #[test]
    fn a_failed_launch_requeues_without_an_attempt_and_the_retry_gets_a_new_session() {
        let (paths, instance, _) = fixture("release");
        let item = build_item(&paths, &instance, "launch");
        let (claimed, first) =
            reserve_for_run(&paths, &instance, &item.id, "delivery-build@demo", 1)
                .unwrap()
                .unwrap();
        let run = claimed.run.unwrap();
        assert!(release_launch(&paths, &instance, &item.id, &run).unwrap());
        // A second release of the same run changes nothing.
        assert!(!release_launch(&paths, &instance, &item.id, &run).unwrap());
        let items = load_all_items(&paths, &instance).unwrap();
        assert_eq!(items[0].status, QueueStatus::Queued);
        assert_eq!(items[0].retries, 0);
        let (retry, second) =
            reserve_for_run(&paths, &instance, &item.id, "delivery-build@demo", 1)
                .unwrap()
                .unwrap();
        assert_ne!(first.session, second.session);
        assert_ne!(retry.run.as_deref(), Some(run.as_str()));
        let ended = crate::runs::load(&paths, &instance, &run).unwrap();
        assert_eq!(ended.outcome.as_deref(), Some("launch-failed"));
    }

    #[test]
    fn the_last_allowed_run_of_a_phase_goes_to_a_person_when_taken_back() {
        let (paths, instance, _) = fixture("last-run");
        let cap = 2;
        // Two items of one phase: the budget is the phase's, not the item's.
        for (round, expected) in [(1, "delivery-build@demo"), (2, "human@demo")] {
            let item = create_item(
                &paths,
                &instance,
                NewQueueItem {
                    destination: "delivery-build@demo".to_string(),
                    summary: format!("T-1 build {round}"),
                    ticket: Some("t-1".to_string()),
                    phase: Some("build".to_string()),
                    ..NewQueueItem::default()
                },
            )
            .unwrap();
            let run = claim_item(&paths, &instance, &item.id, Some("delivery-build"))
                .unwrap()
                .run
                .unwrap();
            let taken = take_back(&paths, &instance, &item.id, &run, "gone", cap, None)
                .unwrap()
                .unwrap();
            assert_eq!(taken.destination, expected, "round {round}");
        }
    }

    #[test]
    fn a_late_run_update_never_reopens_an_ended_run() {
        let (paths, instance, _) = fixture("late-update");
        let item = build_item(&paths, &instance, "late");
        let claimed = claim_item(&paths, &instance, &item.id, Some("delivery-build")).unwrap();
        let run = claimed.run.unwrap();
        // The startup watcher read the run while it was open ...
        let stale = crate::runs::load(&paths, &instance, &run).unwrap();
        assert!(stale.is_open());
        complete_item(&paths, &instance, &item.id, Some("done"), None).unwrap();
        // ... and records its result after the run ended.
        crate::runs::update(&paths, &instance, &run, |record| {
            record.startup = Some("ready".to_string())
        })
        .unwrap();
        let after = crate::runs::load(&paths, &instance, &run).unwrap();
        assert!(!after.is_open());
        assert_eq!(after.startup.as_deref(), Some("ready"));
    }

    #[test]
    fn a_take_back_with_a_fresh_lease_keeps_the_run() {
        let (paths, instance, _) = fixture("lease");
        let item = build_item(&paths, &instance, "lease");
        let claimed = claim_item(&paths, &instance, &item.id, Some("delivery-build")).unwrap();
        let run = claimed.run.unwrap();
        // The run just started: its lease is fresh.
        assert!(
            take_back(&paths, &instance, &item.id, &run, "stale", 3, Some(30))
                .unwrap()
                .is_none()
        );
        // Without a lease recheck (the session died) the take-back happens
        // and the run ends under the same lock.
        let taken = take_back(&paths, &instance, &item.id, &run, "gone", 3, None)
            .unwrap()
            .unwrap();
        assert_eq!(taken.status, QueueStatus::Queued);
        let ended = crate::runs::load(&paths, &instance, &run).unwrap();
        assert_eq!(ended.outcome.as_deref(), Some("stalled"));
    }

    #[test]
    fn an_archive_after_a_torn_append_keeps_every_record() {
        let (paths, instance, _) = fixture("archive-tail");
        let first = build_item(&paths, &instance, "first");
        let second = build_item(&paths, &instance, "second");
        for item in [&first, &second] {
            complete_item(&paths, &instance, &item.id, None, Some("factory")).unwrap();
        }
        // A crash mid-append left half a record with no newline.
        fs::write(archive_file(&paths, &instance), "{\"id\":\"q-9\",\"summ").unwrap();
        assert_eq!(archive_closed(&paths, &instance, -1).unwrap(), 2);
        let archived = archived_items(&paths, &instance);
        let ids: Vec<&str> = archived.iter().map(|item| item.id.as_str()).collect();
        assert_eq!(ids, [first.id.as_str(), second.id.as_str()]);
        assert!(load_all_items(&paths, &instance).unwrap().is_empty());
    }
}
