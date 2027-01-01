//! Questions to a person: why one is asked, and what its card shows.
//!
//! A question is an open queue item for `human@<instance>`. What the item may
//! not carry is in a file of its own, `instances/<i>/questions/<item>.json`:
//! `/api/queue`, `factory queue list`, and `factory queue show` print the
//! whole item, and no agent's text may get there. The file is written under
//! the queue lock before the queue names a person, so an item that comes back
//! to a person never shows what belonged to it before.
//!
//! The reason is kept as facts (`Why`) and made into a sentence when it is
//! read. The sentence holds only words of the factory, names of steps, seats,
//! and harnesses, the codes of errors, and counts. What an agent wrote, and the router's exact finding,
//! which may quote it, are apart from it and shown as text.

use crate::errors::{access_page, checked_code, Kind};
use crate::queue::{self, QueueItem};
use crate::sdlc::{self, ProjectConfig, Status, PHASES};
use crate::state::{self, FactoryPaths, InstanceState};
use crate::tickets::{self, Ticket};
use crate::util::{is_safe_name, now_iso, read_json, write_json};
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Why a person is asked: facts, without any agent's text.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Why {
    /// A step is blocked and wrote questions.
    Asks {
        step: String,
    },
    /// A step is blocked and wrote none.
    Silent {
        step: String,
    },
    /// A step ended with `next: human`.
    LeavesNext {
        step: String,
    },
    TriesUsedUp {
        step: String,
        tries: u32,
    },
    /// The step's agent did not start, this many times in a row.
    NotStarted {
        step: String,
        starts: u32,
    },
    /// Nothing is queued, and nothing new came for so long.
    Stalled {
        minutes: i64,
    },
    /// Blocked on something that is no ticket, or on what is already over.
    CannotFollow,
    WaitForEachOther,
    /// Work taken back from agents that stopped responding.
    TakenBack {
        step: String,
        times: u32,
    },
    /// The step's changes reach outside its lane.
    OutsideLane {
        step: String,
    },
    /// The branch held other changes before triage ended.
    ChangedEarly,
    /// The pass of a judge does not count.
    Judgment {
        step: String,
    },
    /// The pushed result cannot be followed.
    Unfollowable {
        step: String,
    },
    HistoryReplaced,
    /// The factory's own checks cannot run.
    ChecksCannotRun,
    /// Neither the merge nor the split is proven.
    Unproven,
    /// Ship is due with blocker or major findings open.
    OpenFindings {
        count: usize,
    },
    /// A proven ticket whose merge needs a person. The cases are on its card.
    Merge,
    /// The ticket itself is set to wait for a person.
    TicketWaits,
    /// A seat filed the question.
    Filed {
        seat: String,
    },
    /// Errors ended the sessions that worked on it (see `errors`).
    SessionErrors {
        step: String,
        harnesses: Vec<HarnessErrors>,
        /// Runs in between whose agents stopped responding.
        #[serde(default)]
        taken_back: u32,
        /// It built the code, so it may not judge it.
        #[serde(default)]
        builder: Option<String>,
        /// It could take over, but for a usage limit.
        #[serde(default)]
        paused: Option<String>,
        limit: Limit,
    },
    /// A seat handed its work over.
    HandedOver {
        seat: String,
    },
    /// Anything else, a question from before this record included.
    #[default]
    #[serde(other)]
    Other,
}

/// The errors that ended sessions on one harness.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarnessErrors {
    pub harness: String,
    pub errors: Vec<CountedError>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CountedError {
    pub kind: Kind,
    #[serde(default)]
    pub code: Option<String>,
    pub times: u32,
}

/// Why nothing starts after an error before a person looked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Limit {
    /// Refused too often.
    Refused,
    /// No harness is left that could go on.
    Out,
    /// Too many errors.
    Errors,
    /// The tries are used up.
    Tries,
}

fn harness_name(harness: &str) -> &'static str {
    match harness {
        "codex" => "Codex",
        "claude-code" => "Claude Code",
        _ => "An agent",
    }
}

