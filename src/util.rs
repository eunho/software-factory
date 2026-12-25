use anyhow::{anyhow, Context, Result};
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// An exclusive lock held by the operating system on a lock file (`flock` on
/// Unix, `LockFileEx` on Windows). The kernel releases it when the holder
/// exits, however it exits (Ctrl-C, a killed pane, SIGKILL), so no lock is
/// ever left behind and none has to be guessed stale and broken. Separate
/// acquisitions conflict even within one process. The file itself stays in
/// place; only the lock on it matters.
pub struct FileLock {
    _file: fs::File,
}

impl FileLock {
    pub fn acquire(path: &Path, wait: Duration, what: &str) -> Result<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let file = fs::OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(path)
            .with_context(|| format!("open lock {}", path.display()))?;
        let start = Instant::now();
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(Self { _file: file }),
                Err(fs::TryLockError::WouldBlock) => {
                    if start.elapsed() > wait {
                        return Err(anyhow!(
                            "{what} is locked by another process ({})",
                            path.display()
                        ));
                    }
                    std::thread::sleep(Duration::from_millis(25));
                }
                Err(fs::TryLockError::Error(error)) => {
                    return Err(error).with_context(|| format!("lock {}", path.display()));
                }
            }
        }
    }
}

pub fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

pub fn home_dir() -> Result<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| anyhow!("HOME is not set"))
}

/// The factory's home folder, always absolute, so that what is recorded from it
/// (a team file's path) means the same to a caller in another folder.
pub fn factory_home() -> Result<PathBuf> {
    let home = match std::env::var_os("FACTORY_HOME") {
        Some(value) if !value.is_empty() => PathBuf::from(value),
        _ => home_dir()?.join(".factory"),
    };
    let relative = home.is_relative();
    let home = std::path::absolute(&home).with_context(|| format!("resolve {}", home.display()))?;
    let home = follow_parents(&home);
    // A relative name may lead through a link in one folder and not in the
    // next, so what it points to is its one name, once it is there.
    Ok(match relative {
        true => fs::canonicalize(&home).unwrap_or(home),
        false => home,
    })
}

/// An absolute path without `..`, so that a folder has one name from wherever
/// it was named. As the file system does, the folder before a `..` is resolved
/// first: the parent of a link is the parent of what it points to. A folder
/// that is not there yet is left by its name.
fn follow_parents(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        if part != Component::ParentDir {
            out.push(part);
            continue;
        }
        if let Ok(real) = fs::canonicalize(&out) {
            out = real;
        }
        out.pop();
    }
    out
}

pub fn expand_tilde(input: &str) -> Result<PathBuf> {
    if input == "~" {
        return home_dir();
    }
    if let Some(rest) = input.strip_prefix("~/") {
        return Ok(home_dir()?.join(rest));
    }
    Ok(PathBuf::from(input))
}

pub fn write_text(path: &Path, text: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    }
    let tmp = temp_sibling(path);
    {
        let mut file =
            fs::File::create(&tmp).with_context(|| format!("create {}", tmp.display()))?;
        file.write_all(text.as_bytes())
            .with_context(|| format!("write {}", tmp.display()))?;
        file.sync_all().ok();
    }
    // On Unix, rename replaces the destination atomically; a failure is a real
    // error, and the old record must stay. Only Windows refuses to rename over
    // an existing file, so only there is the old file removed first.
    if let Err(error) = fs::rename(&tmp, path) {
        if cfg!(windows) && path.exists() {
            let _ = fs::remove_file(path);
            if fs::rename(&tmp, path).is_ok() {
                return Ok(());
            }
        }
        let _ = fs::remove_file(&tmp);
        return Err(error).with_context(|| format!("replace {}", path.display()));
    }
    Ok(())
}

pub fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let mut text = serde_json::to_string_pretty(value)?;
    text.push('\n');
    write_text(path, &text)
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let text = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))
}

pub fn temp_sibling(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_string());
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_nanos())
        .unwrap_or(0);
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    parent.join(format!(".{}.tmp-{}-{}", name, std::process::id(), nanos))
}

