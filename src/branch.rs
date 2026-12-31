//! Reading the ticket branch: the pushed `origin/<ticket-id>` is the truth.
//! Every git call here is prompt-free and time-bounded.

use crate::sdlc::status_path;
use std::cell::Cell;
use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// A ticket's `status.json` as the router sees it, with where it came from.
#[derive(Debug, Clone)]
pub struct TicketStatus {
    /// File text, or `None` when the source holds no `status.json` yet.
    pub raw: Option<String>,
    /// Where the status was read, e.g. `origin/t-1:docs/sdlc/t-1/status.json`
    /// or a file path. Holds no issue text.
    pub location: String,
    /// When the status last changed: commit time for a branch, mtime for a file.
    pub updated: Option<SystemTime>,
    /// The source exists but could not be read (a git call failed or timed
    /// out, or the file is unreadable). Distinct from "no status yet", which
    /// routes to define: the router must not act on a failed read.
    pub unavailable: bool,
    /// The commit the status was read at, when it came from a branch or a
    /// worktree. Gate records, scope checks, and closure proof key on it.
    pub head: Option<String>,
}

const GIT_READ_TIMEOUT: Duration = Duration::from_secs(20);
/// Largest output a git read may return. A bigger result (a huge blob, a
/// runaway listing) is a failed read, not an unbounded allocation.
pub(crate) const GIT_OUTPUT_LIMIT: u64 = 64 * 1024 * 1024;

thread_local! {
    static UPDATE_DEADLINE: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// While this lives, every git call of this thread belongs to an unattended
/// checkout update: it ends by the deadline, runs no hook, and asks nothing.
pub(crate) struct UpdateScope(Option<Instant>);

pub(crate) fn update_scope(deadline: Instant) -> UpdateScope {
    UpdateScope(UPDATE_DEADLINE.replace(Some(deadline)))
}

impl Drop for UpdateScope {
    fn drop(&mut self) {
        UPDATE_DEADLINE.set(self.0);
    }
}

const UPDATE_CONFIG: [&str; 7] = [
    "core.hooksPath=/dev/null",
    "core.fsmonitor=false",
    "gc.auto=0",
    "maintenance.auto=false",
    "credential.interactive=false",
    "submodule.recurse=false",
    "fetch.recurseSubmodules=false",
];

/// What an update drops from the caller's environment, so that only `-C`
/// chooses the repository, work tree, index, objects, and refs. Transport and
/// configuration variables stay.
const REPOSITORY_ENV: [&str; 13] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_COMMON_DIR",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_NAMESPACE",
    "GIT_PREFIX",
    "GIT_GRAFT_FILE",
    "GIT_SHALLOW_FILE",
    "GIT_NO_REPLACE_OBJECTS",
    "GIT_REPLACE_REF_BASE",
];

#[cfg(unix)]
extern "C" {
    fn setsid() -> i32;
}

/// Start `command` in a session of its own: it leads a process group that a
/// timeout can stop whole, and it has no controlling terminal, so nothing it
/// runs (an inherited SSH command included) can ask a question there.
#[cfg(unix)]
pub(crate) fn own_session(command: &mut Command) {
    use std::os::unix::process::CommandExt as _;
    // SAFETY: between fork and exec the closure only calls `setsid`, which is
    // async-signal-safe, and reads `errno`.
    unsafe {
        command.pre_exec(|| match setsid() {
            -1 => Err(std::io::Error::last_os_error()),
            _ => Ok(()),
        });
    }
}

/// Stop a git command of an update with its helpers. It is asked first, so
/// git removes its lock files.
fn stop_group(child: &mut Child) {
    let group = format!("-{}", child.id());
    let signal = |name: &str| {
        let _ = Command::new("kill")
            .args(["-s", name, "--", &group])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    };
    signal("TERM");
    let asked = Instant::now();
    while asked.elapsed() < Duration::from_secs(1) && matches!(child.try_wait(), Ok(None)) {
        thread::sleep(Duration::from_millis(20));
    }
    signal("KILL");
    let _ = child.kill();
    let _ = child.wait();
}