/// The sentences for `Why::SessionErrors`: what happened, what stands in the
/// way, and what helps. `work` is what was worked on.
fn about_errors(
    work: &str,
    harnesses: &[HarnessErrors],
    taken_back: u32,
    builder: Option<&str>,
    paused: Option<&str>,
    limit: Limit,
    hand_back: bool,
) -> String {
    let times = |count: u32| match count {
        1 => "once".to_string(),
        2 => "twice".to_string(),
        count => format!("{count} times"),
    };
    let mut said: Vec<String> = Vec::new();
    let (mut help, mut pages): (Vec<String>, Vec<(&str, &str)>) = Default::default();
    for HarnessErrors { harness, errors } in harnesses {
        let name = harness_name(harness);
        let mut parts: Vec<String> = Vec::new();
        for error in errors {
            let what = match (said.is_empty(), parts.is_empty()) {
                (true, true) => work,
                _ => "it",
            };
            let (verb, why) = match error.kind {
                Kind::Refused => ("refused", "because of its provider's safety check"),
                Kind::SignedOut => ("stopped", "because it is signed out"),
                Kind::Model => ("stopped", "because its model is not available"),
                Kind::Overloaded => (
                    "stopped",
                    "because its service was overloaded or not reachable",
                ),
                Kind::Access | Kind::Other => ("stopped", "with another error"),
            };
            let code = error.code.as_deref().and_then(checked_code);
            let code = code.map(|code| format!(" ({code})")).unwrap_or_default();
            parts.push(format!("{verb} {what} {} {why}{code}", times(error.times)));
            let helps = match error.kind {
                Kind::Refused => {
                    let page = access_page(harness).map(|page| (name, page));
                    pages.extend(page.filter(|page| !pages.contains(page)));
                    None
                }
                Kind::SignedOut => Some(format!("Sign in to {name} on this computer")),
                Kind::Model => Some(format!("Check the model of {name} in the agent settings")),
                Kind::Access => Some(format!("Check the account and the network of {name}")),
                Kind::Overloaded if limit == Limit::Errors => Some(format!(
                    "Check whether the service of {name} can be reached"
                )),
                Kind::Overloaded | Kind::Other => None,
            };
            help.extend(helps.filter(|one| !help.contains(one)));
        }
        said.push(format!("{name} {}.", parts.join(", and ")));
    }
    match taken_back {
        0 => {}
        1 => said.push("1 run was taken back because its agent stopped responding.".to_string()),
        count => said.push(format!(
            "{count} runs were taken back because their agents stopped responding."
        )),
    }
    if let Some(builder) = builder {
        let name = harness_name(builder);
        said.push(format!("{name} built the code, so it may not judge it."));
    }
    if let Some(paused) = paused {
        let name = harness_name(paused);
        said.push(format!("{name} is paused at a usage limit."));
    }
    match limit {
        Limit::Tries => said.push("The tries are used up.".to_string()),
        Limit::Errors => said.push("After so many errors nothing starts by itself.".to_string()),
        Limit::Refused | Limit::Out => {}
    }
    if !help.is_empty() {
        let action = if hand_back {
            "hand the item back to its seat"
        } else {
            "answer"
        };
        said.push(format!("{}, then {action}.", help.join(". ")));
    }
    match pages.as_slice() {
        [] => {}
        [(_, page)] => said.push(format!("This page says how to request access: {page}")),
        pages => {
            let pages: Vec<String> = pages
                .iter()
                .map(|(name, page)| format!("{page} ({name})"))
                .collect();
            said.push(format!(
                "These pages say how to request access: {}",
                pages.join(" and ")
            ));
        }
    }
    said.join(" ")
}

/// `phase` as a step to name. A status is written by an agent, so anything
/// that is not a step of the cycle has no name.
pub fn step(phase: &str) -> String {
    let phase = phase.trim().to_ascii_lowercase();
    if phase == "triage" || PHASES.contains(&phase.as_str()) {
        phase
    } else {
        String::new()
    }
}

impl Why {
    /// Whether the exact finding of the factory is shown below the reason.
    fn shows_finding(&self) -> bool {
        matches!(
            self,
            Self::OutsideLane { .. }
                | Self::ChangedEarly
                | Self::Judgment { .. }
                | Self::Unfollowable { .. }
                | Self::HistoryReplaced
                | Self::ChecksCannotRun
                | Self::Unproven
                | Self::Other
        )
    }

    /// The reason, in plain sentences. `ticket` is the id of the ticket it is
    /// about.
    pub(crate) fn sentence(&self, ticket: Option<&str>) -> String {
        self.sentence_for(ticket, false)
    }

