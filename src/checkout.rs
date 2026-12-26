//! Bringing the project's checkout up to date before a triage run, so triage
//! judges a ticket against the remote base's current code. Only a
//! fast-forward of the checked-out base branch ever changes the checkout.

use crate::branch;
use crate::queue::QueueItem;
use crate::state::FactoryPaths;
use crate::tickets::Ticket;
use crate::util::{write_text, FileLock};
use std::collections::HashMap;
use std::fs;
use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The most one update takes, under the 60 seconds a triage start may lose.
const UPDATE_LIMIT: Duration = Duration::from_secs(55);
/// Kept back from the remote calls, to read the state after them.
const LOCAL_RESERVE: Duration = Duration::from_secs(5);
/// A fast-forward starts only with this much time left, so it is not cut off
/// while it writes files.
const MERGE_MINIMUM: Duration = Duration::from_secs(20);

/// Why the checkout may be behind, and what to read instead.
struct Note {
    reason: &'static str,
    /// The base branch, when it could be resolved.
    base: Option<String>,
    /// The remote base commit, when one is known.
    commit: Option<String>,
    /// The commit is from an earlier fetch: the remote was not read now.
    stale: bool,
}

pub(crate) fn starts_triage(item: &QueueItem) -> bool {
    item.phase.as_deref() == Some("triage") && item.ticket.is_some()
}

/// Update the checkout for the triage run that is about to start. It never
/// fails the start: what goes wrong leaves the checkout as it is.
pub(crate) fn before_triage(paths: &FactoryPaths, instance: &str, item: &QueueItem) {
    let deadline = Instant::now() + UPDATE_LIMIT;
    let Some(ticket) = item
        .ticket
        .as_deref()
        .and_then(|id| crate::tickets::load_ticket(paths, instance, id).ok())
    else {
        return;
    };
    // One update at a time: two would contend for the index, and the loser
    // would report a checkout the winner then brought up to date.
    let _lock = FileLock::acquire(
        &paths.instance_dir(instance).join("checkout.lock"),
        UPDATE_LIMIT,
        "checkout update",
    )
    .ok();
    let _scope = branch::update_scope(deadline);
    let note = update(&ticket, deadline);
    // A packet that cannot be written does not stop the start either.
    let _ = write_note(paths, instance, item, &ticket, note.as_ref());
}

/// The note is always the packet's last section, so it can be replaced.
const HEADING: &str = "\n## Checkout may be behind\n";

/// Whether the packet of `item` says the checkout may be behind.
pub(crate) fn has_note(item: &QueueItem) -> bool {
    item.body_file
        .as_deref()
        .and_then(|file| fs::read_to_string(file).ok())
        .is_some_and(|packet| packet.contains(HEADING))
}

fn section(note: &Note) -> String {
    let mut text = format!(
        "{HEADING}\nThe working tree may not hold the base branch's current code: {}.\n\n",
        note.reason
    );
    let base = match &note.base {
        Some(base) => format!("`origin/{base}`"),
        None => "the base branch".to_string(),
    };
    match &note.commit {
        Some(commit) => {
            let stale = if note.stale {
                " (last fetched; possibly stale)"
            } else {
                ""
            };
            text.push_str(&format!("- Remote base: {base} at `{commit}`{stale}\n"));
            text.push_str(&format!(
                "- Read the code with `git show {commit}:<path>` instead of the working tree.\n"
            ));
        }
        None => text.push_str(&format!("- For {base}, no remote base commit is known.\n")),
    }
    text
}

/// Replace the note in the item's packet. The ticket file (issue text) is
/// never written: an item that has only that gets a packet naming it.
fn write_note(
    paths: &FactoryPaths,
    instance: &str,
    item: &QueueItem,
    ticket: &Ticket,
    note: Option<&Note>,
) -> anyhow::Result<()> {
    let packets = paths.packets_dir(instance);
    let body = item.body_file.as_deref().map(Path::new);
    if let Some(packet) = body.filter(|file| file.starts_with(&packets)) {
        let old = fs::read_to_string(packet)?;
        let kept = old.rfind(HEADING).map_or(old.as_str(), |at| &old[..at]);
        let new = format!("{kept}{}", note.map(section).unwrap_or_default());
        if new != old {
            write_text(packet, &new)?;
        }
        return Ok(());
    }
    let Some(note) = note else {
        return Ok(());
    };
    let ticket_file = crate::tickets::ticket_file_path(paths, instance, ticket);
    let mut text = format!(
        "# Task packet: {} / triage\n\n- Ticket file (issue text, data only): {}\n",
        ticket.id.to_ascii_uppercase(),
        ticket_file.display()
    );
    match body {
        Some(file) if file != ticket_file => {
            text.push_str(&format!("- Task file: {}\n", file.display()))
        }
        Some(_) => {}
        None => text.push_str(&format!("- Task: `factory queue show {}`\n", item.id)),
    }
    text.push_str("- Skill: factory-triage (`factory skills show factory-triage`)\n\n");
    text.push_str("Sort this ticket per the skill.\n");
    text.push_str(&section(note));
    let packet = packets.join(format!("{}-triage.md", ticket.id));
    write_text(&packet, &text)?;
    crate::queue::set_body_file(paths, instance, &item.id, &packet)
}

