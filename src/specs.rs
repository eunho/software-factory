use crate::skills;
use crate::state::FactoryPaths;
use crate::util::{expand_tilde, is_safe_name};
use crate::yolo::LaunchPolicy;
use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

fn default_version() -> String {
    "0.2".to_string()
}

fn default_profile() -> String {
    "default".to_string()
}

fn default_cwd() -> String {
    ".".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactorySpec {
    #[serde(default = "default_version")]
    pub version: String,
    pub name: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub culture_file: Option<String>,
    #[serde(default)]
    pub pods: Vec<Pod>,
    #[serde(default)]
    pub edges: Vec<Edge>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pod {
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub members: Vec<Member>,
    #[serde(default)]
    pub edges: Vec<Edge>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Member {
    pub id: String,
    pub agent_ref: String,
    #[serde(default)]
    pub runtime: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default = "default_profile")]
    pub profile: String,
    #[serde(default = "default_cwd")]
    pub cwd: String,
    #[serde(default)]
    pub policy: Option<String>,
    #[serde(default)]
    pub guidance: Vec<String>,
    #[serde(default)]
    pub skills: Vec<String>,
    /// `seat` (default): one persistent session. `per-run`: the dispatcher
    /// starts a fresh session for each queue item and stops it afterwards.
    /// `on-demand`: one session, started when there is first work for it.
    #[serde(default)]
    pub execution: Option<String>,
    /// Per-run only: how many runs of this seat may work at once (default 1).
    #[serde(default)]
    pub capacity: Option<u32>,
    /// Reasoning effort: low, medium, high, xhigh, or max.
    #[serde(default)]
    pub effort: Option<String>,
    /// Per-run only: model and effort for a retry (a takeover, or a phase
    /// that already ran since the latest answer).
    #[serde(default)]
    pub retry_model: Option<String>,
    #[serde(default)]
    pub retry_effort: Option<String>,
    /// Per-run only: what a run uses when the seat's own runtime cannot do it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback: Option<Fallback>,
}

/// One more runtime, with its own model and effort.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fallback {
    pub runtime: String,
    /// `None`: the runtime's own default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
}

pub const EFFORT_LEVELS: &[&str] = &["low", "medium", "high", "xhigh", "max"];

impl Member {
    pub fn per_run(&self) -> bool {
        self.execution.as_deref().map(str::trim) == Some("per-run")
    }

