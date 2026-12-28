//! Which harness, model, and effort each role uses: a person's settings on
//! top of the team spec, for every project or for one.
//!
//! A role's setting replaces the spec's values as a whole, so a model never
//! ends up on the other harness. The project's own setting wins over the one
//! for every project.

use crate::specs::{self, LoadedFactory, EFFORT_LEVELS};
use crate::state::{self, emit_event, FactoryPaths, InstanceState, NewEvent};
use crate::util::{read_json, write_json, FileLock};
use crate::{agent, runs, supervise, tickets};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const HARNESSES: &[&str] = &["claude-code", "codex"];
const MAX_CAPACITY: u32 = 10;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoleSetting {
    pub harness: String,
    /// `None`: the harness's own default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// For a second try (per-run seats). `None`: as the first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_effort: Option<String>,
    /// For a run that `harness` cannot do (per-run seats).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback: Option<FallbackSetting>,
    /// Runs at once (per-run seats).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capacity: Option<u32>,
}

/// One more harness, with its own model and effort.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FallbackSetting {
    pub harness: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
}

type Roles = BTreeMap<String, RoleSetting>;

/// `$FACTORY_HOME/agents.json`
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub defaults: Roles,
    pub projects: BTreeMap<String, Roles>,
}

fn settings_path(paths: &FactoryPaths) -> PathBuf {
    paths.home.join("agents.json")
}

/// A file that cannot be read is an error: no agent starts on another model
/// than the one a person chose.
pub fn load(paths: &FactoryPaths) -> Result<Settings> {
    let path = settings_path(paths);
    if !path.try_exists()? {
        return Ok(Settings::default());
    }
    read_json(&path)
}

fn tidy(setting: &mut RoleSetting) {
    let fallback = setting.fallback.as_mut();
    for value in [
        &mut setting.model,
        &mut setting.effort,
        &mut setting.retry_model,
        &mut setting.retry_effort,
    ]
    .into_iter()
    .chain(
        fallback
            .into_iter()
            .flat_map(|fallback| [&mut fallback.model, &mut fallback.effort]),
    ) {
        *value = value
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string);
    }
}

/// A model name that could be one of `harness`.
fn check_model(role: &str, harness: &str, model: &str) -> Result<()> {
    let plain = model.len() <= 100
        && model.starts_with(|ch: char| ch.is_ascii_alphanumeric())
        && model.chars().all(|ch| {
            ch.is_ascii_alphanumeric()
                || matches!(ch, '-' | '_' | '.' | ':' | '/' | '[' | ']' | '@')
        });
    if !plain {
        bail!("{role}: '{model}' is not a model name");
    }
    if harness == "codex" && model.to_ascii_lowercase().starts_with("claude")
        || harness == "claude-code" && model.to_ascii_lowercase().starts_with("gpt")
    {
        bail!("{role}: {model} does not run in {harness}");
    }
    Ok(())
}

fn check(role: &str, setting: &RoleSetting) -> Result<()> {
    if !HARNESSES.contains(&setting.harness.as_str()) {
        bail!("{role}: the harness is claude-code or codex");
    }
    for model in [&setting.model, &setting.retry_model].into_iter().flatten() {
        check_model(role, &setting.harness, model)?;
    }
    if let Some(fallback) = &setting.fallback {
        if !HARNESSES.contains(&fallback.harness.as_str()) {
            bail!("{role}: the harness of the fallback is claude-code or codex");
        }
        if fallback.harness == setting.harness {
            bail!(
                "{role}: the fallback must use the other harness, not {} again",
                setting.harness
            );
        }
        if let Some(model) = &fallback.model {
            check_model(role, &fallback.harness, model)?;
        }
    }
    let fallback_effort = setting.fallback.as_ref().map(|fallback| &fallback.effort);
    for effort in [&setting.effort, &setting.retry_effort]
        .into_iter()
        .chain(fallback_effort)
        .flatten()
    {
        if !EFFORT_LEVELS.contains(&effort.as_str()) {
            bail!("{role}: effort is one of {}", EFFORT_LEVELS.join(", "));
        }
    }
    if setting
        .capacity
        .is_some_and(|count| !(1..=MAX_CAPACITY).contains(&count))
    {
        bail!("{role}: 1 to {MAX_CAPACITY} at once");
    }
    Ok(())
}

