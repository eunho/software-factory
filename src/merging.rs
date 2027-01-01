//! Which merges need a person: what they chose for a project, or what the
//! project's file says without a choice.
//!
//! The choice is kept in the factory's home, where no branch, checkout, or
//! merged file changes it. Whatever cannot be read asks a person first.

use crate::proof::{self, Clearance, Facts, Landing};
use crate::state::{self, emit_event, FactoryPaths, InstanceState, NewEvent};
use crate::tickets::Ticket;
use crate::util::{now_iso, read_json, write_json, FileLock};
use crate::{branch, gate, outside, queue, sdlc, supervise, tickets, update};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Merge {
    /// Ask me first.
    Ask,
    /// Merge it when it is proven.
    Proven,
}

/// `instances/<i>/merging.json`: what a person chose.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Choice {
    to: Merge,
    at: String,
}

/// What counts now, and by whom.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InEffect {
    pub merge: Merge,
    /// `person` or `file`.
    pub by: String,
    /// When the person chose it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    /// Why it asks although neither the person nor the file says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

const OWN: &str = "this is the factory's own repository: what is merged here can run on this computer, so a person approves each merge";

fn choice_path(paths: &FactoryPaths, instance: &str) -> PathBuf {
    paths.instance_dir(instance).join("merging.json")
}

fn choice(paths: &FactoryPaths, instance: &str) -> Result<Option<Choice>> {
    let path = choice_path(paths, instance);
    if !path.try_exists()? {
        return Ok(None);
    }
    read_json(&path).map(Some)
}

/// What is in effect for merges into `base` of `repo`, as last fetched. A
/// person's "proven" is for the project's own repository; "ask" is for every
/// ticket of the project.
pub fn in_effect(paths: &FactoryPaths, instance: &str, repo: &Path, base: &str) -> InEffect {
    let ask = |by: &str, at: Option<String>, why: Option<String>| InEffect {
        merge: Merge::Ask,
        by: by.to_string(),
        at,
        why,
    };
    // Merged code of the factory itself runs here.
    let proven = |by: &str, at: Option<String>| {
        let own = branch::base_head(repo, base)
            .context("the base branch is not known here")
            .and_then(|head| update::is_source(repo, &head));
        match own {
            Ok(false) => InEffect {
                merge: Merge::Proven,
                by: by.to_string(),
                at,
                why: None,
            },
            Ok(true) => ask(by, at, Some(OWN.to_string())),
            Err(error) => ask(
                by,
                at,
                Some(format!(
                    "it cannot be told whether this is the factory's own repository ({error:#})"
                )),
            ),
        }
    };
    let own_project = || {
        state::load_instance(paths, instance).is_ok_and(|state| {
            state::repo_identity(Path::new(&state.cwd)) == state::repo_identity(repo)
        })
    };
    match choice(paths, instance) {
        Err(_) => {
            return ask(
                "person",
                None,
                Some("what was chosen here cannot be read; choose again".to_string()),
            )
        }
        Ok(Some(choice)) if choice.to == Merge::Ask => return ask("person", Some(choice.at), None),
        Ok(Some(choice)) if own_project() => return proven("person", Some(choice.at)),
        Ok(_) => {}
    }
    let file = sdlc::CONFIG_RELATIVE;
    match gate::policy_at_base(repo, base) {
        Ok(Some((policy, _))) => match policy.gates.merge.as_str() {
            "human" => ask("file", None, None),
            "auto" => proven("file", None),
            _ => ask(
                "file",
                None,
                Some(format!(
                    "`gates.merge` in {file} on {base} is neither `human` nor `auto`"
                )),
            ),
        },
        Ok(None) => ask("file", None, Some(format!("{base} has no {file}"))),
        Err(_) => ask(
            "file",
            None,
            Some(format!("{file} on {base} cannot be read")),
        ),
    }
}

/// A project's setting, for the page.
pub fn view(paths: &FactoryPaths, state: &InstanceState) -> Value {
    let repo = Path::new(&state.cwd);
    let base = sdlc::known_base(repo);
    let now = in_effect(paths, &state.name, repo, base.as_deref().unwrap_or("main"));
    let chosen = choice(paths, &state.name).ok().flatten();
    json!({
        "choice": chosen.map(|choice| choice.to),
        "now": now.merge,
        "by": now.by,
        "at": now.at,
        "why": now.why,
    })
}

/// Record what a person chose: `ask`, `proven`, or `file` (no choice). A
/// merge under way ends first; the tickets whose merge that was are returned.
/// Once this returns, no merge command starts on the setting from before.
pub fn choose(paths: &FactoryPaths, project: &str, to: &str) -> Result<Vec<String>> {
    if tickets::by_an_agent() {
        bail!("only a person chooses which merges need them");
    }
    let state = state::load_instance(paths, project)?;
    let to = match to {
        "ask" => Some(Merge::Ask),
        "proven" => Some(Merge::Proven),
        "file" => None,
        _ => bail!("choose ask, proven, or file"),
    };
    if to == Some(Merge::Proven) {
        let repo = Path::new(&state.cwd);
        let own = sdlc::trusted_base(repo)
            .and_then(|base| branch::base_head(repo, &base).context("read the base branch"))
            .and_then(|head| update::is_source(repo, &head))
            .context("it cannot be told whether this is the factory's own repository")?;
        if own {
            bail!("{OWN}");
        }
    }
    let (_lock, waited_for) = wait_for_merges(paths, project)?;
    let path = choice_path(paths, project);
    let before = choice(paths, project);
    if before
        .as_ref()
        .is_ok_and(|before| before.as_ref().map(|choice| choice.to) == to)
    {
        return Ok(waited_for);
    }
    match to {
        Some(to) => write_json(&path, &Choice { to, at: now_iso() })?,
        None => fs::remove_file(&path)?,
    }
    let word = match to {
        Some(Merge::Ask) => "ask",
        Some(Merge::Proven) => "proven",
        None => "file",
    };
    emit_event(
        paths,
        NewEvent {
            event: "merging-changed",
            instance: Some(project),
            detail: Some(word),
            message: &format!("{project} merging: {word}"),
            ..NewEvent::default()
        },
    )?;
    Ok(waited_for)
}

/// `merge.lock`, once no merge command runs, and the tickets whose merge ran
/// meanwhile.
fn wait_for_merges(paths: &FactoryPaths, instance: &str) -> Result<(FileLock, Vec<String>)> {
    let mut seen = BTreeSet::new();
    let started = Instant::now();
    let lock = loop {
        seen.extend(
            open_steps(paths, instance)
                .into_iter()
                .map(|step| step.ticket),
        );
        match FileLock::acquire(&lock_path(paths, instance), Duration::ZERO, "merging") {
            Ok(lock) => break lock,
            Err(_) if started.elapsed() < CHOICE_WAIT => {
                std::thread::sleep(Duration::from_millis(50))
            }
            Err(error) => {
                return Err(error.context("a merge is still under way; nothing was changed"))
            }
        }
    };
    // Whoever holds the lock ends its command first. What is still on record
    // here was left by a step that died.
    for step in open_steps(paths, instance) {
        stop_command(&step).context("a merge is still under way; nothing was changed")?;
        seen.insert(step.ticket);
    }
    Ok((lock, seen.iter().map(|id| id.to_uppercase()).collect()))
}

const CHOICE_WAIT: Duration = Duration::from_secs(180);
/// How long a merge command may run, and then the base be read for its merge.
const COMMAND_SECONDS: u64 = 60;
const LANDING_SECONDS: u64 = 10;

fn lock_path(paths: &FactoryPaths, instance: &str) -> PathBuf {
    paths.instance_dir(instance).join("merge.lock")
}

pub(crate) fn record_path(
    paths: &FactoryPaths,
    instance: &str,
    ticket: &str,
    name: &str,
) -> PathBuf {
    paths
        .instance_dir(instance)
        .join("merges")
        .join(ticket)
        .join(format!("{name}.json"))
}

/// A record that may be missing, but not unreadable.
pub(crate) fn read_record<T: serde::de::DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    if !path.try_exists()? {
        return Ok(None);
    }
    read_json(path).map(Some)
}

/// A reason to ask a person before a merge, and what it is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Case {
    pub kind: Kind,
    /// Paths, risks, phases, criteria, or why it cannot be told. For the page only:
    /// parts of it were written by agents.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub about: Vec<String>,
}

impl Case {
    /// The case and what it is about, for a person.
    pub fn line(&self) -> String {
        match self.about.as_slice() {
            [] => self.kind.words().to_string(),
            about => format!("{}: {}", self.kind.words(), about.join(", ")),
        }
    }

