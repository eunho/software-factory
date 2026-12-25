//! Projects: a repository the factory works in, added from an address or a
//! folder. A project is one instance: its own team, queue, and tickets.

use crate::branch;
use crate::sdlc::{self, Gates, ProjectConfig, CONFIG_RELATIVE};
use crate::state::{self, emit_event, FactoryPaths, NewEvent};
use crate::supervise::{self, UpOptions, UpReport};
use crate::util::{expand_tilde, git_root, is_safe_name, sanitize_id, write_json};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// What a person sees before a repository becomes a project.
#[derive(Debug, Clone, Serialize)]
pub struct Inspection {
    pub path: String,
    pub name: String,
    pub repository: String,
    pub base: String,
    /// The base branch already holds project settings; they are used as is.
    pub configured: bool,
    pub commands: BTreeMap<String, String>,
    pub merge: String,
    /// The project that already works in this repository.
    pub project: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AddProject {
    pub path: String,
    pub name: String,
    #[serde(default)]
    pub spec: Option<String>,
    /// Settings to commit to the base branch when it has none.
    #[serde(default)]
    pub commands: BTreeMap<String, String>,
    #[serde(default)]
    pub merge: Option<String>,
}

/// Run git with a time limit; its error output is the error.
fn git(dir: &Path, args: &[&str], limit: Duration) -> Result<String> {
    // Files, not pipes: a chatty command cannot fill one and hang.
    let scratch = |name: &str| -> Result<(PathBuf, fs::File)> {
        let path =
            crate::util::temp_sibling(&std::env::temp_dir().join(format!("factory-git-{name}")));
        let file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        Ok((path, file))
    };
    let (out_path, out) = scratch("out")?;
    let (err_path, err) = scratch("err")?;
    let mut command = Command::new("git");
    command
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(err);
    if std::env::var_os("GIT_SSH_COMMAND").is_none() {
        command.env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes");
    }
    let read = |path: &Path| {
        let text = String::from_utf8_lossy(&fs::read(path).unwrap_or_default())
            .trim()
            .to_string();
        let _ = fs::remove_file(path);
        text
    };
    let started = Instant::now();
    let mut child = command.spawn().context("run git")?;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break Some(status);
        }
        if started.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let (out, err) = (read(&out_path), read(&err_path));
    match status {
        Some(status) if status.success() => Ok(out),
        Some(_) => bail!(
            "git {}: {}",
            args[0],
            crate::util::truncate_chars(&err, 600)
        ),
        None => bail!("git {} took longer than {} s", args[0], limit.as_secs()),
    }
}

/// The address to clone, when `source` is one: an `https://`, `ssh://`, or
/// `git@host:path` address, or GitHub's `owner/name`. No other transport,
/// and no password in the address: it would be stored and shown.
fn clone_address(source: &str) -> Result<Option<String>> {
    let plain = |part: &str| {
        !part.is_empty()
            && !part.starts_with(['-', '.'])
            && part
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
    };
    if let Some(rest) = source.strip_prefix("https://") {
        let host = rest.split('/').next().unwrap_or("");
        if host.contains('@') {
            bail!("leave the user name and password out of the address; sign in with `gh auth login` instead");
        }
        return Ok(Some(source.to_string()));
    }
    if source.starts_with("ssh://") || (source.starts_with("git@") && source.contains(':')) {
        return Ok(Some(source.to_string()));
    }
    if source.contains("://") || source.contains("::") {
        bail!("use an https:// or ssh address, GitHub's owner/name, or a folder");
    }
    match source.split_once('/') {
        Some((owner, name)) if plain(owner) && plain(name) => {
            Ok(Some(format!("https://github.com/{owner}/{name}.git")))
        }
        _ => Ok(None),
    }
}

fn origin(repo: &Path) -> Option<String> {
    branch::git_output(repo, &["remote", "get-url", "origin"])
        .map(|bytes| String::from_utf8_lossy(&bytes).trim().to_string())
        .filter(|url| !url.is_empty())
}