impl Settings {
    /// The setting that decides a role in a project, and where it is from.
    fn of(&self, project: &str, role: &str) -> Option<(&RoleSetting, &'static str)> {
        self.projects
            .get(project)
            .and_then(|roles| roles.get(role))
            .map(|setting| (setting, "project"))
            .or_else(|| self.defaults.get(role).map(|setting| (setting, "default")))
    }

    /// Put the settings on a loaded team spec, before it is validated.
    pub fn overlay(&self, project: &str, factory: &mut LoadedFactory) {
        for member in factory
            .spec
            .pods
            .iter_mut()
            .flat_map(|pod| pod.members.iter_mut())
        {
            let Some((setting, _)) = self.of(project, &member.id) else {
                continue;
            };
            member.runtime = Some(setting.harness.clone());
            member.model = setting.model.clone();
            member.effort = setting.effort.clone();
            if member.per_run() {
                member.retry_model = setting.retry_model.clone();
                member.retry_effort = setting.retry_effort.clone();
                member.fallback = setting.fallback.clone().map(|fallback| specs::Fallback {
                    runtime: fallback.harness,
                    model: fallback.model,
                    effort: fallback.effort,
                });
                member.capacity = setting.capacity;
            }
        }
    }
}

/// A project's team as its agents would start now, or why it cannot.
fn resolved(
    paths: &FactoryPaths,
    settings: &Settings,
    state: &InstanceState,
) -> Result<LoadedFactory> {
    let mut factory = specs::load_factory_spec(Some(&state.spec_ref), paths)?;
    factory.read_agents_from(Path::new(&state.cwd))?;
    settings.overlay(&state.name, &mut factory);
    // The usual mistake, in words for the page; the spec rule stays the guard.
    let harness = |role: &str| {
        factory
            .spec
            .pods
            .iter()
            .flat_map(|pod| &pod.members)
            .find(|member| member.id == role)
            .and_then(|member| member.runtime.clone())
    };
    if let Some(author) = harness("build") {
        for judge in ["verify", "review"] {
            if harness(judge).as_ref() == Some(&author) {
                bail!(
                    "in {}, build and {judge} would both use {author}; whoever checks the work must use a different harness from the one that built it",
                    state.name
                );
            }
        }
    }
    let errors = specs::validate_factory(&factory, paths);
    if !errors.is_empty() {
        bail!("{}: {}", state.name, errors.join("; "));
    }
    Ok(factory)
}

/// Bring a project's record in line with the settings. A seat whose session
/// is live keeps what that session runs on; it is brought in line when it
/// next starts. Returns those seats.
pub(crate) fn refresh(
    paths: &FactoryPaths,
    settings: &Settings,
    state: &mut InstanceState,
) -> Result<Vec<String>> {
    let factory = resolved(paths, settings, state)?;
    let instance = state.name.clone();
    // The launch posture was decided at `up`; settings do not change it.
    let yolo_off = state.seats.iter().any(|seat| {
        seat.policy.as_deref() == Some("default")
            && seat.run_template.as_ref().is_some_and(|run| !run.yolo)
    });
    let posture = if yolo_off {
        Some("0".to_string())
    } else {
        std::env::var("FACTORY_YOLO").ok()
    };
    let mut waiting = Vec::new();
    for wanted in specs::resolve_all_seats(&factory, paths)? {
        let address = wanted.address(&instance);
        let Some(seat) = state.seats.iter_mut().find(|seat| seat.address == address) else {
            continue;
        };
        if let Some(run) = &mut seat.run_template {
            *run = agent::RunTemplate {
                yolo: run.yolo,
                ..agent::run_template(&wanted)?
            };
            supervise::unname_harness(&Path::new(&state.cwd).join(&seat.startup_path));
        } else {
            let changed = seat.runtime != wanted.runtime || seat.model != wanted.member.model;
            let plan = agent::build_launch_plan_with_env(
                &wanted,
                &instance,
                &seat.startup_path,
                posture.as_deref(),
            )?;
            let changed = changed
                || seat
                    .launch
                    .as_ref()
                    .is_some_and(|launch| *launch != plan.shell_command);
            // A seat without a launch command starts only at `up`.
            if seat.launch.is_none() || supervise::tmux_has_session(&seat.session) {
                if changed {
                    waiting.push(address);
                }
                continue;
            }
            seat.launch = Some(plan.shell_command);
        }
        seat.runtime = wanted.runtime.clone();
        seat.model = wanted.member.model.clone();
        seat.effort = wanted.member.effort.clone();
    }
    Ok(waiting)
}

