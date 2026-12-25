//! GitHub issues as the way in: an open issue labelled `factory` becomes a
//! ticket, one comment on it follows the work, and it is closed when the
//! work is done. Off until a person turns it on for a project.
//!
//! The label is the go-ahead, so it counts only from someone who may write
//! to the repository, and only for the text it was put on.

use crate::state::{self, emit_event, FactoryPaths, InstanceState, NewEvent};
use crate::tickets::{self, IssueLink, Ticket};
use crate::util::{now_iso, output_within, read_json, write_json, FileLock};
use crate::{dashboard, projects, supervise};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub const LABEL: &str = "factory";
/// How often each project's issues are looked at.
pub const EVERY: Duration = Duration::from_secs(60);
/// Set when a person turns issues on, so they need not wait for `EVERY`.
pub static WAKE: AtomicBool = AtomicBool::new(false);

/// `instances/<name>/issues.json`: what a person chose.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Choice {
    on: bool,
    /// `owner/name` on github.com. Kept, so a changed remote is noticed.
    repository: String,
}

/// What was last posted for a ticket.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Posted {
    comment: Option<u64>,
    text: String,
    /// The issue was closed for this result.
    closed: bool,
    /// Nothing more to say, unless the ticket opens again.
    over: bool,
}

/// `instances/<name>/issues-sync.json`: a cache of what GitHub shows, never
/// a source for routing.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Sync {
    at: Option<String>,
    problems: Vec<String>,
    posted: BTreeMap<String, Posted>,
}

fn choice_path(paths: &FactoryPaths, instance: &str) -> PathBuf {
    paths.instance_dir(instance).join("issues.json")
}

fn sync_path(paths: &FactoryPaths, instance: &str) -> PathBuf {
    paths.instance_dir(instance).join("issues-sync.json")
}

fn load_or_default<T: Default + serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    if path.try_exists()? {
        read_json(path)
    } else {
        Ok(T::default())
    }
}

/// `owner/name` when the address is a repository on github.com.
fn github_name(address: &str) -> Option<String> {
    let shown = projects::shown_address(address.trim());
    let path = [
        "https://github.com/",
        "ssh://github.com/",
        "git@github.com:",
    ]
    .iter()
    .find_map(|start| shown.strip_prefix(start))?;
    let path = path.trim_end_matches('/').trim_end_matches(".git");
    let (owner, name) = path.split_once('/')?;
    let plain = |part: &str| {
        !part.is_empty()
            && !part.starts_with('.')
            && part
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
    };
    (plain(owner) && plain(name)).then(|| format!("{owner}/{name}"))
}

fn repository_of(instance: &InstanceState) -> Result<String> {
    projects::origin(Path::new(&instance.cwd))
        .and_then(|url| github_name(&url))
        .with_context(|| format!("{} is not on github.com", instance.name))
}

/// `gh api`, as the account signed in to it. Never waits for a person.
fn api(args: &[&str]) -> Result<Value> {
    let program = std::env::var("FACTORY_GH_BIN").unwrap_or_else(|_| "gh".to_string());
    let mut command = Command::new(program);
    command
        .arg("api")
        .args(args)
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1");
    let text = output_within(command, "gh api", Duration::from_secs(30))?;
    if text.is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&text).context("GitHub's answer is not JSON")
}

fn is_missing(error: &anyhow::Error) -> bool {
    let text = format!("{error:#}");
    text.contains("HTTP 404") || text.contains("HTTP 410")
}