/// An address without a user name or password, for a page.
pub fn shown_address(url: &str) -> String {
    match url.split_once("://") {
        Some((scheme, rest)) => {
            let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
            let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
            format!("{scheme}://{host}/{path}")
        }
        None => url.to_string(),
    }
}

/// Whether two addresses name one repository, however each is written.
fn same_remote(left: &str, right: &str) -> bool {
    let plain = |url: &str| {
        let shown = shown_address(url.trim());
        let rest = match shown.split_once("://") {
            Some((_, rest)) => rest.to_string(),
            // `git@host:path`
            None => match shown.split_once('@') {
                Some((_, rest)) => rest.replacen(':', "/", 1),
                None => shown,
            },
        };
        rest.trim_end_matches('/')
            .trim_end_matches(".git")
            .to_ascii_lowercase()
    };
    plain(left) == plain(right)
}

fn name_from(address: &str) -> String {
    let last = address
        .trim_end_matches('/')
        .trim_end_matches(".git")
        .rsplit(['/', ':'])
        .next()
        .unwrap_or("project");
    let name = sanitize_id(&last.to_ascii_lowercase().replace(['.', '_'], "-"));
    if is_safe_name(&name) {
        name
    } else {
        "project".to_string()
    }
}

/// The checkout for an address: cloned once under `$FACTORY_HOME/projects`,
/// and used again when the same address is added later.
fn checkout(paths: &FactoryPaths, address: &str) -> Result<PathBuf> {
    let dir = paths.home.join("projects");
    fs::create_dir_all(&dir)?;
    let name = name_from(address);
    let mut target = dir.join(&name);
    let mut number = 2;
    while target.exists() {
        if origin(&target).as_deref() == Some(address) {
            return Ok(target);
        }
        target = dir.join(format!("{name}-{number}"));
        number += 1;
    }
    // Complete under its final name, or not there at all.
    let draft = crate::util::temp_sibling(&target);
    let cloned = git(
        &dir,
        &[
            "clone",
            "--quiet",
            "--",
            address,
            &draft.display().to_string(),
        ],
        Duration::from_secs(600),
    )
    .and_then(|_| fs::rename(&draft, &target).context("keep the clone"));
    if let Err(error) = cloned {
        let _ = fs::remove_dir_all(&draft);
        return Err(error);
    }
    Ok(target)
}

/// Look at a repository without changing it (an address is cloned first).
pub fn inspect(paths: &FactoryPaths, source: &str) -> Result<Inspection> {
    let source = source.trim();
    if source.is_empty() {
        bail!("name a repository: an address, GitHub's owner/name, or a folder");
    }
    let repo = match clone_address(source)? {
        Some(address) => checkout(paths, &address)?,
        None => {
            let folder = expand_tilde(source)?;
            if !folder.is_absolute() {
                bail!("write the folder's full path, or an address");
            }
            let folder = folder
                .canonicalize()
                .with_context(|| format!("{} does not exist", folder.display()))?;
            git_root(&folder)
                .and_then(|root| root.canonicalize().ok())
                .with_context(|| format!("{} is not a git repository", folder.display()))?
        }
    };
    let address = origin(&repo).with_context(|| {
        format!(
            "{} has no remote named origin; the factory works through pushed branches",
            repo.display()
        )
    })?;
    let base = sdlc::trusted_base(&repo)?;
    let policy = crate::gate::policy_at_base(&repo, &base)?;
    let identity = state::repo_identity(&repo);
    let project = state::list_instances(paths)?
        .into_iter()
        .find(|other| {
            // Another copy of the same remote would share its ticket branches.
            let cwd = Path::new(&other.cwd);
            state::repo_identity(cwd) == identity
                || origin(cwd).is_some_and(|url| same_remote(&url, &address))
        })
        .map(|other| other.name);
    Ok(Inspection {
        path: repo.display().to_string(),
        name: name_from(&address),
        repository: shown_address(&address),
        configured: policy.is_some(),
        merge: policy.as_ref().map_or_else(
            || Gates::default().merge,
            |(policy, _)| policy.gates.merge.clone(),
        ),
        commands: match policy {
            Some((policy, _)) => policy.commands,
            None => sdlc::detect_commands(&repo),
        },
        base,
        project,
    })
}