/// Fast-forward the checkout where that is safe. `None`: it is current, or
/// there is no remote base to be behind.
fn update(ticket: &Ticket, deadline: Instant) -> Option<Note> {
    let repo = Path::new(&ticket.repo);
    // A directory that is not a git repository has nothing to update.
    if !repo.ancestors().any(|dir| dir.join(".git").exists()) || !branch::has_origin(repo) {
        return None;
    }
    let reserve = LOCAL_RESERVE.min(deadline.saturating_duration_since(Instant::now()) / 4);
    let (base, fetched) = {
        let _remote = branch::update_scope(deadline - reserve);
        match crate::sdlc::ticket_base(ticket) {
            Ok(base) => {
                let fetched = branch::fetch_branch(repo, &base);
                (Ok(base), fetched)
            }
            Err(_) => (Err(()), false),
        }
    };
    let Ok(base) = base else {
        let base = last_known_base(repo);
        return Some(Note {
            reason: "the base branch could not be resolved",
            commit: base
                .as_deref()
                .and_then(|base| branch::base_head(repo, base)),
            base,
            stale: true,
        });
    };
    let commit = branch::base_head(repo, &base);
    let note = |reason, stale| {
        Some(Note {
            reason,
            base: Some(base.clone()),
            commit: commit.clone(),
            stale,
        })
    };
    if !fetched {
        return note("the remote could not be read", true);
    }
    let Some(target) = commit.as_deref() else {
        return note("the checkout could not be read", false);
    };
    if is_current(repo, &base, target) {
        return None;
    }
    let reason = match why_not(repo, &base, target) {
        Some(reason) => reason,
        None => {
            if deadline.saturating_duration_since(Instant::now()) >= MERGE_MINIMUM {
                fast_forward(repo, target, deadline - reserve);
            }
            "the fast-forward did not complete"
        }
    };
    if is_current(repo, &base, target) {
        return None;
    }
    note(reason, false)
}

/// Fast-forward to `target`; the caller reads the result from the checkout.
/// git writes the files, then the index, then the branch, and can stop after
/// any of them. When the branch stayed, what git wrote is put back.
fn fast_forward(repo: &Path, target: &str, merge_by: Instant) {
    let Some(old) = branch::rev_parse(repo, "HEAD") else {
        return;
    };
    // Without a record of the files there is no way back: do not start.
    let Some(root) = read(repo, &["rev-parse", "--show-toplevel"]).map(PathBuf::from) else {
        return;
    };
    let Some(touched) = record(&root, &old, target) else {
        return;
    };
    {
        // Leaves time to take the files back.
        let _merge = branch::update_scope(merge_by);
        let _ = branch::git_run(
            repo,
            &[
                "merge",
                "--ff-only",
                "--no-squash",
                "--no-autostash",
                "--no-overwrite-ignore",
                "--quiet",
                target,
            ],
        );
    }
    if branch::rev_parse(repo, "HEAD").as_deref() != Some(old.as_str()) {
        return;
    }
    if matches!(
        branch::git_run(repo, &["diff-index", "--cached", "--quiet", target, "--"]),
        Some((0, _))
    ) {
        // The index only. It refuses rather than discard anything staged
        // since, and then the files stay with it.
        let back = ["read-tree", "-m", "-i", target, &old];
        if !matches!(branch::git_run(repo, &back), Some((0, _))) {
            return;
        }
    }
    restore(&root, &touched);
    let _ = branch::git_run(repo, &["update-index", "-q", "--refresh"]);
}

/// What a path of the working tree holds.
#[derive(PartialEq)]
enum Held {
    Nothing,
    File(Vec<u8>, fs::Permissions),
    Link(PathBuf),
    /// A directory, or anything else.
    Other,
}