/// Turn issues on or off for a project. Turning on checks the repository and
/// makes the label when it has none.
pub fn choose(paths: &FactoryPaths, instance: &str, on: bool) -> Result<()> {
    let state = state::load_instance(paths, instance)?;
    let path = choice_path(paths, instance);
    let mut choice: Choice = load_or_default(&path)?;
    if on {
        let repository = repository_of(&state)?;
        let seen = api(&[&format!("repos/{repository}")])
            .context("look at the repository on GitHub (is `gh auth login` done?)")?;
        if seen["permissions"]["push"] != true {
            bail!("the account signed in to `gh` may not write to {repository}");
        }
        if seen["has_issues"] != true {
            bail!("issues are turned off for {repository} on GitHub");
        }
        if let Err(error) = api(&[&format!("repos/{repository}/labels/{LABEL}")]) {
            if !is_missing(&error) {
                return Err(error);
            }
            api(&[
                &format!("repos/{repository}/labels"),
                "-f",
                &format!("name={LABEL}"),
                "-f",
                "color=7aa2f7",
                "-f",
                "description=The software factory works on this",
            ])
            .context("make the label")?;
        }
        choice.repository = repository;
    }
    choice.on = on;
    write_json(&path, &choice)?;
    WAKE.store(on, Ordering::Relaxed);
    emit_event(
        paths,
        NewEvent {
            event: "issues",
            instance: Some(instance),
            detail: Some(if on { "on" } else { "off" }),
            message: &format!(
                "{instance} {} GitHub issues labelled {LABEL}",
                if on { "takes" } else { "no longer takes" }
            ),
            ..NewEvent::default()
        },
    )?;
    Ok(())
}

/// For the projects page.
pub fn view(paths: &FactoryPaths, instance: &str) -> Value {
    let available = state::load_instance(paths, instance)
        .and_then(|state| repository_of(&state))
        .ok();
    let choice = load_or_default::<Choice>(&choice_path(paths, instance));
    let sync = load_or_default::<Sync>(&sync_path(paths, instance)).unwrap_or_default();
    match choice {
        Ok(choice) => json!({
            "on": choice.on,
            "repository": available,
            "label": LABEL,
            "at": sync.at,
            "problems": if choice.on { sync.problems } else { Vec::new() },
        }),
        Err(error) => json!({
            "on": false, "repository": available, "label": LABEL, "at": null,
            "problems": [format!("{error:#}")],
        }),
    }
}

/// Look at every project that takes issues. Returns what went wrong; one
/// project's trouble does not stop the others.
pub fn sync_all(paths: &FactoryPaths) -> Vec<String> {
    // An agent's process never files work a person asked for.
    if tickets::by_an_agent() {
        return Vec::new();
    }
    let (instances, _) = state::list_instances_lenient(paths);
    let mut errors = Vec::new();
    for instance in instances {
        if matches!(instance.status.as_str(), "stopping" | "stopped") {
            continue;
        }
        if let Err(error) = sync(paths, &instance) {
            errors.push(format!("{} issues: {error:#}", instance.name));
        }
    }
    errors
}

fn sync(paths: &FactoryPaths, instance: &InstanceState) -> Result<()> {
    let choice: Choice = load_or_default(&choice_path(paths, &instance.name))?;
    if !choice.on {
        return Ok(());
    }
    // One look at a time: two would file the same issue twice.
    let _lock = FileLock::acquire(
        &paths.instance_dir(&instance.name).join("issues.lock"),
        Duration::from_secs(1),
        "the issues of this project",
    )?;
    let path = sync_path(paths, &instance.name);
    let mut record: Sync = load_or_default(&path)?;
    let result = exchange(paths, instance, &choice, &mut record, &path);
    match &result {
        Ok(problems) => {
            record.at = Some(now_iso());
            record.problems = problems.clone();
        }
        Err(error) => record.problems = vec![format!("{error:#}")],
    }
    write_json(&path, &record)?;
    result.map(|_| ())
}

/// The ticket and everything split from it.
fn family<'a>(all: &'a [Ticket], root: &'a Ticket) -> Vec<&'a Ticket> {
    let mut found = vec![root];
    let mut next = 0;
    while next < found.len() {
        let parent = found[next].id.as_str();
        for child in all {
            if child.parent.as_deref() == Some(parent)
                && !found.iter().any(|known| known.id == child.id)
            {
                found.push(child);
            }
        }
        next += 1;
    }
    found
}

fn is_closed(ticket: &Ticket) -> bool {
    matches!(ticket.state.as_str(), "done" | "wontfix")
}