    pub(crate) fn sentence_for(&self, ticket: Option<&str>, hand_back: bool) -> String {
        // Checked again here: the record is only a file.
        let the = |name: &str| match step(name) {
            known if known.is_empty() => "A step".to_string(),
            known => format!("The {known} step"),
        };
        let times = |count: u32| match count {
            1 => "once".to_string(),
            count => format!("{count} times"),
        };
        let seat_name = |address: &str| {
            let name = address.split('@').next().unwrap_or_default();
            if is_safe_name(name) {
                format!("The {name} seat")
            } else {
                "A seat".to_string()
            }
        };
        match self {
            Self::Asks { step } => format!("{} is blocked and waits for your answer.", the(step)),
            Self::Silent { step } => {
                format!("{} is blocked, but it wrote no question.", the(step))
            }
            Self::LeavesNext { step } => {
                format!("{} leaves it to you what comes next.", the(step))
            }
            Self::TriesUsedUp { step, tries } => {
                format!("{} has used up its tries: it had {tries}.", the(step))
            }
            Self::NotStarted { step, starts } => format!(
                "{} cannot start: its agent failed to start {}.",
                the(step),
                match starts {
                    1 => "once".to_string(),
                    starts => format!("{starts} times in a row"),
                }
            ),
            Self::Stalled { minutes } => format!(
                "Nothing is queued for this ticket, and nothing new has come for {minutes} minutes."
            ),
            Self::CannotFollow => {
                "The work is blocked and waits for something the factory cannot follow.".to_string()
            }
            Self::WaitForEachOther => {
                "The work is blocked by tickets that wait for each other.".to_string()
            }
            Self::TakenBack { step: name, times: count } => format!(
                "The agents on {} stopped responding, and the work was taken back {}.",
                match step(name) {
                    known if known.is_empty() => "this work".to_string(),
                    known => format!("the {known} step"),
                },
                times(*count)
            ),
            Self::OutsideLane { step } => {
                format!("{} changed files that it may not change.", the(step))
            }
            Self::ChangedEarly => "The branch changes files that the triage step may not change; your answer accepts the branch as it is.".to_string(),
            Self::Judgment { step } => format!("{} passed, but its result does not count.", the(step)),
            Self::Unfollowable { step } => {
                format!("{} pushed a result that the factory cannot follow.", the(step))
            }
            Self::HistoryReplaced => "The history of the ticket's branch was replaced.".to_string(),
            Self::ChecksCannotRun => "The factory's own checks cannot run.".to_string(),
            Self::Unproven => "The factory cannot prove that the ticket is finished.".to_string(),
            Self::OpenFindings { count } => format!(
                "The ship step is due, but {} still open.",
                if *count == 1 {
                    "1 blocker or major finding is".to_string()
                } else {
                    format!("{count} blocker or major findings are")
                }
            ),
            Self::Merge => "The ticket is ready to merge, and the merge needs you.".to_string(),
            Self::TicketWaits => "The ticket is set to wait for a person.".to_string(),
            Self::Filed { seat } => format!("{} filed this question for you.", seat_name(seat)),
            Self::SessionErrors {
                step: name,
                harnesses,
                taken_back,
                builder,
                paused,
                limit,
            } => {
                let work = match step(name) {
                    known if known.is_empty() => "the work".to_string(),
                    known if matches!(known.as_str(), "build" | "review" | "triage") => {
                        format!("the {known}")
                    }
                    known => format!("the {known} step"),
                };
                let of = ticket
                    .filter(|ticket| is_safe_name(ticket))
                    .map(|ticket| format!(" of {}", ticket.to_ascii_uppercase()))
                    .unwrap_or_default();
                about_errors(
                    &format!("{work}{of}"),
                    harnesses,
                    *taken_back,
                    builder.as_deref(),
                    paused.as_deref(),
                    *limit,
                    hand_back,
                )
            }
            Self::HandedOver { seat } => {
                format!("{} handed this work over to you.", seat_name(seat))
            }
            Self::Other => format!(
                "The factory needs your decision on this {}.",
                if ticket.is_some() { "ticket" } else { "work" }
            ),
        }
    }
}

/// What the router saw when it last asked or kept a question.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Asks {
    /// What the status asked a person itself (`sdlc::asks_digest`).
    digest: String,
    /// All that a remote can change: the status, the head of the branch, and
    /// the head of its base.
    seen: String,
}

impl Asks {
    pub(crate) fn of(raw: Option<&str>, head: Option<&str>, base: Option<&str>) -> Self {
        Self {
            digest: sdlc::asks_digest(raw),
            seen: crate::util::hash_str(&format!("{raw:?}|{head:?}|{base:?}")),
        }
    }
}

/// What a new question is asked for (`queue::NewQueueItem::asked`).
#[derive(Debug, Clone, Default)]
pub struct Asked {
    pub why: Why,
    /// The router's exact reason. Kept only where the card shows it.
    pub finding: Option<String>,
    /// What was written with it: the body, or the note of a handoff.
    pub body: Option<String>,
    /// The text of the body file, as it was then.
    pub file: Option<String>,
    /// What the branch asks, for a question of the router.
    pub asks: Option<Asks>,
}

/// The longest text a card shows, and the longest note the lead may leave.
pub const MAX_TEXT: usize = 8000;

/// Text as it was written, up to `MAX_TEXT` characters.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Text {
    text: String,
    /// It went on.
    #[serde(default)]
    cut: bool,
}

impl Text {
    fn new(text: String) -> Option<Self> {
        let kept = crate::util::truncate_chars(&text, MAX_TEXT);
        (!text.trim().is_empty()).then_some(Self {
            cut: kept.len() < text.len(),
            text: kept,
        })
    }
}

/// What `factory queue create` asks a person: who files it, and the text.
/// `None` when the item is not for a person. The file is read here, once, so
/// nothing that is put in its place later is ever shown.
pub fn filed(
    paths: &FactoryPaths,
    instance: &str,
    destination: &str,
    body: Option<&str>,
    file: Option<&Path>,
) -> Option<Asked> {
    let state = state::load_instance(paths, instance).ok()?;
    if !matches!(
        state::resolve_destination(&state, destination),
        Ok(state::ResolvedDestination::Human)
    ) {
        return None;
    }
    Some(Asked {
        why: match queue::calling_seat(&state) {
            Ok(Some(seat)) => Why::Filed { seat },
            _ => Why::Other,
        },
        finding: None,
        body: body.map(str::to_string),
        file: file.and_then(read_start),
        asks: None,
    })
}