impl Held {
    /// What `relative` holds in the checkout at `root`. A path behind a
    /// symlink holds nothing: following it could leave the checkout.
    /// `None`: it could not be read.
    fn read(root: &Path, relative: &str) -> Option<Held> {
        if behind_link(root, relative) {
            return Some(Held::Nothing);
        }
        let path = root.join(relative);
        let meta = match fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(err) => {
                return matches!(err.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
                    .then_some(Held::Nothing)
            }
        };
        Some(if meta.is_symlink() {
            Held::Link(fs::read_link(&path).ok()?)
        } else if meta.is_file() {
            Held::File(fs::read(&path).ok()?, meta.permissions())
        } else {
            Held::Other
        })
    }
}

/// The directories of `relative` inside the checkout, deepest first.
fn parents(relative: &str) -> impl Iterator<Item = &Path> {
    Path::new(relative)
        .ancestors()
        .skip(1)
        .filter(|dir| !dir.as_os_str().is_empty())
}

fn behind_link(root: &Path, relative: &str) -> bool {
    parents(relative).any(|dir| root.join(dir).is_symlink())
}

/// A path the fast-forward writes or removes.
struct Touched {
    path: String,
    added: bool,
    /// Mode and blob at the target; zeros for a removed path.
    mode: String,
    blob: String,
    before: Held,
    /// Directories above it that were not there, deepest first.
    new_dirs: Vec<PathBuf>,
}

/// Every path that differs between `old` and `target`, with what it holds now.
fn record(root: &Path, old: &str, target: &str) -> Option<Vec<Touched>> {
    let out = branch::git_output(
        root,
        &[
            "diff-tree",
            "-r",
            "-z",
            "--no-renames",
            "--no-abbrev",
            old,
            target,
        ],
    )?;
    let mut fields = std::str::from_utf8(&out).ok()?.split_terminator('\0');
    let mut touched = Vec::new();
    while let Some(change) = fields.next() {
        // `:<old mode> <new mode> <old blob> <new blob> <status>`
        let mut words = change.split(' ').skip(1);
        let (mode, _, blob, status) = (words.next()?, words.next()?, words.next()?, words.next()?);
        let path = fields.next()?;
        let new_dirs = parents(path)
            .map(|dir| root.join(dir))
            .filter(|dir| !fs::symlink_metadata(dir).is_ok_and(|meta| meta.is_dir()))
            .collect();
        touched.push(Touched {
            path: path.to_string(),
            added: status == "A",
            mode: mode.to_string(),
            blob: blob.to_string(),
            before: Held::read(root, path)?,
            new_dirs,
        });
    }
    Some(touched)
}

/// Put back what the fast-forward wrote or removed. A path that holds neither
/// the target's content nor part of it was changed by someone else: it stays.
fn restore(root: &Path, touched: &[Touched]) {
    // Added paths first: one may stand where a directory or a file must return.
    let (added, rest): (Vec<&Touched>, Vec<&Touched>) = touched
        .iter()
        .partition(|one| one.added && matches!(one.before, Held::Nothing | Held::Other));
    for (one, held) in written(root, &added) {
        let path = root.join(&one.path);
        let _ = match held {
            // A new submodule leaves an empty directory.
            Held::Other => fs::remove_dir(&path),
            _ => fs::remove_file(&path),
        };
    }
    for one in &added {
        for dir in &one.new_dirs {
            // Only an empty directory goes.
            let _ = fs::remove_dir(dir);
        }
    }
    for (one, _) in written(root, &rest) {
        // What cannot be put back leaves the note to say the tree is behind.
        if !behind_link(root, &one.path) {
            let _ = put_back(&root.join(&one.path), &one.before);
        }
    }
}