    /// The same for a queue item's file, which holds no criterion and no
    /// reason.
    pub fn brief(&self) -> String {
        match self.kind {
            Kind::StandIn => format!("{}: listed on the ticket's page", self.kind.words()),
            _ => self.line(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    EveryMerge,
    HumanRisk,
    NoRisk,
    /// Something was proven with a stand-in only, or nobody said how.
    StandIn,
    ProtectedPath,
    PolicyFile,
    Tries,
    /// They approved a merge, and the code is not what it was.
    Changed,
    CannotTell,
}

impl Kind {
    pub fn words(self) -> &'static str {
        match self {
            Kind::EveryMerge => "every merge",
            Kind::HumanRisk => "a risk kept for people",
            Kind::NoRisk => "no usable risk recorded",
            Kind::StandIn => "outside dependencies not proven for real",
            Kind::ProtectedPath => "a protected path",
            Kind::PolicyFile => "the policy file",
            Kind::Tries => "tries used up",
            Kind::Changed => "code that changed after an approval",
            Kind::CannotTell => "something that cannot be told",
        }
    }
}

/// The kinds of `cases` in words: what an event or a route may say.
pub fn kinds(cases: &[Case]) -> String {
    let words: Vec<_> = cases.iter().map(|case| case.kind.words()).collect();
    words.join(", ")
}

/// What counts as proven with a stand-in only, one line each.
pub fn stand_ins(cases: &[Case]) -> Vec<String> {
    let ours = cases.iter().filter(|case| case.kind == Kind::StandIn);
    ours.flat_map(|case| case.about.clone()).collect()
}

/// A person's "Merge it".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Approval {
    /// The person. Never written to a branch.
    pub by: String,
    pub at: String,
    pub commit: String,
    pub question: String,
    /// `Ticket::declines` when it was given: cancelling the ticket ends it.
    #[serde(default)]
    pub declines: usize,
}

/// Whether a commit may be merged without asking (again).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Judged {
    pub now: InEffect,
    pub cases: Vec<Case>,
    /// The person's approval that covers the commit.
    pub approval: Option<Approval>,
}

impl Judged {
    pub fn needs_person(&self) -> bool {
        !self.cases.is_empty() && self.approval.is_none()
    }

    /// The cases that still need a person.
    pub fn open_cases(&self) -> Vec<Case> {
        if self.needs_person() {
            self.cases.clone()
        } else {
            Vec::new()
        }
    }
}

/// Every approval given for a ticket, oldest first.
pub fn approvals(paths: &FactoryPaths, instance: &str, ticket: &str) -> Result<Vec<Approval>> {
    read_record(&record_path(paths, instance, ticket, "approvals")).map(Option::unwrap_or_default)
}

/// The approvals that count: none from before the ticket was last cancelled.
/// Those stay on record only.
fn standing(paths: &FactoryPaths, instance: &str, ticket: &Ticket) -> Result<Vec<Approval>> {
    let mut known = approvals(paths, instance, &ticket.id)?;
    known.retain(|approval| approval.declines == ticket.declines());
    Ok(known)
}

/// A person's "Merge it": for this question and the commit it is about. The
/// answer that goes with it closes the question and starts ship.
pub fn approve(
    paths: &FactoryPaths,
    instance: &str,
    reference: &str,
    question: &str,
    commit: &str,
    by: &str,
) -> Result<()> {
    if tickets::by_an_agent() {
        bail!("only a person approves a merge");
    }
    // A question that is over by now is closed first.
    let _ = sdlc::advance_ticket(paths, instance, reference, false);
    {
        let _lock = tickets::lock_ticket(paths, instance, reference)?;
        let mut ticket = tickets::load_ticket(paths, instance, reference)?;
        if let Some(why) = tickets::not_approved(paths, instance, &ticket.id) {
            bail!("{why}");
        }
        let asked = queue::get_item(paths, instance, question)
            .ok()
            .filter(|item| {
                item.status.is_open()
                    && item.destination.starts_with("human@")
                    && item.ticket.as_deref() == Some(&ticket.id)
            })
            .and_then(|item| item.merge);
        match asked {
            None => bail!(
                "question {question} does not ask about a merge of {} now; read what is asked",
                ticket.reference()
            ),
            Some(asked) if asked != commit => {
                bail!("question {question} is about another commit; read what is asked now")
            }
            Some(_) => {}
        }
        let mut known = approvals(paths, instance, &ticket.id)?;
        known.push(Approval {
            by: by.to_string(),
            at: now_iso(),
            commit: commit.to_string(),
            question: question.to_string(),
            declines: ticket.declines(),
        });
        write_json(
            &record_path(paths, instance, &ticket.id, "approvals"),
            &known,
        )?;
        finish_approval(paths, instance, &mut ticket)?;
    }
    sdlc::advance_ticket(paths, instance, reference, false).map(|_| ())
}

/// Write the answer of an approval whose question is still open: always the
/// second half of `approve`, also after a crash. The caller holds the ticket
/// lock. Ship copies answers to the branch, so it does not name the person.
pub fn finish_approval(paths: &FactoryPaths, instance: &str, ticket: &mut Ticket) -> Result<()> {
    if !crate::util::is_safe_name(&ticket.id) {
        return Ok(());
    }
    // One that cannot be read approves nothing.
    let Some(approval) = standing(paths, instance, ticket)
        .ok()
        .and_then(|known| known.into_iter().next_back())
    else {
        return Ok(());
    };
    let open = queue::get_item(paths, instance, &approval.question).is_ok_and(|item| {
        item.status.is_open() && item.merge.as_deref() == Some(approval.commit.as_str())
    });
    if open {
        let text = format!("Merge it: commit {} is approved.", approval.commit);
        let question = Some(approval.question.as_str());
        tickets::write_answer(paths, instance, ticket, &text, None, false, question)?;
    }
    Ok(())
}

/// What a person sees about the open question whether to merge `commit`.
pub fn card(facts: &Facts<'_>, question: &str, commit: &str) -> Value {
    let judged = judge(facts, commit);
    let clearance = read_json::<Clearance>(&proof::verdict_path(facts, "cleared"))
        .ok()
        .filter(|clearance| clearance.oid == commit);
    let given = standing(facts.paths, facts.instance, facts.ticket).unwrap_or_default();
    json!({
        "question": question,
        "commit": commit,
        "cases": judged.cases,
        "proof": clearance.map(|clearance| proof_of(facts, &clearance)),
        // They approved, and the code is not what it was.
        "changed": !given.is_empty() && judged.approval.is_none(),
        "pull_request": pull_request(facts.status),
    })
}

/// The pull request `status.json` names, when it is a plain web address.
pub fn pull_request(status: Option<&sdlc::Status>) -> Option<String> {
    let address = status?.extra.get("pull_request")?.as_str()?.trim();
    (address.starts_with("https://") && !address.contains(|c: char| c.is_whitespace()))
        .then(|| address.to_string())
}