    pub fn on_demand(&self) -> bool {
        self.execution.as_deref().map(str::trim) == Some("on-demand")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Edge {
    pub kind: String,
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AgentSpec {
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub defaults: AgentDefaults,
    #[serde(default)]
    pub profiles: BTreeMap<String, AgentProfile>,
    #[serde(default)]
    pub resources: AgentResources,
    #[serde(default)]
    pub startup: AgentStartup,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AgentDefaults {
    #[serde(default)]
    pub runtime: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AgentProfile {
    #[serde(default)]
    pub uses: ProfileUses,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProfileUses {
    #[serde(default)]
    pub skills: Vec<String>,
    #[serde(default)]
    pub guidance: Vec<String>,
    #[serde(default)]
    pub subagents: Vec<String>,
    #[serde(default)]
    pub runtime_resources: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AgentResources {
    #[serde(default)]
    pub guidance: Vec<NamedPath>,
    #[serde(default)]
    pub skills: Vec<NamedPath>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NamedPath {
    pub id: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AgentStartup {
    #[serde(default)]
    pub files: Vec<StartupFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartupFile {
    pub path: String,
    #[serde(default)]
    pub delivery_hint: String,
    #[serde(default)]
    pub required: bool,
}

#[derive(Debug, Clone)]
pub enum SpecOrigin {
    Bundled { dir: String },
    File { dir: PathBuf },
}

fn join_virtual(base: &str, relative: &str) -> Option<String> {
    let mut parts: Vec<&str> = base.split('/').filter(|part| !part.is_empty()).collect();
    for part in relative.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

impl SpecOrigin {
    pub fn read(&self, relative: &str) -> Option<String> {
        match self {
            Self::Bundled { dir } => {
                let key = join_virtual(dir, relative)?;
                crate::bundled::BUNDLED_FILES
                    .iter()
                    .find(|file| file.path == key)
                    .map(|file| file.content.to_string())
            }
            Self::File { dir } => fs::read_to_string(Path::new(dir).join(relative)).ok(),
        }
    }

    pub fn child(&self, relative: &str) -> Result<SpecOrigin> {
        let cleaned = relative.strip_prefix("local:").unwrap_or(relative).trim();
        match self {
            Self::Bundled { dir } => {
                let mut combined = join_virtual(dir, cleaned)
                    .ok_or_else(|| anyhow!("path '{relative}' climbs above the spec root"))?;
                if combined.ends_with(".yaml") || combined.ends_with(".yml") {
                    combined = combined
                        .rsplit_once('/')
                        .map(|(parent, _)| parent.to_string())
                        .unwrap_or_default();
                }
                Ok(Self::Bundled { dir: combined })
            }
            Self::File { dir } => {
                let mut path = PathBuf::from(dir).join(cleaned);
                if path.is_file() {
                    path = path
                        .parent()
                        .map(Path::to_path_buf)
                        .ok_or_else(|| anyhow!("spec file has no parent"))?;
                }
                Ok(Self::File { dir: path })
            }
        }
    }

    pub fn describe(&self) -> String {
        match self {
            Self::Bundled { dir } => format!("builtin:{dir}"),
            Self::File { dir } => dir.display().to_string(),
        }
    }

    pub fn manifest_name(&self) -> &'static str {
        match self {
            Self::Bundled { .. } => "builtin",
            Self::File { .. } => "user",
        }
    }
}

#[derive(Debug, Clone)]
pub struct LoadedFactory {
    pub spec: FactorySpec,
    pub origin: SpecOrigin,
    pub reference: String,
    pub manifest: String,
}

impl LoadedFactory {
    /// Read relative `path:` agents from `dir`. A project's team is its
    /// folder's: it must not change with where the process asking runs.
    pub fn read_agents_from(&mut self, dir: &Path) -> Result<()> {
        for member in self.spec.pods.iter_mut().flat_map(|pod| &mut pod.members) {
            if let Some(rest) = member.agent_ref.trim().strip_prefix("path:") {
                let path = expand_tilde(rest)?;
                if path.is_relative() {
                    member.agent_ref = format!("path:{}", dir.join(path).display());
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct LoadedAgent {
    pub spec: AgentSpec,
    pub origin: SpecOrigin,
    pub reference: String,
    pub manifest: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SpecSummary {
    pub name: String,
    pub kind: String,
    pub source: String,
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seats: Option<usize>,
}

fn bundled_entries(prefix: &str, file_name: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for file in crate::bundled::BUNDLED_FILES {
        let Some(rest) = file.path.strip_prefix(prefix) else {
            continue;
        };
        let mut parts = rest.split('/');
        let Some(name) = parts.next() else { continue };
        let Some(leaf) = parts.next() else { continue };
        if leaf == file_name && parts.next().is_none() && !name.is_empty() {
            out.push((name.to_string(), file.path.to_string()));
        }
    }
    out.sort();
    out
}

pub fn load_factory_spec(input: Option<&str>, paths: &FactoryPaths) -> Result<LoadedFactory> {
    let input = input.unwrap_or("sdlc-factory").trim();
    // `builtin:<name>` is how an instance records its team: a name, whatever
    // files are lying where this runs.
    let named = input.strip_prefix("builtin:");
    let looks_like_path = named.is_none()
        && (input.ends_with(".yaml")
            || input.ends_with(".yml")
            || input.contains('/')
            || input.contains('\\')
            || Path::new(input).exists());
    let input = named.unwrap_or(input);

    if looks_like_path {
        let candidate = expand_tilde(input)?;
        let path = if candidate.is_absolute() {
            candidate
        } else {
            std::env::current_dir()?.join(candidate)
        };
        if !path.exists() {
            bail!("factory spec '{}' does not exist", path.display());
        }
        let manifest = fs::read_to_string(&path)
            .with_context(|| format!("read factory spec {}", path.display()))?;
        let spec: FactorySpec = serde_yaml::from_str(&manifest)
            .with_context(|| format!("parse factory spec {}", path.display()))?;
        let dir = path
            .parent()
            .map(Path::to_path_buf)
            .ok_or_else(|| anyhow!("factory spec has no parent directory"))?;
        return Ok(LoadedFactory {
            spec,
            origin: SpecOrigin::File { dir },
            reference: path.display().to_string(),
            manifest,
        });
    }

    let user_dir = paths.user_factories_dir().join(input);
    let user_file = user_dir.join("factory.yaml");
    if user_file.exists() {
        let manifest = fs::read_to_string(&user_file)
            .with_context(|| format!("read {}", user_file.display()))?;
        let spec: FactorySpec = serde_yaml::from_str(&manifest)
            .with_context(|| format!("parse {}", user_file.display()))?;
        return Ok(LoadedFactory {
            spec,
            origin: SpecOrigin::File { dir: user_dir },
            reference: user_file.display().to_string(),
            manifest,
        });
    }

    let builtin_path = format!("specs/factories/{input}/factory.yaml");
    if let Some(file) = crate::bundled::BUNDLED_FILES
        .iter()
        .find(|file| file.path == builtin_path)
    {
        let manifest = file.content.to_string();
        let spec: FactorySpec = serde_yaml::from_str(&manifest)
            .with_context(|| format!("parse builtin factory spec '{input}'"))?;
        return Ok(LoadedFactory {
            spec,
            origin: SpecOrigin::Bundled {
                dir: format!("specs/factories/{input}"),
            },
            reference: format!("builtin:{input}"),
            manifest,
        });
    }

    let available = list_factory_specs(paths)?
        .into_iter()
        .map(|summary| summary.name)
        .collect::<Vec<_>>();
    bail!(
        "unknown factory spec '{input}'; available: {}",
        available.join(", ")
    )
}

fn load_agent_from_origin(
    origin: SpecOrigin,
    reference: String,
    paths: Option<&FactoryPaths>,
) -> Result<LoadedAgent> {
    let manifest = origin
        .read("agent.yaml")
        .ok_or_else(|| anyhow!("no agent.yaml found for agent spec '{reference}'"))?;
    let spec: AgentSpec = serde_yaml::from_str(&manifest)
        .with_context(|| format!("parse agent spec '{reference}'"))?;
    let _ = paths;
    Ok(LoadedAgent {
        spec,
        origin,
        reference,
        manifest,
    })
}

pub fn load_agent_ref(
    factory: &LoadedFactory,
    agent_ref: &str,
    paths: &FactoryPaths,
) -> Result<LoadedAgent> {
    let raw = agent_ref.trim();
    if raw.is_empty() {
        bail!("empty agent_ref");
    }
    if let Some(rest) = raw.strip_prefix("builtin:") {
        let cleaned = rest.trim_start_matches('/');
        let dir = if cleaned.ends_with(".yaml") || cleaned.ends_with(".yml") {
            cleaned
                .rsplit_once('/')
                .map(|(parent, _)| format!("specs/{parent}"))
                .unwrap_or_else(|| "specs".to_string())
        } else {
            format!("specs/{cleaned}")
        };
        return load_agent_from_origin(SpecOrigin::Bundled { dir }, raw.to_string(), Some(paths));
    }
    if let Some(rest) = raw.strip_prefix("path:") {
        let path = expand_tilde(rest)?;
        let path = if path.is_absolute() {
            path
        } else {
            std::env::current_dir()?.join(path)
        };
        let dir = if path.is_file() {
            path.parent()
                .map(Path::to_path_buf)
                .ok_or_else(|| anyhow!("agent spec file has no parent"))?
        } else {
            path
        };
        return load_agent_from_origin(SpecOrigin::File { dir }, raw.to_string(), Some(paths));
    }
    if let Some(rest) = raw.strip_prefix("local:") {
        let origin = factory.origin.child(rest)?;
        return load_agent_from_origin(origin, raw.to_string(), Some(paths));
    }
    if raw.starts_with("agents/") {
        return load_agent_from_origin(
            SpecOrigin::Bundled {
                dir: format!("specs/{raw}"),
            },
            raw.to_string(),
            Some(paths),
        );
    }
    bail!(
        "concrete agent_ref '{raw}' in factory '{}' is not supported; use builtin:, local:, or path:",
        factory.spec.name
    );
}

pub fn agent_skills(agent: &LoadedAgent, profile: &str) -> Result<Vec<String>> {
    let Some(profile_spec) = agent.spec.profiles.get(profile) else {
        let available: Vec<_> = agent.spec.profiles.keys().cloned().collect();
        bail!(
            "agent '{}' has no profile '{profile}' (available: {})",
            agent.spec.name,
            if available.is_empty() {
                "none".to_string()
            } else {
                available.join(", ")
            }
        );
    };
    Ok(profile_spec.uses.skills.clone())
}

pub fn agent_guidance(agent: &LoadedAgent) -> Result<Vec<(String, String)>> {
    let mut out = Vec::new();
    for guidance in &agent.spec.resources.guidance {
        let content = agent.origin.read(&guidance.path).ok_or_else(|| {
            anyhow!(
                "agent '{}' names missing guidance '{}'",
                agent.spec.name,
                guidance.path
            )
        })?;
        if content.trim().is_empty() {
            bail!(
                "agent '{}' has empty guidance '{}'",
                agent.spec.name,
                guidance.path
            );
        }
        out.push((guidance.path.clone(), content));
    }
    for startup in &agent.spec.startup.files {
        if out.iter().any(|(path, _)| path == &startup.path) {
            continue;
        }
        if let Some(content) = agent.origin.read(&startup.path) {
            out.push((startup.path.clone(), content));
        } else if startup.required {
            bail!(
                "agent '{}' names missing required startup file '{}'",
                agent.spec.name,
                startup.path
            );
        }
    }
    Ok(out)
}

pub fn validate_agent(agent: &LoadedAgent, profile: &str) -> Vec<String> {
    let mut errors = Vec::new();
    if !is_safe_name(&agent.spec.name) {
        errors.push(format!(
            "agent name '{}' must be lowercase letters, digits, and dashes",
            agent.spec.name
        ));
    }
    match agent_skills(agent, profile) {
        Ok(skills_list) => {
            for skill in skills_list {
                if !skills::skill_exists(&skill) {
                    errors.push(format!(
                        "agent '{}' profile '{profile}' names unknown skill '{skill}'",
                        agent.spec.name
                    ));
                }
            }
        }
        Err(error) => errors.push(error.to_string()),
    }
    if let Err(error) = agent_guidance(agent) {
        errors.push(error.to_string());
    }
    errors
}

pub fn validate_loaded_agent_file(agent: &LoadedAgent) -> Vec<String> {
    let profile = if agent.spec.profiles.contains_key("default") {
        "default".to_string()
    } else {
        agent
            .spec
            .profiles
            .keys()
            .next()
            .cloned()
            .unwrap_or_default()
    };
    validate_agent(agent, &profile)
}

pub(crate) fn normalize_runtime(runtime: &str) -> String {
    match runtime.to_ascii_lowercase().as_str() {
        "claude" | "claude-code" | "claude_code" => "claude-code".to_string(),
        "codex" | "openai-codex" => "codex".to_string(),
        other => other.to_string(),
    }
}

pub fn effective_runtime(member: &Member, agent: &LoadedAgent) -> Result<String> {
    let runtime = member
        .runtime
        .clone()
        .or_else(|| agent.spec.defaults.runtime.clone())
        .ok_or_else(|| {
            anyhow!(
                "seat '{}' has no runtime and agent '{}' has no default",
                member.id,
                agent.spec.name
            )
        })?;
    let runtime = normalize_runtime(&runtime);
    if runtime != "claude-code" && runtime != "codex" {
        bail!(
            "seat '{}' has unsupported runtime '{runtime}' (use claude-code or codex)",
            member.id
        );
    }
    Ok(runtime)
}

struct ResolvedMemberInfo {
    pod: String,
    member: Member,
    runtime: String,
}

fn resolve_all_members(
    factory: &LoadedFactory,
    paths: &FactoryPaths,
) -> (Vec<ResolvedMemberInfo>, Vec<String>) {
    let mut resolved = Vec::new();
    let mut errors = Vec::new();
    for pod in &factory.spec.pods {
        for member in &pod.members {
            match load_agent_ref(factory, &member.agent_ref, paths) {
                Ok(agent) => {
                    let runtime = match effective_runtime(member, &agent) {
                        Ok(runtime) => runtime,
                        Err(error) => {
                            errors.push(error.to_string());
                            String::new()
                        }
                    };
                    let mut member_errors = validate_agent(&agent, &member.profile);
                    for skill in &member.skills {
                        if !skills::skill_exists(skill) {
                            member_errors.push(format!(
                                "seat '{}' names unknown skill '{skill}'",
                                member.id
                            ));
                        }
                    }
                    errors.extend(member_errors);
                    resolved.push(ResolvedMemberInfo {
                        pod: pod.id.clone(),
                        member: member.clone(),
                        runtime,
                    });
                }
                Err(error) => errors.push(error.to_string()),
            }
        }
    }
    (resolved, errors)
}

pub fn validate_factory(factory: &LoadedFactory, paths: &FactoryPaths) -> Vec<String> {
    let spec = &factory.spec;
    let mut errors = Vec::new();
    if !is_safe_name(&spec.name) {
        errors.push(format!(
            "factory name '{}' must be lowercase letters, digits, and dashes",
            spec.name
        ));
    }
    if spec.pods.is_empty() {
        errors.push("factory has no pods".to_string());
    }
    if let Some(culture) = &spec.culture_file {
        if factory.origin.read(culture).is_none() {
            errors.push(format!("culture_file '{culture}' does not exist"));
        }
    }

    let mut pod_ids = BTreeSet::new();
    let mut addresses = BTreeSet::new();
    let mut members_by_pod: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut members_by_id: BTreeMap<String, usize> = BTreeMap::new();
    let mut pod_members: BTreeSet<(String, String)> = BTreeSet::new();

    for pod in &spec.pods {
        if !is_safe_name(&pod.id) {
            errors.push(format!("pod id '{}' is not a safe lowercase name", pod.id));
        }
        if !pod_ids.insert(pod.id.clone()) {
            errors.push(format!("duplicate pod id '{}'", pod.id));
        }
        if pod.members.is_empty() {
            errors.push(format!("pod '{}' has no members", pod.id));
        }
        let mut local_members = BTreeSet::new();
        for member in &pod.members {
            if !is_safe_name(&member.id) {
                errors.push(format!(
                    "member id '{}' in pod '{}' is not a safe lowercase name",
                    member.id, pod.id
                ));
            }
            if !local_members.insert(member.id.clone()) {
                errors.push(format!(
                    "duplicate member '{}' in pod '{}'",
                    member.id, pod.id
                ));
            }
            let address = format!("{}-{}", pod.id, member.id);
            if !addresses.insert(address.clone()) {
                errors.push(format!("duplicate seat address '{address}'"));
            }
            *members_by_id.entry(member.id.clone()).or_insert(0) += 1;
            pod_members.insert((pod.id.clone(), member.id.clone()));
            if let Err(error) = LaunchPolicy::parse(member.policy.as_deref()) {
                errors.push(format!("seat '{address}': {error}"));
            }
            if let Some(execution) = member.execution.as_deref() {
                if !matches!(execution.trim(), "seat" | "per-run" | "on-demand") {
                    errors.push(format!(
                        "seat '{address}': execution '{execution}' must be seat, per-run, or on-demand"
                    ));
                }
            }
            if member.capacity == Some(0) {
                errors.push(format!("seat '{address}': capacity must be at least 1"));
            }
            if (member.capacity.is_some()
                || member.retry_model.is_some()
                || member.retry_effort.is_some())
                && !member.per_run()
            {
                errors.push(format!(
                    "seat '{address}': capacity, retry_model, and retry_effort need execution: per-run"
                ));
            }
            if member.fallback.is_some() && !member.per_run() {
                errors.push(format!(
                    "seat '{address}': a fallback needs execution: per-run"
                ));
            }
            let fallback_effort = member.fallback.as_ref().map(|fallback| &fallback.effort);
            for effort in [&member.effort, &member.retry_effort]
                .into_iter()
                .chain(fallback_effort)
                .flatten()
            {
                if !EFFORT_LEVELS.contains(&effort.trim()) {
                    errors.push(format!(
                        "seat '{address}': effort '{effort}' must be one of {}",
                        EFFORT_LEVELS.join(", ")
                    ));
                }
            }
        }
        members_by_pod.insert(pod.id.clone(), local_members);
    }

    let (resolved, mut resolution_errors) = resolve_all_members(factory, paths);
    errors.append(&mut resolution_errors);

    let canonical_endpoints: BTreeSet<String> = resolved
        .iter()
        .map(|info| format!("{}-{}", info.pod, info.member.id))
        .collect();

    let endpoint_exists = |raw: &str| -> bool {
        let normalized = raw.replace('.', "-");
        if canonical_endpoints.contains(&normalized) || canonical_endpoints.contains(raw) {
            return true;
        }
        if let Some((pod, member)) = raw.split_once('.') {
            return pod_members.contains(&(pod.to_string(), member.to_string()));
        }
        members_by_id.get(raw).copied().unwrap_or(0) == 1
    };

    let valid_kinds = [
        "delegates_to",
        "can_observe",
        "collaborates_with",
        "escalates_to",
    ];
    for pod in &spec.pods {
        for edge in &pod.edges {
            if !valid_kinds.contains(&edge.kind.as_str()) {
                errors.push(format!(
                    "pod '{}' has unknown edge kind '{}'",
                    pod.id, edge.kind
                ));
            }
            if !members_by_pod
                .get(&pod.id)
                .map(|members| members.contains(&edge.from))
                .unwrap_or(false)
            {
                errors.push(format!(
                    "pod '{}' edge starts at unknown member '{}'",
                    pod.id, edge.from
                ));
            }
            if !members_by_pod
                .get(&pod.id)
                .map(|members| members.contains(&edge.to))
                .unwrap_or(false)
            {
                errors.push(format!(
                    "pod '{}' edge ends at unknown member '{}'",
                    pod.id, edge.to
                ));
            }
        }
    }
    for edge in &spec.edges {
        if !valid_kinds.contains(&edge.kind.as_str()) {
            errors.push(format!("unknown top-level edge kind '{}'", edge.kind));
        }
        if !endpoint_exists(&edge.from) {
            errors.push(format!(
                "top-level edge starts at unknown seat '{}'",
                edge.from
            ));
        }
        if !endpoint_exists(&edge.to) {
            errors.push(format!("top-level edge ends at unknown seat '{}'", edge.to));
        }
    }

    for info in &resolved {
        let Some(fallback) = &info.member.fallback else {
            continue;
        };
        let runtime = normalize_runtime(&fallback.runtime);
        let address = format!("{}-{}", info.pod, info.member.id);
        if !matches!(runtime.as_str(), "claude-code" | "codex") {
            errors.push(format!(
                "seat '{address}' has unsupported fallback runtime '{runtime}' (use claude-code or codex)"
            ));
        } else if runtime == info.runtime {
            errors.push(format!(
                "seat '{address}' already uses runtime '{runtime}'; its fallback must use the other one"
            ));
        }
    }

    let build_runtimes: Vec<_> = resolved
        .iter()
        .filter(|info| info.member.id == "build" || info.member.id == "builder")
        .map(|info| info.runtime.clone())
        .filter(|runtime| !runtime.is_empty())
        .collect();
    for info in &resolved {
        if matches!(info.member.id.as_str(), "verify" | "review" | "reviewer")
            && !info.runtime.is_empty()
            && build_runtimes
                .iter()
                .any(|runtime| runtime == &info.runtime)
        {
            errors.push(format!(
                "seat '{}-{}' uses runtime '{}', the same family as build; verify and review must use a different model family",
                info.pod, info.member.id, info.runtime
            ));
        }
    }
    errors
}

#[derive(Debug, Clone)]
pub struct ResolvedSeat {
    pub pod: String,
    pub label: String,
    pub member: Member,
    pub agent: LoadedAgent,
    pub runtime: String,
    pub skills: Vec<String>,
    pub extra_skills: Vec<String>,
    pub guidance: Vec<(String, String)>,
}

impl ResolvedSeat {
    pub fn address(&self, instance: &str) -> String {
        format!("{}-{}@{}", self.pod, self.member.id, instance)
    }

    pub fn local_address(&self) -> String {
        format!("{}-{}", self.pod, self.member.id)
    }
}

pub fn resolve_seat(factory: &LoadedFactory, pod: &Pod, member: &Member) -> Result<ResolvedSeat> {
    let agent = load_agent_ref(factory, &member.agent_ref, &FactoryPaths::with_home("."))?;
    let runtime = effective_runtime(member, &agent)?;
    let profile_skills = agent_skills(&agent, &member.profile)?;
    let mut skills_list = profile_skills;
    for skill in &member.skills {
        if !skills_list.contains(skill) {
            skills_list.push(skill.clone());
        }
    }
    let guidance = agent_guidance(&agent)?;
    Ok(ResolvedSeat {
        pod: pod.id.clone(),
        label: if pod.label.is_empty() {
            pod.id.clone()
        } else {
            pod.label.clone()
        },
        member: member.clone(),
        agent,
        runtime,
        skills: skills_list,
        extra_skills: member.skills.clone(),
        guidance,
    })
}

pub fn resolve_all_seats(
    factory: &LoadedFactory,
    paths: &FactoryPaths,
) -> Result<Vec<ResolvedSeat>> {
    let mut seats = Vec::new();
    for pod in &factory.spec.pods {
        for member in &pod.members {
            let agent = load_agent_ref(factory, &member.agent_ref, paths)?;
            let runtime = effective_runtime(member, &agent)?;
            let mut seat_skills = agent_skills(&agent, &member.profile)?;
            for skill in &member.skills {
                if !seat_skills.contains(skill) {
                    seat_skills.push(skill.clone());
                }
            }
            let mut guidance = agent_guidance(&agent)?;
            for extra in &member.guidance {
                let content = factory.origin.read(extra).ok_or_else(|| {
                    anyhow!(
                        "seat '{}-{}' names missing guidance '{}'",
                        pod.id,
                        member.id,
                        extra
                    )
                })?;
                guidance.push((extra.clone(), content));
            }
            seats.push(ResolvedSeat {
                pod: pod.id.clone(),
                label: if pod.label.is_empty() {
                    pod.id.clone()
                } else {
                    pod.label.clone()
                },
                member: member.clone(),
                agent,
                runtime,
                skills: seat_skills,
                extra_skills: member.skills.clone(),
                guidance,
            });
        }
    }
    Ok(seats)
}

pub fn culture_text(factory: &LoadedFactory) -> Option<String> {
    factory
        .spec
        .culture_file
        .as_ref()
        .and_then(|file| factory.origin.read(file))
}

pub fn list_factory_specs(paths: &FactoryPaths) -> Result<Vec<SpecSummary>> {
    let mut out = Vec::new();
    for (name, _) in bundled_entries("specs/factories/", "factory.yaml") {
        let loaded = load_factory_spec(Some(&format!("builtin:{name}")), paths);
        match loaded {
            Ok(loaded) => out.push(SpecSummary {
                name: loaded.spec.name.clone(),
                kind: "factory".to_string(),
                source: "builtin".to_string(),
                description: loaded.spec.summary.clone(),
                path: None,
                seats: Some(loaded.spec.pods.iter().map(|pod| pod.members.len()).sum()),
            }),
            Err(error) => out.push(SpecSummary {
                name,
                kind: "factory".to_string(),
                source: "builtin".to_string(),
                description: format!("invalid builtin spec: {error}"),
                path: None,
                seats: None,
            }),
        }
    }
    let dir = paths.user_factories_dir();
    if dir.exists() {
        for entry in fs::read_dir(&dir).with_context(|| format!("read {}", dir.display()))? {
            let entry = entry?;
            let path = entry.path();
            let manifest = path.join("factory.yaml");
            if !manifest.exists() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            match fs::read_to_string(&manifest)
                .ok()
                .and_then(|text| serde_yaml::from_str::<FactorySpec>(&text).ok())
            {
                Some(spec) => out.push(SpecSummary {
                    name: spec.name.clone(),
                    kind: "factory".to_string(),
                    source: "user".to_string(),
                    description: spec.summary.clone(),
                    path: Some(manifest.display().to_string()),
                    seats: Some(spec.pods.iter().map(|pod| pod.members.len()).sum()),
                }),
                None => out.push(SpecSummary {
                    name,
                    kind: "factory".to_string(),
                    source: "user".to_string(),
                    description: "invalid factory.yaml".to_string(),
                    path: Some(manifest.display().to_string()),
                    seats: None,
                }),
            }
        }
    }
    out.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(out)
}

pub fn load_agent_by_name(name: &str, paths: &FactoryPaths) -> Result<LoadedAgent> {
    let user_dir = paths.user_agents_dir().join(name);
    if user_dir.join("agent.yaml").exists() {
        return load_agent_from_origin(
            SpecOrigin::File { dir: user_dir },
            format!("user:{name}"),
            Some(paths),
        );
    }
    load_agent_from_origin(
        SpecOrigin::Bundled {
            dir: format!("specs/agents/{name}"),
        },
        format!("builtin:{name}"),
        Some(paths),
    )
}

pub fn load_agent_file(path: &Path) -> Result<LoadedAgent> {
    let manifest =
        fs::read_to_string(path).with_context(|| format!("read agent spec {}", path.display()))?;
    let spec: AgentSpec = serde_yaml::from_str(&manifest)
        .with_context(|| format!("parse agent spec {}", path.display()))?;
    let dir = if path.is_file() {
        path.parent()
            .map(Path::to_path_buf)
            .ok_or_else(|| anyhow!("agent spec has no parent directory"))?
    } else {
        path.to_path_buf()
    };
    Ok(LoadedAgent {
        spec,
        origin: SpecOrigin::File { dir },
        reference: path.display().to_string(),
        manifest,
    })
}

pub fn list_agent_specs(paths: &FactoryPaths) -> Result<Vec<SpecSummary>> {
    let mut out = Vec::new();
    for (name, _) in bundled_entries("specs/agents/", "agent.yaml") {
        let loaded = load_agent_by_name(&name, paths)?;
        out.push(SpecSummary {
            name: loaded.spec.name.clone(),
            kind: "agent".to_string(),
            source: "builtin".to_string(),
            description: loaded.spec.description.clone(),
            path: None,
            seats: None,
        });
    }
    let dir = paths.user_agents_dir();
    if dir.exists() {
        for entry in fs::read_dir(&dir).with_context(|| format!("read {}", dir.display()))? {
            let entry = entry?;
            let manifest = entry.path().join("agent.yaml");
            if !manifest.exists() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            match load_agent_by_name(&name, paths) {
                Ok(loaded) => out.push(SpecSummary {
                    name: loaded.spec.name.clone(),
                    kind: "agent".to_string(),
                    source: "user".to_string(),
                    description: loaded.spec.description.clone(),
                    path: Some(manifest.display().to_string()),
                    seats: None,
                }),
                Err(error) => out.push(SpecSummary {
                    name,
                    kind: "agent".to_string(),
                    source: "user".to_string(),
                    description: format!("invalid agent.yaml: {error}"),
                    path: Some(manifest.display().to_string()),
                    seats: None,
                }),
            }
        }
    }
    out.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(out)
}

pub fn preview_factory(factory: &LoadedFactory, paths: &FactoryPaths) -> Result<String> {
    let errors = validate_factory(factory, paths);
    let mut out = String::new();
    out.push_str(&format!(
        "Factory: {} ({})\n",
        factory.spec.name, factory.reference
    ));
    if !factory.spec.summary.trim().is_empty() {
        out.push_str(&format!("{}\n", factory.spec.summary.trim()));
    }
    out.push('\n');
    out.push_str(&format!(
        "{:<28} {:<14} {:<14} {:<12} {}\n",
        "SEAT", "POD", "RUNTIME", "POLICY", "SKILLS"
    ));
    let seats = resolve_all_seats(factory, paths)?;
    for seat in &seats {
        out.push_str(&format!(
            "{:<28} {:<14} {:<14} {:<12} {}\n",
            seat.local_address(),
            seat.pod,
            seat.runtime,
            seat.member.policy.as_deref().unwrap_or("default"),
            seat.skills.join(", ")
        ));
    }
    if errors.is_empty() {
        out.push_str("\nValidation: ok\n");
    } else {
        out.push_str("\nValidation errors:\n");
        for error in errors {
            out.push_str(&format!("- {error}\n"));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_home(tag: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "sdlc-factory-specs-{tag}-{}-{}",
            std::process::id(),
            crate::util::now_iso().replace(':', "-")
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn starter_factory_is_valid_and_has_eight_seats() {
        let paths = FactoryPaths::with_home(temp_home("starter"));
        let factory = load_factory_spec(None, &paths).unwrap();
        assert_eq!(factory.spec.name, "sdlc-factory");
        let errors = validate_factory(&factory, &paths);
        assert!(errors.is_empty(), "errors: {errors:#?}");
        let seats = resolve_all_seats(&factory, &paths).unwrap();
        assert_eq!(seats.len(), 8);
        assert!(seats
            .iter()
            .any(|seat| seat.local_address() == "delivery-build"));
        assert!(seats
            .iter()
            .any(|seat| seat.local_address() == "assurance-review"));
        let build = seats.iter().find(|seat| seat.member.id == "build").unwrap();
        let review = seats
            .iter()
            .find(|seat| seat.member.id == "review")
            .unwrap();
        assert_eq!(build.runtime, "claude-code");
        assert_eq!(review.runtime, "codex");
        for seat in &seats {
            assert!(
                !seat.guidance.is_empty(),
                "seat {} has no guidance",
                seat.local_address()
            );
            for skill in &seat.skills {
                assert!(
                    skills::skill_exists(skill),
                    "seat {} skill {skill}",
                    seat.local_address()
                );
            }
        }
    }

    #[test]
    fn invalid_edge_is_reported() {
        let paths = FactoryPaths::with_home(temp_home("edge"));
        let mut factory = load_factory_spec(None, &paths).unwrap();
        factory.spec.edges.push(Edge {
            kind: "delegates_to".to_string(),
            from: "control-lead".to_string(),
            to: "missing-seat".to_string(),
        });
        let errors = validate_factory(&factory, &paths);
        assert!(errors.iter().any(|error| error.contains("missing-seat")));
    }

    #[test]
    fn same_family_judge_is_reported() {
        let paths = FactoryPaths::with_home(temp_home("family"));
        let mut factory = load_factory_spec(None, &paths).unwrap();
        for pod in &mut factory.spec.pods {
            for member in &mut pod.members {
                if member.id == "review" {
                    member.runtime = Some("claude-code".to_string());
                }
            }
        }
        let errors = validate_factory(&factory, &paths);
        assert!(
            errors
                .iter()
                .any(|error| error.contains("different model family")),
            "errors: {errors:#?}"
        );
    }

    #[test]
    fn a_fallback_is_checked_in_the_team_spec() {
        let paths = FactoryPaths::with_home(temp_home("fallback"));
        // The errors of the starter team with this fallback for a role.
        let errors = |role: &str, yaml: &str| {
            let mut factory = load_factory_spec(None, &paths).unwrap();
            for member in factory
                .spec
                .pods
                .iter_mut()
                .flat_map(|pod| &mut pod.members)
            {
                assert!(member.fallback.is_none(), "the starter team has none");
                if member.id == role {
                    member.fallback = Some(serde_yaml::from_str(yaml).unwrap());
                }
            }
            validate_factory(&factory, &paths).join("; ")
        };
        assert_eq!(errors("build", "{runtime: codex}"), "");
        assert_eq!(
            errors("verify", "{runtime: claude, model: opus, effort: high}"),
            ""
        );
        for (role, yaml, why) in [
            (
                "build",
                "{runtime: claude-code}",
                "'delivery-build' already uses",
            ),
            (
                "build",
                "{runtime: cursor}",
                "'delivery-build' has unsupported",
            ),
            (
                "build",
                "{runtime: codex, effort: huge}",
                "'delivery-build': effort 'huge'",
            ),
            (
                "lead",
                "{runtime: codex}",
                "'control-lead': a fallback needs",
            ),
        ] {
            let found = errors(role, yaml);
            assert!(found.contains(why), "{role} {yaml}: {found}");
        }
        // Beside the older retry values, as a spec file holds them.
        let member: Member = serde_yaml::from_str(
            "{id: build, agent_ref: x, execution: per-run, retry_model: opus, retry_effort: high, fallback: {runtime: codex}}",
        )
        .unwrap();
        assert_eq!(member.retry_model.as_deref(), Some("opus"));
        assert_eq!(member.fallback.unwrap().runtime, "codex");
    }

    #[test]
    fn user_factory_is_discovered() {
        let home = temp_home("user");
        let paths = FactoryPaths::with_home(&home);
        let dir = paths.user_factories_dir().join("mine");
        fs::create_dir_all(&dir).unwrap();
        let mut spec = load_factory_spec(None, &paths).unwrap().spec;
        spec.name = "mine".to_string();
        fs::write(
            dir.join("factory.yaml"),
            serde_yaml::to_string(&spec).unwrap(),
        )
        .unwrap();
        fs::write(dir.join("CULTURE.md"), "culture").unwrap();
        let listed = list_factory_specs(&paths).unwrap();
        assert!(listed
            .iter()
            .any(|item| item.name == "mine" && item.source == "user"));
        let loaded = load_factory_spec(Some("mine"), &paths).unwrap();
        assert_eq!(loaded.spec.name, "mine");
    }
}