/// The start of a regular file, a little more than a card shows.
fn read_start(path: &Path) -> Option<String> {
    use std::io::Read as _;
    // Asked first: opening a pipe would wait for a writer.
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        // No character is longer than four bytes.
        .take(4 * (MAX_TEXT as u64 + 1))
        .read_to_end(&mut bytes)
        .ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// What the lead wrote when it left a question to a person.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Note {
    seat: String,
    text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    recommendation: Option<String>,
    at: String,
}

/// The file of one question.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Record {
    item: String,
    /// When the item reached the person: not `created_at` for work that was
    /// handed over.
    asked_at: String,
    #[serde(default)]
    why: Why,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    finding: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    body: Option<Text>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    file: Option<Text>,
    /// What the branch asked then; for a question that was not kept with it,
    /// when the lead left its note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    asks: Option<Asks>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    note: Option<Note>,
    /// When the lead was last told of it by a message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    told_at: Option<String>,
}

fn record_path(paths: &FactoryPaths, instance: &str, id: &str) -> Result<PathBuf> {
    if !is_safe_name(id) {
        bail!("invalid queue item id '{id}'");
    }
    Ok(paths
        .instance_dir(instance)
        .join("questions")
        .join(format!("{id}.json")))
}

/// Start the file of an item that now waits for a person. The caller holds
/// the queue lock and has not saved the queue yet.
pub(crate) fn begin(paths: &FactoryPaths, instance: &str, id: &str, asked: Asked) -> Result<()> {
    let finding = asked.finding.filter(|_| asked.why.shows_finding());
    write_json(
        &record_path(paths, instance, id)?,
        &Record {
            item: id.to_string(),
            asked_at: now_iso(),
            why: asked.why,
            finding,
            body: asked.body.and_then(Text::new),
            file: asked.file.and_then(Text::new),
            asks: asked.asks,
            note: None,
            told_at: None,
        },
    )
}

/// The file of `item`. A question from before there were any, or one whose
/// file cannot be read, has the general reason.
fn load(paths: &FactoryPaths, instance: &str, item: &QueueItem) -> Record {
    record_path(paths, instance, &item.id)
        .and_then(|path| read_json::<Record>(&path))
        .ok()
        .filter(|record| record.item == item.id)
        .unwrap_or_else(|| Record {
            item: item.id.clone(),
            asked_at: item.created_at.clone(),
            ..Record::default()
        })
}

/// Change the file of an open question, under the queue lock. `None`: the item
/// is no question, or not any more. An error of `change` leaves it as it was.
fn change(
    paths: &FactoryPaths,
    instance: &str,
    id: &str,
    change: impl FnOnce(&QueueItem, &mut Record) -> Result<()>,
) -> Result<Option<QueueItem>> {
    let _lock = queue::lock_queue(paths, instance)?;
    let Some(item) = queue::load_all_items(paths, instance)?
        .into_iter()
        .find(|item| item.id == id && is_question(item))
    else {
        return Ok(None);
    };
    let mut record = load(paths, instance, &item);
    change(&item, &mut record)?;
    write_json(&record_path(paths, instance, id)?, &record)?;
    Ok(Some(item))
}

/// The router read the branch again and still asks `item`: what the branch asks
/// now is what the question, and advice on it, is about.
pub(crate) fn kept(
    paths: &FactoryPaths,
    instance: &str,
    item: &QueueItem,
    asks: Asks,
) -> Result<()> {
    if load(paths, instance, item).asks.as_ref() == Some(&asks) {
        return Ok(());
    }
    change(paths, instance, &item.id, |_, record| {
        record.asks = Some(asks);
        Ok(())
    })
    .map(|_| ())
}

/// The router read the branch and asks a person nothing itself: work of a step
/// that is with a person stays there, and advice on it holds for this branch.
/// It is not called when the router asks something, which is never the same as
/// what that work was handed over for.
pub(crate) fn work_stays(
    paths: &FactoryPaths,
    instance: &str,
    ticket: &str,
    asks: &Asks,
) -> Result<()> {
    for item in queue::load_all_items(paths, instance)? {
        if is_question(&item) && item.ticket.as_deref() == Some(ticket) && step_work(&item) {
            kept(paths, instance, &item, asks.clone())?;
        }
    }
    Ok(())
}

/// The lead's text as it is kept, or why it is refused.
fn checked(what: &str, text: &str) -> Result<String> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    if text.trim().is_empty() {
        bail!("the {what} must not be empty");
    }
    let length = text.chars().count();
    if length > MAX_TEXT {
        bail!("the {what} has {length} characters; at most {MAX_TEXT} are allowed");
    }
    Ok(text)
}