/// Why a commit counts as proven, kept as it was when it was merged.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Proof {
    pub commit: String,
    pub base: String,
    /// The checks that passed, and when.
    pub checks: Vec<String>,
    pub checked_at: Option<String>,
    pub verify: Option<Verdict>,
    pub review: Option<Verdict>,
    pub risks: Vec<Risk>,
    /// Open minor findings.
    pub minor: Vec<Minor>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Verdict {
    pub run: Option<String>,
    pub harness: Option<String>,
    pub at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Minor {
    pub id: String,
    pub title: String,
}

pub fn proof_of(facts: &Facts<'_>, clearance: &Clearance) -> Proof {
    let (paths, instance, id) = (facts.paths, facts.instance, &facts.ticket.id);
    let gate = gate::green_record(
        paths,
        instance,
        facts.repo,
        id,
        &clearance.oid,
        facts.config,
    );
    let verdict = |phase: &str| {
        let verdict = read_json::<proof::Verdict>(&proof::verdict_path(facts, phase)).ok()?;
        let run = verdict
            .run
            .as_deref()
            .and_then(|run| crate::runs::load(paths, instance, run).ok());
        Some(Verdict {
            harness: run.and_then(|run| run.runtime),
            run: verdict.run,
            at: verdict.at,
        })
    };
    let minor = facts.status.map(|status| {
        status
            .open_findings()
            .into_iter()
            .map(|finding| Minor {
                id: finding.id.clone(),
                title: finding.title.clone(),
            })
            .collect()
    });
    Proof {
        commit: clearance.oid.clone(),
        base: clearance.base.clone(),
        checks: gate.as_ref().map_or(Vec::new(), |gate| gate.checks.clone()),
        checked_at: gate.map(|gate| gate.at),
        verify: verdict("verify"),
        review: verdict("review"),
        risks: risks(paths, instance, id).unwrap_or_default(),
        minor: minor.unwrap_or_default(),
    }
}

pub fn judge(facts: &Facts<'_>, commit: &str) -> Judged {
    let base = &facts.config.base_branch;
    let now = in_effect(facts.paths, facts.instance, facts.repo, base);
    let mut cases = cases(facts, &now, commit);
    // An approval that cannot be read or compared is none.
    let given = standing(facts.paths, facts.instance, facts.ticket);
    let approval = given.as_ref().ok().and_then(|given| {
        given
            .iter()
            .rev()
            .find(|approval| proof::covers(facts, &approval.commit, commit) == Ok(true))
            .cloned()
    });
    // The approval may have ended the case it was asked for (the tries), so
    // that it no longer covers the code is a case of its own.
    match given {
        Ok(given) if given.is_empty() || approval.is_some() => {}
        Ok(_) => cases.push(Case {
            kind: Kind::Changed,
            about: Vec::new(),
        }),
        Err(_) => cases.push(Case {
            kind: Kind::CannotTell,
            about: vec!["the earlier approvals cannot be read".to_string()],
        }),
    }
    Judged {
        now,
        cases,
        approval,
    }
}

/// Every reason to ask a person first; none: the proof is enough. What cannot
/// be read is a reason of its own and hides no other.
fn cases(facts: &Facts<'_>, now: &InEffect, commit: &str) -> Vec<Case> {
    let mut cases = Vec::new();
    let mut unknown = Vec::new();
    let mut add = |kind, about: Vec<String>| cases.push(Case { kind, about });
    if now.merge == Merge::Ask {
        add(Kind::EveryMerge, now.why.iter().cloned().collect());
    }
    match risks(facts.paths, facts.instance, &facts.ticket.id) {
        Ok(risks) => {
            let (known, unusable): (Vec<_>, Vec<_>) =
                risks.iter().partition(|risk| risk.level().is_some());
            let human = &facts.config.autonomy.human_risks;
            let kept: BTreeSet<String> = known
                .iter()
                .filter_map(|risk| risk.level())
                .filter(|level| {
                    human
                        .iter()
                        .any(|risk| risk.trim().eq_ignore_ascii_case(level))
                })
                .map(str::to_string)
                .collect();
            if !kept.is_empty() {
                add(Kind::HumanRisk, kept.into_iter().collect());
            }
            if known.is_empty() || !unusable.is_empty() {
                let said: BTreeSet<_> = unusable
                    .iter()
                    .map(|risk| format!("{}: {}", risk.phase, risk.value))
                    .collect();
                add(Kind::NoRisk, said.into_iter().collect());
            }
        }
        Err(_) => unknown.push("the recorded risks cannot be read".to_string()),
    }
    match outside::at_commit(facts, commit) {
        Ok(lines) if lines.is_empty() => {}
        Ok(lines) => add(Kind::StandIn, lines),
        Err(why) => unknown.push(why),
    }
    match change(facts, commit) {
        Ok(changed) => {
            let patterns = &facts.config.protected_paths;
            let protected: Vec<_> = changed
                .iter()
                .filter(|path| {
                    patterns
                        .iter()
                        .any(|pattern| proof::matches_protected(pattern, path))
                })
                .cloned()
                .collect();
            if !protected.is_empty() {
                add(Kind::ProtectedPath, protected);
            }
            if changed.iter().any(|path| path == sdlc::CONFIG_RELATIVE) {
                add(Kind::PolicyFile, vec![sdlc::CONFIG_RELATIVE.to_string()]);
            }
        }
        Err(why) => unknown.push(why),
    }
    match tickets::last_answer_by_a_person(facts.paths, facts.instance, facts.ticket) {
        Ok(answered) => {
            let used: Vec<_> = PHASES
                .iter()
                .filter(|phase| {
                    let id = &facts.ticket.id;
                    crate::runs::attempts(facts.paths, facts.instance, id, phase, answered)
                        >= facts.config.limits.max_attempts
                })
                .map(|phase| phase.to_string())
                .collect();
            if !used.is_empty() {
                add(Kind::Tries, used);
            }
        }
        Err(_) => unknown.push("the ticket's answers cannot be read".to_string()),
    }
    if crate::runs::some_unreadable(facts.paths, facts.instance) {
        unknown.push("a record of an earlier run cannot be read".to_string());
    }
    if !unknown.is_empty() {
        add(Kind::CannotTell, unknown);
    }
    cases
}

const PHASES: [&str; 7] = [
    "triage", "define", "plan", "build", "verify", "review", "ship",
];

/// Every path that differs between the base and the commit. While a question
/// waits the base may move on; others' work there is not the ticket's.
fn change(facts: &Facts<'_>, commit: &str) -> Result<Vec<String>, String> {
    let base = proof::facts_base(facts)?;
    branch::merge_base(facts.repo, &base, commit)
        .and_then(|fork| branch::changed_paths(facts.repo, &fork, commit))
        .ok_or_else(|| "the ticket's changes cannot be listed".to_string())
}

/// `risk.json`: a risk a finished phase pushed, as it wrote it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Risk {
    pub value: Value,
    pub phase: String,
    pub run: Option<String>,
    pub commit: Option<String>,
    pub at: String,
}

impl Risk {
    /// `low`, `medium`, or `high`; `None` for anything else.
    pub fn level(&self) -> Option<&str> {
        self.value
            .as_str()
            .filter(|value| ["low", "medium", "high"].contains(value))
    }
}

pub fn risks(paths: &FactoryPaths, instance: &str, ticket: &str) -> Result<Vec<Risk>> {
    read_record(&record_path(paths, instance, ticket, "risk")).map(Option::unwrap_or_default)
}

/// Keep the risk a finished phase pushed. None is ever removed, so a later
/// phase cannot talk an earlier one down.
pub fn record_risk(facts: &Facts<'_>) -> Result<()> {
    let id = &facts.ticket.id;
    let Some(status) = facts.status.filter(|_| crate::util::is_safe_name(id)) else {
        return Ok(());
    };
    let Some(value) = status.extra.get("risk").filter(|value| !value.is_null()) else {
        return Ok(());
    };
    // What cannot be read stays as it is: it asks a person.
    let Ok(mut known) = risks(facts.paths, facts.instance, id) else {
        return Ok(());
    };
    let phase = status.phase.trim().to_ascii_lowercase();
    let run = crate::runs::latest(facts.paths, facts.instance, id, &phase).map(|run| run.id);
    if known
        .iter()
        .any(|risk| risk.value == *value && risk.phase == phase && risk.run == run)
    {
        return Ok(());
    }
    known.push(Risk {
        value: value.clone(),
        phase,
        run,
        commit: facts.head.map(str::to_string),
        at: now_iso(),
    });
    write_json(
        &record_path(facts.paths, facts.instance, id, "risk"),
        &known,
    )
}

/// `step.json`: a merge command that was started and whose end is not known.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Step {
    ticket: String,
    clearance: Clearance,
    judged: Judged,
    proof: Proof,
    /// The command's process group, and when its leader started.
    pgid: u32,
    started: Option<String>,
    /// Unix seconds after which the command may no longer run.
    until: i64,
}

/// `merged.json`: how a ticket was merged, as it was then.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Merged {
    pub ticket: String,
    pub mark: Mark,
    /// The merge step merged it.
    pub step: bool,
    /// The commit that was checked, and the one that brought it in.
    pub commit: String,
    pub merged: String,
    pub at: String,
    /// What was in effect, the cases that held, and the approval.
    pub judged: Judged,
    pub proof: Proof,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mark {
    /// A person approved this code.
    Approved,
    /// Merged by the merge step without a person.
    Alone,
    /// Merged another way, with no approval on record.
    Outside,
}

impl Mark {
    fn words(self) -> &'static str {
        match self {
            Mark::Approved => "approved",
            Mark::Alone => "without a person",
            Mark::Outside => "outside the factory, no approval on record",
        }
    }
}

/// Keep how a ticket was merged, and say so once.
fn keep_mark(paths: &FactoryPaths, instance: &str, record: &Merged) -> Result<()> {
    let path = record_path(paths, instance, &record.ticket, "merged");
    let known: Option<Merged> = read_json(&path).ok();
    if known.is_some_and(|known| known.commit == record.commit && known.merged == record.merged) {
        return Ok(());
    }
    write_json(&path, record)?;
    let reference = record.ticket.to_uppercase();
    emit_event(
        paths,
        NewEvent {
            event: "merged",
            instance: Some(instance),
            ticket: Some(&reference),
            detail: Some(record.mark.words()),
            message: &format!("{reference} merged: {}", record.mark.words()),
            ..NewEvent::default()
        },
    )
}