/// Run git without ever waiting on a credential or passphrase prompt.
pub(crate) fn git_output(repo: &Path, args: &[&str]) -> Option<Vec<u8>> {
    match git_run(repo, args) {
        Some((0, out)) => Some(out),
        _ => None,
    }
}

/// Run git and return its exit code with its output. `None`: git could not
/// run, timed out, or wrote more than the output limit.
pub(crate) fn git_run(repo: &Path, args: &[&str]) -> Option<(i32, Vec<u8>)> {
    let deadline = UPDATE_DEADLINE.get();
    let limit = match deadline {
        Some(deadline) => deadline
            .saturating_duration_since(Instant::now())
            .min(GIT_READ_TIMEOUT),
        None => GIT_READ_TIMEOUT,
    };
    if limit.is_zero() {
        return None;
    }
    let mut command = Command::new("git");
    command.arg("-C").arg(repo);
    if deadline.is_some() {
        for setting in UPDATE_CONFIG {
            command.args(["-c", setting]);
        }
        for name in REPOSITORY_ENV {
            command.env_remove(name);
        }
        command
            .env("GIT_ASKPASS", "")
            .env("SSH_ASKPASS", "")
            .env("SSH_ASKPASS_REQUIRE", "never")
            .env("GCM_INTERACTIVE", "never");
        #[cfg(unix)]
        own_session(&mut command);
    }
    command
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if std::env::var_os("GIT_SSH_COMMAND").is_none() {
        command.env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes");
    }
    let mut child = command.spawn().ok()?;
    // Drain stdout while git runs: a large `git show` fills the pipe, and git
    // would block on the write and never exit.
    let mut stdout = child.stdout.take()?;
    let reader = thread::spawn(move || {
        use std::io::Read as _;
        let mut out = Vec::new();
        let _ = (&mut stdout)
            .take(GIT_OUTPUT_LIMIT + 1)
            .read_to_end(&mut out);
        // Dropping the pipe here makes a writer past the limit exit on EPIPE.
        out
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if start.elapsed() < limit => {
                thread::sleep(Duration::from_millis(20));
            }
            _ if deadline.is_some() => {
                stop_group(&mut child);
                break None;
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    // After a timeout a helper process may still hold the pipe; leave the
    // reader thread to finish on its own rather than block on it.
    let status = status?;
    while deadline.is_some() && !reader.is_finished() {
        if start.elapsed() >= limit {
            return None;
        }
        thread::sleep(Duration::from_millis(5));
    }
    let out = reader.join().unwrap_or_default();
    if out.len() as u64 > GIT_OUTPUT_LIMIT {
        return None;
    }
    Some((status.code()?, out))
}

/// Whether a ref is there. `None`: git could not tell.
fn ref_exists(repo: &Path, reference: &str) -> Option<bool> {
    match git_run(repo, &["rev-parse", "--verify", "--quiet", reference]) {
        Some((0, _)) => Some(true),
        Some((1, _)) => Some(false),
        _ => None,
    }
}

/// Read `relative` at one commit of `reference`. The ref is resolved once, so
/// the text and its time come from the same commit even if a fetch moves the
/// ref meanwhile. A path missing at that commit is "no status yet"; a failed
/// read of a path that is there is `unavailable`.
pub(crate) fn git_status_at(repo: &Path, reference: &str, relative: &str) -> TicketStatus {
    let short = reference
        .strip_prefix("refs/remotes/")
        .or_else(|| reference.strip_prefix("refs/heads/"))
        .unwrap_or(reference);
    let location = format!("{short}:{relative}");
    let unavailable = |location: String| TicketStatus {
        raw: None,
        location,
        updated: None,
        unavailable: true,
        head: None,
    };
    let Some(oid) = git_output(
        repo,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{reference}^{{commit}}"),
        ],
    )
    .map(|bytes| String::from_utf8_lossy(&bytes).trim().to_string())
    .filter(|oid| !oid.is_empty()) else {
        return unavailable(location);
    };
    let object = format!("{oid}:{relative}");
    let Some(kind) = git_output(repo, &["cat-file", "-t", &object]) else {
        // `cat-file` fails both for a missing path and for a failed call;
        // tell them apart by listing the path at that commit.
        let listed = git_output(repo, &["ls-tree", "--name-only", &oid, "--", relative]);
        return match listed {
            Some(bytes) if bytes.iter().all(u8::is_ascii_whitespace) => TicketStatus {
                raw: None,
                location,
                updated: None,
                unavailable: false,
                head: Some(oid),
            },
            _ => unavailable(location),
        };
    };
    if String::from_utf8_lossy(&kind).trim() != "blob" {
        return unavailable(location);
    }
    let Some(bytes) = git_output(repo, &["cat-file", "blob", &object]) else {
        return unavailable(location);
    };
    let updated = git_output(repo, &["log", "-1", "--format=%ct", &oid, "--", relative])
        .and_then(|bytes| String::from_utf8_lossy(&bytes).trim().parse::<u64>().ok())
        .map(|seconds| UNIX_EPOCH + Duration::from_secs(seconds));
    TicketStatus {
        raw: Some(String::from_utf8_lossy(&bytes).into_owned()),
        location,
        updated,
        unavailable: false,
        head: Some(oid),
    }
}

fn file_status_at(path: &Path) -> TicketStatus {
    let (raw, unavailable) = match fs::read_to_string(path) {
        Ok(text) => (Some(text), false),
        Err(error) => (None, error.kind() != std::io::ErrorKind::NotFound),
    };
    TicketStatus {
        raw,
        location: path.display().to_string(),
        updated: fs::metadata(path).and_then(|meta| meta.modified()).ok(),
        unavailable,
        head: None,
    }
}

/// Read a ticket's `status.json` from the place that holds the truth: a
/// commit, never a working tree that may hold uncommitted edits.
///
/// 1. With an `origin`: the pushed branch `origin/<ticket-id>` (fetched first
///    when `fetch` is true). A failed fetch is `unavailable`, not "no status";
///    a branch not pushed yet has no status.
/// 2. Without an `origin`: the local branch `<ticket-id>` at its commit.
/// 3. Plain-file mode, only for a directory that is not a git repository:
///    the file in place (it has no commit, so nothing that needs one, like
///    the factory gate or closure, can pass on it).
///
/// A repository whose probe fails (it has `.git` but git cannot read it) is
/// `unavailable`.
pub fn read_ticket_status(
    repo: &Path,
    artifact_dir: &str,
    ticket_id: &str,
    fetch: bool,
) -> TicketStatus {
    let relative = format!("{}/{ticket_id}/status.json", artifact_dir.trim_matches('/'));
    let in_place = status_path(repo, artifact_dir, ticket_id);
    if git_output(repo, &["rev-parse", "--git-dir"]).is_none() {
        if repo.join(".git").exists() {
            return TicketStatus {
                raw: None,
                location: format!("{}: git cannot read the repository", repo.display()),
                updated: None,
                unavailable: true,
                head: None,
            };
        }
        return file_status_at(&in_place);
    }
    let absent = |location: String| TicketStatus {
        raw: None,
        location,
        updated: None,
        unavailable: false,
        head: None,
    };
    if has_origin(repo) {
        let remote_ref = format!("refs/remotes/origin/{ticket_id}");
        if fetch && !fetch_branch_or_absent(repo, ticket_id) {
            return TicketStatus {
                raw: None,
                location: format!("origin/{ticket_id}:{relative} (fetch failed)"),
                updated: None,
                unavailable: true,
                head: None,
            };
        }
        // `git_status_at` answers "unavailable" when the ref cannot be read.
        return match ref_exists(repo, &remote_ref) {
            Some(false) => absent(format!("origin/{ticket_id}:{relative}")),
            _ => git_status_at(repo, &remote_ref, &relative),
        };
    }
    let local_ref = format!("refs/heads/{ticket_id}");
    match ref_exists(repo, &local_ref) {
        Some(false) => absent(format!("{ticket_id}:{relative}")),
        _ => git_status_at(repo, &local_ref, &relative),
    }
}

/// Fetch a ticket branch. True when it was fetched or the remote does not
/// have it (not pushed yet, or deleted: the stale tracking ref is removed);
/// false when the remote could not be read.
fn fetch_branch_or_absent(repo: &Path, branch: &str) -> bool {
    let remote_ref = format!("refs/remotes/origin/{branch}");
    let Some(listed) = git_output(
        repo,
        &[
            "ls-remote",
            "--heads",
            "origin",
            &format!("refs/heads/{branch}"),
        ],
    ) else {
        return false;
    };
    if listed.iter().all(u8::is_ascii_whitespace) {
        // A stale ref that stays would be read as the branch.
        return git_output(repo, &["update-ref", "-d", &remote_ref]).is_some();
    }
    let refspec = format!("+refs/heads/{branch}:{remote_ref}");
    git_output(repo, &["fetch", "--quiet", "--no-tags", "origin", &refspec]).is_some()
}

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8_lossy(&bytes).trim().to_string()
}

/// The repository has an `origin` remote. When git cannot tell, the answer is
/// yes: the read that follows then fails, instead of falling back to local
/// branches as if there were no remote.
pub fn has_origin(repo: &Path) -> bool {
    match git_run(repo, &["remote", "get-url", "origin"]) {
        Some((2, _)) => false,
        // Not a repository, or one whose configuration git cannot read.
        Some((128, _)) => repo.join(".git").exists(),
        _ => true,
    }
}

/// Where the last known head of a cleared ticket branch is kept, so a branch
/// deleted at its merge can still be read.
fn retained_ref(instance: &str, ticket_id: &str) -> String {
    format!("refs/factory/{instance}/{ticket_id}")
}

pub fn retain(repo: &Path, instance: &str, ticket_id: &str, head: &str) -> bool {
    let name = retained_ref(instance, ticket_id);
    rev_parse(repo, &name).as_deref() == Some(head)
        || git_output(repo, &["update-ref", &name, head]).is_some()
}

pub fn retained(repo: &Path, instance: &str, ticket_id: &str) -> Option<String> {
    rev_parse(repo, &retained_ref(instance, ticket_id))
}

/// The remote answers (or there is none to ask).
pub fn readable(repo: &Path) -> bool {
    !has_origin(repo) || git_output(repo, &["ls-remote", "--heads", "origin", "HEAD"]).is_some()
}

/// The commit `reference` names, or `None` when it does not resolve.
pub fn rev_parse(repo: &Path, reference: &str) -> Option<String> {
    git_output(
        repo,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{reference}^{{commit}}"),
        ],
    )
    .map(text)
    .filter(|oid| !oid.is_empty())
}