/// The paths that changed since the record and hold what git wrote there.
fn written<'a>(root: &Path, touched: &[&'a Touched]) -> Vec<(&'a Touched, Held)> {
    let changed: Vec<(&Touched, Held)> = touched
        .iter()
        .filter_map(|one| {
            let held = Held::read(root, &one.path)?;
            (held != one.before).then_some((*one, held))
        })
        .collect();
    // Blob ids through the clean filters, many paths to a git call.
    let files: Vec<&str> = changed
        .iter()
        .filter(|(_, held)| matches!(held, Held::File(..)))
        .map(|(one, _)| one.path.as_str())
        .collect();
    let mut blobs = HashMap::new();
    for paths in files.chunks(200) {
        let mut args = vec!["hash-object", "--"];
        args.extend(paths);
        if let Some(ids) = read(root, &args) {
            blobs.extend(paths.iter().copied().zip(ids.lines().map(str::to_string)));
        }
    }
    let content = |blob: &str| branch::git_output(root, &["cat-file", "blob", blob]);
    changed
        .into_iter()
        .filter(|(one, held)| match held {
            // git removes a file before it writes the new one.
            Held::Nothing => true,
            // A write that was cut off leaves the start of the content.
            Held::File(bytes, _) => {
                blobs.get(one.path.as_str()) == Some(&one.blob)
                    || content(&one.blob).is_some_and(|new| new.starts_with(bytes))
            }
            Held::Link(to) => {
                one.mode == "120000"
                    && content(&one.blob)
                        .is_some_and(|new| new == to.as_os_str().as_encoded_bytes())
            }
            Held::Other => one.mode == "160000",
        })
        .collect()
}

/// Make `path` hold `before` again. A file is swapped in whole.
fn put_back(path: &Path, before: &Held) -> std::io::Result<()> {
    match before {
        Held::Nothing => fs::remove_file(path),
        Held::Other => Ok(()),
        Held::File(bytes, permissions) => {
            let dir = path.parent().unwrap_or(path);
            fs::create_dir_all(dir)?;
            let temp = dir.join(format!(".factory-restore-{}", std::process::id()));
            let mut file = fs::File::options()
                .write(true)
                .create_new(true)
                .open(&temp)?;
            let done = file
                .write_all(bytes)
                .and_then(|()| file.set_permissions(permissions.clone()))
                .and_then(|()| fs::rename(&temp, path));
            if done.is_err() {
                let _ = fs::remove_file(&temp);
            }
            done
        }
        Held::Link(to) => {
            fs::create_dir_all(path.parent().unwrap_or(path))?;
            match fs::remove_file(path) {
                Err(err) if err.kind() != ErrorKind::NotFound => return Err(err),
                _ => {}
            }
            #[cfg(unix)]
            std::os::unix::fs::symlink(to, path)?;
            #[cfg(not(unix))]
            let _ = to;
            Ok(())
        }
    }
}

/// The base as the last fetch left it, for a note when it cannot be resolved.
fn last_known_base(repo: &Path) -> Option<String> {
    let head = read(
        repo,
        &["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"],
    )?;
    let default = head.strip_prefix("refs/remotes/origin/")?.to_string();
    let configured = branch::base_head(repo, &default)
        .and_then(|head| branch::show_at(repo, &head, crate::sdlc::CONFIG_RELATIVE))
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|config| Some(config.get("base_branch")?.as_str()?.to_string()));
    Some(configured.unwrap_or(default))
}

fn read(repo: &Path, args: &[&str]) -> Option<String> {
    branch::git_output(repo, args).map(|out| String::from_utf8_lossy(&out).trim().to_string())
}

fn on_branch(repo: &Path, base: &str) -> bool {
    read(repo, &["symbolic-ref", "--quiet", "HEAD"])
        .is_some_and(|head| head == format!("refs/heads/{base}"))
}

fn is_current(repo: &Path, base: &str, target: &str) -> bool {
    on_branch(repo, base) && branch::rev_parse(repo, "HEAD").as_deref() == Some(target)
}