/// How a ticket was merged; `None` for one from before this was kept.
pub fn merged(paths: &FactoryPaths, instance: &str, ticket: &str) -> Option<Merged> {
    read_json(&record_path(paths, instance, ticket, "merged")).ok()
}

/// Ship closes a ticket: a merge the step did not see gets its mark. One the
/// earlier version cleared gets none.
pub fn mark_closed(facts: &Facts<'_>) -> Result<()> {
    let id = &facts.ticket.id;
    let Some(clearance) = facts.head.and_then(|head| proof::cleared(facts, head)) else {
        return Ok(());
    };
    let own = proof::own_dir(facts);
    let marked = merged(facts.paths, facts.instance, id).is_some_and(|known| {
        branch::code_equivalent(facts.repo, &known.commit, &clearance.oid, &own)
    });
    if marked || clearance.person.is_none() {
        return Ok(());
    }
    let base = proof::facts_base(facts).map_err(anyhow::Error::msg)?;
    let landed = match proof::landing(facts, &clearance, &base) {
        Ok(Landing::As(merged)) => Some(merged),
        _ => facts
            .status
            .and_then(|status| status.extra.get("merged_sha")?.as_str().map(str::to_string)),
    };
    let judged = judge(facts, &clearance.oid);
    let record = Merged {
        ticket: id.clone(),
        mark: match judged.approval {
            Some(_) => Mark::Approved,
            None => Mark::Outside,
        },
        step: false,
        merged: landed.unwrap_or_default(),
        at: now_iso(),
        judged,
        proof: proof_of(facts, &clearance),
        commit: clearance.oid,
    };
    keep_mark(facts.paths, facts.instance, &record)
}

/// What counted for a commit that is on the base: as it was at the merge,
/// when that is on record.
pub fn stand_ins_landed(facts: &Facts<'_>, commit: &str) -> Vec<String> {
    let own = proof::own_dir(facts);
    match merged(facts.paths, facts.instance, &facts.ticket.id) {
        Some(known) if branch::code_equivalent(facts.repo, &known.commit, commit, &own) => {
            stand_ins(&known.judged.cases)
        }
        _ => stand_ins(&judge(facts, commit).cases),
    }
}

/// What counts for a ticket, for its page: from the last accepted verify pass,
/// and once that was merged, as it was then. None for a ticket closed before
/// this was kept.
pub fn stand_ins_shown(paths: &FactoryPaths, instance: &str, ticket: &Ticket) -> Vec<String> {
    let verify = outside::verdict(paths, instance, &ticket.id, "verify")
        .ok()
        .flatten();
    if let Some(known) = merged(paths, instance, &ticket.id) {
        let same = |verify: &proof::Verdict| {
            let then = known.proof.verify.as_ref();
            then.is_some_and(|then| then.at == verify.at && then.run == verify.run)
        };
        if verify.as_ref().is_none_or(same) {
            return stand_ins(&known.judged.cases);
        }
    }
    if verify.is_none() || matches!(ticket.state.as_str(), "done" | "wontfix") {
        return Vec::new();
    }
    outside::of_ticket(paths, instance, &ticket.id, verify).unwrap_or_default()
}

/// The tickets of every project that were merged without a person's approval,
/// newest first.
pub fn without_approval(paths: &FactoryPaths) -> Result<Vec<Value>> {
    let mut all = Vec::new();
    for state in state::list_instances(paths)? {
        let Ok(dirs) = fs::read_dir(paths.instance_dir(&state.name).join("merges")) else {
            continue;
        };
        for id in dirs
            .flatten()
            .filter_map(|dir| dir.file_name().into_string().ok())
        {
            let Some(record) = merged(paths, &state.name, &id) else {
                continue;
            };
            if record.mark == Mark::Approved {
                continue;
            }
            let title = tickets::load_ticket(paths, &state.name, &id).map(|ticket| ticket.title);
            all.push((
                record.at.clone(),
                json!({
                    "instance": state.name,
                    "ticket": id.to_uppercase(),
                    "title": title.unwrap_or_default(),
                    "mark": record.mark,
                    "at": record.at,
                }),
            ));
        }
    }
    all.sort_by(|left, right| right.0.cmp(&left.0));
    Ok(all.into_iter().map(|(_, entry)| entry).collect())
}

/// How a merge step ended.
#[derive(Debug)]
pub enum Ended {
    /// On the base, now or before.
    Merged { commit: String, merged: String },
    /// The command was not run: a person decides first.
    NeedsPerson { commit: String, cases: Vec<Case> },
}

/// Steps on record. Only one can be under way in an instance.
fn open_steps(paths: &FactoryPaths, instance: &str) -> Vec<Step> {
    let Ok(dirs) = fs::read_dir(paths.instance_dir(instance).join("merges")) else {
        return Vec::new();
    };
    dirs.flatten()
        .filter_map(|dir| read_json(&dir.path().join("step.json")).ok())
        .collect()
}

/// Stop what is left of a step's command, unless its id now names another
/// process.
fn stop_command(step: &Step) -> Result<()> {
    let started = supervise::process_started(step.pgid)?;
    if started.is_none() || started == step.started {
        gate::stop_group(step.pgid)?;
    }
    Ok(())
}

/// Find out how a merge ended that nobody is left to report: its command gets
/// the rest of its time, then the base decides. An error leaves the record,
/// and nothing may be merged before it is gone. The caller holds the ticket
/// lock, so no live step works on this ticket.
pub fn settle(paths: &FactoryPaths, instance: &str, ticket: &Ticket) -> Result<Option<Merged>> {
    let path = record_path(paths, instance, &ticket.id, "step");
    let Some(step) = read_record::<Step>(&path)? else {
        return Ok(None);
    };
    while chrono::Utc::now().timestamp() < step.until && !supervise::group_is_gone(step.pgid)? {
        std::thread::sleep(Duration::from_millis(200));
    }
    stop_command(&step)?;
    finish(paths, instance, ticket, &step, Duration::ZERO)
}

/// Read the base for a step whose command is over, for up to `wait`, and
/// record what it says.
fn finish(
    paths: &FactoryPaths,
    instance: &str,
    ticket: &Ticket,
    step: &Step,
    wait: Duration,
) -> Result<Option<Merged>> {
    let started = Instant::now();
    let landing = loop {
        let landing = read_landing(paths, instance, ticket, &step.clearance);
        if matches!(landing, Ok(Landing::As(_) | Landing::Altered(_))) || started.elapsed() >= wait
        {
            break landing;
        }
        std::thread::sleep(Duration::from_millis(500));
    };
    let path = record_path(paths, instance, &ticket.id, "step");
    match landing? {
        Landing::As(merged) => {
            let record = Merged {
                ticket: ticket.id.clone(),
                mark: match step.judged.approval {
                    Some(_) => Mark::Approved,
                    None => Mark::Alone,
                },
                step: true,
                commit: step.clearance.oid.clone(),
                merged,
                at: now_iso(),
                judged: step.judged.clone(),
                proof: step.proof.clone(),
            };
            keep_mark(paths, instance, &record)?;
            fs::remove_file(&path)?;
            Ok(Some(record))
        }
        // The router judges an altered merge when ship ends.
        Landing::No | Landing::Altered(_) => {
            fs::remove_file(&path)?;
            Ok(None)
        }
    }
}

fn read_landing(
    paths: &FactoryPaths,
    instance: &str,
    ticket: &Ticket,
    clearance: &Clearance,
) -> Result<Landing> {
    if !sdlc::refresh_ticket_base(ticket)? {
        bail!("the base branch could not be read to see whether the merge went through");
    }
    let config = sdlc::ticket_config(ticket)?;
    let facts = Facts {
        paths,
        instance,
        ticket,
        repo: Path::new(&ticket.repo),
        config: &config,
        status: None,
        head: None,
    };
    let base = proof::facts_base(&facts).map_err(anyhow::Error::msg)?;
    proof::landing(&facts, clearance, &base).map_err(anyhow::Error::msg)
}

