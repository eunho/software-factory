//! Keeps this computer out of what agents publish. A ticket's notes are
//! pushed with its branch, and the repository may be public, so git itself
//! takes out home folders, the computer's name, and the person's address when
//! an agent's session stages a file under a `t-<n>/` folder.
//!
//! It works through a git config of its own for agent sessions
//! (`GIT_CONFIG_GLOBAL`), which includes the person's: no repository's
//! config, attributes, or hooks are touched.

use crate::state::FactoryPaths;
use crate::util::{home_dir, shell_quote, write_text};
use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn output(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (output.status.success() && !text.is_empty()).then_some(text)
}

/// A value for a git config file.
fn quoted(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Write the git config for agent sessions and return its path.
pub fn git_config(paths: &FactoryPaths) -> Result<PathBuf> {
    let dir = paths.state_dir().join("git");
    let (config, attributes) = (dir.join("config"), dir.join("attributes"));
    let own = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .map_or_else(|| home_dir().map(|home| home.join(".config")), Ok)?
        .join("git");
    // One that is ours already comes from a seat's shell that started this.
    let chosen = std::env::var_os("GIT_CONFIG_GLOBAL")
        .map(PathBuf::from)
        .filter(|path| *path != config);
    let included = match &chosen {
        Some(path) => vec![path.clone()],
        None => vec![own.join("config"), home_dir()?.join(".gitconfig")],
    };
    // Only one global attributes file is read, so the person's comes along.
    let named = included.iter().rev().find_map(|file| {
        output(
            "git",
            &[
                "config",
                "--file",
                file.to_str()?,
                "--includes",
                "--type=path",
                "--get",
                "core.attributesFile",
            ],
        )
    });
    let theirs = named.map_or_else(|| own.join("attributes"), PathBuf::from);
    let mut rules = fs::read_to_string(theirs).unwrap_or_default();
    if !rules.is_empty() && !rules.ends_with('\n') {
        rules.push('\n');
    }
    rules.push_str("**/t-[0-9]*/** filter=factory-private\n");

    let program = std::env::current_exe().context("find the factory program")?;
    let mut text = String::from("# Written by SDLC Software Factory for agent sessions.\n");
    for file in &included {
        let file = quoted(&file.display().to_string());
        text.push_str(&format!("[include]\n\tpath = {file}\n"));
    }
    // `required` also asks for a way back, or no checkout works.
    text.push_str(&format!(
        "[core]\n\tattributesFile = {}\n[filter \"factory-private\"]\n\tclean = {}\n\tsmudge = cat\n\trequired = true\n",
        quoted(&attributes.display().to_string()),
        quoted(&format!("{} scrub", shell_quote(&program.display().to_string()))),
    ));
    for (path, text) in [(&attributes, &rules), (&config, &text)] {
        if fs::read_to_string(path).ok().as_ref() != Some(text) {
            write_text(path, text)?;
        }
    }
    Ok(config)
}

/// What a text must not name, and what stands in for it.
#[derive(Debug, Default)]
pub struct Private {
    folders: Vec<(String, &'static str)>,
    names: Vec<(String, &'static str)>,
}

impl Private {
    pub fn here() -> Self {
        let mut found = Self::default();
        let mut folder = |path: &Path, instead: &'static str| {
            let real = path.canonicalize().ok();
            for path in [Some(path.to_path_buf()), real].into_iter().flatten() {
                let text = path.display().to_string();
                let text = text.trim_end_matches('/');
                // `/` or one like `/tmp` says nothing about anyone.
                if text.matches('/').count() > 1 || text == "/root" {
                    found.folders.push((text.to_string(), instead));
                }
            }
        };
        if let Ok(home) = home_dir() {
            folder(&home, "~");
        }
        folder(&std::env::temp_dir(), "$TMPDIR");
        // The longest first: one may hold another.
        found
            .folders
            .sort_by_key(|(text, _)| std::cmp::Reverse(text.len()));
        found.folders.dedup();
        if let Some(host) = output("hostname", &[]) {
            let short = host.split('.').next().unwrap_or("").to_string();
            for name in [host, short] {
                // Not one that is also a plain word (`ubuntu`, `server`).
                let telling =
                    name.contains(|ch: char| matches!(ch, '.' | '-') || ch.is_ascii_digit());
                if telling && name.len() > 3 {
                    found.names.push((name, "this-computer"));
                }
            }
        }
        if let Some(email) = output("git", &["config", "user.email"]) {
            if email.contains('@') && !email.ends_with("@users.noreply.github.com") {
                found.names.push((email, "(email)"));
            }
        }
        found
    }

    /// The bytes without them. Anything that is not text is left as it is.
    pub fn scrub(&self, bytes: Vec<u8>) -> Vec<u8> {
        if bytes.contains(&0) {
            return bytes;
        }
        let mut text = match String::from_utf8(bytes) {
            Ok(text) => text,
            Err(other) => return other.into_bytes(),
        };
        for (what, instead) in &self.folders {
            text = replace(&text, what, instead, false);
        }
        for (what, instead) in &self.names {
            text = replace(&text, what, instead, true);
        }
        text.into_bytes()
    }
}

/// Replace `what` where it stands by itself, not as part of a longer name.
fn replace(text: &str, what: &str, instead: &str, is_name: bool) -> String {
    let joins = |ch: char| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_');
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (at, _) in text.match_indices(what) {
        let mut after = text[at + what.len()..].chars();
        let next = after.next();
        let longer = next.is_some_and(joins)
            // `mp.local.example` is another name; `mp.local.` ends a sentence.
            || (is_name && next == Some('.') && after.next().is_some_and(joins));
        let before = text[..at].chars().next_back();
        let within = is_name && before.is_some_and(|ch| joins(ch) || ch == '.');
        if longer || within {
            continue;
        }
        out.push_str(&text[last..at]);
        out.push_str(instead);
        last = at + what.len();
    }
    out.push_str(&text[last..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_names_this_computer_is_taken_out() {
        let private = Private {
            folders: vec![("/Users/ann".to_string(), "~")],
            names: vec![
                ("mp.local".to_string(), "this-computer"),
                ("ann@mail.example".to_string(), "(email)"),
            ],
        };
        let scrub = |text: &str| String::from_utf8(private.scrub(text.into())).unwrap();
        for (text, clean) in [
            ("$ /Users/ann/code/x init", "$ ~/code/x init"),
            ("file:///Users/ann", "file://~"),
            ("\"host\": \"mp.local\",", "\"host\": \"this-computer\","),
            ("ran on mp.local.", "ran on this-computer."),
            ("by Ann <ann@mail.example>", "by Ann <(email)>"),
            // Others' names, and ordinary words.
            ("/Users/anna/x", "/Users/anna/x"),
            ("amp.local mp.local.example", "amp.local mp.local.example"),
            ("joann@mail.example", "joann@mail.example"),
        ] {
            assert_eq!(scrub(text), clean);
            assert_eq!(scrub(clean), clean, "the same again");
        }
        for bytes in [b"\0/Users/ann/x".to_vec(), b"\xff/Users/ann/x".to_vec()] {
            assert_eq!(private.scrub(bytes.clone()), bytes);
        }
    }
}