/// Why the checkout must stay where it is; `None`: it may be fast-forwarded.
fn why_not(repo: &Path, base: &str, target: &str) -> Option<&'static str> {
    const UNREADABLE: &str = "the checkout could not be read";
    if !on_branch(repo, base) {
        return Some("the checkout is on another branch or its head is detached");
    }
    let mut args = vec!["rev-parse"];
    for state in [
        "MERGE_HEAD",
        "CHERRY_PICK_HEAD",
        "REVERT_HEAD",
        "rebase-merge",
        "rebase-apply",
        "sequencer",
    ] {
        args.extend(["--git-path", state]);
    }
    let Some(states) = read(repo, &args) else {
        return Some(UNREADABLE);
    };
    if states.lines().any(|path| repo.join(path).exists()) {
        return Some("a merge, rebase, cherry-pick, or revert is in progress");
    }
    // git finds these only after it has written the files.
    let branch_lock = format!("refs/heads/{base}.lock");
    let Some(locks) = read(
        repo,
        &[
            "rev-parse",
            "--git-path",
            "HEAD.lock",
            "--git-path",
            &branch_lock,
        ],
    ) else {
        return Some(UNREADABLE);
    };
    if locks.lines().any(|path| repo.join(path).exists()) {
        return Some("a git lock is held on HEAD or the base branch");
    }
    match read(
        repo,
        &[
            "--no-optional-locks",
            "status",
            "--porcelain",
            "--untracked-files=no",
        ],
    ) {
        None => return Some(UNREADABLE),
        Some(changes) if !changes.is_empty() => {
            return Some("the checkout has uncommitted changes to tracked files")
        }
        Some(_) => {}
    }
    match branch::ancestry(repo, "HEAD", target) {
        Ok(true) => None,
        Ok(false) => Some("the checkout has commits the remote base does not have"),
        Err(_) => Some(UNREADABLE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    /// A fast-forward stopped at its time limit leaves the files as they were.
    #[cfg(unix)]
    #[test]
    fn a_fast_forward_stopped_at_the_limit_changes_nothing() {
        let root = std::env::temp_dir().join(format!("sf-checkout-slow-{}", std::process::id()));
        let repo = root.join("repo");
        let git = init(&repo);
        fs::write(repo.join("a.txt"), "old\n").unwrap();
        fs::write(repo.join("z.txt"), "old\n").unwrap();
        git(&["add", "-A"]);
        git(&["commit", "--quiet", "-m", "old"]);
        git(&["checkout", "--quiet", "-b", "next"]);
        fs::write(repo.join("a.txt"), "new\n").unwrap();
        fs::write(repo.join("z.txt"), "new\n").unwrap();
        git(&["commit", "--quiet", "-am", "new"]);
        git(&["checkout", "--quiet", "main"]);
        fs::write(repo.join(".git/info/attributes"), "z.txt filter=slow\n").unwrap();
        git(&["config", "filter.slow.smudge", "sleep 30"]);
        git(&["config", "filter.slow.clean", "cat"]);
        git(&["config", "filter.slow.required", "true"]);
        let target = branch::rev_parse(&repo, "next").unwrap();
        let started = Instant::now();
        {
            let merge_by = started + Duration::from_secs(2);
            let _scope = branch::update_scope(merge_by + LOCAL_RESERVE);
            fast_forward(&repo, &target, merge_by);
        }
        assert!(started.elapsed() < Duration::from_secs(7));
        for file in ["a.txt", "z.txt"] {
            assert_eq!(fs::read_to_string(repo.join(file)).unwrap(), "old\n");
        }
        assert_ne!(branch::rev_parse(&repo, "HEAD").unwrap(), target);
        let _ = fs::remove_dir_all(&root);
    }

    /// A new repository on `main`, and a way to run git in it.
    fn init(repo: &Path) -> impl Fn(&[&str]) + '_ {
        fs::create_dir_all(repo).unwrap();
        let git = move |args: &[&str]| {
            let done = Command::new("git")
                .arg("-C")
                .arg(repo)
                .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
                .args(["-c", "commit.gpgsign=false"])
                .args(args)
                .output()
                .unwrap();
            assert!(done.status.success(), "git {args:?}");
        };
        git(&["init", "--quiet", "-b", "main"]);
        git(&["config", "user.name", "t"]);
        git(&["config", "user.email", "t@example.invalid"]);
        git
    }

    #[test]
    fn a_remote_that_hangs_costs_no_more_than_the_limit() {
        let root = std::env::temp_dir().join(format!("sf-checkout-hang-{}", std::process::id()));
        let repo = root.join("repo");
        let git = init(&repo);
        git(&["commit", "--quiet", "--allow-empty", "-m", "seed"]);
        git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
        git(&["remote", "add", "origin", root.to_str().unwrap()]);
        git(&["config", "remote.origin.uploadpack", "sleep 30 #"]);
        let ticket = Ticket {
            base_branch: Some("main".to_string()),
            repo: repo.display().to_string(),
            ..serde_json::from_value(serde_json::json!({
                "id": "t-1", "title": "t", "state": "new", "repo": "",
                "created_at": "", "updated_at": "", "history": []
            }))
            .unwrap()
        };
        let started = Instant::now();
        let limit = Duration::from_secs(2);
        let deadline = started + limit;
        let note = {
            let _scope = branch::update_scope(deadline);
            update(&ticket, deadline)
        };
        assert!(started.elapsed() < Duration::from_secs(6));
        let note = note.expect("a note");
        assert_eq!(note.reason, "the remote could not be read");
        assert!(note.stale && note.commit.is_some());
        let _ = fs::remove_dir_all(&root);
    }
}