/// `factory merge`: check the pushed commit again and, when nothing needs a
/// person, run the merge command and record what the base says. Errors say
/// what ship does next.
pub fn merge(
    paths: &FactoryPaths,
    instance: &str,
    reference: &str,
    command: &[String],
    quiet: bool,
) -> Result<Ended> {
    let ticket = tickets::load_ticket(paths, instance, reference)?;
    let ended = |record: Merged| Ended::Merged {
        commit: record.commit,
        merged: record.merged,
    };
    sdlc::ship_custody(paths, instance, &ticket)?;
    {
        // The merge may have deleted the branch the gate would read.
        let _ticket = tickets::lock_ticket(paths, instance, reference)?;
        if let Some(record) = settle(paths, instance, &ticket)? {
            return Ok(ended(record));
        }
    }
    sdlc::ship_gate(paths, instance, &ticket)?;
    let _merging = FileLock::acquire(&lock_path(paths, instance), CHOICE_WAIT, "merging")?;
    let _ticket = tickets::lock_ticket(paths, instance, reference)?;
    sdlc::ship_custody(paths, instance, &ticket)?;
    if let Some(record) = settle(paths, instance, &ticket)? {
        return Ok(ended(record));
    }
    sdlc::with_ship_facts(paths, instance, reference, |facts, unread| {
        // Merged already, by whomever: also squashed, which `prove` would
        // take for a base that moved.
        let base = proof::facts_base(facts).map_err(anyhow::Error::msg)?;
        if let Some(earlier) = facts.head.and_then(|head| proof::cleared(facts, head)) {
            match proof::landing(facts, &earlier, &base).map_err(anyhow::Error::msg)? {
                Landing::As(merged) => {
                    return Ok(Ended::Merged {
                        commit: earlier.oid,
                        merged,
                    })
                }
                Landing::Altered(why) => bail!("{}", altered(&why)),
                Landing::No => {}
            }
        }
        if let Some(why) = unread {
            bail!("{why}");
        }
        no_open_question(facts)?;
        let (mut clearance, _) = proof::prove(facts)?;
        let judged = judge(facts, &clearance.oid);
        clearance.person = Some(judged.needs_person());
        if judged.needs_person() {
            let _queue = queue::lock_queue(paths, instance)?;
            sdlc::ship_custody(paths, instance, facts.ticket)?;
            proof::keep_clearance(facts, &clearance)?;
            return Ok(Ended::NeedsPerson {
                commit: clearance.oid,
                cases: judged.cases,
            });
        }
        let commit = clearance.oid.clone();
        names_commit(command, &commit, &facts.config.base_branch)?;
        let (step, passed) = run(facts, clearance, judged, command, quiet)?;
        let wait = Duration::from_secs(LANDING_SECONDS).min(limit());
        match finish(paths, instance, facts.ticket, &step, wait) {
            Ok(Some(record)) => Ok(ended(record)),
            Ok(None) => {
                let read = read_landing(paths, instance, facts.ticket, &step.clearance)?;
                if let Landing::Altered(why) = read {
                    bail!("{}", altered(&why));
                }
                bail!(
                    "{} was not merged: {}. Fix what stopped it and run this again, or set status blocked and next human when only a person can",
                    proof::short(&commit),
                    match passed {
                        Some(true) => "the command ended without an error, but the base does not have the commit",
                        Some(false) => "the command failed",
                        None => "the command took too long and was stopped",
                    }
                )
            }
            Err(error) => Err(error.context(
                "the command ran, and whether it merged is not known yet. Run this again: it looks at the base first and merges nothing twice",
            )),
        }
    })
}

/// Refuse a merge command that is not about the commit that was proven. The
/// factory cannot know what every command does; it makes sure that a push is a
/// plain `git push` of the commit, that GitHub's merge is tied to it, and that
/// any other command writes out no push and names the commit and no other. A branch or a short id may be something else by now.
fn names_commit(command: &[String], commit: &str, base: &str) -> Result<()> {
    let words: Vec<&str> = command.iter().map(String::as_str).collect();
    let program = words
        .first()
        .and_then(|word| Path::new(word).file_name()?.to_str());
    let hub = program == Some("gh") && words.windows(2).any(|pair| pair == ["pr", "merge"]);
    let push = (program == Some("git"))
        .then(|| git_push(&words[1..]))
        .flatten();
    if let Some((options, arguments)) = push {
        if let Some(option) = options.iter().find(|word| !PUSH_OPTIONS.contains(word)) {
            bail!("the command was not run: a push that merges takes no `{option}`: `git push origin {commit}:refs/heads/{base}`");
        }
        let targets = [base.to_string(), format!("refs/heads/{base}")];
        let named = match arguments.as_slice() {
            [_, what] => what
                .split_once(':')
                .is_some_and(|(from, to)| from == commit && targets.iter().any(|t| t == to)),
            _ => false,
        };
        if !named {
            bail!("the command was not run: the push must name the checked commit and nothing else: `git push origin {commit}:refs/heads/{base}`");
        }
        return Ok(());
    }
    if hub {
        const TIE: &str = "--match-head-commit";
        let tied: Vec<&str> = words
            .iter()
            .enumerate()
            .filter_map(|(at, word)| match word.strip_prefix(TIE)? {
                "" => Some(words.get(at + 1).copied().unwrap_or_default()),
                rest => rest.strip_prefix('='),
            })
            .collect();
        if tied.is_empty() || tied.iter().any(|oid| *oid != commit) {
            bail!("the command was not run: tie it to the checked commit with `{TIE} {commit}`");
        }
        return Ok(());
    }
    if writes_push(&words) {
        bail!("the command was not run: a push is started only directly, not through another command: `git push origin {commit}:refs/heads/{base}`");
    }
    let named: Vec<bool> = words
        .iter()
        .flat_map(|word| full_ids(word))
        .map(|(oid, after)| oid == commit && !matches!(after, Some('~' | '^' | '@')))
        .collect();
    if named.is_empty() || named.contains(&false) {
        bail!("the command was not run: it must name the checked commit in full, {commit}, and no other commit");
    }
    Ok(())
}

/// The options a push may have: none changes what is pushed, or how.
const PUSH_OPTIONS: [&str; 10] = [
    "-q",
    "--quiet",
    "-v",
    "--verbose",
    "--progress",
    "--no-progress",
    "--porcelain",
    "--atomic",
    "--verify",
    "--no-verify",
];

/// Whether a push is written out anywhere in a command. Line breaks, quotes
/// and backslashes can split the word for the eye, not for a shell. What a
/// script only calls is not seen.
fn writes_push(words: &[&str]) -> bool {
    let text: String = words
        .join(" ")
        .chars()
        .filter(|c| !matches!(c, '\\' | '\'' | '"' | '\n' | '\r'))
        .collect();
    let text = text.to_ascii_lowercase();
    text.contains("push") || text.contains("send-pack")
}

/// The options and the other arguments of `git push`; `None`: not a push.
fn git_push<'a>(words: &[&'a str]) -> Option<(Vec<&'a str>, Vec<&'a str>)> {
    let mut words = words.iter().copied();
    loop {
        match words.next()? {
            "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace" => {
                words.next();
            }
            "push" => return Some(words.partition(|word| word.starts_with('-'))),
            option if option.starts_with('-') => {}
            _ => return None,
        }
    }
}

/// The full commit ids in a word, each with the character after it.
fn full_ids(word: &str) -> impl Iterator<Item = (&str, Option<char>)> {
    word.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|part| matches!(part.len(), 40 | 64) && part.chars().all(|c| c.is_ascii_hexdigit()))
        .map(move |part| {
            let end = part.as_ptr() as usize - word.as_ptr() as usize + part.len();
            (part, word[end..].chars().next())
        })
}

fn no_open_question(facts: &Facts<'_>) -> Result<()> {
    if !queue::open_human_items(facts.paths, facts.instance, &facts.ticket.id)?.is_empty() {
        bail!("a question about this ticket is open; end this run, the answer starts the next one");
    }
    Ok(())
}

fn altered(why: &str) -> String {
    format!("the ticket is on the base, but not as it was checked: {why}. Do not merge again; set status blocked and next human")
}

/// `FACTORY_MERGE_SECONDS` can only shorten a merge command's time.
fn limit() -> Duration {
    let asked = std::env::var("FACTORY_MERGE_SECONDS")
        .ok()
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(COMMAND_SECONDS);
    Duration::from_secs(asked.min(COMMAND_SECONDS))
}

