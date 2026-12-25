//! The machines a person named (`$FACTORY_HOME/machines.json`) and the check
//! of each over the system's `ssh`.

use crate::state::FactoryPaths;
use crate::tickets;
use crate::util::{self, FileLock};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MachineFile {
    machines: BTreeMap<String, Entry>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    destination: String,
}

/// One machine as listed. A hand-edited entry that breaks the rules carries
/// the reason and never its destination.
#[derive(Debug, Clone, Serialize)]
pub struct Machine {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub destination: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
}

fn list_file(paths: &FactoryPaths) -> PathBuf {
    paths.home.join("machines.json")
}

fn load(paths: &FactoryPaths) -> Result<MachineFile> {
    let path = list_file(paths);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(MachineFile::default())
        }
        Err(error) => return Err(error).with_context(|| format!("read {}", path.display())),
    };
    // The parser's own message can quote the file, and so a password in it.
    serde_json::from_str(&text).or_else(|error| {
        bail!(
            "{} is not a machine list (line {}, column {}); it is left as it is",
            path.display(),
            error.line(),
            error.column()
        )
    })
}

/// What a destination must be before it is stored or handed to `ssh`. The
/// reason never repeats the destination.
fn valid_destination(destination: &str) -> Result<(), &'static str> {
    if destination.is_empty() {
        return Err("the destination is empty");
    }
    if destination.starts_with('-') {
        return Err("a destination cannot start with '-'");
    }
    if destination
        .chars()
        .any(|ch| ch.is_whitespace() || ch.is_control())
    {
        return Err("a destination cannot hold white space or control characters");
    }
    let uri = destination.strip_prefix("ssh://");
    if let Some((user, _)) = uri.unwrap_or(destination).rsplit_once('@') {
        // `ssh` decodes the user of an ssh:// address, so %3A is a ':' too.
        if user.contains(':') || (uri.is_some() && user.to_ascii_lowercase().contains("%3a")) {
            return Err("a destination cannot carry a password; use key login");
        }
    }
    Ok(())
}

fn described(name: &str, entry: &Entry) -> Machine {
    let problem = if util::is_safe_name(name) {
        valid_destination(&entry.destination).err()
    } else {
        Some("not a safe name")
    };
    Machine {
        name: name.escape_default().to_string(),
        destination: problem.is_none().then(|| entry.destination.clone()),
        refused: problem.map(str::to_string),
    }
}

/// Every machine, sorted by name.
pub fn list(paths: &FactoryPaths) -> Result<Vec<Machine>> {
    Ok(load(paths)?
        .machines
        .iter()
        .map(|(name, entry)| described(name, entry))
        .collect())
}

fn for_a_person() -> Result<()> {
    if tickets::by_an_agent() {
        bail!("machines are added and removed by a person; an agent can list and check them");
    }
    Ok(())
}

fn change<T>(paths: &FactoryPaths, edit: impl FnOnce(&mut MachineFile) -> Result<T>) -> Result<T> {
    for_a_person()?;
    let _lock = FileLock::acquire(
        &paths.home.join("machines.json.lock"),
        Duration::from_secs(10),
        "the machine list",
    )?;
    let mut file = load(paths)?;
    let result = edit(&mut file)?;
    util::write_json(&list_file(paths), &file)?;
    Ok(result)
}

pub fn add(paths: &FactoryPaths, name: &str, destination: &str) -> Result<()> {
    change(paths, |file| {
        // Not echoed: swapped arguments would put a destination here.
        if !util::is_safe_name(name) {
            bail!("a machine name holds lower-case letters, digits, and inner dashes only");
        }
        if let Err(reason) = valid_destination(destination) {
            bail!("{reason}");
        }
        if file.machines.contains_key(name) {
            bail!("machine '{name}' is already in the list");
        }
        let destination = destination.to_string();
        file.machines
            .insert(name.to_string(), Entry { destination });
        Ok(())
    })
}

fn unknown(name: &str) -> anyhow::Error {
    if util::is_safe_name(name) {
        anyhow::anyhow!("no machine '{name}'")
    } else {
        anyhow::anyhow!("no machine by that name")
    }
}

pub fn remove(paths: &FactoryPaths, name: &str) -> Result<()> {
    change(paths, |file| {
        file.machines.remove(name).ok_or_else(|| unknown(name))?;
        Ok(())
    })
}

/// The list as text.
pub fn render_list(machines: &[Machine]) -> String {
    if machines.is_empty() {
        return "no machines (add one with `factory machine add <name> <destination>`)\n".into();
    }
    let width = machines.iter().map(|m| m.name.len()).max().unwrap_or(0);
    machines
        .iter()
        .map(|machine| {
            let what = match (&machine.destination, &machine.refused) {
                (Some(destination), _) => destination.clone(),
                (None, reason) => format!("refused: {}", reason.as_deref().unwrap_or_default()),
            };
            format!("{:width$}  {what}\n", machine.name)
        })
        .collect()
}
