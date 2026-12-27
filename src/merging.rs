//! Which merges need a person: what they chose for a project, or what the
//! project's file says without a choice.
//!
//! The choice is kept in the factory's home, where no branch, checkout, or
//! merged file changes it. Whatever cannot be read asks a person first.

use crate::state::{self, emit_event, FactoryPaths, InstanceState, NewEvent};
use crate::util::{now_iso, read_json, write_json};
use crate::{branch, gate, tickets, update};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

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
    let file = crate::sdlc::CONFIG_RELATIVE;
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
    let base = crate::sdlc::known_base(repo);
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

/// Record what a person chose: `ask`, `proven`, or `file` (no choice).
pub fn choose(paths: &FactoryPaths, project: &str, to: &str) -> Result<()> {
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
        let own = crate::sdlc::trusted_base(repo)
            .and_then(|base| branch::base_head(repo, &base).context("read the base branch"))
            .and_then(|head| update::is_source(repo, &head))
            .context("it cannot be told whether this is the factory's own repository")?;
        if own {
            bail!("{OWN}");
        }
    }
    let path = choice_path(paths, project);
    let before = choice(paths, project);
    if before
        .as_ref()
        .is_ok_and(|before| before.as_ref().map(|choice| choice.to) == to)
    {
        return Ok(());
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
    )
}