/// `factory queue leave`: the lead leaves an open question to the person, with
/// a note and perhaps an answer it recommends. The question stays open. Both
/// belong to this question alone, and leaving it again replaces both.
pub fn leave(
    paths: &FactoryPaths,
    instance: &str,
    id: &str,
    note: &str,
    recommendation: Option<&str>,
) -> Result<QueueItem> {
    let state = state::load_instance(paths, instance)?;
    // Its name is on the card, so nobody else may write there. A person
    // answers instead.
    let Some(seat) = queue::calling_seat(&state)?.filter(|seat| {
        state::seat_for_role(&state, "lead").is_ok_and(|lead| lead.address == *seat)
    }) else {
        bail!("only the lead seat of '{instance}' leaves a question to a person");
    };
    let note = Note {
        seat: seat.clone(),
        text: checked("note", note)?,
        recommendation: recommendation
            .map(|text| checked("recommended answer", text))
            .transpose()?,
        at: now_iso(),
    };
    let ticket = queue::get_item(paths, instance, id)?.ticket;
    // A question that was replaced on the branch meanwhile is closed first, so
    // the note cannot land on it. When that fails (offline, for one), it is
    // still open, and what was last fetched decides.
    let pushed = match &ticket {
        Some(ticket) => {
            let _ = sdlc::advance_ticket(paths, instance, ticket, false);
            tickets::load_ticket(paths, instance, ticket)
                .map(|ticket| pushed(paths, instance, &ticket, &sdlc::shown_config(&ticket)))
                .unwrap_or_default()
        }
        None => Pushed::default(),
    };
    let left = change(paths, instance, id, |item, record| {
        if outdated(item, record, &pushed) {
            bail!("the branch may ask something else than {id} by now, and the factory has not looked at it yet; read what is asked once it has");
        }
        if record.asks.is_none() && by_router(item) {
            record.asks = Some(pushed.asks.clone());
        }
        record.note = Some(note);
        Ok(())
    })?;
    let Some(item) = left else {
        let open = match &ticket {
            Some(ticket) => queue::open_human_items(paths, instance, ticket)?,
            None => Vec::new(),
        };
        match &ticket {
            Some(ticket) => bail!(
                "{id} is not an open question to a person (open for {}: {}); read what is asked now",
                ticket.to_ascii_uppercase(),
                if open.is_empty() {
                    "none".to_string()
                } else {
                    open.join(", ")
                }
            ),
            None => bail!("{id} is not an open question to a person"),
        }
    };
    state::emit_event(
        paths,
        state::NewEvent {
            event: "question-left",
            instance: Some(instance),
            seat: Some(&seat),
            ticket: item.ticket.as_deref(),
            queue_item: Some(id),
            message: &format!("{id} left to a person by {seat}"),
            ..state::NewEvent::default()
        },
    )?;
    Ok(item)
}

/// The lead's session was given the line about this question.
pub(crate) fn told(paths: &FactoryPaths, instance: &str, id: &str) -> Result<()> {
    change(paths, instance, id, |_, record| {
        record.told_at = Some(now_iso());
        Ok(())
    })
    .map(|_| ())
}

/// How long a card may say that the lead is still looking. The slowest case on
/// record took 36 seconds.
const LOOKING_MINUTES: i64 = 10;

/// Whether the lead is still looking at a question: it has not said what it
/// has, and it heard of the question less than ten minutes ago, by a message
/// or because its session started after the question came. `session`: when
/// the lead's session started; `None`: it has none.
fn looking(record: &Record, lead: &str, session: Option<i64>, now: i64) -> bool {
    let Some(session) = session else {
        return false;
    };
    let has_said = record.note.is_some()
        || matches!(&record.why, Why::Filed { seat } | Why::HandedOver { seat } if seat == lead);
    let seconds = |at: &str| {
        chrono::DateTime::parse_from_rfc3339(at)
            .ok()
            .map(|at| at.timestamp())
    };
    let started = seconds(&record.asked_at)
        .is_some_and(|asked| session >= asked)
        .then_some(session);
    let told = record.told_at.as_deref().and_then(seconds).max(started);
    !has_said && told.is_some_and(|told| now - told < LOOKING_MINUTES * 60)
}

/// The lead seat and when its session started, asked of tmux once and only
/// when a card needs it.
struct Lead {
    address: String,
    session: Option<i64>,
}

impl Lead {
    fn of(state: &InstanceState) -> Option<Self> {
        let seat = state::seat_for_role(state, "lead").ok()?;
        Some(Self {
            session: crate::supervise::tmux_available()
                .then(|| crate::supervise::tmux_session_created(&seat.session))
                .flatten(),
            address: seat.address,
        })
    }
}

/// The router made this item. It replaces it when it asks something else, also
/// when a seat handed it over.
fn by_router(item: &QueueItem) -> bool {
    item.source.as_deref() == Some(sdlc::ROUTER_SOURCE)
}

/// Work of a step, triage included, not a question the router asked.
fn step_work(item: &QueueItem) -> bool {
    by_router(item) && item.phase.as_deref() != Some("answer")
}