/// Run the merge command: no input, no terminal, and no longer than `limit`.
/// Whether it passed; `None`: it was stopped. Nothing it started is left.
fn run(
    facts: &Facts<'_>,
    clearance: Clearance,
    judged: Judged,
    command: &[String],
    quiet: bool,
) -> Result<(Step, Option<bool>)> {
    use std::io::Write as _;
    let limit = limit();
    // The shell waits for a word before it becomes the command. Should this
    // process die before the step is on record, the command never starts.
    let mut shell = Command::new("/bin/sh");
    shell
        .args(["-c", "read -r _ && exec \"$@\" </dev/null", "merge"])
        .args(command)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GH_PROMPT_DISABLED", "1")
        .stdin(Stdio::piped());
    if quiet {
        // Standard output is this command's own answer.
        shell.stdout(std::io::stderr());
    }
    branch::own_session(&mut shell);
    let mut child = shell.spawn().context("start the merge command")?;
    let mut go = child.stdin.take();
    let recorded = (|| {
        let step = Step {
            ticket: facts.ticket.id.clone(),
            proof: proof_of(facts, &clearance),
            clearance,
            judged,
            pgid: child.id(),
            started: supervise::process_started(child.id())?,
            until: chrono::Utc::now().timestamp() + limit.as_secs() as i64,
        };
        // Until the command starts, the queue lock keeps a take-back from
        // ending the run and a question from being opened.
        let _queue = queue::lock_queue(facts.paths, facts.instance)?;
        sdlc::ship_custody(facts.paths, facts.instance, facts.ticket)?;
        no_open_question(facts)?;
        proof::keep_clearance(facts, &step.clearance)?;
        write_json(
            &record_path(facts.paths, facts.instance, &facts.ticket.id, "step"),
            &step,
        )?;
        if let Some(mut go) = go.take() {
            let _ = go.write_all(b"go\n");
        }
        Ok(step)
    })();
    let step = match recorded {
        Ok(step) => step,
        Err(error) => {
            drop(go.take()); // End of input: the shell ends by itself.
            let _ = child.wait();
            return Err(error);
        }
    };
    let begun = Instant::now();
    let passed = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status.success()),
            Ok(None) if begun.elapsed() < limit => std::thread::sleep(Duration::from_millis(50)),
            _ => break None,
        }
    };
    // Also what it left in the background.
    let stopped = gate::stop_group(step.pgid);
    let _ = child.wait();
    stopped.context("the merge command could not be stopped; run this again")?;
    Ok((step, passed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdlc::ProjectConfig;

    /// A proven-looking ticket on a local repository, and no reason to ask.
    struct Desk {
        paths: FactoryPaths,
        repo: PathBuf,
        ticket: Ticket,
    }

    fn git(repo: &Path, args: &[&str]) -> String {
        let output = Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{args:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap().trim().to_string()
    }

    impl Desk {
        fn new(name: &str, policy: Value) -> Self {
            let root = std::env::temp_dir().join(format!("merging-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            let repo = root.join("repo");
            fs::create_dir_all(&repo).unwrap();
            git(&repo, &["init", "--quiet", "-b", "main"]);
            let desk = Self {
                paths: FactoryPaths {
                    home: root.join("home"),
                },
                repo,
                ticket: serde_json::from_value(json!({
                    "id": "t-1", "title": "x", "body": "", "repo": root.join("repo"),
                    "state": "in-progress", "created_at": now_iso(), "updated_at": now_iso(),
                }))
                .unwrap(),
            };
            desk.write(sdlc::CONFIG_RELATIVE, &policy.to_string());
            desk.write("src/kept.rs", "one\ntwo\nthree\n");
            desk.write("deploy/old.sh", "one\ntwo\nthree\n");
            desk.commit("base");
            git(&desk.repo, &["checkout", "--quiet", "-b", "t-1"]);
            desk.list(json!({}));
            desk
        }

        /// The list define wrote, as the factory keeps it.
        fn list(&self, list: Value) {
            let path = record_path(&self.paths, "demo", "t-1", "outside");
            let kept = json!({"list": list, "commit": "c", "at": now_iso()});
            write_json(&path, &kept).unwrap();
        }

        /// A judge's pass on the head, with its record; `after`: the verify
        /// pass a review followed.
        fn verdict(&self, phase: &str, proofs: Value, after: Option<&str>) -> String {
            let head = git(&self.repo, &["rev-parse", "HEAD"]);
            let path = proof::receipt_path(&self.paths, "demo", "t-1", phase);
            let verdict = json!({
                "ticket": "t-1", "phase": phase, "oid": head, "at": now_iso(),
                "proofs": proofs, "after": after,
            });
            write_json(&path, &verdict).unwrap();
            head
        }

        fn write(&self, path: &str, text: &str) {
            let path = self.repo.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }

        fn commit(&self, message: &str) {
            git(&self.repo, &["add", "-A"]);
            git(&self.repo, &["commit", "--quiet", "-m", message]);
        }

        fn risk(&self, phase: &str, value: Value) {
            let config = ProjectConfig::default();
            let status = serde_json::from_value(json!({"phase": phase, "risk": value})).unwrap();
            let facts = Facts {
                paths: &self.paths,
                instance: "demo",
                ticket: &self.ticket,
                repo: &self.repo,
                config: &config,
                status: Some(&status),
                head: None,
            };
            record_risk(&facts).unwrap();
        }

        fn run(&self, number: u32, phase: &str, answers_seen: u32, outcome: Option<&str>) {
            let id = format!("q-{number:04}-r1");
            let path = self.paths.instance_dir("demo").join("runs");
            fs::create_dir_all(&path).unwrap();
            let run = json!({
                "id": id, "item": format!("q-{number:04}"), "seat": "x@demo", "ticket": "t-1",
                "phase": phase, "started_at": now_iso(), "heartbeat_at": now_iso(), "outcome": outcome,
                "answers_seen": answers_seen,
            });
            write_json(&path.join(format!("{id}.json")), &run).unwrap();
        }

        fn answer(&mut self, text: &str) {
            self.ticket.answers_recorded += 1;
            let dir = self.paths.instance_dir("demo").join("tickets/t-1.answers");
            fs::create_dir_all(&dir).unwrap();
            let file = format!("{:03}.md", self.ticket.answers_recorded);
            fs::write(dir.join(file), text).unwrap();
        }

        fn judged(&self) -> Judged {
            let (policy, _) = gate::policy_at_base(&self.repo, "main").unwrap().unwrap();
            let config = ProjectConfig {
                base_branch: "main".to_string(),
                ..policy
            };
            let head = git(&self.repo, &["rev-parse", "HEAD"]);
            judge(
                &Facts {
                    paths: &self.paths,
                    instance: "demo",
                    ticket: &self.ticket,
                    repo: &self.repo,
                    config: &config,
                    status: None,
                    head: Some(&head),
                },
                &head,
            )
        }

        /// The one case that holds, and what it is about.
        fn only(&self, kind: Kind) -> Vec<String> {
            let cases = self.judged().cases;
            assert_eq!(cases.len(), 1, "{cases:?}");
            assert_eq!(cases[0].kind, kind, "{cases:?}");
            cases[0].about.clone()
        }

        fn none(&self) {
            let cases = self.judged().cases;
            assert!(cases.is_empty(), "{cases:?}");
        }
    }

    fn policy() -> Value {
        json!({"commands": {"test": "cargo test"}, "protected_paths": ["deploy/"]})
    }

    /// A desk with an ordinary change and a low risk.
    fn ordinary(name: &str, policy: Value) -> Desk {
        let desk = Desk::new(name, policy);
        desk.write("src/new.rs", "new\n");
        desk.commit("change");
        desk.risk("define", json!("low"));
        desk.none();
        desk
    }

    #[test]
    fn merging_asks_for_every_merge_when_the_file_says_so() {
        let mut policy = policy();
        policy["gates"] = json!({"merge": "human"});
        let desk = Desk::new("every", policy);
        desk.risk("define", json!("low"));
        desk.only(Kind::EveryMerge);
    }

    /// The repository is not the project's own: no instance names it.
    #[test]
    fn merging_choice_proven_is_for_the_projects_own_repository() {
        let mut asks = policy();
        asks["gates"] = json!({"merge": "human"});
        let desk = Desk::new("other-repo", asks);
        desk.risk("define", json!("low"));
        let choose = |to| {
            let at = now_iso();
            write_json(&choice_path(&desk.paths, "demo"), &Choice { to, at }).unwrap();
        };
        choose(Merge::Proven);
        desk.only(Kind::EveryMerge);
        assert_eq!(desk.judged().now.by, "file");
        let desk = ordinary("other-ask", policy());
        let at = now_iso();
        let to = Merge::Ask;
        write_json(&choice_path(&desk.paths, "demo"), &Choice { to, at }).unwrap();
        desk.only(Kind::EveryMerge);
        assert_eq!(desk.judged().now.by, "person");
    }

    #[test]
    fn merging_keeps_every_risk_a_finished_phase_pushed() {
        let desk = ordinary("risk", policy());
        desk.risk("verify", json!("high"));
        desk.risk("review", json!("low"));
        desk.risk("ship", Value::Null);
        assert_eq!(desk.only(Kind::HumanRisk), ["high"]);

        let mut medium = policy();
        medium["autonomy"] = json!({"human_risks": ["medium"]});
        let desk = ordinary("medium", medium);
        desk.risk("verify", json!("high"));
        desk.none();
        desk.risk("review", json!("medium"));
        assert_eq!(desk.only(Kind::HumanRisk), ["medium"]);

        for (name, value) in [("word", json!("none")), ("number", json!(1))] {
            let desk = ordinary(name, policy());
            desk.risk("verify", value.clone());
            desk.risk("review", json!("low"));
            assert_eq!(desk.only(Kind::NoRisk), [format!("verify: {value}")]);
        }
        let desk = Desk::new("norisk", policy());
        desk.write("src/new.rs", "new\n");
        desk.commit("change");
        assert!(desk.only(Kind::NoRisk).is_empty());

        let desk = ordinary("broken", policy());
        let path = record_path(&desk.paths, "demo", "t-1", "risk");
        fs::write(&path, "[{").unwrap();
        desk.risk("verify", json!("low"));
        assert_eq!(fs::read_to_string(&path).unwrap(), "[{");
        desk.only(Kind::CannotTell);
    }

    #[test]
    fn merging_asks_when_something_outside_was_not_proven_for_real() {
        let desk = ordinary("stand-in", policy());
        let stand_in = |why: &str| json!({"AC1": {"how": "stand-in", "why": why}});
        desk.verdict("verify", json!({"AC1": {"how": "?"}}), None);
        desk.none();
        desk.verdict("verify", stand_in("no account"), None);
        assert_eq!(desk.only(Kind::StandIn), ["AC1: no account"]);

        desk.list(json!({"AC1": ["a service"]}));
        let verify = desk.verdict("verify", json!({"AC1": {"how": "real"}}), None);
        desk.none();
        desk.verdict("review", stand_in("not shown"), Some(&verify));
        assert_eq!(desk.only(Kind::StandIn), ["AC1: not shown"]);
        // A review of an earlier verify pass, or of none that is known.
        for after in [Some("other"), None] {
            desk.verdict("review", stand_in("not shown"), after);
            desk.none();
        }
        // The ticket's own notes change nothing, other code does.
        desk.write("docs/sdlc/t-1/ship.md", "notes\n");
        desk.commit("notes");
        desk.none();
        desk.write("src/new.rs", "other\n");
        desk.commit("more");
        let unsaid = ["AC1: verify did not say how it was proven"];
        assert_eq!(desk.only(Kind::StandIn), unsaid);
        let verify = proof::receipt_path(&desk.paths, "demo", "t-1", "verify");
        fs::remove_file(&verify).unwrap();
        assert_eq!(desk.only(Kind::StandIn), unsaid);

        let list = record_path(&desk.paths, "demo", "t-1", "outside");
        desk.list(Value::Null);
        assert_eq!(desk.only(Kind::StandIn).len(), 1);
        fs::remove_file(&list).unwrap();
        assert_eq!(desk.only(Kind::StandIn).len(), 1);
        fs::write(&list, "{").unwrap();
        desk.only(Kind::CannotTell);
        desk.list(json!({}));
        desk.none();
        for phase in ["verify", "review"] {
            let path = proof::receipt_path(&desk.paths, "demo", "t-1", phase);
            fs::write(&path, "{").unwrap();
            desk.only(Kind::CannotTell);
            fs::remove_file(&path).unwrap();
        }
    }

    /// Only an accepted define pass says what a ticket rests on.
    #[test]
    fn merging_keeps_the_list_of_the_last_define_pass() {
        let desk = ordinary("list", policy());
        let config = ProjectConfig::default();
        let pushed = |phase: &str, state: &str, list: Option<Value>| {
            let mut status = json!({"phase": phase, "status": state});
            if let Some(list) = list {
                status["outside"] = list;
            }
            let status = serde_json::from_value(status).unwrap();
            let facts = Facts {
                paths: &desk.paths,
                instance: "demo",
                ticket: &desk.ticket,
                repo: &desk.repo,
                config: &config,
                status: Some(&status),
                head: None,
            };
            outside::record_list(&facts).unwrap();
        };
        pushed("define", "pass", Some(json!({"AC1": ["a service"]})));
        desk.only(Kind::StandIn);
        for (phase, state) in [("plan", "pass"), ("ship", "pass"), ("define", "fail")] {
            pushed(phase, state, Some(json!({})));
            desk.only(Kind::StandIn);
        }
        pushed(" Define", "PASS", Some(json!({})));
        desk.none();
        pushed("define", "pass", None);
        assert_eq!(desk.only(Kind::StandIn).len(), 1);
    }

    /// Records of an earlier version have none of the new fields.
    #[test]
    fn merging_still_reads_earlier_records() {
        let verdict = json!({"ticket": "t-1", "phase": "verify", "oid": "c", "at": "x"});
        let read: proof::Verdict = serde_json::from_value(verdict.clone()).unwrap();
        assert!(read.proofs.is_none() && read.after.is_none());
        assert_eq!(serde_json::to_value(read).unwrap(), verdict);
        let merged = json!({
            "ticket": "t-1", "mark": "alone", "step": true, "commit": "c", "merged": "m", "at": "x",
            "judged": {"now": {"merge": "proven", "by": "file"}, "cases": [{"kind": "no-risk"}], "approval": null},
            "proof": {"commit": "c", "base": "b", "checks": [], "checked_at": null, "verify": null,
                "review": null, "risks": [], "minor": []},
        });
        let read: Merged = serde_json::from_value(merged.clone()).unwrap();
        assert_eq!(serde_json::to_value(read).unwrap(), merged);
    }

    #[test]
    fn merging_asks_for_protected_paths_and_the_policy_file() {
        let desk = ordinary("deleted", policy());
        fs::remove_file(desk.repo.join("deploy/old.sh")).unwrap();
        desk.commit("delete");
        assert_eq!(desk.only(Kind::ProtectedPath), ["deploy/old.sh"]);

        let desk = ordinary("renamed", policy());
        git(&desk.repo, &["mv", "deploy/old.sh", "src/moved.sh"]);
        desk.commit("rename");
        assert_eq!(desk.only(Kind::ProtectedPath), ["deploy/old.sh"]);

        let desk = ordinary("moved-in", policy());
        git(&desk.repo, &["mv", "src/kept.rs", "deploy/kept.rs"]);
        desk.commit("rename");
        assert_eq!(desk.only(Kind::ProtectedPath), ["deploy/kept.rs"]);

        let desk = ordinary("policy", policy());
        desk.write(sdlc::CONFIG_RELATIVE, "{}");
        desk.commit("policy");
        assert_eq!(desk.only(Kind::PolicyFile), [sdlc::CONFIG_RELATIVE]);
        // Others' work on the base is not the ticket's.
        let desk = ordinary("base-moved", policy());
        git(&desk.repo, &["checkout", "--quiet", "main"]);
        desk.write("deploy/other.sh", "other\n");
        desk.commit("other");
        git(&desk.repo, &["checkout", "--quiet", "t-1"]);
        desk.none();
    }

    #[test]
    fn merging_asks_about_a_check_script_only_when_its_path_is_protected() {
        let mut scripted = policy();
        // A program the factory does not know is no reason to ask either.
        scripted["commands"] = json!({"lint": "bazel test", "test": "sh ci/tests.sh"});
        let changed = |name: &str, policy: Value| {
            let desk = ordinary(name, policy);
            desk.write("ci/tests.sh", "true\n");
            desk.write("web/clippy.toml", "");
            desk.write("tests/new.rs", "a test\n");
            desk.commit("checks");
            desk
        };
        changed("check-script", scripted.clone()).none();
        scripted["protected_paths"] = json!(["ci/**"]);
        let desk = changed("protected-script", scripted);
        assert_eq!(desk.only(Kind::ProtectedPath), ["ci/tests.sh"]);
    }

    #[test]
    fn merging_asks_when_the_tries_were_used_up() {
        const PERSON: &str = "## Answer 1: x at y\n\n<!-- factory:human-answer -->\n\ngo\n";
        const LEAD: &str =
            "## Answer 2: x at y\n\n<!-- factory:answered -->\n\n<!-- factory:human-answer -->\n";
        let mut desk = ordinary("tries", policy());
        desk.run(1, "build", 0, None);
        desk.run(2, "build", 0, Some("completed"));
        desk.run(3, "build", 0, Some("launch-failed"));
        desk.run(4, "verify", 0, None);
        desk.none();
        // An error uses up a try only when the work may have caused it.
        for (kind, cases) in [("refused", 0), ("signed-out", 0), ("other", 1)] {
            crate::runs::update(&desk.paths, "demo", "q-0003-r1", |run| {
                run.outcome = Some("session-error".to_string());
                run.error = serde_json::from_value(json!({"kind": kind})).unwrap();
            })
            .unwrap();
            match cases {
                0 => desk.none(),
                _ => assert_eq!(desk.only(Kind::Tries), ["build"]),
            }
        }
        desk.run(3, "build", 0, Some("launch-failed"));
        desk.run(5, "build", 0, None);
        assert_eq!(desk.only(Kind::Tries), ["build"]);
        // The lead's answer resets nothing, whatever it quotes.
        desk.answer(LEAD);
        assert_eq!(desk.only(Kind::Tries), ["build"]);
        desk.answer(PERSON);
        desk.none();
        for number in 6..9 {
            desk.run(number, "triage", 2, None);
        }
        assert_eq!(desk.only(Kind::Tries), ["triage"]);
        desk.answer(LEAD);
        assert_eq!(desk.only(Kind::Tries), ["triage"]);
        fs::remove_dir_all(desk.paths.instance_dir("demo").join("tickets")).unwrap();
        desk.only(Kind::CannotTell);
        let desk = ordinary("broken-run", policy());
        desk.run(1, "build", 0, None);
        desk.none();
        fs::write(
            crate::runs::runs_dir(&desk.paths, "demo").join("q-0002-r1.json"),
            "{",
        )
        .unwrap();
        desk.only(Kind::CannotTell);
    }

    #[test]
    fn merging_approval_covers_the_same_code_and_clean_merges_of_the_base() {
        let mut asks = policy();
        asks["gates"] = json!({"merge": "human"});
        let desk = Desk::new("covers", asks);
        desk.write("src/kept.rs", "one\ntwo\nTHREE\n");
        desk.commit("change");
        let approval = Approval {
            by: "someone".to_string(),
            at: now_iso(),
            commit: git(&desk.repo, &["rev-parse", "HEAD"]),
            question: "q-0001".to_string(),
            declines: 0,
        };
        let path = record_path(&desk.paths, "demo", "t-1", "approvals");
        write_json(&path, &[&approval]).unwrap();
        let approved = || !desk.judged().needs_person();
        assert!(approved());
        desk.write("docs/sdlc/t-1/ship.md", "notes\n");
        desk.commit("notes");
        assert!(approved());
        let on_main = |path: &str, text: &str| {
            git(&desk.repo, &["checkout", "--quiet", "main"]);
            desk.write(path, text);
            desk.commit("base moves");
            git(&desk.repo, &["checkout", "--quiet", "t-1"]);
        };
        on_main("src/other.rs", "other\n");
        git(&desk.repo, &["merge", "--quiet", "--no-edit", "main"]);
        assert!(approved());
        // Someone decided what the conflict becomes: new code.
        on_main("src/kept.rs", "one\ntwo\n3\n");
        let _ = Command::new("git")
            .arg("-C")
            .arg(&desk.repo)
            .args(["merge", "--quiet", "main"])
            .output();
        desk.write("src/kept.rs", "one\ntwo\nTHREE\n");
        desk.commit("resolved");
        assert!(!approved());
        write_json(
            &path,
            &[
                &approval,
                &Approval {
                    commit: git(&desk.repo, &["rev-parse", "HEAD"]),
                    ..approval.clone()
                },
            ],
        )
        .unwrap();
        assert!(approved());
        desk.write("src/more.rs", "more\n");
        desk.commit("new code");
        assert!(!approved());
        fs::write(&path, "[").unwrap();
        assert!(!approved());
    }

    #[test]
    fn merging_commands_must_name_the_checked_commit() {
        let (commit, other) = ("a1".repeat(20), "b2".repeat(20));
        let allowed = |command: &str| {
            let command = command.replace("OTHER", &other).replace("OID", &commit);
            let words: Vec<_> = command.split(' ').map(str::to_string).collect();
            names_commit(&words, &commit, "main").is_ok()
        };
        for command in [
            "git push origin OID:refs/heads/main",
            "/usr/bin/git -C repo -c a=b push --quiet origin OID:main",
            "gh pr merge 7 --squash --match-head-commit OID",
            "gh -R a/b pr merge 7 --match-head-commit=OID",
            "glab mr merge 7 --sha OID",
            "forge merge sha=OID",
            "sh merge.sh OID",
        ] {
            assert!(allowed(command), "{command}");
        }
        for command in [
            "git push",
            "git push origin",
            "git push origin main",
            "git push --all origin",
            "git push origin OTHER:main",
            "git push origin t-1:main",
            "git push origin a1a1a1a1:main",
            "git push origin OID~1:main",
            "git push origin +OID:main",
            "git push origin OID:other",
            "git push origin OID",
            "git push origin OID:main OTHER:main",
            "git push -o OID origin t-1:main",
            "git push --force origin OID:main",
            "git push -qf origin OID:main",
            "git push origin OID:main --force-with-lease",
            "git push --receive-pack=x origin OID:main",
            "git --config-env a=b push --force origin OID:main",
            "git -c alias.p=push\t--force p origin OID:main",
            "env git push -f origin OID:main",
            "sh -c cd\twork&&git\tpush\torigin\t+OID:main",
            "sh -c rm\t-f\tx;git\tpush\t-q\torigin\tOID:main",
            "sh -c git\tpush\t\\\n--force\torigin\tOID:main",
            "sh -c git\tpu\\\nsh\torigin\tOID:main",
            "sh -c git\tp'us'h\torigin\tOID:main",
            "sh -c git\tsend-pack\t.\tOID:main",
            "env git push origin OID:main",
            "git -c alias.p=push p origin OID:main",
            "gh pr merge 7 --squash",
            "gh pr merge 7 --body OID",
            "gh pr merge 7 --match-head-commit OTHER",
            "gh pr merge 7 --match-head-commit",
            "gh pr merge 7 --match-head-commit OID --match-head-commit=OTHER",
            "glab mr merge 7",
            "glab mr merge 7 --sha OTHER",
            "forge merge OID OTHER",
            "forge merge OID~1",
            "forge merge a1a1a1a1",
            "true",
        ] {
            assert!(!allowed(command), "{command}");
        }
    }

    #[test]
    fn merging_sees_a_submodule_the_repository_hides() {
        let desk = Desk::new(
            "submodule",
            json!({"commands": {"test": "cargo test"}, "protected_paths": ["vendor"]}),
        );
        desk.risk("define", json!("low"));
        let link = |digit: &str| {
            let entry = format!("160000,{},vendor", digit.repeat(40));
            git(
                &desk.repo,
                &["update-index", "--add", "--cacheinfo", &entry],
            );
            git(&desk.repo, &["commit", "--quiet", "-m", "vendor"]);
            git(&desk.repo, &["rev-parse", "HEAD"])
        };
        git(&desk.repo, &["checkout", "--quiet", "main"]);
        fs::create_dir_all(desk.repo.join("vendor")).unwrap();
        desk.write(
            ".gitmodules",
            "[submodule \"vendor\"]\n\tpath = vendor\n\turl = ../v\n\tignore = all\n",
        );
        git(&desk.repo, &["add", ".gitmodules"]);
        let before = link("1");
        git(&desk.repo, &["checkout", "--quiet", "-B", "t-1"]);
        desk.none();
        let after = link("2");
        assert_eq!(desk.only(Kind::ProtectedPath), ["vendor"]);
        let vendor = ["vendor".to_string()];
        let same = branch::same_paths(&desk.repo, &before, &after, &vendor);
        assert_eq!(same, Some(false));
        let own = "docs/sdlc/t-1/";
        assert!(!branch::code_equivalent(&desk.repo, &before, &after, own));
        let moved = branch::changes_after(&desk.repo, &before, &after, &vendor);
        assert_eq!(moved, Ok(vec![after]));
    }

    #[test]
    fn merging_shows_every_case_beside_what_cannot_be_told() {
        let mut policy = policy();
        policy["gates"] = json!({"merge": "human"});
        let desk = Desk::new("all", policy);
        desk.write("deploy/new.sh", "x\n");
        desk.commit("change");
        desk.risk("define", json!("high"));
        desk.risk("verify", json!("?"));
        for number in 1..4 {
            desk.run(number, "plan", 0, None);
        }
        let judged = desk.judged();
        let all: Vec<_> = judged.cases.iter().map(|case| case.kind).collect();
        use Kind::*;
        assert_eq!(all, [EveryMerge, HumanRisk, NoRisk, ProtectedPath, Tries]);
        // The words say nothing an agent wrote.
        let words = kinds(&judged.cases);
        assert!(!words.contains("deploy") && !words.contains('?'), "{words}");
        assert!(judged.needs_person());
    }
}