/// Commit the project settings to the base branch, through a worktree of its
/// own: the person's checkout and branch stay as they are. The repository's
/// hooks and branch rules apply.
fn commit_settings(paths: &FactoryPaths, repo: &Path, config: &ProjectConfig) -> Result<()> {
    let base = config.base_branch.as_str();
    let tree = crate::util::temp_sibling(&paths.state_dir().join("settings"));
    let place = tree.display().to_string();
    let quick = Duration::from_secs(60);
    git(
        repo,
        &[
            "worktree",
            "add",
            "--quiet",
            "--detach",
            &place,
            &format!("origin/{base}"),
        ],
        quick,
    )?;
    let pushed = (|| {
        write_json(&tree.join(CONFIG_RELATIVE), config)?;
        git(&tree, &["add", "--force", "--", CONFIG_RELATIVE], quick)?;
        let message = "Add the Software Factory project settings";
        git(&tree, &["commit", "--quiet", "-m", message], quick)?;
        git(
            &tree,
            &[
                "push",
                "--quiet",
                "origin",
                &format!("HEAD:refs/heads/{base}"),
            ],
            Duration::from_secs(300),
        )
    })();
    let _ = git(repo, &["worktree", "remove", "--force", &place], quick);
    pushed.map(|_| ()).with_context(|| {
        format!("could not put {CONFIG_RELATIVE} on {base}; add it there yourself, then add the project again")
    })
}

/// Make a repository a project: put its settings on the base branch when it
/// has none, then start its team.
pub fn add(paths: &FactoryPaths, wanted: &AddProject) -> Result<UpReport> {
    let name = wanted.name.trim();
    if !is_safe_name(name) {
        bail!("a project name has lowercase letters, digits, and dashes");
    }
    if paths.instance_file(name).exists() {
        bail!("a project named '{name}' already exists");
    }
    let seen = inspect(paths, &wanted.path)?;
    if let Some(project) = &seen.project {
        bail!("project '{project}' already works in this repository");
    }
    let repo = PathBuf::from(&seen.path);
    if !seen.configured {
        let merge = wanted.merge.as_deref().unwrap_or(&seen.merge);
        if !matches!(merge, "auto" | "human") {
            bail!("merge must be auto or human");
        }
        let commands: BTreeMap<String, String> = wanted
            .commands
            .iter()
            .map(|(name, command)| (name.clone(), command.trim().to_string()))
            .filter(|(_, command)| !command.is_empty())
            .collect();
        if commands.is_empty()
            || !commands
                .keys()
                .all(|name| matches!(name.as_str(), "typecheck" | "lint" | "test"))
        {
            bail!("name at least one check: typecheck, lint, or test; nothing ships unchecked");
        }
        let mut config = ProjectConfig {
            base_branch: seen.base.clone(),
            commands,
            ..ProjectConfig::default()
        };
        config.gates.merge = merge.to_string();
        commit_settings(paths, &repo, &config)?;
    }
    keep_out_of_git(&repo)?;
    start_team(paths, name, wanted.spec.as_deref(), &repo)
}

/// The team's launch files are this machine's: git ignores them here, without
/// a change to the repository's own `.gitignore`.
fn keep_out_of_git(repo: &Path) -> Result<()> {
    const LINE: &str = "/.factory/";
    let place = git(
        repo,
        &[
            "rev-parse",
            "--path-format=absolute",
            "--git-path",
            "info/exclude",
        ],
        Duration::from_secs(20),
    )?;
    let place = PathBuf::from(place);
    let mut text = fs::read_to_string(&place).unwrap_or_default();
    if !text.lines().any(|line| line.trim() == LINE) {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(LINE);
        text.push('\n');
        crate::util::write_text(&place, &text)?;
    }
    Ok(())
}

fn start_team(
    paths: &FactoryPaths,
    name: &str,
    spec: Option<&str>,
    repo: &Path,
) -> Result<UpReport> {
    let spec = spec.map(str::trim).filter(|spec| !spec.is_empty());
    supervise::up(
        paths,
        UpOptions {
            spec: spec.map(|spec| spec.trim_start_matches("builtin:").to_string()),
            cwd: Some(repo.to_path_buf()),
            name: Some(name.to_string()),
            dry_run: false,
            // The hub that runs this is the dispatcher.
            no_daemon: true,
        },
    )
}