/// Fetch one branch into `refs/remotes/origin/<branch>`, quietly and without
/// prompts. Returns false when there is no `origin` or the fetch failed.
pub fn fetch_branch(repo: &Path, branch: &str) -> bool {
    if git_output(repo, &["remote", "get-url", "origin"]).is_none() {
        return false;
    }
    let refspec = format!("+refs/heads/{branch}:refs/remotes/origin/{branch}");
    git_output(repo, &["fetch", "--quiet", "--no-tags", "origin", &refspec]).is_some()
}

/// Fetch every branch of `origin` once (the dispatcher does this per
/// repository per tick, then reads refs without fetching again).
pub fn fetch_all(repo: &Path) -> bool {
    if git_output(repo, &["remote", "get-url", "origin"]).is_none() {
        return false;
    }
    git_output(
        repo,
        &[
            "fetch",
            "--quiet",
            "--no-tags",
            "--prune",
            "origin",
            "+refs/heads/*:refs/remotes/origin/*",
        ],
    )
    .is_some()
}

/// The pushed head of a ticket branch; the local branch only in a repository
/// without an `origin` (unpushed commits are not the ticket's state).
pub fn ticket_head(repo: &Path, ticket_id: &str) -> Option<String> {
    rev_parse(repo, &branch_ref(repo, ticket_id))
}