/// The harnesses each judge can use.
type Judges = BTreeMap<String, Vec<String>>;

fn judges(paths: &FactoryPaths, settings: &Settings, state: &InstanceState) -> Result<Judges> {
    let factory = resolved(paths, settings, state)?;
    Ok(specs::resolve_all_seats(&factory, paths)?
        .into_iter()
        .filter(|seat| matches!(seat.member.id.as_str(), "verify" | "review"))
        .map(|seat| {
            let per_run = seat.member.per_run();
            let fallback = seat.member.fallback.filter(|_| per_run);
            let fallback = fallback.map(|fallback| specs::normalize_runtime(&fallback.runtime));
            let harnesses = std::iter::once(seat.runtime).chain(fallback).collect();
            (seat.member.id, harnesses)
        })
        .collect())
}

/// The same from the project's record: what its judges run on now.
fn judges_on_record(state: &InstanceState) -> Judges {
    let judge = |seat: &&state::SeatState| matches!(seat.member.as_str(), "verify" | "review");
    let harnesses = |seat: &state::SeatState| match &seat.run_template {
        Some(run) => {
            let fallback = run.fallback.as_ref().map(|other| other.runtime.clone());
            std::iter::once(run.runtime.clone())
                .chain(fallback)
                .collect()
        }
        None => vec![seat.runtime.clone()],
    };
    let seats = state.seats.iter().filter(judge);
    seats
        .map(|seat| (seat.member.clone(), harnesses(seat)))
        .collect()
}

/// Work already built that only its own model family could judge after this
/// change: that verdict could never count. A judge that had no other harness
/// before loses nothing, so it stands in the way of no change.
fn judged_by_its_author(
    paths: &FactoryPaths,
    before: &Settings,
    settings: &Settings,
    state: &InstanceState,
) -> Result<()> {
    let after = judges(paths, settings, state)?;
    let before = judges(paths, before, state).unwrap_or_else(|_| judges_on_record(state));
    for ticket in tickets::list_tickets(paths, &state.name)?
        .iter()
        .filter(|ticket| !matches!(ticket.state.as_str(), "done" | "wontfix"))
    {
        // Any harness may have built it when the records do not say which.
        let (built, unknown) = match runs::builder(paths, &state.name, &ticket.id) {
            Ok(None) => continue,
            Ok(Some((built, _))) => (vec![built], None),
            Err(why) => (
                HARNESSES.iter().map(|name| name.to_string()).collect(),
                Some(why),
            ),
        };
        for built in &built {
            let may = |harnesses: &Vec<String>| harnesses.iter().any(|harness| harness != built);
            for (role, harnesses) in &after {
                if may(harnesses) || !before.get(role).is_some_and(may) {
                    continue;
                }
                let (ticket, project) = (ticket.reference(), &state.name);
                match &unknown {
                    None => bail!("{ticket} in {project} was built with {built}, which would now also {role} it; finish or cancel it first"),
                    Some(why) => bail!("{ticket} in {project} may lose the only harness that can {role} it: {why}; repair or restore that record, or finish or cancel the ticket first"),
                }
            }
        }
    }
    Ok(())
}