/// Start a stopped project again, with the team it had.
pub fn start(paths: &FactoryPaths, name: &str) -> Result<UpReport> {
    let state = state::load_instance(paths, name)?;
    start_team(paths, name, Some(&state.spec_ref), Path::new(&state.cwd))
}

/// Paused: agents finish what they are on, and nothing new starts.
pub fn set_paused(paths: &FactoryPaths, name: &str, paused: bool) -> Result<()> {
    let _lifecycle = state::lock_lifecycle(paths, name)?;
    // Reservations read the flag under this lock.
    let _queue = crate::queue::lock_queue(paths, name)?;
    let mut instance = state::load_instance(paths, name)?;
    if matches!(instance.status.as_str(), "stopping" | "stopped") {
        bail!("project '{name}' is stopped; start it instead");
    }
    if instance.paused == paused {
        return Ok(());
    }
    instance.paused = paused;
    state::save_instance(paths, &instance)?;
    let word = if paused { "paused" } else { "resumed" };
    emit_event(
        paths,
        NewEvent {
            event: word,
            instance: Some(name),
            message: &format!("{name} {word}"),
            ..NewEvent::default()
        },
    )?;
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
pub struct ProjectView {
    pub name: String,
    pub path: String,
    pub repository: Option<String>,
    pub base: Option<String>,
    pub team: String,
    /// Why no ticket can pass its checks yet.
    pub problem: Option<String>,
}

/// The projects as last fetched; no remote is contacted.
pub fn list(paths: &FactoryPaths) -> Result<Vec<ProjectView>> {
    Ok(state::list_instances(paths)?
        .into_iter()
        .map(|instance| {
            let repo = PathBuf::from(&instance.cwd);
            let base = branch::git_output(
                &repo,
                &[
                    "symbolic-ref",
                    "--short",
                    "--quiet",
                    "refs/remotes/origin/HEAD",
                ],
            )
            .map(|bytes| String::from_utf8_lossy(&bytes).trim().to_string())
            .and_then(|name| name.strip_prefix("origin/").map(str::to_string));
            let problem =
                base.as_deref()
                    .and_then(|base| match crate::gate::policy_at_base(&repo, base) {
                        Ok(Some((policy, _))) if policy.commands.is_empty() => {
                            Some(format!("{CONFIG_RELATIVE} on {base} names no check"))
                        }
                        Ok(Some(_)) => None,
                        Ok(None) => Some(format!("{base} has no {CONFIG_RELATIVE}")),
                        Err(error) => Some(format!("{error:#}")),
                    });
            ProjectView {
                repository: origin(&repo).map(|url| shown_address(&url)),
                name: instance.name,
                path: instance.cwd,
                team: instance.spec_name,
                base,
                problem,
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_addresses_are_cloned() {
        let address = |source: &str| clone_address(source).unwrap();
        assert_eq!(
            address("octo/site").as_deref(),
            Some("https://github.com/octo/site.git")
        );
        assert_eq!(
            address("git@github.com:octo/site.git").as_deref(),
            Some("git@github.com:octo/site.git")
        );
        assert_eq!(address("/work/site"), None);
        assert_eq!(address("~/work/site"), None);
        assert_eq!(address("--upload-pack=x/y"), None);
        for refused in [
            "ext::sh -c id",
            "file:///etc",
            "http://example.com/x",
            "https://user:secret@example.com/x.git",
        ] {
            assert!(clone_address(refused).is_err(), "{refused}");
        }
        assert_eq!(
            shown_address("https://user:secret@example.com/x.git"),
            "https://example.com/x.git"
        );
        assert!(same_remote(
            "git@github.com:octo/site.git",
            "https://github.com/Octo/site"
        ));
        assert!(!same_remote("https://a.example/x", "https://b.example/x"));
        assert_eq!(
            name_from("git@github.com:octo/My_Site.js.git"),
            "my-site-js"
        );
    }
}