/// The one ref that stands for `branch`: what was fetched from `origin`, or
/// the local branch in a repository without one. A tracking ref left over
/// from a removed `origin` is never read.
fn branch_ref(repo: &Path, branch: &str) -> String {
    if has_origin(repo) {
        format!("refs/remotes/origin/{branch}")
    } else {
        format!("refs/heads/{branch}")
    }
}

/// The base branch head: `origin/<base>`; the local `<base>` only in a
/// repository without an `origin`.
pub fn base_head(repo: &Path, base: &str) -> Option<String> {
    rev_parse(repo, &branch_ref(repo, base))
}

/// Refresh the base branch. False: there is an `origin` and it could not be
/// read, so nothing may be decided from the last fetched ref.
pub fn refresh_base(repo: &Path, base: &str) -> bool {
    !has_origin(repo) || fetch_branch(repo, base)
}

/// The default branch of `origin`, as the remote names it now, else as it
/// was recorded at clone time.
pub fn default_branch(repo: &Path) -> Option<String> {
    let remote = git_output(repo, &["ls-remote", "--symref", "origin", "HEAD"])
        .map(text)
        .and_then(|listed| {
            listed
                .lines()
                .find_map(|line| line.strip_prefix("ref: refs/heads/"))
                .and_then(|rest| rest.split_whitespace().next())
                .map(str::to_string)
        });
    remote.or_else(|| recorded_default_branch(repo))
}