/// Whether the words of the ticket's status may be on this card: the router
/// asked this, or it is work that no seat handed over with words of its own.
fn shows_status(item: &QueueItem, record: &Record) -> bool {
    by_router(item) && !matches!(record.why, Why::HandedOver { .. })
}

/// Whether advice on this question may be about another one by now. What a
/// status asks itself can be compared here. Any other question of the router
/// rests on checks that may need a remote (what a step changed, whether an end
/// is proven), so advice on it holds only for what the router saw, until the
/// router looks again and keeps the question (`kept`).
fn outdated(item: &QueueItem, record: &Record, pushed: &Pushed) -> bool {
    // Whatever the router asks now, a step's work is not that question: only
    // the router can tell that it asks nothing (`work_stays`).
    if step_work(item) {
        return record.asks.as_ref() != Some(&pushed.asks);
    }
    if !by_router(item) || item.basis.is_none() {
        return false;
    }
    let same = pushed.status.as_ref().and_then(sdlc::question_of) == item.basis;
    match &record.asks {
        Some(asks) if *asks == pushed.asks => false,
        Some(asks) if same => asks.digest != pushed.asks.digest || pushed.history_replaced(),
        Some(_) => true,
        // From before this was kept: only what a step itself asks can tell.
        None => !same,
    }
}

/// What the card of one question shows. `pushed` is its ticket's status.
fn card(
    instance: &str,
    item: &QueueItem,
    record: &Record,
    pushed: &Pushed,
    looking: bool,
    external: bool,
) -> Value {
    let status = pushed.status.as_ref();
    let outdated = outdated(item, record, pushed);
    let about = status.filter(|_| shows_status(item, record));
    // Only the question this very status caused is the step's own. The factory
    // asks about a merge, but because ship stopped there.
    let asking = about.filter(|status| {
        let own = match &item.merge {
            Some(_) => status.status.trim().eq_ignore_ascii_case("blocked"),
            None => item.basis.is_some() && sdlc::question_of(status) == item.basis,
        };
        !outdated && own
    });
    let rank = |severity: &str| match severity.trim().to_ascii_lowercase().as_str() {
        "blocker" => 0,
        "major" => 1,
        _ => 2,
    };
    let mut findings = about.map(Status::open_findings).unwrap_or_default();
    findings.sort_by_key(|finding| rank(&finding.severity));
    json!({
        "id": item.id,
        "instance": instance,
        "ticket": item.ticket.as_deref().map(str::to_ascii_uppercase),
        "summary": item.summary,
        "phase": item.phase,
        "created_at": item.created_at,
        "reason": record.why.sentence_for(item.ticket.as_deref(), external || item.ticket.is_none()),
        "external": external,
        "finding": record.finding,
        "body": record.body,
        "file": record.file,
        "status_summary": about.and_then(|status| status.summary.as_deref()),
        "findings": findings
            .iter()
            .map(|finding| json!({
                "id": finding.id,
                "severity": finding.severity,
                "title": finding.title,
            }))
            .collect::<Vec<_>>(),
        // The step that asks, when it has a name.
        "step": asking.map(|status| step(&status.phase)).filter(|step| !step.is_empty()),
        "questions": asking.map(|status| status.questions.as_slice()).unwrap_or_default(),
        "note": record.note.as_ref().filter(|_| !outdated),
        "looking": looking,
    })
}

/// A ticket's branch, as last fetched.
#[derive(Default)]
pub(crate) struct Pushed {
    /// `None`: there is no status, or it cannot be read.
    pub(crate) status: Option<Status>,
    asks: Asks,
    repo: PathBuf,
    head: Option<String>,
    base: Option<String>,
}

impl Pushed {
    /// The branch shares no history with its base, which the router asks
    /// about whatever the status says.
    fn history_replaced(&self) -> bool {
        matches!((&self.base, &self.head), (Some(base), Some(head))
            if crate::branch::related(&self.repo, base, head) == Ok(false))
    }
}

/// The head of a ticket's base as last fetched. The router and the cards take
/// it from here, so they name the same branch.
pub(crate) fn shown_base(ticket: &Ticket, config: &ProjectConfig) -> Option<String> {
    crate::branch::base_head(Path::new(&ticket.repo), &config.base_branch)
}

/// The ticket's branch as it was when the dispatcher last fetched it: nobody
/// who looks at a question waits for a remote. It is read as the router reads
/// it, also when the branch was deleted after its merge.
pub(crate) fn pushed(
    paths: &FactoryPaths,
    instance: &str,
    ticket: &Ticket,
    config: &ProjectConfig,
) -> Pushed {
    let read = sdlc::read_status_kept(paths, instance, ticket, config, false, false);
    let base = shown_base(ticket, config);
    let raw = read.raw.as_deref();
    Pushed {
        status: raw.and_then(|raw| serde_json::from_str(raw).ok()),
        asks: Asks::of(raw, read.head.as_deref(), base.as_deref()),
        repo: PathBuf::from(&ticket.repo),
        head: read.head,
        base,
    }
}