/// Save a person's settings for a project, or for every project, and bring
/// the running ones in line. `None` removes a role's setting. All or nothing.
/// Returns the seats that change when they next start.
pub fn change(
    paths: &FactoryPaths,
    project: Option<&str>,
    roles: BTreeMap<String, Option<RoleSetting>>,
) -> Result<Vec<String>> {
    std::fs::create_dir_all(paths.state_dir())?;
    let _lock = FileLock::acquire(
        &paths.state_dir().join("agents.lock"),
        Duration::from_secs(10),
        "the agent settings",
    )?;
    let before = load(paths)?;
    let mut settings = before.clone();
    let kept = match project {
        Some(project) => settings.projects.entry(project.to_string()).or_default(),
        None => &mut settings.defaults,
    };
    for (role, setting) in roles {
        if !crate::util::is_safe_name(&role) {
            bail!("unknown role");
        }
        match setting {
            Some(mut setting) => {
                tidy(&mut setting);
                check(&role, &setting)?;
                kept.insert(role, setting);
            }
            None => {
                kept.remove(&role);
            }
        }
    }
    settings.projects.retain(|_, roles| !roles.is_empty());
    let affected: Vec<InstanceState> = state::list_instances(paths)?
        .into_iter()
        .filter(|state| project.is_none_or(|project| state.name == project))
        .collect();
    // Every lock first, then every check, then the changes.
    let mut locks = Vec::new();
    for state in &affected {
        locks.push(state::lock_lifecycle(paths, &state.name)?);
        judged_by_its_author(paths, &before, &settings, state)?;
    }
    write_json(&settings_path(paths), &settings)?;
    let mut waiting = Vec::new();
    for state in &affected {
        // Reservations read the record under this lock.
        let _queue = crate::queue::lock_queue(paths, &state.name)?;
        let mut state = state::load_instance(paths, &state.name)?;
        waiting.extend(refresh(paths, &settings, &mut state)?);
        state::save_instance(paths, &state)?;
    }
    emit_event(
        paths,
        NewEvent {
            event: "agents-changed",
            instance: project,
            message: &format!(
                "agent settings changed for {}",
                project.unwrap_or("every project")
            ),
            ..NewEvent::default()
        },
    )?;
    Ok(waiting)
}

/// Model names to suggest. Any other name the harness knows can be typed.
fn known_models() -> Value {
    let codex = std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| crate::util::home_dir().ok().map(|home| home.join(".codex")))
        .and_then(|dir| read_json::<Value>(&dir.join("models_cache.json")).ok())
        .and_then(|cache| {
            let listed = cache.get("models")?.as_array()?.iter();
            Some(
                listed
                    .filter(|model| model["visibility"] == "list")
                    .filter_map(|model| model["slug"].as_str().map(str::to_string))
                    .collect::<Vec<_>>(),
            )
        })
        .unwrap_or_default();
    json!({"claude-code": ["fable", "opus", "sonnet", "haiku"], "codex": codex})
}

/// Everything the settings page shows.
pub fn view(paths: &FactoryPaths) -> Result<Value> {
    let settings = load(paths)?;
    let mut projects = serde_json::Map::new();
    for state in state::list_instances(paths)? {
        let roles = match resolved(paths, &settings, &state)
            .and_then(|factory| specs::resolve_all_seats(&factory, paths))
        {
            Ok(seats) => seats
                .iter()
                .map(|seat| {
                    let member = &seat.member;
                    json!({
                        "role": member.id,
                        "about": seat.agent.spec.description,
                        "per_run": member.per_run(),
                        "from": settings.of(&state.name, &member.id).map_or("team", |(_, from)| from),
                        "setting": RoleSetting {
                            harness: seat.runtime.clone(),
                            model: member.model.clone(),
                            effort: member.effort.clone(),
                            retry_model: member.retry_model.clone(),
                            retry_effort: member.retry_effort.clone(),
                            fallback: member.fallback.clone().map(|fallback| FallbackSetting {
                                harness: specs::normalize_runtime(&fallback.runtime),
                                model: fallback.model,
                                effort: fallback.effort,
                            }),
                            capacity: member.capacity,
                        },
                    })
                })
                .collect::<Vec<_>>(),
            Err(error) => {
                projects.insert(state.name, json!({"error": format!("{error:#}")}));
                continue;
            }
        };
        projects.insert(state.name, json!({"team": state.spec_name, "roles": roles}));
    }
    Ok(json!({
        "defaults": settings.defaults,
        "projects": projects,
        "models": known_models(),
        "efforts": EFFORT_LEVELS,
        "max_at_once": MAX_CAPACITY,
    }))
}