/// Run a command that never asks anything, with a time limit. Its output is
/// the result; its error output, shortened, is the error.
pub(crate) fn output_within(
    mut command: std::process::Command,
    what: &str,
    limit: Duration,
) -> Result<String> {
    // Files, not pipes: a chatty command cannot fill one and hang.
    let scratch = |name: &str| -> Result<(PathBuf, fs::File)> {
        let path = temp_sibling(&std::env::temp_dir().join(format!("factory-run-{name}")));
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt as _;
            options.mode(0o600);
        }
        let file = options.open(&path)?;
        Ok((path, file))
    };
    let (out_path, out) = scratch("out")?;
    let (err_path, err) = scratch("err")?;
    let read = |path: &Path| {
        let text = String::from_utf8_lossy(&fs::read(path).unwrap_or_default())
            .trim()
            .to_string();
        let _ = fs::remove_file(path);
        text
    };
    let started = Instant::now();
    let spawned = command
        .stdin(std::process::Stdio::null())
        .stdout(out)
        .stderr(err)
        .spawn();
    let mut child = match spawned {
        Ok(child) => child,
        Err(error) => {
            read(&out_path);
            read(&err_path);
            return Err(error).with_context(|| format!("run {what}"));
        }
    };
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
        Some(_) => Err(anyhow!("{what}: {}", truncate_chars(&err, 600))),
        None => Err(anyhow!("{what} took longer than {} s", limit.as_secs())),
    }
}

pub fn hostname() -> String {
    if let Ok(value) = std::env::var("FACTORY_HOST") {
        if !value.trim().is_empty() {
            return value.trim().to_string();
        }
    }
    if let Ok(value) = std::env::var("HOSTNAME") {
        if !value.trim().is_empty() {
            return value.trim().to_string();
        }
    }
    if let Ok(value) = fs::read_to_string("/etc/hostname") {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    if let Ok(output) = Command::new("hostname").output() {
        if output.status.success() {
            let trimmed = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !trimmed.is_empty() {
                return trimmed;
            }
        }
    }
    "localhost".to_string()
}

pub fn shell_quote(value: &str) -> String {
    if !value.is_empty()
        && value.chars().all(|ch| {
            ch.is_ascii_alphanumeric()
                || matches!(
                    ch,
                    '_' | '@' | '%' | '+' | '=' | ':' | ',' | '.' | '/' | '-'
                )
        })
    {
        return value.to_string();
    }
    format!("'{}'", value.replace('\'', "'\\''"))
}

pub fn sanitize_id(value: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in value.chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_alphanumeric() {
            out.push(lower);
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

pub fn is_safe_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-')
        && !value.starts_with('-')
        && !value.ends_with('-')
}

pub fn normalize_ticket_id(value: &str) -> String {
    let lowered = value.trim().to_ascii_lowercase().replace('_', "-");
    let mut out = String::new();
    let mut last_dash = false;
    for ch in lowered.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

pub fn hash_str(value: &str) -> String {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

pub fn git_root(start: &Path) -> Option<PathBuf> {
    let output = Command::new("git")
        .arg("-C")
        .arg(start)
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(PathBuf::from(text))
    }
}

pub fn truncate_chars(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        value.to_string()
    } else {
        value.chars().take(max).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lock_excludes_until_released_and_leftover_files_do_not_block() {
        let dir = std::env::temp_dir().join(format!(
            "sdlc-factory-util-lock-{}-{}",
            std::process::id(),
            now_iso().replace(':', "-")
        ));
        let path = dir.join("x.lock");
        // A file left by a holder that died is not a lock.
        fs::create_dir_all(&dir).unwrap();
        fs::write(&path, "left behind").unwrap();
        let held = FileLock::acquire(&path, Duration::from_secs(1), "x").unwrap();
        let started = Instant::now();
        let second = FileLock::acquire(&path, Duration::from_millis(200), "x");
        assert!(second.is_err());
        assert!(started.elapsed() < Duration::from_secs(2));
        drop(held);
        assert!(FileLock::acquire(&path, Duration::from_millis(200), "x").is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn a_parent_is_followed_as_the_file_system_follows_it() {
        let dir =
            std::env::temp_dir().join(format!("sdlc-factory-util-path-{}", std::process::id()));
        fs::create_dir_all(dir.join("deep/inner")).unwrap();
        let dir = fs::canonicalize(&dir).unwrap();
        std::os::unix::fs::symlink(dir.join("deep/inner"), dir.join("link")).unwrap();

        assert_eq!(
            follow_parents(&dir.join("link/../home")),
            dir.join("deep/home")
        );
        assert_eq!(
            follow_parents(&dir.join("absent/../home")),
            dir.join("home")
        );
        // Without `..` the name stays as it was given.
        assert_eq!(
            follow_parents(&dir.join("link/home")),
            dir.join("link/home")
        );
        fs::remove_dir_all(&dir).unwrap();
    }
}