/// Read the labelled issues and the pull requests, file what is new, and
/// bring the comments up to date. Returns the issues that were left alone,
/// by number and reason; never their text.
fn exchange(
    paths: &FactoryPaths,
    instance: &InstanceState,
    choice: &Choice,
    record: &mut Sync,
    record_path: &Path,
) -> Result<Vec<String>> {
    let name = instance.name.as_str();
    let repository = repository_of(instance)?;
    if repository != choice.repository {
        bail!(
            "the repository was {} and is now {repository}; turn issues off and on again",
            choice.repository
        );
    }
    let (owner, repo) = repository.split_once('/').context("repository name")?;
    let known = tickets::list_tickets(paths, name)?;
    let due = |all: &[Ticket], record: &Sync| -> Vec<Ticket> {
        all.iter()
            .filter(|ticket| ticket.issue.is_some())
            .filter(|ticket| {
                let last_word = record.posted.get(&ticket.id).is_some_and(|last| last.over);
                !last_word || !family(all, ticket).iter().all(|one| is_closed(one))
            })
            .cloned()
            .collect()
    };
    // The pull requests of the tickets still being followed come along in
    // the same request. Ids are the factory's own (`t-<n>`).
    let mut branches: Vec<&str> = due(&known, record)
        .iter()
        .flat_map(|ticket| {
            let root = known.iter().find(|one| one.id == ticket.id);
            root.map(|root| family(&known, root)).unwrap_or_default()
        })
        .map(|ticket| ticket.id.as_str())
        .collect();
    branches.sort_unstable();
    branches.dedup();
    let pulls: String = branches
        .iter()
        .enumerate()
        .map(|(at, id)| {
            format!(
                " p{at}: pullRequests(headRefName: \"{id}\", first: 5, orderBy: {{field: CREATED_AT, direction: DESC}}) {{ nodes {{ url createdAt isCrossRepository }} }}"
            )
        })
        .collect();
    let query = format!(
        "query($owner: String!, $name: String!) {{ viewer {{ login }} repository(owner: $owner, name: $name) {{ \
         issues(labels: [\"{LABEL}\"], states: OPEN, first: 100, orderBy: {{field: CREATED_AT, direction: ASC}}) {{ totalCount nodes {{ \
         number title body lastEditedAt editor {{ login }} \
         timelineItems(itemTypes: [LABELED_EVENT, RENAMED_TITLE_EVENT], last: 100) {{ nodes {{ __typename \
         ... on LabeledEvent {{ createdAt actor {{ login }} label {{ name }} }} \
         ... on RenamedTitleEvent {{ createdAt actor {{ login }} }} }} }} }} }}{pulls} }} }}"
    );
    let answer = api(&[
        "graphql",
        "-f",
        &format!("owner={owner}"),
        "-f",
        &format!("name={repo}"),
        "-f",
        &format!("query={query}"),
    ])?;
    let found = &answer["data"]["repository"];
    let viewer = answer["data"]["viewer"]["login"]
        .as_str()
        .context("GitHub did not name the signed-in account")?;
    let issues = found["issues"]["nodes"]
        .as_array()
        .context("GitHub did not list the issues")?;

    let mut problems = Vec::new();
    if found["issues"]["totalCount"].as_u64().unwrap_or(0) > issues.len() as u64 {
        problems.push(format!(
            "only the oldest {} labelled issues are looked at",
            issues.len()
        ));
    }
    let mut writers = BTreeMap::new();
    for issue in issues {
        let Some(number) = issue["number"].as_u64() else {
            continue;
        };
        let filed = |at: &str| {
            known.iter().any(|ticket| {
                ticket.issue.as_ref().is_some_and(|link| {
                    link.number == number && (!is_closed(ticket) || link.labelled_at.as_str() >= at)
                })
            })
        };
        let mut may_write = |login: &str| may_write(&repository, viewer, login, &mut writers);
        let labelled_at = match go_ahead(issue, &filed, &mut may_write)? {
            GoAhead::Yes(at) => at,
            GoAhead::Filed => continue,
            GoAhead::No(why) => {
                problems.push(format!("issue #{number} was not taken: {why}"));
                continue;
            }
        };
        let url = format!("https://github.com/{repository}/issues/{number}");
        let body = visible(issue["body"].as_str().unwrap_or(""));
        let (_, item) = tickets::ticket_add_for_issue(
            paths,
            name,
            issue["title"].as_str().unwrap_or(""),
            &format!("From {url}\n\n{body}"),
            IssueLink {
                number,
                url,
                labelled_at,
            },
        )?;
        if let Some(item) = &item {
            let _ = supervise::nudge_item(paths, name, &item.destination, &item.id);
        }
        crate::actions::WAKE.store(true, Ordering::Relaxed);
    }

    let mut pull_urls: BTreeMap<String, String> = BTreeMap::new();
    for (at, id) in branches.iter().enumerate() {
        let since = known
            .iter()
            .find(|ticket| ticket.id == *id)
            .map_or("", |ticket| ticket.created_at.as_str());
        let url = found[format!("p{at}")]["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            // A fork may use the same branch name, and so may older work.
            .filter(|pull| pull["isCrossRepository"] == false)
            .filter(|pull| pull["createdAt"].as_str().is_some_and(|made| made >= since))
            .find_map(|pull| pull["url"].as_str());
        if let Some(url) = url {
            pull_urls.insert((*id).to_string(), url.to_string());
        }
    }
    let all = tickets::list_tickets(paths, name)?;
    let work = dashboard::work_of(paths, name)?;
    for ticket in due(&all, record) {
        let link = ticket.issue.as_ref().context("issue link")?;
        let mut posted = record.posted.get(&ticket.id).cloned().unwrap_or_default();
        let before = posted.clone();
        let result = follow(
            &repository,
            viewer,
            link,
            &ticket,
            &comment(&all, &ticket, &work, &pull_urls),
            finished(&all, &ticket),
            &mut posted,
        );
        if posted != before {
            // Saved each time, so a crash does not post it again.
            record.posted.insert(ticket.id.clone(), posted);
            write_json(record_path, record)?;
        }
        if let Err(error) = result {
            problems.push(format!("issue #{} was not updated: {error:#}", link.number));
        }
    }
    Ok(problems)
}

enum GoAhead {
    /// When the label was put on.
    Yes(String),
    Filed,
    No(&'static str),
}

/// Whether the label stands for the issue as it reads now.
fn go_ahead(
    issue: &Value,
    filed: &dyn Fn(&str) -> bool,
    may_write: &mut dyn FnMut(&str) -> Result<bool>,
) -> Result<GoAhead> {
    let events: Vec<&Value> = issue["timelineItems"]["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .collect();
    let labelled = events.iter().rev().find(|event| {
        event["__typename"] == "LabeledEvent"
            && event["label"]["name"]
                .as_str()
                .is_some_and(|name| name.eq_ignore_ascii_case(LABEL))
    });
    let Some(at) = labelled.and_then(|event| event["createdAt"].as_str()) else {
        return Ok(GoAhead::No("GitHub does not say who added the label"));
    };
    if filed(at) {
        return Ok(GoAhead::Filed);
    }
    let mut by_writer = |who: &Value| match who["login"].as_str() {
        Some(login) => may_write(login),
        None => Ok(false),
    };
    // An issue template can put a label on anyone's issue.
    if !by_writer(&labelled.context("label")?["actor"])? {
        return Ok(GoAhead::No(
            "the label was not added by someone who may write to the repository",
        ));
    }
    const CHANGED: &str =
        "its text was changed after it was labelled; read it, then remove the label and add it again";
    if issue["lastEditedAt"]
        .as_str()
        .is_some_and(|edit| edit >= at)
        && !by_writer(&issue["editor"])?
    {
        return Ok(GoAhead::No(CHANGED));
    }
    let renamed = events
        .iter()
        .rev()
        .find(|event| event["__typename"] == "RenamedTitleEvent");
    if let Some(event) = renamed {
        if event["createdAt"].as_str().is_none_or(|edit| edit >= at) && !by_writer(&event["actor"])?
        {
            return Ok(GoAhead::No(CHANGED));
        }
    }
    Ok(GoAhead::Yes(at.to_string()))
}

fn may_write(
    repository: &str,
    viewer: &str,
    login: &str,
    seen: &mut BTreeMap<String, bool>,
) -> Result<bool> {
    // Checked when issues were turned on.
    if login == viewer {
        return Ok(true);
    }
    if let Some(known) = seen.get(login) {
        return Ok(*known);
    }
    if !login
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
    {
        return Ok(false);
    }
    let allowed = match api(&[&format!(
        "repos/{repository}/collaborators/{login}/permission"
    )]) {
        Ok(answer) => matches!(answer["permission"].as_str(), Some("admin" | "write")),
        Err(error) if is_missing(&error) => false,
        Err(error) => return Err(error),
    };
    seen.insert(login.to_string(), allowed);
    Ok(allowed)
}

/// The text as a person sees it on GitHub: a hidden comment was not read by
/// whoever added the label, so its place is marked and its words are left out.
fn visible(body: &str) -> String {
    let mut out = String::new();
    let mut rest = body;
    while let Some(start) = rest.find("<!--") {
        out.push_str(&rest[..start]);
        out.push_str("[hidden comment left out]");
        rest = match rest[start + 4..].find("-->") {
            Some(end) => &rest[start + 4 + end + 3..],
            None => "",
        };
    }
    out.push_str(rest);
    out
}

/// Done, with all that was split from it.
fn finished(all: &[Ticket], ticket: &Ticket) -> bool {
    let family = family(all, ticket);
    ticket.state == "done"
        && family.iter().all(|one| is_closed(one))
        && (family.len() == 1 || family[1..].iter().any(|one| one.state == "done"))
}

fn marker(ticket: &Ticket) -> String {
    format!("<!-- sdlc-factory:{} -->", ticket.id)
}

/// The comment for a ticket: its step and pull requests, nothing an agent
/// wrote and nothing about this machine, since the issue may be public.
/// Also whether it says that the work is over.
fn comment(
    all: &[Ticket],
    ticket: &Ticket,
    work: &[dashboard::Work],
    pulls: &BTreeMap<String, String>,
) -> (String, bool) {
    let family = family(all, ticket);
    let open = family.iter().filter(|one| !is_closed(one)).count();
    let step = |one: &Ticket| {
        let column = work
            .iter()
            .find(|work| work.ticket == one.reference())
            .map_or("triage", |work| work.column.as_str());
        match column {
            "human" | "proposed" => "waiting for a maintainer's decision".to_string(),
            column => column.to_string(),
        }
    };
    let over = open == 0;
    let status = if finished(all, ticket) {
        "Done.".to_string()
    } else if over {
        format!(
            "Stopped without finishing. To try again, remove the `{LABEL}` label and add it again."
        )
    } else if family.len() > 1 && is_closed(ticket) {
        format!(
            "Split into {} smaller tickets; {open} still open.",
            family.len() - 1
        )
    } else {
        format!("Step: {}.", step(ticket))
    };
    let mut text = format!(
        "{}\n**SDLC Software Factory** · {}\n\n{status}",
        marker(ticket),
        ticket.reference()
    );
    for one in &family {
        if let Some(url) = pulls.get(&one.id) {
            text.push_str(&format!("\nPull request: {url}"));
        }
    }
    (text, over)
}

/// Post or change the ticket's one comment, and close the issue at the end.
fn follow(
    repository: &str,
    viewer: &str,
    link: &IssueLink,
    ticket: &Ticket,
    (text, over): &(String, bool),
    finished: bool,
    posted: &mut Posted,
) -> Result<()> {
    let issue = format!("repos/{repository}/issues/{}", link.number);
    if posted.text != *text {
        if posted.comment.is_none() && posted.text.is_empty() {
            // A crash may have come between posting it and saving its id.
            posted.comment = api(&[&format!("{issue}/comments?per_page=100")])?
                .as_array()
                .into_iter()
                .flatten()
                .find(|comment| {
                    comment["user"]["login"] == viewer
                        && comment["body"]
                            .as_str()
                            .is_some_and(|body| body.starts_with(&marker(ticket)))
                })
                .and_then(|comment| comment["id"].as_u64());
        }
        let body = format!("body={text}");
        match posted.comment {
            Some(id) => {
                let place = format!("repos/{repository}/issues/comments/{id}");
                match api(&["-X", "PATCH", &place, "-f", &body]) {
                    // Someone deleted it, and does not want it back.
                    Err(error) if is_missing(&error) => {}
                    other => drop(other?),
                }
            }
            None => {
                let made = api(&[&format!("{issue}/comments"), "-f", &body])?;
                posted.comment = made["id"].as_u64();
            }
        }
        posted.text = text.clone();
    }
    if finished && !posted.closed {
        api(&[
            "-X",
            "PATCH",
            &issue,
            "-f",
            "state=closed",
            "-f",
            "state_reason=completed",
        ])
        .context("close it")?;
        posted.closed = true;
    }
    posted.closed &= finished;
    posted.over = *over;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_github_repositories_are_named() {
        for url in [
            "https://github.com/octo/site.git",
            "https://user:secret@github.com/octo/site",
            "git@github.com:octo/site.git",
            "ssh://git@github.com/octo/site.git",
        ] {
            assert_eq!(github_name(url).as_deref(), Some("octo/site"), "{url}");
        }
        for url in [
            "https://gitlab.com/octo/site",
            "https://github.com.evil.example/octo/site",
            "https://github.com/octo/site/extra",
            "https://github.com/octo",
            "/tmp/shop.git",
        ] {
            assert_eq!(github_name(url), None, "{url}");
        }
    }

    #[test]
    fn hidden_text_is_marked_not_passed_on() {
        assert_eq!(
            visible("a <!-- do x --> b"),
            "a [hidden comment left out] b"
        );
        assert_eq!(visible("a <!-- open\nend"), "a [hidden comment left out]");
        assert_eq!(visible("plain"), "plain");
    }

    fn issue(events: Value, edited: Option<(&str, &str)>) -> Value {
        json!({
            "lastEditedAt": edited.map(|(at, _)| at),
            "editor": edited.map(|(_, by)| json!({"login": by})),
            "timelineItems": {"nodes": events},
        })
    }

    #[test]
    fn the_label_counts_from_a_writer_and_for_the_text_it_was_put_on() {
        let label = |at: &str, by: &str| json!({"__typename": "LabeledEvent", "createdAt": at, "actor": {"login": by}, "label": {"name": "factory"}});
        let rename = |at: &str, by: &str| json!({"__typename": "RenamedTitleEvent", "createdAt": at, "actor": {"login": by}});
        let taken = |issue: Value| {
            matches!(
                go_ahead(&issue, &|_| false, &mut |login| Ok(login == "owner")).unwrap(),
                GoAhead::Yes(_)
            )
        };
        let (one, two, three) = (
            "2026-01-01T00:00:01Z",
            "2026-01-01T00:00:02Z",
            "2026-01-01T00:00:03Z",
        );
        assert!(taken(issue(json!([label(two, "owner")]), None)));
        // A template's label is the reporter's own.
        assert!(!taken(issue(json!([label(two, "guest")]), None)));
        assert!(!taken(issue(json!([]), None)));
        // Text changed before the label was read; changed after, it was not.
        assert!(taken(issue(
            json!([label(two, "owner")]),
            Some((one, "guest"))
        )));
        assert!(!taken(issue(
            json!([label(two, "owner")]),
            Some((two, "guest"))
        )));
        assert!(!taken(issue(
            json!([label(two, "owner")]),
            Some((three, "guest"))
        )));
        assert!(taken(issue(
            json!([label(two, "owner")]),
            Some((three, "owner"))
        )));
        assert!(!taken(issue(
            json!([label(two, "owner"), rename(three, "guest")]),
            None
        )));
        // Labelled again after reading.
        assert!(taken(issue(
            json!([
                label(one, "owner"),
                rename(two, "guest"),
                label(three, "owner")
            ]),
            Some((two, "guest"))
        )));
        // The latest label counts, not an earlier one.
        assert!(!taken(issue(
            json!([label(one, "owner"), label(two, "guest")]),
            None
        )));
    }
}