/// The default branch of `origin` as this clone recorded it; no remote is
/// asked.
pub fn recorded_default_branch(repo: &Path) -> Option<String> {
    git_output(
        repo,
        &["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"],
    )
    .map(text)
    .and_then(|name| {
        name.strip_prefix("refs/remotes/origin/")
            .map(str::to_string)
    })
}

/// Text of `relative` at `revision`; `None` when absent or unreadable.
pub fn show_at(repo: &Path, revision: &str, relative: &str) -> Option<String> {
    git_output(
        repo,
        &["cat-file", "blob", &format!("{revision}:{relative}")],
    )
    .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// `show_at`, telling a path that is not there (`Ok(None)`) from one that
/// could not be read.
pub fn text_at(repo: &Path, revision: &str, relative: &str) -> Result<Option<String>, String> {
    if let Some(text) = show_at(repo, revision, relative) {
        return Ok(Some(text));
    }
    let args = ["ls-tree", "--full-tree", "-z", "--name-only"];
    match git_output(repo, &[&args[..], &[revision, "--", relative]].concat()) {
        Some(listed) if listed.is_empty() => Ok(None),
        _ => Err(format!("git could not read {relative}")),
    }
}

const ALL_SUBMODULES: &str = "--ignore-submodules=none";

/// Paths that differ between two commits or trees; `None` when git fails.
/// NUL-delimited, so no path name is quoted or split. Like every comparison
/// here it counts submodules, whatever the repository tells git to ignore.
pub fn changed_paths(repo: &Path, from: &str, to: &str) -> Option<Vec<String>> {
    let out = git_output(
        repo,
        &[
            "diff",
            ALL_SUBMODULES,
            "--name-only",
            "-z",
            "--no-renames",
            from,
            to,
            "--",
        ],
    )?;
    Some(
        out.split(|byte| *byte == 0)
            .filter(|path| !path.is_empty())
            .map(|path| String::from_utf8_lossy(path).into_owned())
            .collect(),
    )
}

/// Paths where `result` differs from a plain merge of `theirs` into `ours`
/// (from `base`). A path that merge cannot settle counts as different,
/// whatever `result` holds there: someone decided it. `None` when git fails.
pub fn changed_beyond_merge(
    repo: &Path,
    base: &str,
    ours: &str,
    theirs: &str,
    result: &str,
) -> Option<Vec<String>> {
    let (code, out) = git_run(
        repo,
        &[
            "merge-tree",
            "--write-tree",
            "-z",
            "--name-only",
            "--no-messages",
            "--merge-base",
            base,
            ours,
            theirs,
        ],
    )?;
    if code > 1 {
        return None;
    }
    let mut fields = out
        .split(|byte| *byte == 0)
        .map(|field| {
            String::from_utf8_lossy(field)
                .trim_end_matches('\n')
                .to_string()
        })
        .filter(|field| !field.is_empty());
    let tree = fields.next()?;
    let mut changed = changed_paths(repo, &tree, result)?;
    for conflicted in fields {
        if !changed.contains(&conflicted) {
            changed.push(conflicted);
        }
    }
    Some(changed)
}

/// The commit that last changed `relative`, as of `head`.
pub fn last_change(repo: &Path, head: &str, relative: &str) -> Option<String> {
    let path = format!(":(top,literal){relative}");
    git_output(repo, &["log", "-1", "--format=%H", head, "--", &path])
        .map(text)
        .filter(|oid| !oid.is_empty())
}

/// Whether a commit is in the repository. `None`: git could not tell.
pub fn commit_exists(repo: &Path, oid: &str) -> Option<bool> {
    let object = format!("{oid}^{{commit}}");
    git_run(repo, &["rev-parse", "--verify", "--quiet", &object]).map(|(code, _)| code == 0)
}

/// Whether two commits share any history; an error when git could not tell.
pub fn related(repo: &Path, left: &str, right: &str) -> Result<bool, String> {
    match git_run(repo, &["merge-base", left, right]) {
        Some((0, _)) => Ok(true),
        Some((1, _)) => Ok(false),
        _ => Err("git could not read the history".to_string()),
    }
}

/// Whether `ancestor` is reachable from `descendant`; an error when git
/// could not tell, which is not a "no".
pub fn ancestry(repo: &Path, ancestor: &str, descendant: &str) -> Result<bool, String> {
    match git_run(repo, &["merge-base", "--is-ancestor", ancestor, descendant]) {
        Some((0, _)) => Ok(true),
        Some((1, _)) => Ok(false),
        _ => Err("git could not read the history".to_string()),
    }
}

/// The commit that brought `commit` onto the base's first-parent line (its
/// merge, or its direct child there). `None`: `commit` is the base head.
/// The base must contain `commit`; anything unreadable is an error.
pub fn landed_by(repo: &Path, commit: &str, base_head: &str) -> Result<Option<String>, String> {
    if commit == base_head {
        return Ok(None);
    }
    let listed = git_output(
        repo,
        &[
            "rev-list",
            "--first-parent",
            base_head,
            &format!("^{commit}"),
        ],
    )
    .map(text)
    .ok_or_else(|| "git could not list the base's history".to_string())?;
    // Newest first: every commit from the landing on contains `commit`.
    let line: Vec<&str> = listed.lines().collect();
    let (mut contains, mut lacks) = (0, line.len());
    while contains < lacks {
        let middle = (contains + lacks) / 2;
        if ancestry(repo, commit, line[middle])? {
            contains = middle + 1;
        } else {
            lacks = middle;
        }
    }
    match contains.checked_sub(1) {
        Some(index) => Ok(Some(line[index].to_string())),
        None => Err("the base does not contain the commit".to_string()),
    }
}

/// Every path a commit after `base` up to `head` changed, also when a later
/// one took the change back. Of a merge, what it changed itself.
pub fn touched_paths(repo: &Path, base: &str, head: &str) -> Option<Vec<String>> {
    let out = git_output(
        repo,
        &[
            "log",
            ALL_SUBMODULES,
            "-c",
            "--name-only",
            "-z",
            "--no-renames",
            "--format=",
            &format!("{base}..{head}"),
            "--",
        ],
    )?;
    let mut paths: Vec<String> = out
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
        .map(|path| String::from_utf8_lossy(path).into_owned())
        .collect();
    paths.sort();
    paths.dedup();
    Some(paths)
}

/// The oldest commit after `base` on `commit`'s first-parent line that
/// changed one of `paths`. `Ok(None)`: none did.
pub fn first_change(
    repo: &Path,
    base: &str,
    commit: &str,
    paths: &[String],
) -> Result<Option<String>, String> {
    changes_after(repo, base, commit, paths).map(|listed| listed.into_iter().next())
}

/// Every commit after `base` on `commit`'s first-parent line that changed one
/// of `paths`, oldest first.
pub fn changes_after(
    repo: &Path,
    base: &str,
    commit: &str,
    paths: &[String],
) -> Result<Vec<String>, String> {
    let without = format!("^{base}");
    let specs: Vec<String> = paths
        .iter()
        .map(|path| format!(":(top,literal){path}"))
        .collect();
    let mut args = vec!["rev-list", "--first-parent", commit, &without, "--"];
    args.extend(specs.iter().map(String::as_str));
    let listed = git_output(repo, &args)
        .map(text)
        .ok_or_else(|| "git could not list the base's history".to_string())?;
    Ok(listed.lines().rev().map(str::to_string).collect())
}

/// The base as it was before `commit` landed on it: `base_head` when it has
/// not landed, `commit` itself when it lies on the base's own line.
pub fn base_before(repo: &Path, commit: &str, base_head: &str) -> Result<String, String> {
    if !ancestry(repo, commit, base_head)? {
        return Ok(base_head.to_string());
    }
    match landed_by(repo, commit, base_head)? {
        Some(landing) => rev_parse(repo, &format!("{landing}^1"))
            .ok_or_else(|| "git could not read the landing's parent".to_string()),
        None => Ok(commit.to_string()),
    }
}

pub fn merge_base(repo: &Path, left: &str, right: &str) -> Option<String> {
    git_output(repo, &["merge-base", left, right])
        .map(text)
        .filter(|oid| !oid.is_empty())
}

/// True when two commits hold the same tree outside `excluded` (a ticket's
/// artifact directory): the code a gate ran on is the code at `head`.
/// `paths` have the same content at `left` and `right` (a path missing at
/// both counts as the same). `None`: git could not compare.
pub fn same_paths(repo: &Path, left: &str, right: &str, paths: &[String]) -> Option<bool> {
    if paths.is_empty() || left == right {
        return Some(true);
    }
    // Root-anchored, literal pathspecs: the paths come from `git diff`.
    let specs: Vec<String> = paths
        .iter()
        .map(|path| format!(":(top,literal){path}"))
        .collect();
    let mut args = vec!["diff", ALL_SUBMODULES, "--name-only", left, right, "--"];
    args.extend(specs.iter().map(String::as_str));
    let output = git_output(repo, &args)?;
    Some(output.iter().all(u8::is_ascii_whitespace))
}

pub fn code_equivalent(repo: &Path, left: &str, right: &str, excluded: &str) -> bool {
    if left == right {
        return true;
    }
    // The whole tree from the repository root, whatever directory the
    // ticket's repo path names.
    let exclude = format!(":(top,literal,exclude){}", excluded.trim_matches('/'));
    git_output(
        repo,
        &[
            "diff",
            ALL_SUBMODULES,
            "--quiet",
            left,
            right,
            "--",
            ":(top)",
            &exclude,
        ],
    )
    .is_some()
}