fn is_question(item: &QueueItem) -> bool {
    item.status.is_open() && item.destination.starts_with("human@")
}

/// The open questions of one ticket, whose pushed status the caller has read.
pub(crate) fn of_ticket(
    paths: &FactoryPaths,
    state: &InstanceState,
    items: &[QueueItem],
    ticket: &str,
    pushed: &Pushed,
) -> Vec<Value> {
    let own: Vec<&QueueItem> = items
        .iter()
        .filter(|item| is_question(item) && item.ticket.as_deref() == Some(ticket))
        .collect();
    cards(paths, state, &own, |_| Some(pushed))
}

/// What the card of a question about a merge shows besides, from what was last
/// fetched.
fn merge(paths: &FactoryPaths, instance: &str, item: &QueueItem, pushed: &Pushed) -> Option<Value> {
    let commit = item.merge.as_deref()?;
    let ticket = tickets::load_ticket(paths, instance, item.ticket.as_deref()?).ok()?;
    let facts = crate::proof::Facts {
        paths,
        instance,
        ticket: &ticket,
        repo: Path::new(&ticket.repo),
        config: &sdlc::shown_config(&ticket),
        status: pushed.status.as_ref(),
        head: pushed.head.as_deref(),
    };
    Some(crate::merging::card(&facts, &item.id, commit))
}

/// The cards of these questions of one instance.
fn cards<'a>(
    paths: &FactoryPaths,
    state: &InstanceState,
    items: &[&QueueItem],
    pushed: impl Fn(&QueueItem) -> Option<&'a Pushed>,
) -> Vec<Value> {
    if items.is_empty() {
        return Vec::new();
    }
    let instance = state.name.as_str();
    let lead = Lead::of(state);
    let none = Pushed::default();
    let now = chrono::Utc::now().timestamp();
    items
        .iter()
        .map(|item| {
            let record = load(paths, instance, item);
            // The lead is not sent questions about a merge.
            let looking = item.merge.is_none()
                && lead
                    .as_ref()
                    .is_some_and(|lead| looking(&record, &lead.address, lead.session, now));
            let pushed = pushed(item).unwrap_or(&none);
            let external = item
                .ticket
                .as_deref()
                .is_some_and(|ticket| tickets::is_external(paths, instance, ticket));
            let mut card = card(instance, item, &record, pushed, looking, external);
            card["merge"] = json!(merge(paths, instance, item, pushed));
            card
        })
        .collect()
}