/// `load_factory_spec` with a project's settings on it, for `factory up`.
pub fn load_team(
    paths: &FactoryPaths,
    spec: Option<&str>,
    name: Option<&str>,
) -> Result<LoadedFactory> {
    let mut factory = specs::load_factory_spec(spec, paths)?;
    let project = name.unwrap_or(&factory.spec.name).to_string();
    load(paths)
        .context("read the agent settings")?
        .overlay(&project, &mut factory);
    Ok(factory)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setting(harness: &str, model: &str) -> RoleSetting {
        RoleSetting {
            harness: harness.to_string(),
            model: Some(model.to_string()),
            ..RoleSetting::default()
        }
    }

    #[test]
    fn a_setting_replaces_the_role_and_the_project_wins() {
        let paths = FactoryPaths::with_home("/nonexistent-factory-home");
        let mut settings = Settings::default();
        settings
            .defaults
            .insert("build".to_string(), setting("claude-code", "opus"));
        settings.projects.insert(
            "shop".to_string(),
            BTreeMap::from([("build".to_string(), setting("claude-code", "haiku"))]),
        );
        let build = |project: &str| {
            let mut factory = specs::load_factory_spec(None, &paths).unwrap();
            settings.overlay(project, &mut factory);
            assert!(specs::validate_factory(&factory, &paths).is_empty());
            specs::resolve_all_seats(&factory, &paths)
                .unwrap()
                .into_iter()
                .find(|seat| seat.member.id == "build")
                .unwrap()
                .member
        };
        assert_eq!(build("shop").model.as_deref(), Some("haiku"));
        assert_eq!(build("other").model.as_deref(), Some("opus"));
        // The spec's retry effort is not mixed into a person's setting.
        assert_eq!(build("other").retry_effort, None);
        assert_eq!(build("other").fallback, None);

        // A fallback goes to a per-run role, and to no other.
        let with_fallback = RoleSetting {
            retry_model: Some("opus".to_string()),
            fallback: Some(fallback("codex", "gpt-6-astra")),
            ..setting("claude-code", "haiku")
        };
        for role in ["build", "lead"] {
            settings
                .defaults
                .insert(role.to_string(), with_fallback.clone());
        }
        let mut factory = specs::load_factory_spec(None, &paths).unwrap();
        settings.overlay("other", &mut factory);
        assert!(specs::validate_factory(&factory, &paths).is_empty());
        let seats = specs::resolve_all_seats(&factory, &paths).unwrap();
        let of = |role: &str| seats.iter().find(|seat| seat.member.id == role).unwrap();
        assert_eq!(of("lead").member.fallback, None);
        let template = agent::run_template(of("build")).unwrap();
        assert_eq!(template.retry_model.as_deref(), Some("opus"));
        let kept = template.fallback.unwrap();
        assert_eq!(
            (kept.runtime.as_str(), kept.model.as_deref()),
            ("codex", Some("gpt-6-astra"))
        );

        // A setting without one removes the spec's.
        settings
            .defaults
            .insert("build".to_string(), setting("claude-code", "haiku"));
        settings.overlay("other", &mut factory);
        assert!(factory
            .spec
            .pods
            .iter()
            .flat_map(|pod| &pod.members)
            .all(|member| member.fallback.is_none()));
    }

    fn fallback(harness: &str, model: &str) -> FallbackSetting {
        FallbackSetting {
            harness: harness.to_string(),
            model: Some(model.to_string()),
            effort: None,
        }
    }

    #[test]
    fn odd_settings_are_refused() {
        let ok = setting("codex", "gpt-6-astra");
        assert!(check("build", &ok).is_ok());
        let with = |fallback: FallbackSetting| RoleSetting {
            fallback: Some(fallback),
            ..setting("codex", "gpt-6-astra")
        };
        assert!(check("build", &with(fallback("claude-code", "opus"))).is_ok());
        for bad in [
            setting("cursor", "x"),
            setting("codex", "--config"),
            setting("codex", "a b"),
            setting("codex", "claude-opus-5-6"),
            setting("claude-code", "gpt-6-astra"),
            RoleSetting {
                effort: Some("huge".to_string()),
                ..ok.clone()
            },
            RoleSetting {
                capacity: Some(0),
                ..ok.clone()
            },
            with(fallback("codex", "gpt-6-astra")),
            with(fallback("cursor", "x")),
            with(fallback("claude-code", "--model")),
            with(fallback("claude-code", "gpt-6-astra")),
            with(FallbackSetting {
                effort: Some("huge".to_string()),
                ..fallback("claude-code", "opus")
            }),
        ] {
            let why = check("build", &bad).unwrap_err().to_string();
            assert!(why.starts_with("build: "), "{why}: {bad:?}");
        }
        // Blank is left out, and an unknown field is an error.
        let mut blank = with(fallback("claude-code", " "));
        tidy(&mut blank);
        assert_eq!(blank.fallback.unwrap().model, None);
        let read = |text: &str| serde_json::from_str::<RoleSetting>(text);
        assert!(read(
            r#"{"harness":"codex","retry_effort":"high","fallback":{"harness":"claude-code"}}"#
        )
        .is_ok());
        assert!(
            read(r#"{"harness":"codex","fallback":{"harness":"claude-code","capacity":2}}"#)
                .is_err()
        );
    }

    /// A project on the starter team, with one ticket built on `built`.
    fn project(tag: &str, built: &str) -> FactoryPaths {
        let home = std::env::temp_dir().join(format!(
            "sdlc-factory-team-{tag}-{}-{}",
            std::process::id(),
            crate::util::now_iso().replace(':', "-")
        ));
        let paths = FactoryPaths::with_home(&home);
        let now = crate::util::now_iso();
        let factory = specs::load_factory_spec(None, &paths).unwrap();
        let seats: Vec<Value> = specs::resolve_all_seats(&factory, &paths)
            .unwrap()
            .iter()
            .map(|seat| {
                json!({
                    "address": seat.address("demo"), "pod": seat.pod, "member": seat.member.id,
                    "role": seat.member.id, "runtime": seat.runtime, "cwd": ".",
                    "session": "none", "startup_path": format!("{}.md", seat.member.id),
                    "status": "per-run",
                    "run_template": seat.member.per_run()
                        .then(|| agent::run_template(seat).unwrap()),
                })
            })
            .collect();
        let write = |path: PathBuf, value: Value| write_json(&path, &value).unwrap();
        write(
            paths.instance_file("demo"),
            json!({
                "name": "demo", "spec_name": "sdlc-factory", "spec_ref": "builtin:sdlc-factory",
                "cwd": home, "host": "test", "created_at": now, "updated_at": now,
                "status": "running", "seats": seats,
            }),
        );
        write(
            paths.tickets_dir("demo").join("t-1.json"),
            json!({
                "id": "t-1", "title": "x", "state": "in-progress", "repo": home,
                "created_at": now, "updated_at": now,
            }),
        );
        write(
            runs::runs_dir(&paths, "demo").join("q-0001-r1.json"),
            json!({
                "id": "q-0001-r1", "item": "q-0001", "ticket": "t-1", "phase": "build",
                "seat": "delivery-build@demo", "runtime": built, "outcome": "done",
                "started_at": now, "heartbeat_at": now, "ended_at": now,
            }),
        );
        paths
    }

    fn save(paths: &FactoryPaths, roles: &[(&str, RoleSetting)]) -> Result<Vec<String>> {
        let roles = roles
            .iter()
            .map(|(role, setting)| (role.to_string(), Some(setting.clone())))
            .collect();
        change(paths, Some("demo"), roles)
    }

    fn with(setting: RoleSetting, harness: &str) -> RoleSetting {
        RoleSetting {
            fallback: Some(FallbackSetting {
                harness: harness.to_string(),
                ..FallbackSetting::default()
            }),
            ..setting
        }
    }

    #[test]
    fn a_change_may_not_take_the_last_judge_from_built_work() {
        let paths = project("last-judge", "claude-code");
        let (claude, codex) = (
            setting("claude-code", "opus"),
            setting("codex", "gpt-6-astra"),
        );
        let swapped = |verify: RoleSetting, review: RoleSetting| {
            [
                ("build", codex.clone()),
                ("verify", verify),
                ("review", review),
            ]
        };
        // The code was built on Claude Code, which would now judge it.
        let why = save(&paths, &swapped(claude.clone(), claude.clone()))
            .unwrap_err()
            .to_string();
        assert!(
            why.contains("T-1 in demo was built with claude-code, which would now also"),
            "{why}"
        );
        assert!(load(&paths).unwrap().projects.is_empty(), "nothing saved");
        // One judge without a fallback is enough to refuse.
        let other = with(claude.clone(), "codex");
        assert!(save(&paths, &swapped(other.clone(), claude.clone())).is_err());
        save(&paths, &swapped(other.clone(), other.clone())).unwrap();
        // The record is in line, so the next run can use it.
        let state = state::load_instance(&paths, "demo").unwrap();
        let verify = state
            .seats
            .iter()
            .find(|seat| seat.role == "verify")
            .unwrap();
        let template = verify.run_template.as_ref().unwrap();
        assert_eq!(template.fallback.as_ref().unwrap().runtime, "codex");
        // Taking that fallback away again is refused.
        assert!(save(&paths, &[("review", claude)]).is_err());
        // Work that is over does not count.
        let mut ticket = tickets::load_ticket(&paths, "demo", "t-1").unwrap();
        ticket.state = "done".to_string();
        tickets::save_ticket(&paths, "demo", &ticket).unwrap();
        save(&paths, &[("review", setting("claude-code", "opus"))]).unwrap();
    }

    #[test]
    fn a_ticket_nobody_could_judge_blocks_no_change() {
        // A build on its fallback, with judges that have none.
        let paths = project("no-judge", "codex");
        save(&paths, &[("plan", setting("claude-code", "haiku"))]).unwrap();
        let repaired = with(setting("codex", "gpt-6-astra"), "claude-code");
        save(&paths, &[("verify", repaired.clone())]).unwrap();
        save(&paths, &[("review", repaired)]).unwrap();
        // Now they can, and that may not be taken away.
        assert!(save(&paths, &[("verify", setting("codex", "gpt-6-astra"))]).is_err());
    }

    #[test]
    fn no_harness_is_taken_from_a_judge_while_the_builder_is_not_known() {
        let paths = project("unknown-builder", "claude-code");
        let record = runs::runs_dir(&paths, "demo").join("q-0001-r1.json");
        std::fs::write(&record, "{").unwrap();
        // Another model leaves the judges what they have.
        save(&paths, &[("verify", setting("codex", "gpt-6-astra"))]).unwrap();
        let more = with(setting("codex", "gpt-6-astra"), "claude-code");
        save(&paths, &[("verify", more)]).unwrap();
        // Either harness may be the only one that can judge.
        let why = save(&paths, &[("verify", setting("codex", "gpt-6-astra"))])
            .unwrap_err()
            .to_string();
        assert!(
            why.contains("the record of run q-0001-r1 cannot be read"),
            "{why}"
        );
        // A harness the factory does not have says as little.
        let mut run = runs::Run {
            id: "q-0001-r1".to_string(),
            ticket: Some("t-1".to_string()),
            phase: Some("build".to_string()),
            runtime: Some(String::new()),
            ..runs::Run::default()
        };
        let mut refused = || {
            runs::save(&paths, "demo", &run).unwrap();
            run.runtime = Some("claude-code".to_string());
            save(&paths, &[("verify", setting("codex", "gpt-6-astra"))]).err()
        };
        let why = refused().unwrap().to_string();
        assert!(why.contains("names an unknown harness"), "{why}");
        assert!(refused().is_none());
    }

    #[test]
    fn settings_that_do_not_resolve_are_compared_by_the_record() {
        let paths = project("record", "claude-code");
        std::fs::create_dir_all(&paths.home).unwrap();
        // Written by hand: build and its judges on one harness.
        let broken = Settings {
            defaults: BTreeMap::from([("build".to_string(), setting("codex", "x"))]),
            ..Settings::default()
        };
        write_json(&settings_path(&paths), &broken).unwrap();
        let claude = setting("claude-code", "opus");
        let judges = [("verify", claude.clone()), ("review", claude)];
        assert!(save(&paths, &judges).is_err(), "codex judges it on record");
    }

    #[test]
    fn a_change_takes_the_harness_out_of_a_running_projects_startup_file() {
        let paths = project("startup", "claude-code");
        let file = paths.home.join("build.md");
        std::fs::write(&file, "# Seat\n- Runtime: x\n\n## Skills\n").unwrap();
        save(
            &paths,
            &[("build", with(setting("claude-code", "opus"), "codex"))],
        )
        .unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text, "# Seat\n\n## Skills\n");
    }
}