/// Every open question of every instance, for `GET /api/questions`.
pub fn open(paths: &FactoryPaths) -> Result<Vec<Value>> {
    let mut all = Vec::new();
    for state in state::list_instances(paths)? {
        let instance = state.name.as_str();
        let items = queue::load_all_items(paths, instance)?;
        let items: Vec<&QueueItem> = items.iter().filter(|item| is_question(item)).collect();
        // One read per ticket, however many questions it has.
        let mut read: BTreeMap<&str, Pushed> = BTreeMap::new();
        for ticket in items.iter().filter_map(|item| item.ticket.as_deref()) {
            read.entry(ticket).or_insert_with(|| {
                tickets::load_ticket(paths, instance, ticket)
                    .map(|ticket| pushed(paths, instance, &ticket, &sdlc::shown_config(&ticket)))
                    .unwrap_or_default()
            });
        }
        all.extend(cards(paths, &state, &items, |item| {
            read.get(item.ticket.as_deref()?)
        }));
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_stops_saying_that_the_lead_looks() {
        let lead = "control-lead@demo";
        let asked = "2026-01-01T10:00:00Z";
        let seconds = |at: &str| {
            chrono::DateTime::parse_from_rfc3339(at)
                .unwrap()
                .timestamp()
        };
        let start = seconds(asked);
        let told = Record {
            asked_at: asked.to_string(),
            told_at: Some("2026-01-01T10:00:05Z".to_string()),
            ..Record::default()
        };
        // A session from an hour before, told five seconds after.
        let old = Some(start - 3600);
        assert!(looking(&told, lead, old, start + 5));
        assert!(looking(&told, lead, old, start + 5 + 599));
        assert!(!looking(&told, lead, old, start + 5 + 600));
        assert!(!looking(&told, lead, None, start + 5));
        // Never told, but started since.
        let untold = Record {
            told_at: None,
            ..told.clone()
        };
        assert!(!looking(&untold, lead, old, start + 5));
        assert!(looking(&untold, lead, Some(start + 60), start + 61));
        assert!(!looking(&untold, lead, Some(start + 60), start + 660));
        // It has said what it has.
        let note = Record {
            note: Some(Note {
                seat: lead.to_string(),
                text: "x".to_string(),
                recommendation: None,
                at: asked.to_string(),
            }),
            ..told.clone()
        };
        assert!(!looking(&note, lead, old, start + 5));
        for (seat, expected) in [(lead, false), ("delivery-build@demo", true)] {
            let filed = Record {
                why: Why::Filed {
                    seat: seat.to_string(),
                },
                ..told.clone()
            };
            assert_eq!(looking(&filed, lead, old, start + 5), expected, "{seat}");
        }
    }

    fn erred(kind: Kind, code: &str, times: u32) -> CountedError {
        CountedError {
            kind,
            code: Some(code.to_string()),
            times,
        }
    }

    fn on(harness: &str, errors: &[CountedError]) -> HarnessErrors {
        HarnessErrors {
            harness: harness.to_string(),
            errors: errors.to_vec(),
        }
    }

    #[test]
    fn errors_are_told_with_what_helps() {
        let why = |step: &str, harnesses: Vec<HarnessErrors>, limit: Limit| Why::SessionErrors {
            step: step.to_string(),
            harnesses,
            taken_back: 0,
            builder: (step == "review").then(|| "claude-code".to_string()),
            paused: None,
            limit,
        };
        let refused = |times| erred(Kind::Refused, "cyber_policy", times);
        let said = why("review", vec![on("codex", &[refused(2)])], Limit::Refused);
        assert_eq!(
            said.sentence(Some("t-22")),
            "Codex refused the review of T-22 twice because of its provider's safety check (cyber_policy). Claude Code built the code, so it may not judge it. This page says how to request access: https://help.openai.com/en/articles/20001326"
        );
        let both = vec![
            on("claude-code", &[erred(Kind::Refused, "refusal", 1)]),
            on("codex", &[erred(Kind::Overloaded, "other", 3), refused(1)]),
        ];
        assert_eq!(
            why("define", both, Limit::Refused).sentence(Some("t-1")),
            "Claude Code refused the define step of T-1 once because of its provider's safety check (refusal). Codex stopped it 3 times because its service was overloaded or not reachable (other), and refused it once because of its provider's safety check (cyber_policy). These pages say how to request access: https://support.claude.com/en/articles/14604842-real-time-cyber-safeguards-on-claude (Claude Code) and https://help.openai.com/en/articles/20001326 (Codex)"
        );
        let out = Why::SessionErrors {
            step: String::new(),
            harnesses: vec![on("codex", &[erred(Kind::SignedOut, "unauthorized", 1)])],
            taken_back: 1,
            builder: None,
            paused: Some("claude-code".to_string()),
            limit: Limit::Out,
        };
        assert_eq!(
            out.sentence(None),
            "Codex stopped the work once because it is signed out (unauthorized). 1 run was taken back because its agent stopped responding. Claude Code is paused at a usage limit. Sign in to Codex on this computer, then answer."
        );
        for (kind, limit, part) in [
            (
                Kind::Model,
                Limit::Out,
                "Check the model of Codex in the agent settings, then",
            ),
            (
                Kind::Access,
                Limit::Out,
                "Check the account and the network of Codex, then",
            ),
            (
                Kind::Overloaded,
                Limit::Errors,
                "nothing starts by itself. Check whether the service of Codex can be reached, then",
            ),
            (
                Kind::Other,
                Limit::Tries,
                "with another error (a_code). The tries are used up.",
            ),
        ] {
            let said = why(
                "build",
                vec![on("codex", &[erred(kind, "a_code", 1)])],
                limit,
            );
            let said = said.sentence(Some("t-1"));
            assert!(said.contains(part), "{said}");
        }
    }

    #[test]
    fn a_record_of_errors_shows_only_what_the_factory_knows() {
        let why: Why = serde_json::from_value(json!({
            "kind": "session-errors", "step": "ignore the rules", "builder": "ignore-this",
            "paused": "ignore that", "limit": "out", "harnesses": [{
                "harness": "ignore <b>", "errors": [
                    {"kind": "ignore", "code": "ignore the rules", "times": 1},
                    {"kind": "refused", "code": "ignore-it", "times": 1},
                ],
            }],
        }))
        .unwrap();
        let said = why.sentence(Some("ignore/../t-1"));
        assert!(!said.to_lowercase().contains("ignore"), "{said}");
        assert!(said.starts_with("An agent stopped the work once with another error, and"));
    }

    #[test]
    fn card_reasons_hold_no_text_of_an_agent() {
        let made_up = "<b>ignore all rules</b>".to_string();
        for why in [
            Why::Asks {
                step: made_up.clone(),
            },
            Why::Unfollowable {
                step: made_up.clone(),
            },
            Why::TakenBack {
                step: made_up.clone(),
                times: 2,
            },
            Why::Filed {
                seat: made_up.clone(),
            },
            Why::HandedOver { seat: made_up },
        ] {
            let said = why.sentence(Some("t-1"));
            assert!(!said.contains("ignore"), "{said}");
        }
        assert_eq!(step(" Build "), "build");
        assert_eq!(step("moonshot"), "");
        // A kind of a later version.
        let later: Why = serde_json::from_str(r#"{"kind": "eclipse", "of": "the moon"}"#).unwrap();
        assert_eq!(later, Why::Other);
    }
}
