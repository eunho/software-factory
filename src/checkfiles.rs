//! Which files decide what the checks of a repository run (check files).
//!
//! A ticket that changes one could loosen the checks that judge it, so its
//! merge asks a person. The list is made from the base branch: a branch
//! cannot shorten it. Where this cannot follow what a command does, it names
//! the program, and every merge asks until the policy lists `check_files`.
//!
//! What a script in another language starts is not read (known limit); the
//! files it names are.

use crate::branch;
use crate::sdlc::ProjectConfig;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::rc::Rc;
use std::sync::Mutex;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CheckFiles {
    /// Files the commands and their scripts name, in lower case: some file
    /// systems find `Check.sh` for `check.sh`.
    named: BTreeSet<String>,
    /// Name patterns, in any folder, of what steers the tools in use.
    steering: BTreeSet<&'static str>,
    /// The policy's own patterns.
    listed: Vec<String>,
    /// Every symbolic link at the base whose target is inside the repository,
    /// with that target.
    links: Vec<(String, String)>,
    /// Programs that are not known, unless the policy lists `check_files`.
    pub unknown: BTreeSet<String>,
}

impl CheckFiles {
    /// The check files among `changed`.
    pub fn among(&self, changed: &[String]) -> Vec<String> {
        let is_one = |path: &&String| {
            self.also_called(path)
                .is_none_or(|names| names.iter().any(|name| self.is_one(name)))
        };
        changed.iter().filter(is_one).cloned().collect()
    }

    fn is_one(&self, path: &str) -> bool {
        let lower = path.to_lowercase();
        // A link, a file, or a submodule in the place of a folder decides
        // about everything in it.
        let inside = format!("{lower}/");
        self.named.contains(&lower)
            || self
                .named
                .range(inside.clone()..)
                .next()
                .is_some_and(|named| named.starts_with(&inside))
            || self
                .steering
                .iter()
                .any(|pattern| steers(pattern, &lower) || steers(pattern, &inside))
            || self.listed.iter().any(|pattern| {
                crate::proof::matches_protected(pattern, path)
                    || pattern
                        .trim()
                        .trim_start_matches("./")
                        .starts_with(&format!("{path}/"))
            })
    }

    /// `path` and its names through links; `None`: too many to tell.
    fn also_called(&self, path: &str) -> Option<BTreeSet<String>> {
        let mut names = BTreeSet::from([path.to_string()]);
        let mut last = vec![path.to_string()];
        for _ in 0..MOST_LINKS {
            let mut more = Vec::new();
            for name in &last {
                for (link, target) in &self.links {
                    let Some(rest) = inside(name, target) else {
                        continue;
                    };
                    let through = format!("{link}/{rest}");
                    let through = through.trim_end_matches('/').to_string();
                    if names.insert(through.clone()) {
                        more.push(through);
                    }
                    if names.len() > 2000 {
                        return None;
                    }
                }
            }
            last = more;
        }
        Some(names)
    }
}

/// A path through more links than this is not followed: links can lead round
/// in a circle.
const MOST_LINKS: usize = 4;

/// What is left of `path` in `folder`; empty for the folder itself.
fn inside<'p>(path: &'p str, folder: &str) -> Option<&'p str> {
    if folder.is_empty() || path == folder {
        return Some(if folder.is_empty() { path } else { "" });
    }
    path.strip_prefix(folder)?.strip_prefix('/')
}

/// `name`, `pre*post`, or `folder/`, matched in any folder. `path` is in
/// lower case.
fn steers(pattern: &str, path: &str) -> bool {
    if let Some(folder) = pattern.strip_suffix('/') {
        return path
            .rsplit_once('/')
            .is_some_and(|(parents, _)| parents.split('/').any(|parent| parent == folder));
    }
    let name = path.rsplit('/').next().unwrap_or(path);
    match pattern.split_once('*') {
        Some((before, after)) => {
            name.len() >= before.len() + after.len()
                && name.starts_with(before)
                && name.ends_with(after)
        }
        None => name == pattern,
    }
}

type Known = HashMap<String, CheckFiles>;
static KNOWN: Mutex<Option<Known>> = Mutex::new(None);

/// The check files of `policy` at the commit `base` holds. Kept in memory:
/// the page asks again and again.
pub fn of(repo: &Path, base: &str, policy: &ProjectConfig) -> Result<CheckFiles, String> {
    let commands: Vec<&String> = ["typecheck", "lint", "test"]
        .iter()
        .filter_map(|name| policy.commands.get(*name))
        .collect();
    let key = format!(
        "{}|{base}|{commands:?}|{:?}",
        repo.display(),
        policy.check_files
    );
    let known =
        |known: &mut Option<Known>| known.get_or_insert_with(HashMap::new).get(&key).cloned();
    if let Some(found) = KNOWN.lock().ok().and_then(|mut all| known(&mut all)) {
        return Ok(found);
    }
    let mut walk = Walk::new(repo, base)?;
    for command in commands {
        walk.shell(command, "", &[]);
    }
    walk.follow()?;
    walk.found
        .steering
        .extend([".gitattributes", ".gitmodules"]);
    walk.settings_behind_links();
    let mut found = walk.found;
    if let Some(listed) = &policy.check_files {
        found.listed = listed.clone();
        found.unknown.clear();
    }
    if let Ok(mut all) = KNOWN.lock() {
        let all = all.get_or_insert_with(HashMap::new);
        if all.len() >= 64 {
            all.clear();
        }
        all.insert(key, found.clone());
    }
    Ok(found)
}

const CARGO: &str = "cargo.toml cargo.lock build.rs .cargo/ rust-toolchain rust-toolchain.toml \
    clippy.toml .clippy.toml rustfmt.toml .rustfmt.toml nextest.toml deny.toml";
const NODE: &str = "package.json package-lock.json npm-shrinkwrap.json pnpm-lock.yaml \
    pnpm-workspace.yaml .pnpmfile.* yarn.lock bun.lock bun.lockb bunfig.toml .npmrc \
    .yarnrc* .yarn/ .pnp.* tsconfig*.json jsconfig*.json .eslintrc* .eslintignore \
    eslint.config.* .prettierrc* .prettierignore prettier.config.* .editorconfig \
    jest.config.* jest.setup.* vitest.config.* vitest.workspace.* vitest.setup.* \
    vite.config.* babel.config.* .babelrc* .swcrc .mocharc* karma.conf.* \
    playwright.config.* cypress.config.* biome.json* .stylelintrc* .stylelintignore \
    stylelint.config.* ava.config.* .taprc .nycrc* nyc.config.* .c8rc* tslint.json \
    turbo.json nx.json project.json lerna.json webpack.config.* rollup.config.* \
    next.config.* svelte.config.* .oxlintrc* knip.* .nvmrc .node-version .tool-versions";
const PYTHON: &str = "pyproject.toml setup.py setup.cfg pytest.ini .pytest.ini tox.ini noxfile.py \
    conftest.py requirements*.txt constraints*.txt uv.lock uv.toml poetry.lock \
    poetry.toml pdm.lock pipfile pipfile.lock .python-version .tool-versions mypy.ini \
    .mypy.ini ruff.toml .ruff.toml .flake8 pylintrc .pylintrc .isort.cfg .coveragerc \
    pyrightconfig.json hatch.toml .bandit";
const GO: &str = "go.mod go.sum go.work go.work.sum .golangci.* staticcheck.conf";
const MAKE: &str = "makefile gnumakefile *.mk";
const JUST: &str = "justfile .justfile *.just";
const SHELL_LINT: &str = ".shellcheckrc shellcheckrc .editorconfig";
const YAML_LINT: &str = ".yamllint* actionlint.y*";

/// What steers a program; `None`: the program is not known.
fn steering(program: &str) -> Option<&'static str> {
    Some(match program {
        "cargo" | "rustc" | "rustfmt" | "rustup" => CARGO,
        "npm" | "pnpm" | "yarn" | "bun" | "npx" | "bunx" | "node" | "corepack" | "tsc" | "tsx"
        | "ts-node" | "vue-tsc" | "svelte-check" | "eslint" | "prettier" | "jest" | "vitest"
        | "mocha" | "ava" | "tap" | "c8" | "nyc" | "playwright" | "cypress" | "biome"
        | "stylelint" | "tslint" | "xo" | "standard" | "oxlint" | "knip" | "karma" | "jasmine"
        | "tsd" | "vite" | "webpack" | "rollup" | "esbuild" | "tsup" | "next" | "babel" | "swc"
        | "npm-run-all" | "run-s" | "run-p" | "turbo" | "nx" | "lerna" | "concurrently"
        | "cross-env" | "rimraf" | "shx" => NODE,
        "python" | "python3" | "pytest" | "py.test" | "ruff" | "mypy" | "flake8" | "black"
        | "isort" | "pylint" | "pyright" | "basedpyright" | "tox" | "nox" | "coverage"
        | "bandit" | "unittest" | "doctest" | "compileall" | "uv" | "uvx" | "poetry" | "pdm"
        | "pipenv" | "hatch" | "pip" | "pip3" | "venv" => PYTHON,
        "go" | "gofmt" | "gofumpt" | "goimports" | "golangci-lint" | "staticcheck"
        | "gotestsum" => GO,
        "make" | "gmake" => MAKE,
        "just" => JUST,
        "shellcheck" | "shfmt" => SHELL_LINT,
        "yamllint" | "actionlint" => YAML_LINT,
        _ if PLAIN.split_whitespace().any(|known| known == program) => "",
        _ => return None,
    })
}

/// Shell words and tools that read no settings of the repository.
const PLAIN: &str = ": . [ [[ ]] test true false echo printf cd pushd popd pwd set unset export \
    local declare typeset readonly shift return exit break continue read trap wait kill umask \
    ulimit shopt setopt getopts let hash type source alias unalias exec command builtin sh bash \
    zsh dash ksh env cat cp mv rm mkdir rmdir ln ls touch chmod head tail sort uniq wc tr cut \
    paste sed awk gawk grep egrep fgrep rg find xargs tee diff cmp comm join seq sleep date \
    basename dirname realpath readlink mktemp stat du df file which uname whoami id hostname \
    tput clear yes expr bc jq git tar gzip gunzip zip unzip sha256sum shasum md5 md5sum cksum \
    od hexdump xxd strings rev fold nl split column pgrep pkill ps lsof nproc sysctl sw_vers \
    getconf timeout gtimeout nice nohup time stdbuf sudo setsid curl";

const CARGO_COMMANDS: &str = "check c test t clippy fmt build b run r doc d bench nextest deny \
    audit tree metadata fetch vendor update clean locate-project version generate-lockfile \
    package verify-project llvm-cov tarpaulin hack machete udeps semver-checks miri";

/// Programs that start the program their arguments name.
const PREFIXES: &str = "env timeout gtimeout nice nohup time stdbuf sudo setsid exec command \
    builtin npx bunx uvx cross-env xargs c8 nyc";

/// Options that take the next word, for the programs looked through and the
/// package managers.
const VALUED: &str = "-s -u -k -n -p -c -C -I -L -P -F -w --signal --kill-after --package \
    --with --python --extra --group --filter --dir --prefix --workspace --cwd --unset --chdir \
    --directory --project --manifest-path --config --color -Z";

/// Scripts in other languages.
const OTHERS: [&str; 9] = [
    ".py", ".js", ".mjs", ".cjs", ".ts", ".mts", ".rb", ".pl", ".php",
];

/// Text whose words can name files.
struct Text {
    text: Rc<str>,
    /// The folder of the file it is from.
    folder: String,
    /// Commands for a shell; otherwise a script in another language.
    shell: bool,
    /// The folders it can be run from: those of every text that runs it.
    given: BTreeSet<String>,
    /// Those, and the ones it goes to or names itself.
    from: Vec<String>,
    /// The texts that source it. It can change the folder they are in.
    sourced_by: BTreeSet<usize>,
    waits: bool,
}

struct Walk<'a> {
    repo: &'a Path,
    base: &'a str,
    /// Every file at the base, and whether it can be executed.
    files: BTreeMap<String, bool>,
    folders: BTreeSet<String>,
    /// Every symbolic link at the base, by its path in lower case: the path
    /// and what the link says.
    links: BTreeMap<String, (String, String)>,
    /// Submodules: what is in them is not at the base.
    modules: BTreeSet<String>,
    found: CheckFiles,
    /// Every text once, by what it is and how it is run. It is followed again
    /// when it turns out to be run from another folder.
    texts: Vec<Text>,
    known: HashMap<String, usize>,
    waiting: Vec<usize>,
    /// The text that is followed now.
    now: usize,
    shown: HashMap<String, Rc<str>>,
    /// Folders a command goes to: the text, the path, and how to name it.
    goes: BTreeSet<(usize, String, String)>,
    /// The scripts of every `package.json`: folder, name, text. Read once a
    /// package manager is used.
    scripts: Option<Vec<(String, String, String)>>,
    /// Shell functions of any text: one script can use another's.
    functions: BTreeSet<String>,
}

/// Where a path leads.
#[derive(Default)]
struct Places {
    /// What it can be at the base, without links. The root is empty, and only
    /// a link leads there.
    real: Vec<String>,
    /// The path as written, when a link is on the way.
    linked: Option<String>,
}

impl Places {
    /// The name `real` is used by.
    fn name<'p>(&'p self, real: &'p str) -> &'p str {
        self.linked.as_deref().unwrap_or(real)
    }

    /// The folders a script found here can be run from: `from`, and the one
    /// its name is in.
    fn from(&self, from: &[String]) -> Vec<String> {
        let mut from = from.to_vec();
        if let Some(linked) = &self.linked {
            let folder = folder_of(linked).to_string();
            if !from.contains(&folder) {
                from.push(folder);
            }
        }
        from
    }
}

fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// `path` seen from `folder`, without `.` and `..`; `None` outside the
/// repository.
fn seen_from(folder: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

impl<'a> Walk<'a> {
    fn new(repo: &'a Path, base: &'a str) -> Result<Self, String> {
        let listed = branch::git_output(repo, &["ls-tree", "-r", "-z", "--full-tree", base])
            .ok_or("the base branch's files cannot be listed")?;
        let mut files = BTreeMap::new();
        let mut folders = BTreeSet::from([String::new()]);
        let mut links = BTreeMap::new();
        let mut modules = BTreeSet::new();
        for entry in String::from_utf8_lossy(&listed).split('\0') {
            let Some((mode, path)) = entry.split_once('\t') else {
                continue;
            };
            if mode.starts_with("120000") {
                let oid = mode.rsplit(' ').next().unwrap_or_default();
                let target = branch::git_output(repo, &["cat-file", "blob", oid])
                    .ok_or("a link on the base branch cannot be read")?;
                let target = String::from_utf8_lossy(&target).into_owned();
                links.insert(path.to_lowercase(), (path.to_string(), target));
            } else {
                files.insert(path.to_string(), mode.starts_with("100755"));
            }
            if mode.starts_with("160000") {
                modules.insert(path.to_string());
            }
            let mut folder = folder_of(path);
            while !folder.is_empty() && folders.insert(folder.to_string()) {
                folder = folder_of(folder);
            }
        }
        Ok(Self {
            repo,
            base,
            files,
            folders,
            links,
            modules,
            found: CheckFiles::default(),
            texts: Vec::new(),
            known: HashMap::new(),
            waiting: Vec::new(),
            now: 0,
            shown: HashMap::new(),
            goes: BTreeSet::new(),
            scripts: None,
            functions: BTreeSet::new(),
        })
    }

    /// Follow the links on the way of `path`, as the system does: `..` leaves
    /// the folder a link leads to. The links are added to `passed`. `None`
    /// leaves the repository; the error is a link that cannot be resolved.
    fn resolve(
        &self,
        start: &str,
        path: &str,
        passed: &mut Vec<String>,
    ) -> Result<Option<String>, String> {
        // What is still to go, the next part last, and whether a link says it.
        let mut parts: Vec<(&str, bool)> = path.rsplit('/').map(|part| (part, false)).collect();
        parts.extend(start.rsplit('/').map(|part| (part, false)));
        let mut at = String::new();
        while let Some((part, by_link)) = parts.pop() {
            match part {
                "" | "." => continue,
                ".." if at.is_empty() => {
                    return match passed.last() {
                        Some(link) if by_link => Err(link.clone()),
                        _ => Ok(None),
                    }
                }
                ".." => {
                    at.truncate(folder_of(&at).len());
                    continue;
                }
                _ => {}
            }
            let above = at.len();
            if above > 0 {
                at.push('/');
            }
            at.push_str(part);
            if let Some((link, target)) = self.links.get(&at.to_lowercase()) {
                passed.push(link.clone());
                if target.starts_with('/') || passed.len() > MOST_LINKS {
                    return Err(link.clone());
                }
                at.truncate(above);
                parts.extend(target.rsplit('/').map(|part| (part, true)));
            } else if self.modules.contains(&at) && parts.iter().any(|(part, _)| !part.is_empty()) {
                return Err(at);
            }
        }
        Ok(Some(at))
    }

    /// Where a link leads, if that is something at the base.
    fn target_of(&self, link: &str) -> Option<String> {
        let target = self.resolve("", link, &mut Vec::new()).ok()??;
        (self.files.contains_key(&target) || self.folders.contains(&target)).then_some(target)
    }

    /// Where `path` leads from `folder`, the links on the way, and what of it
    /// cannot be resolved.
    fn look(&self, folder: &str, path: &str) -> (Places, Vec<String>, Vec<String>) {
        let written = seen_from(folder, path);
        if self.links.is_empty() && self.modules.is_empty() {
            let real = written.into_iter().collect();
            return (Places { real, linked: None }, Vec::new(), Vec::new());
        }
        let (mut real, mut links, mut lost) = (Vec::new(), Vec::new(), Vec::new());
        // `cd` takes `..` as written, everything else as the system does.
        for (start, path) in [(folder, path), ("", written.as_deref().unwrap_or_default())] {
            let mut passed = Vec::new();
            match self.resolve(start, path, &mut passed) {
                Ok(Some(path)) if !real.contains(&path) => real.push(path),
                Ok(_) => {}
                Err(link) => lost.push(link),
            }
            links.extend(passed);
        }
        for link in &links {
            if self.target_of(link).is_none() {
                lost.push(link.clone());
            }
        }
        if links.is_empty() {
            real.retain(|path| !path.is_empty());
            return (Places { real, linked: None }, links, lost);
        }
        let linked = Some(written.unwrap_or_default());
        (Places { real, linked }, links, lost)
    }

    /// The same for a path the checks use: links on the way are check files,
    /// and one that cannot be resolved is unknown.
    fn places(&mut self, folder: &str, path: &str) -> Places {
        let (places, links, lost) = self.look(folder, path);
        if let Some(linked) = places.linked.iter().find(|linked| !linked.is_empty()) {
            self.found.named.insert(linked.to_lowercase());
            let files = places
                .real
                .iter()
                .filter(|path| !self.folders.contains(*path));
            self.found
                .named
                .extend(files.map(|path| path.to_lowercase()));
        }
        self.found
            .named
            .extend(links.iter().chain(&lost).map(|link| link.to_lowercase()));
        for link in lost {
            self.unknown(&link);
        }
        places
    }

    /// Tools read their settings through links as well.
    fn settings_behind_links(&mut self) {
        let links: Vec<String> = self.links.values().map(|(link, _)| link.clone()).collect();
        for link in links {
            if let Some(target) = self.target_of(&link) {
                self.found.links.push((link, target));
            } else {
                let lower = link.to_lowercase();
                let inside = format!("{lower}/");
                let steering = &self.found.steering;
                if steering
                    .iter()
                    .any(|pattern| steers(pattern, &lower) || steers(pattern, &inside))
                {
                    self.unknown(&link);
                }
            }
        }
    }

    fn show(&mut self, path: &str) -> Result<Rc<str>, String> {
        if let Some(text) = self.shown.get(path) {
            return Ok(text.clone());
        }
        let bytes = branch::git_output(self.repo, &["show", &format!("{}:{path}", self.base)])
            .ok_or("a file the checks use cannot be read on the base")?;
        let text: Rc<str> = String::from_utf8_lossy(&bytes).into();
        self.shown.insert(path.to_string(), text.clone());
        Ok(text)
    }

    /// Follow a text that can be run from the folders `from`.
    fn visit(&mut self, key: String, text: Rc<str>, folder: &str, shell: bool, from: &[String]) {
        let next = self.texts.len();
        let at = *self.known.entry(key).or_insert(next);
        if at == next {
            self.texts.push(Text {
                text,
                folder: folder.to_string(),
                shell,
                given: BTreeSet::new(),
                from: Vec::new(),
                sourced_by: BTreeSet::new(),
                waits: true,
            });
            self.waiting.push(at);
        }
        self.give(at, from);
    }

    fn visit_file(&mut self, path: &str, text: Rc<str>, shell: bool, from: &[String]) {
        self.visit(file_key(path, shell), text, folder_of(path), shell, from);
    }

    /// Commands that are in no file of their own.
    fn shell(&mut self, text: &str, folder: &str, from: &[String]) {
        let key = format!("text\0{folder}\0{text}");
        self.visit(key, text.into(), folder, true, from);
    }

    fn give(&mut self, at: usize, from: &[String]) {
        let text = &mut self.texts[at];
        let before = text.given.len();
        text.given.extend(from.iter().cloned());
        if text.given.len() > before && !std::mem::replace(&mut text.waits, true) {
            self.waiting.push(at);
        }
    }

    fn follow(&mut self) -> Result<(), String> {
        while let Some(at) = self.waiting.pop() {
            self.now = at;
            let Text {
                text,
                folder,
                shell,
                given,
                sourced_by,
                ..
            } = &self.texts[at];
            let (text, folder, shell) = (text.clone(), folder.clone(), *shell);
            let callers: Vec<usize> = sourced_by.iter().copied().collect();
            let script = if shell {
                Script::parse(&text)
            } else {
                Script {
                    loose: vec![text.to_string()],
                    ..Script::default()
                }
            };
            let from = self.seen_folders(&script, &folder, given.iter());
            self.texts[at].waits = false;
            self.texts[at].from = from.clone();
            for caller in callers {
                self.give(caller, &from);
            }
            self.functions.extend(script.functions.iter().cloned());
            for word in script.words().collect::<BTreeSet<_>>() {
                self.names(word, &from, shell)?;
            }
            for command in &script.commands {
                self.command(command, &script, &folder, &from)?;
            }
        }
        // Only now is it known where each text can be run from.
        for (at, path, shown) in std::mem::take(&mut self.goes) {
            let there = |folder: &String| {
                let (places, ..) = self.look(folder, &path);
                places.real.is_empty() || places.real.iter().any(|path| self.folders.contains(path))
            };
            if !self.texts[at].from.iter().any(there) {
                self.unknown(&shown);
            }
        }
        let functions = &self.functions;
        self.found
            .unknown
            .retain(|program| !functions.contains(program));
        Ok(())
    }

    /// Where a path in a text can be seen from: the root, the text's own
    /// folder, those it is run from, and every folder it names, seen from any
    /// of these.
    fn seen_folders<'f>(
        &self,
        script: &Script,
        own: &str,
        given: impl Iterator<Item = &'f String>,
    ) -> Vec<String> {
        let named: BTreeSet<&str> = script.words().flat_map(pieces).collect();
        // `dirname` makes a folder of any path.
        let above = script.words().any(|word| word == "dirname");
        let mut from = vec![String::new()];
        let mut known = BTreeSet::from([String::new()]);
        let mut add = |from: &mut Vec<String>, folder: &str| {
            if known.insert(folder.to_string()) {
                from.push(folder.to_string());
            }
        };
        add(&mut from, own);
        for folder in given {
            add(&mut from, folder);
        }
        let mut at = 0;
        while let Some(start) = from.get(at).cloned() {
            at += 1;
            if above {
                add(&mut from, folder_of(&start));
            }
            for piece in &named {
                let (places, ..) = self.look(&start, piece);
                for path in &places.real {
                    // Also as written: `cd ..` goes back the way it came.
                    for name in [path.as_str(), places.name(path)] {
                        if self.folders.contains(path) {
                            add(&mut from, name);
                        } else if above && self.files.contains_key(path) {
                            add(&mut from, folder_of(name));
                        }
                    }
                }
            }
        }
        from
    }

    /// A command goes to the folder `to`. One that cannot be told, or that the
    /// base does not have, is unknown.
    fn goes_to(&mut self, command: &str, to: &Word, script: &Script) {
        let value = to
            .variable
            .as_ref()
            .and_then(|variable| script.value_of(variable).or_else(|| to.default.clone()));
        let text = value.as_deref().unwrap_or(&to.text);
        if text.starts_with(['/', '~']) || text == "-" {
            return;
        }
        let shown = format!("{command} {text}");
        if text.contains(['*', '?', '[', '{']) || !script.is_placed(to) {
            self.unknown(&shown);
            return;
        }
        let path = text.trim_start_matches('\0').trim_start_matches('/');
        if !path.is_empty() {
            self.goes.insert((self.now, path.to_string(), shown));
        }
    }

    /// Take in the files `word` names, and read those that are scripts.
    fn names(&mut self, word: &str, from: &[String], runs: bool) -> Result<(), String> {
        for piece in pieces(word) {
            let like_a_path = piece.contains(['/', '.']);
            for folder in from {
                let places = self.places(folder, piece);
                for path in &places.real {
                    let there = self.files.contains_key(path);
                    if there || (like_a_path && !self.folders.contains(path)) {
                        self.found.named.insert(path.to_lowercase());
                    }
                    if there {
                        self.read_script(path, places.name(path), runs, &places.from(from))?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Follow a file at the base when it is a script. One in another language
    /// that no shebang or mode marks counts only where something runs it: a
    /// module such a script imports is source.
    /// `name` is the path it is used by, which can be a link.
    fn read_script(
        &mut self,
        path: &str,
        name: &str,
        runs: bool,
        from: &[String],
    ) -> Result<(), String> {
        const SHELLS: [&str; 5] = [".sh", ".bash", ".zsh", ".ksh", ".bats"];
        const NO_TEXT: [&str; 4] = [".png", ".jpg", ".ico", ".wasm"];
        let ends = |list: &[&str]| {
            [path, name]
                .iter()
                .any(|path| list.iter().any(|end| path.to_lowercase().ends_with(end)))
        };
        if ends(&NO_TEXT) {
            return Ok(());
        }
        let make = is_make(path) || is_make(name);
        let bare = !name_of(path).contains('.');
        let marked = self.files.get(path) == Some(&true);
        if !(ends(&SHELLS) || marked || bare || make || (runs && ends(&OTHERS))) {
            return Ok(());
        }
        let text = self.show(path)?;
        let first = text.lines().next().unwrap_or_default();
        let shebang = first.starts_with("#!");
        if make {
            // Its rules are read when a command runs it. What it includes is
            // named by it.
            self.visit_file(path, text, false, from);
            return Ok(());
        }
        if bare && !marked && !shebang && !ends(&SHELLS) && !ends(&OTHERS) {
            return Ok(());
        }
        let shell = if shebang {
            ["sh", "bash", "zsh", "dash", "ksh"]
                .iter()
                .any(|shell| first.split(['/', ' ']).any(|part| part.trim() == *shell))
        } else {
            ends(&SHELLS)
        };
        self.visit_file(path, text, shell, from);
        Ok(())
    }

    fn unknown(&mut self, program: &str) {
        let shown: String = program
            .chars()
            .map(|c| if c == '\0' { '$' } else { c })
            .take(60)
            .collect();
        self.found.unknown.insert(shown);
    }

    /// One command: what steers its program, and what it runs in turn.
    fn command(
        &mut self,
        words: &[Word],
        script: &Script,
        folder: &str,
        from: &[String],
    ) -> Result<(), String> {
        let mut words = words;
        // Skip what stands before the program.
        loop {
            match words.first() {
                None => return Ok(()),
                Some(word) if word.is_assignment() => words = &words[1..],
                Some(word) if !word.quoted => match word.text.as_str() {
                    "if" | "then" | "else" | "elif" | "while" | "until" | "do" | "!" | "{"
                    | "time" => words = &words[1..],
                    "for" | "select" | "case" | "fi" | "done" | "esac" | "}" | "function"
                    | "in" => return Ok(()),
                    _ => break,
                },
                Some(_) => break,
            }
        }
        let (first, rest) = (&words[0], &words[1..]);
        if let Some(variable) = &first.variable {
            if matches!(variable.as_str(), "MAKE" | "SHELL") {
                let program = if variable == "MAKE" { "make" } else { "sh" };
                return self.program(program, rest, script, folder, from);
            }
            let value = script.value_of(variable).or_else(|| first.default.clone());
            return match value {
                Some(value) if !value.trim().is_empty() && !value.contains('\0') => {
                    let mut said = Script::parse(&value).commands.pop().unwrap_or_default();
                    // Its own variable again would never end.
                    if said.first().is_none_or(|word| word.variable.is_some()) {
                        self.unknown(&format!("${variable}"));
                        return Ok(());
                    }
                    said.extend(rest.iter().cloned());
                    self.command(&said, script, folder, from)
                }
                _ => {
                    self.unknown(&format!("${variable}"));
                    Ok(())
                }
            };
        }
        self.program(&first.text, rest, script, folder, from)
    }

    fn program(
        &mut self,
        program: &str,
        rest: &[Word],
        script: &Script,
        folder: &str,
        from: &[String],
    ) -> Result<(), String> {
        if program.is_empty() {
            return Ok(());
        }
        let path = program.trim_start_matches('\0').trim_start_matches('/');
        if program.contains('/') {
            let mut own = Vec::new();
            for folder in from {
                let places = self.places(folder, path);
                for path in &places.real {
                    if self.files.contains_key(path) {
                        own.push((path.clone(), places.from(from)));
                    }
                }
            }
            if !own.is_empty() {
                // Followed as a name. Without a `#!` line a shell runs it.
                for (path, from) in own {
                    let other = OTHERS.iter().any(|end| path.to_lowercase().ends_with(end));
                    if !other && !self.show(&path)?.starts_with("#!") {
                        self.follow_as(&path, true, &from)?;
                    }
                }
                return Ok(());
            }
            let installed = [
                "/bin/",
                "/usr/bin/",
                "/usr/local/bin/",
                "/opt/homebrew/bin/",
            ]
            .iter()
            .any(|place| program.starts_with(place))
                || program.contains("node_modules/.bin/")
                || program.contains("venv/bin/");
            if !installed {
                self.unknown(program);
                return Ok(());
            }
            return self.program(name_of(program), rest, script, folder, from);
        }
        let Some(steering) = steering(program) else {
            self.unknown(program);
            return Ok(());
        };
        self.found.steering.extend(steering.split_whitespace());
        let is = |list: &str| list.split_whitespace().any(|known| known == program);
        for to in other_folders(program, rest) {
            match to {
                Ok(to) => self.goes_to(&format!("{program} -C"), &to, script),
                Err(attached) => self.unknown(&format!("{program} {attached}")),
            }
        }
        let mut plain = arguments(rest);
        match program {
            "cd" | "pushd" => {
                let to = rest
                    .iter()
                    .find(|word| word.text == "-" || !word.text.starts_with(['-', '+']));
                if let Some(to) = to {
                    self.goes_to(program, to, script);
                }
            }
            "sh" | "bash" | "zsh" | "dash" | "ksh" => {
                match given_to_shell(rest) {
                    Given::Code(code) if code.text.contains('\0') => self.unknown("$"),
                    Given::Code(code) => self.shell(&code.text, folder, from),
                    Given::File(file) => self.given_file(program, file, script, from, true)?,
                    // What it is fed cannot be told.
                    Given::Input => self.unknown(program),
                    Given::Nothing => {}
                }
            }
            "." | "source" => match plain.next() {
                Some(file) => self.given_file(program, file, script, from, true)?,
                None => self.unknown(program),
            },
            "find" => {
                let at =
                    |word: &Word| word.text.starts_with("-exec") || word.text.starts_with("-ok");
                if let Some(at) = rest.iter().position(at) {
                    if matches!(rest[at].text.as_str(), "-execdir" | "-okdir") {
                        self.unknown("find -execdir");
                    }
                    return self.command(&rest[at + 1..], script, folder, from);
                }
            }
            "concurrently" => {
                for word in plain {
                    self.shell(&word.text, folder, from);
                }
            }
            "cargo" => {
                let named = plain.find(|word| !word.text.starts_with('+'));
                if let Some(named) = named {
                    let known = CARGO_COMMANDS
                        .split_whitespace()
                        .any(|known| known == named.text);
                    if !known {
                        self.unknown(&format!("cargo {}", named.text));
                    }
                }
            }
            "python" | "python3" => {
                if let Some(at) = rest.iter().position(|word| word.text == "-m") {
                    if let Some(module) = rest.get(at + 1) {
                        if steering_of_module(&module.text) {
                            self.found.steering.extend(PYTHON.split_whitespace());
                        } else {
                            self.unknown(&format!("{program} -m {}", module.text));
                        }
                    }
                } else if let Some(file) = given_to_other(rest) {
                    self.given_file(program, file, script, from, false)?;
                }
            }
            "node" | "tsx" | "ts-node" => {
                if let Some(file) = given_to_other(rest) {
                    self.given_file(program, file, script, from, false)?;
                }
            }
            "uv" | "poetry" | "pipenv" | "pdm" | "hatch" => {
                if plain.next().is_some_and(|word| word.text == "run") {
                    let at = rest.iter().position(|word| word.text == "run");
                    let after = &rest[at.map_or(0, |at| at + 1)..];
                    return self.looked_through(after, script, folder, from);
                }
            }
            "npm" | "pnpm" | "yarn" | "bun" => {
                return self.package_manager(program, rest, script, folder, from)
            }
            "npm-run-all" | "run-s" | "run-p" | "turbo" | "nx" | "lerna" => self.reach(None)?,
            "make" | "gmake" | "just" => self.make(program, rest, from)?,
            _ if is(PREFIXES) => return self.looked_through(rest, script, folder, from),
            _ => {}
        }
        Ok(())
    }

    /// The script an interpreter is given: it is one whatever its name and
    /// mode say. One that cannot be told is unknown.
    fn given_file(
        &mut self,
        program: &str,
        file: &Word,
        script: &Script,
        from: &[String],
        shell: bool,
    ) -> Result<(), String> {
        let value = file.variable.as_ref().and_then(|variable| {
            script
                .value_of(variable)
                .or_else(|| file.default.clone())
                .filter(|value| !value.trim().is_empty())
        });
        let text = value.as_deref().unwrap_or(&file.text);
        let mut there = false;
        for piece in pieces(text) {
            for folder in from {
                let places = self.places(folder, piece);
                for path in &places.real {
                    if self.files.contains_key(path) {
                        there = true;
                        self.found.named.insert(path.to_lowercase());
                        self.follow_as(path, shell, &places.from(from))?;
                        if matches!(program, "." | "source") {
                            self.sourced(path);
                        }
                    } else if piece == text && !self.folders.contains(path) {
                        // Only the branch may have it.
                        self.found.named.insert(path.to_lowercase());
                    }
                }
            }
        }
        let told = if text.contains('\0') {
            script.is_placed(file)
        } else {
            there || !text.contains(['*', '?', '[', '{'])
        };
        if !told || (!there && text.contains('\0')) {
            self.unknown(&format!("{program} {text}"));
        }
        Ok(())
    }

    /// Read a file at the base as what runs it does: a shell, or a program
    /// for another language.
    fn follow_as(&mut self, path: &str, shell: bool, from: &[String]) -> Result<(), String> {
        let text = self.show(path)?;
        // A built program is no text.
        if !text.contains('\0') {
            self.visit_file(path, text, shell, from);
        }
        Ok(())
    }

    /// The text followed now sources the file, and is left in its folder.
    fn sourced(&mut self, path: &str) {
        let Some(at) = self.known.get(&file_key(path, true)).copied() else {
            return;
        };
        if self.texts[at].sourced_by.insert(self.now) {
            let from = self.texts[at].from.clone();
            self.give(self.now, &from);
        }
    }

    /// The program that `rest`, the arguments of another one, starts.
    fn looked_through(
        &mut self,
        rest: &[Word],
        script: &Script,
        folder: &str,
        from: &[String],
    ) -> Result<(), String> {
        let mut at = 0;
        while let Some(word) = rest.get(at) {
            let text = word.text.as_str();
            let number = text.starts_with(|c: char| c.is_ascii_digit());
            if VALUED.split_whitespace().any(|valued| valued == text) {
                at += 2;
            } else if text.starts_with('-') || word.is_assignment() || number {
                at += 1;
            } else {
                // `npx tool@1.2` runs `tool`.
                let mut words = rest[at..].to_vec();
                if let Some((name, _)) = words[0]
                    .text
                    .split_once('@')
                    .filter(|(name, _)| !name.is_empty())
                {
                    words[0].text = name.to_string();
                }
                return self.command(&words, script, folder, from);
            }
        }
        Ok(())
    }

    fn package_manager(
        &mut self,
        program: &str,
        rest: &[Word],
        script: &Script,
        folder: &str,
        from: &[String],
    ) -> Result<(), String> {
        let after = |name: &str| {
            let at = rest.iter().position(|word| word.text == name);
            at.map_or(&rest[rest.len()..], |at| &rest[at + 1..])
        };
        let mut plain = arguments(rest);
        let mut named = plain.next();
        if program == "yarn" && named.is_some_and(|word| word.text == "workspace") {
            plain.next();
            named = plain.next();
        }
        self.reach(Some(""))?;
        let Some(named) = named else {
            return self.install();
        };
        match named.text.as_str() {
            "run" | "run-script" => match plain.next() {
                Some(name) => self.script_or_program(name, after(&name.text), script, folder, from),
                None => Ok(()),
            },
            "test" if program == "bun" => Ok(()),
            "test" | "t" | "tst" => self.reach(Some("test")),
            "start" | "stop" | "restart" => self.reach(Some(&named.text)),
            "ci" | "install" | "i" | "add" | "rebuild" => self.install(),
            "exec" | "x" | "dlx" => self.looked_through(after(&named.text), script, folder, from),
            "workspaces" | "recursive" | "multi" => self.reach(None),
            "audit" | "ls" | "list" | "pack" | "version" | "why" | "outdated" | "config"
            | "cache" | "store" | "prune" | "dedupe" | "view" | "info" => Ok(()),
            _ if program == "npm" => {
                self.unknown(&format!("npm {}", named.text));
                Ok(())
            }
            _ => self.script_or_program(named, after(&named.text), script, folder, from),
        }
    }

    fn install(&mut self) -> Result<(), String> {
        ["preinstall", "install", "postinstall", "prepare"]
            .iter()
            .try_for_each(|name| self.reach(Some(name)))
    }

    /// `yarn name`: a script of a `package.json`, else a program.
    fn script_or_program(
        &mut self,
        named: &Word,
        rest: &[Word],
        script: &Script,
        folder: &str,
        from: &[String],
    ) -> Result<(), String> {
        if named.text.contains(['\0', '*']) {
            return self.reach(None);
        }
        let scripts = self.scripts.iter().flatten();
        if scripts.into_iter().any(|(_, name, _)| *name == named.text) {
            return self.reach(Some(&named.text));
        }
        let mut words = vec![named.clone()];
        words.extend(rest.iter().cloned());
        self.command(&words, script, folder, from)
    }

    /// Follow the package scripts called `name`; `None`: every one, since it
    /// cannot be told which. Files are taken from all of them.
    fn reach(&mut self, name: Option<&str>) -> Result<(), String> {
        if self.scripts.is_none() {
            let packages = self.called(|path| name_of(path) == "package.json");
            let mut scripts = Vec::new();
            for (path, real) in packages {
                let text = self.show(&real)?;
                // One that is no JSON runs nothing.
                let Ok(package) = serde_json::from_str::<serde_json::Value>(&text) else {
                    continue;
                };
                for (name, text) in package["scripts"].as_object().into_iter().flatten() {
                    if let Some(text) = text.as_str() {
                        let folder = folder_of(&path).to_string();
                        scripts.push((folder, name.clone(), text.to_string()));
                    }
                }
            }
            for (folder, _, text) in &scripts {
                let script = Script::parse(text);
                let from = self.seen_folders(&script, folder, std::iter::empty());
                for word in script.words() {
                    self.names(word, &from, true)?;
                }
            }
            self.scripts = Some(scripts);
        }
        let scripts = self.scripts.clone().unwrap_or_default();
        for (folder, own, text) in scripts {
            let wanted = name.is_none_or(|name| {
                own == name
                    || own.strip_prefix("pre") == Some(name)
                    || own.strip_prefix("post") == Some(name)
            });
            // It is run from the folder of its package.
            if wanted && name != Some("") {
                self.shell(&text, &folder, &[]);
            }
        }
        Ok(())
    }

    /// The files at the base whose path is `wanted`, links to files as well:
    /// that path, and the file.
    fn called(&self, wanted: impl Fn(&str) -> bool) -> Vec<(String, String)> {
        let files = self.files.keys().map(|path| (path.clone(), path.clone()));
        let links = self.links.values().filter_map(|(link, _)| {
            let target = wanted(link).then(|| self.target_of(link))??;
            self.files
                .contains_key(&target)
                .then(|| (link.clone(), target))
        });
        files
            .filter(|(path, _)| wanted(path))
            .chain(links)
            .collect()
    }

    /// The recipes a `make` or `just` command runs, in the files it can see.
    fn make(&mut self, program: &str, rest: &[Word], from: &[String]) -> Result<(), String> {
        let just = program == "just";
        let mut files: BTreeSet<String> = BTreeSet::new();
        for folder in from {
            let used = self.called(|path| {
                let name = name_of(path).to_lowercase();
                folder_of(path) == folder
                    && if just {
                        matches!(name.as_str(), "justfile" | ".justfile")
                    } else {
                        matches!(name.as_str(), "makefile" | "gnumakefile")
                    }
            });
            files.extend(used.into_iter().map(|(_, file)| file));
        }
        for word in rest {
            for piece in pieces(&word.text) {
                for folder in from {
                    let real = self.places(folder, piece).real;
                    files.extend(
                        real.into_iter()
                            .filter(|path| self.files.contains_key(path)),
                    );
                }
            }
        }
        let goals: Vec<String> = arguments(rest)
            .filter(|word| !word.is_assignment())
            .map(|word| word.text.clone())
            .collect();
        // What the files include can hold the recipes as well.
        let mut texts = Vec::new();
        let mut queue: Vec<String> = files.into_iter().collect();
        let mut seen = BTreeSet::new();
        while let Some(path) = queue.pop() {
            if !seen.insert(path.clone()) {
                continue;
            }
            self.found.named.insert(path.to_lowercase());
            let text = self.show(&path)?;
            let own = folder_of(&path).to_string();
            let script = Script {
                loose: vec![text.to_string()],
                ..Script::default()
            };
            let from = self.seen_folders(&script, &own, from.iter());
            self.names(&text, &from, true)?;
            for line in text.lines() {
                let line = line.trim_start_matches('-').trim();
                let included = ["include ", "sinclude ", "import ", "mod "]
                    .iter()
                    .find_map(|word| line.strip_prefix(word));
                for piece in included.into_iter().flat_map(pieces) {
                    for folder in &from {
                        let real = self.places(folder, piece).real;
                        queue.extend(
                            real.into_iter()
                                .filter(|path| self.files.contains_key(path)),
                        );
                    }
                }
            }
            texts.push((own, text.to_string()));
        }
        for (folder, text) in recipes(&texts, &goals) {
            self.shell(&text, &folder, from);
        }
        Ok(())
    }
}

fn file_key(path: &str, shell: bool) -> String {
    format!("{}\0{path}", if shell { "shell" } else { "other" })
}

/// The folders a program is told to work in. One written as `-Cfolder` is an
/// error: no word names it, so nothing is looked for there.
fn other_folders(program: &str, rest: &[Word]) -> Vec<Result<Word, String>> {
    let options: &[&str] = match program {
        "make" | "gmake" => &["-C", "--directory"],
        "env" => &["-C", "--chdir"],
        "just" => &["-d", "--working-directory"],
        "uv" => &["--directory"],
        "pnpm" => &["-C", "--dir"],
        "npm" => &["--prefix"],
        "yarn" | "bun" => &["--cwd"],
        _ => return Vec::new(),
    };
    let mut found = Vec::new();
    for (at, word) in rest.iter().enumerate() {
        for option in options {
            let Some(tail) = word.text.strip_prefix(option) else {
                continue;
            };
            if tail.is_empty() {
                found.extend(rest.get(at + 1).cloned().map(Ok));
            } else if let Some(value) = tail.strip_prefix('=') {
                found.push(Ok(Word {
                    text: value.to_string(),
                    ..word.clone()
                }));
            } else if option.len() == 2 {
                found.push(Err(word.text.clone()));
            }
        }
    }
    found
}

fn is_make(path: &str) -> bool {
    let lower = path.to_lowercase();
    MAKE.split_whitespace()
        .chain(JUST.split_whitespace())
        .any(|pattern| steers(pattern, &lower))
}

fn steering_of_module(module: &str) -> bool {
    steering(module) == Some(PYTHON)
}

/// What a shell's arguments make it run.
enum Given<'w> {
    Code(&'w Word),
    File(&'w Word),
    /// What comes in on its input.
    Input,
    Nothing,
}

fn given_to_shell(rest: &[Word]) -> Given<'_> {
    let (mut code, mut input) = (false, false);
    let mut words = rest.iter();
    let mut first = None;
    while let Some(word) = words.next() {
        let text = word.text.as_str();
        match text {
            "--version" | "--help" => return Given::Nothing,
            "--rcfile" | "--init-file" => {
                words.next();
            }
            "-" | "--" => {
                first = words.next();
                break;
            }
            _ if text.starts_with("--") => {}
            _ if text.starts_with(['-', '+']) => {
                code |= text.starts_with('-') && text.contains('c');
                input |= text.starts_with('-') && text.contains('s');
                // `-o pipefail`, also as `-euo pipefail`.
                if text.contains(['o', 'O']) {
                    words.next();
                }
            }
            _ => {
                first = Some(word);
                break;
            }
        }
    }
    match first {
        Some(word) if code => Given::Code(word),
        Some(word) if !input => Given::File(word),
        _ => Given::Input,
    }
}

/// The script file among the arguments of python or node, if there is one.
fn given_to_other(rest: &[Word]) -> Option<&Word> {
    const TAKES_ONE: &str = "-W -X -r --require --import --loader --experimental-loader \
        --env-file --test-reporter --test-name-pattern -C --conditions --tsconfig";
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        match word.text.as_str() {
            "-c" | "-e" | "-p" | "-pe" | "--eval" | "--print" => return None,
            text if TAKES_ONE.split_whitespace().any(|option| option == text) => {
                words.next();
            }
            text if text.starts_with('-') => {}
            _ => return Some(word),
        }
    }
    None
}

/// The words of a command that are no options, nor the value of a known one.
fn arguments(rest: &[Word]) -> impl Iterator<Item = &Word> {
    let mut skip = false;
    rest.iter().filter(move |word| {
        if std::mem::take(&mut skip) {
            return false;
        }
        let option =
            word.text.starts_with('-') || word.text.starts_with('+') && word.text.len() > 1;
        // `bash -c` and `make -C` alike: the value is no name of a script.
        skip = VALUED.split_whitespace().any(|valued| valued == word.text);
        !option && word.text != "--"
    })
}

/// The recipes `goals` need, with the assignments they can use before each.
/// Every recipe when a goal or what it needs is not plain.
fn recipes(files: &[(String, String)], goals: &[String]) -> Vec<(String, String)> {
    struct Rule {
        folder: String,
        targets: Vec<String>,
        needs: Vec<String>,
        recipe: String,
    }
    let mut rules: Vec<Rule> = Vec::new();
    let mut settings = String::new();
    for (folder, text) in files {
        let mut open = false;
        let joined = text.replace("\\\n", " ");
        for line in joined.lines() {
            if line.starts_with([' ', '\t']) {
                if let (true, Some(rule)) = (open, rules.last_mut()) {
                    rule.recipe
                        .push_str(line.trim_start().trim_start_matches(['@', '-', '+']));
                    rule.recipe.push('\n');
                }
                continue;
            }
            let line = line.split(" #").next().unwrap_or(line).trim_end();
            if line.is_empty() || line.starts_with(['#', '[']) {
                continue;
            }
            let assigns = line.split_once('=').filter(|(name, _)| {
                !name
                    .trim_end_matches([':', '?', '+', '!', ' '])
                    .contains([' ', ':'])
            });
            if let Some((name, value)) = assigns {
                let name = name.trim_end_matches([':', '?', '+', '!', ' ']);
                let value = value.trim().trim_matches(['"', '\'']);
                settings.push_str(&format!("{name}='{}'\n", value.replace('\'', "")));
                open = false;
                continue;
            }
            let Some((targets, needs)) = line.split_once(':') else {
                open = false;
                continue;
            };
            let (needs, inline) = needs.split_once(';').unwrap_or((needs, ""));
            let list = |text: &str| -> Vec<String> {
                text.trim_start_matches(':')
                    .split_whitespace()
                    .map(|word| word.trim_matches(['@', '(', ')', '&']).to_string())
                    .filter(|word| !word.is_empty() && word != "|")
                    .collect()
            };
            rules.push(Rule {
                folder: folder.clone(),
                targets: list(targets),
                needs: list(needs),
                recipe: format!("{inline}\n"),
            });
            open = true;
        }
    }
    let mut wanted: Vec<String> = goals.to_vec();
    if wanted.is_empty() {
        let first = rules
            .iter()
            .flat_map(|rule| rule.targets.first())
            .find(|target| !target.starts_with('.'));
        wanted.extend(first.cloned());
    }
    let mut seen = BTreeSet::new();
    let mut all = false;
    while let Some(goal) = wanted.pop() {
        if !seen.insert(goal.clone()) {
            continue;
        }
        all |= goal.contains(['$', '%', '*', '\0']);
        for rule in rules.iter().filter(|rule| rule.targets.contains(&goal)) {
            wanted.extend(rule.needs.iter().cloned());
        }
    }
    // `$(MAKE) name` in a recipe is a command of its own and comes back here.
    rules
        .iter()
        .filter(|rule| {
            all || rule.targets.iter().any(|target| {
                seen.contains(target)
                    || (target.contains(['$', '%']) && !rule.recipe.trim().is_empty())
            })
        })
        .filter(|rule| !rule.recipe.trim().is_empty())
        .map(|rule| (rule.folder.clone(), format!("{settings}{}", rule.recipe)))
        .collect()
}

/// What of a word can be a path: the word, and what stands between the marks
/// that join things to one. A leading variable or `$(...)` and its slash are
/// dropped; any other makes it no path.
fn pieces(word: &str) -> impl Iterator<Item = &str> {
    let marks = |c: char| c.is_whitespace() || "=:,;\"'`()<>|&[]{}".contains(c);
    std::iter::once(word)
        .chain(word.split(marks).filter(move |piece| *piece != word))
        .map(|piece| match piece.strip_prefix('\0') {
            Some(rest) => rest.trim_start_matches('/'),
            None => match piece.strip_prefix('$') {
                // A script in another language, or a make file.
                Some(rest) => rest.split_once('/').map_or("", |(_, rest)| rest),
                None => piece,
            },
        })
        .filter(|piece| !piece.is_empty() && !piece.contains(['\0', '*', '?', '\n']))
}

#[derive(Debug, Clone, Default)]
struct Word {
    /// Without quotes; `\0` stands for what only the shell knows.
    text: String,
    /// The word is this one variable, and `${name:-default}`.
    variable: Option<String>,
    default: Option<String>,
    quoted: bool,
    /// What each `\0` stands for.
    holes: Vec<Hole>,
}

/// What stands where only the shell knows the text, as far as it tells a
/// folder.
#[derive(Debug, Clone)]
enum Hole {
    /// The script itself, its folder, the current one, or the root.
    Place,
    /// A variable, and what its default is made of.
    Variable(String, Option<Box<Hole>>),
    /// Made of these, all of which have to be told.
    Of(Vec<Hole>),
    Unknown,
}

/// `text` is a path, or one that starts with its only hole.
fn hole_leads(text: &str) -> bool {
    match text.strip_prefix('\0') {
        Some(rest) => !rest.contains('\0') && (rest.is_empty() || rest.starts_with('/')),
        None => !text.contains('\0'),
    }
}

impl Word {
    /// What the word is made of, seen as a path.
    fn hole(&self) -> Hole {
        let value = match self.text.split_once('=') {
            Some((_, value)) if self.is_assignment() => value,
            _ => &self.text,
        };
        if hole_leads(value) && value.matches('\0').count() == self.holes.len() {
            Hole::Of(self.holes.clone())
        } else {
            Hole::Unknown
        }
    }

    fn is_assignment(&self) -> bool {
        self.text.split_once('=').is_some_and(|(name, _)| {
            let name = name.trim_end_matches('+');
            !name.is_empty()
                && !name.starts_with(|c: char| c.is_ascii_digit())
                && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
    }
}

/// Shell text taken apart, well enough to see which programs it starts.
#[derive(Debug, Default)]
struct Script {
    commands: Vec<Vec<Word>>,
    /// Words outside commands: redirections, lists, here-documents.
    loose: Vec<String>,
    functions: BTreeSet<String>,
}

/// `tail` is what follows the name in `${name...}`.
fn variable_hole(name: &str, tail: &str, default: Option<Hole>) -> Hole {
    match name {
        // `${0%/*}` and `${BASH_SOURCE[0]}` as well.
        "0" | "BASH_SOURCE" | "PWD" | "OLDPWD" | "CURDIR" => Hole::Place,
        _ if tail.is_empty() || default.is_some() => {
            Hole::Variable(name.to_string(), default.map(Box::new))
        }
        _ => Hole::Unknown,
    }
}

struct Lexer {
    chars: Vec<char>,
    at: usize,
    out: Script,
    command: Vec<Word>,
    word: Option<Word>,
    /// The next word is a redirection's.
    redirect: bool,
    /// Here-documents whose text starts on the next line.
    documents: Vec<String>,
    /// For each open `case`: whether a pattern comes next.
    cases: Vec<bool>,
}

impl Script {
    fn parse(text: &str) -> Self {
        let mut lexer = Lexer {
            chars: text.chars().collect(),
            at: 0,
            out: Script::default(),
            command: Vec::new(),
            word: None,
            redirect: false,
            documents: Vec::new(),
            cases: Vec::new(),
        };
        lexer.run();
        lexer.out
    }

    fn words(&self) -> impl Iterator<Item = &str> {
        self.commands
            .iter()
            .flatten()
            .map(|word| word.text.as_str())
            .chain(self.loose.iter().map(String::as_str))
    }

    /// Whether it can be told where the path `word` leads: to a folder that
    /// `seen_folders` finds.
    fn is_placed(&self, word: &Word) -> bool {
        self.is_told(&word.hole(), &mut Vec::new())
    }

    fn is_told(&self, hole: &Hole, seen: &mut Vec<String>) -> bool {
        match hole {
            Hole::Place => true,
            Hole::Unknown => false,
            Hole::Of(holes) => holes.iter().all(|hole| self.is_told(hole, seen)),
            Hole::Variable(name, default) => {
                let sets = |word: &&Word| {
                    word.is_assignment()
                        && word.text.split_once('=').is_some_and(|(own, _)| {
                            own.strip_suffix('+').unwrap_or(own) == name.as_str()
                        })
                };
                let mut set = self.commands.iter().flatten().filter(sets);
                match (set.next(), set.next()) {
                    (Some(word), None) if !seen.contains(name) => {
                        seen.push(name.clone());
                        let told = self.is_told(&word.hole(), seen);
                        seen.pop();
                        told
                    }
                    (_, Some(_)) => false,
                    _ => default
                        .as_ref()
                        .is_some_and(|default| self.is_told(default, seen)),
                }
            }
        }
    }

    /// What `$(...)` around this text stands for.
    fn hole(&self) -> Hole {
        let tells = |command: &Vec<Word>| {
            let is = |at: usize, text: &str| command.get(at).is_some_and(|word| word.text == text);
            match command.first().map(|word| word.text.as_str()) {
                Some("cd" | "pwd" | "dirname" | "realpath" | "readlink" | ":") => true,
                Some("git") => is(1, "rev-parse") && is(2, "--show-toplevel"),
                _ => false,
            }
        };
        if self.commands.is_empty() || !self.commands.iter().all(tells) {
            return Hole::Unknown;
        }
        Hole::Of(self.commands.iter().flatten().map(Word::hole).collect())
    }

    /// What the text itself sets a variable to, when it does so once.
    fn value_of(&self, variable: &str) -> Option<String> {
        let mut values = self.commands.iter().flatten().filter_map(|word| {
            let (name, value) = word.text.split_once('=')?;
            (name == variable).then(|| match (&word.default, value) {
                (Some(default), "\0") => default.clone(),
                _ => value.to_string(),
            })
        });
        values.next().filter(|_| values.next().is_none())
    }
}

impl Lexer {
    fn peek(&self, ahead: usize) -> char {
        self.chars.get(self.at + ahead).copied().unwrap_or('\n')
    }

    fn push(&mut self, c: char) {
        self.word.get_or_insert_with(Word::default).text.push(c);
    }

    fn end_word(&mut self) {
        let Some(word) = self.word.take() else {
            return;
        };
        if std::mem::take(&mut self.redirect) {
            self.out.loose.push(word.text);
            return;
        }
        self.command.push(word);
        let is = |at: usize, text: &str| {
            self.command
                .get(at)
                .is_some_and(|word| !word.quoted && word.text == text)
        };
        let start = self.command.len().saturating_sub(3);
        if self.command.len() >= 3 && is(start, "case") && is(start + 2, "in") {
            self.cases.push(true);
            self.end_command();
        }
    }

    fn end_command(&mut self) {
        self.end_word();
        self.redirect = false;
        let command = std::mem::take(&mut self.command);
        if command
            .first()
            .is_some_and(|word| !word.quoted && word.text == "esac")
        {
            self.cases.pop();
        }
        if let [first, name, ..] = command.as_slice() {
            if first.text == "function" {
                self.out.functions.insert(name.text.clone());
            }
        }
        if !command.is_empty() {
            self.out.commands.push(command);
        }
    }

    /// Whether the text is inside `[[ ... ]]`.
    fn in_test(&self) -> bool {
        self.command.iter().any(|word| word.text == "[[")
            && self.command.last().is_none_or(|word| word.text != "]]")
    }

    /// The index of the bracket that closes the one before `from`.
    fn closing(&self, from: usize, open: char, close: char) -> usize {
        let (mut depth, mut at) = (1, from);
        while at < self.chars.len() {
            match self.chars[at] {
                '\\' => at += 1,
                '\'' => {
                    at += 1;
                    while at < self.chars.len() && self.chars[at] != '\'' {
                        at += 1;
                    }
                }
                c if c == open => depth += 1,
                c if c == close => {
                    depth -= 1;
                    if depth == 0 {
                        return at;
                    }
                }
                _ => {}
            }
            at += 1;
        }
        self.chars.len()
    }

    fn text(&self, from: usize, to: usize) -> String {
        let to = to.min(self.chars.len());
        self.chars[from.min(to)..to].iter().collect()
    }

    /// Commands inside another one.
    fn inner(&mut self, text: &str) -> Hole {
        let inner = Script::parse(text);
        let hole = inner.hole();
        self.out.commands.extend(inner.commands);
        self.out.loose.extend(inner.loose);
        self.out.functions.extend(inner.functions);
        hole
    }

    /// `$...` at the current place.
    fn expansion(&mut self) {
        let alone = self.word.as_ref().is_none_or(|word| word.text.is_empty());
        let mut variable = None;
        let mut default = None;
        let mut hole = Hole::Unknown;
        match self.peek(1) {
            '(' if self.peek(2) == '(' => {
                self.at = self.closing(self.at + 2, '(', ')') + 1;
            }
            '(' => {
                let end = self.closing(self.at + 2, '(', ')');
                let text = self.text(self.at + 2, end);
                self.at = end + 1;
                // `$(NAME)` is a variable in a make file, and hardly ever a
                // command in a shell script.
                let name = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_';
                if !text.is_empty() && text.chars().all(name) {
                    hole = variable_hole(&text, "", None);
                    variable = Some(text);
                } else {
                    hole = self.inner(&text);
                }
            }
            '{' => {
                let end = self.closing(self.at + 2, '{', '}');
                let text = self.text(self.at + 2, end);
                self.at = end + 1;
                let name = |c: char| !(c.is_ascii_alphanumeric() || c == '_');
                let split = text.find(name).unwrap_or(text.len());
                let (head, tail) = text.split_at(split);
                variable = Some(head.to_string());
                default = [":-", "-", ":=", "="]
                    .iter()
                    .find_map(|mark| tail.strip_prefix(mark))
                    .map(|value| value.trim_matches(['"', '\'']).to_string());
                if let Some(default) = &default {
                    self.out.loose.push(default.clone());
                }
                let inside = match &default {
                    Some(default) => default.as_str(),
                    None => tail,
                };
                let made_of = if text.contains("$(") {
                    self.inner(&format!(": {inside}"))
                } else if inside.contains(['$', '`']) {
                    Script::parse(&format!(": {inside}")).hole()
                } else {
                    Hole::Of(Vec::new())
                };
                hole = variable_hole(head, tail, default.is_some().then_some(made_of));
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                let mut end = self.at + 1;
                while self
                    .chars
                    .get(end)
                    .is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_')
                {
                    end += 1;
                }
                let name = self.text(self.at + 1, end);
                hole = variable_hole(&name, "", None);
                variable = Some(name);
                self.at = end;
            }
            c if c.is_ascii_digit() || "@*#?$!-".contains(c) => {
                if c == '0' {
                    hole = Hole::Place;
                }
                self.at += 2;
            }
            _ => {
                self.at += 1;
                self.push('$');
                return;
            }
        }
        let word = self.word.get_or_insert_with(Word::default);
        if default.is_some() {
            word.default = default;
        }
        word.variable = variable.filter(|_| alone);
        word.text.push('\0');
        word.holes.push(hole);
    }

    /// A place whose text only the shell knows.
    fn push_hole(&mut self, hole: Hole) {
        let word = self.word.get_or_insert_with(Word::default);
        word.text.push('\0');
        word.holes.push(hole);
    }

    fn quoted(&mut self) {
        self.word.get_or_insert_with(Word::default).quoted = true;
        self.at += 1;
        while self.at < self.chars.len() {
            match self.chars[self.at] {
                '"' => break,
                '\\' => {
                    self.at += 1;
                    let c = self.peek(0);
                    if c != '\n' {
                        self.push(c);
                    }
                    self.at += 1;
                }
                '$' => {
                    let before = self.word.as_ref().and_then(|word| word.variable.clone());
                    self.expansion();
                    if before.is_some() {
                        if let Some(word) = &mut self.word {
                            word.variable = None;
                        }
                    }
                }
                '`' => self.backquoted(),
                c => {
                    self.push(c);
                    if let Some(word) = &mut self.word {
                        word.variable = None;
                    }
                    self.at += 1;
                }
            }
        }
        self.at += 1;
    }

    fn backquoted(&mut self) {
        let mut end = self.at + 1;
        while end < self.chars.len() && self.chars[end] != '`' {
            end += if self.chars[end] == '\\' { 2 } else { 1 };
        }
        let text = self.text(self.at + 1, end);
        let hole = self.inner(&text);
        self.push_hole(hole);
        self.at = end + 1;
    }

    /// The text of the here-documents that start on this line.
    fn read_documents(&mut self) {
        for mark in std::mem::take(&mut self.documents) {
            loop {
                let from = self.at;
                while self.at < self.chars.len() && self.chars[self.at] != '\n' {
                    self.at += 1;
                }
                let line = self.text(from, self.at);
                let last = self.at >= self.chars.len();
                self.at += 1;
                if line.trim() == mark {
                    break;
                }
                self.out.loose.push(line);
                if last {
                    break;
                }
            }
        }
    }

    fn redirection(&mut self) {
        // The number before it is a file descriptor.
        if self
            .word
            .as_ref()
            .is_some_and(|word| word.text.chars().all(|c| c.is_ascii_digit()))
        {
            self.word = None;
        }
        self.end_word();
        if self.peek(0) == '<' && self.peek(1) == '<' && self.peek(2) != '<' {
            self.at += 2;
            if self.peek(0) == '-' {
                self.at += 1;
            }
            while self.peek(0) == ' ' {
                self.at += 1;
            }
            let from = self.at;
            while !self.peek(0).is_whitespace() && !";|&)".contains(self.peek(0)) {
                self.at += 1;
            }
            let mark = self.text(from, self.at).replace(['"', '\'', '\\'], "");
            self.documents.push(mark);
            return;
        }
        while "<>&|".contains(self.peek(0)) && self.at < self.chars.len() {
            self.at += 1;
        }
        self.redirect = true;
    }

    fn run(&mut self) {
        while self.at < self.chars.len() {
            let c = self.chars[self.at];
            let pattern = self.cases.last() == Some(&true);
            match c {
                '\n' => {
                    self.end_command();
                    self.at += 1;
                    self.read_documents();
                }
                c if c.is_whitespace() => {
                    self.end_word();
                    self.at += 1;
                }
                '#' if self.word.is_none() => {
                    while self.at < self.chars.len() && self.chars[self.at] != '\n' {
                        self.at += 1;
                    }
                }
                '\\' => {
                    if self.peek(1) != '\n' {
                        let next = self.peek(1);
                        self.push(next);
                    }
                    self.at += 2;
                }
                '\'' => {
                    self.word.get_or_insert_with(Word::default).quoted = true;
                    self.at += 1;
                    while self.at < self.chars.len() && self.chars[self.at] != '\'' {
                        let c = self.chars[self.at];
                        self.push(c);
                        self.at += 1;
                    }
                    self.at += 1;
                }
                '"' => self.quoted(),
                '`' => self.backquoted(),
                '$' => self.expansion(),
                '{' if self.peek(1) == '{' => {
                    // A value of a just file.
                    while self.at < self.chars.len()
                        && !(self.chars[self.at] == '}' && self.peek(1) == '}')
                    {
                        self.at += 1;
                    }
                    self.at += 2;
                    self.push_hole(Hole::Unknown);
                }
                '&' if self.peek(1) == '>' => self.redirection(),
                '<' | '>' if !self.in_test() => self.redirection(),
                '&' | '|' | ';' | '(' | ')' | '<' | '>' if self.in_test() => {
                    self.end_word();
                    self.at += 1;
                }
                '(' => {
                    let list = self
                        .word
                        .as_ref()
                        .is_some_and(|word| word.text.ends_with('='));
                    let after = (1..).find(|ahead| self.peek(*ahead) != ' ').unwrap_or(1);
                    if list {
                        let end = self.closing(self.at + 1, '(', ')');
                        let text = self.text(self.at + 1, end);
                        self.out.loose.push(text);
                        self.word = None;
                        self.at = end + 1;
                    } else if self.peek(after) == ')' && !pattern {
                        self.end_word();
                        if let Some(name) = self.command.pop() {
                            self.out.functions.insert(name.text);
                        }
                        self.command.clear();
                        self.at += after + 1;
                    } else if self.peek(1) == '(' && self.command.is_empty() {
                        self.at = self.closing(self.at + 1, '(', ')') + 1;
                    } else {
                        if !pattern {
                            self.end_command();
                        }
                        self.at += 1;
                    }
                }
                ')' if pattern => {
                    self.word = None;
                    self.command.clear();
                    if let Some(open) = self.cases.last_mut() {
                        *open = false;
                    }
                    self.at += 1;
                }
                '|' if pattern => {
                    self.end_word();
                    self.at += 1;
                }
                ';' if self.peek(1) == ';' => {
                    self.end_command();
                    if let Some(open) = self.cases.last_mut() {
                        *open = true;
                    }
                    self.at += 2;
                }
                '&' | '|' | ';' | ')' => {
                    self.end_command();
                    self.at += 1;
                }
                c => {
                    self.push(c);
                    if let Some(word) = &mut self.word {
                        word.variable = None;
                    }
                    self.at += 1;
                }
            }
        }
        self.end_command();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::PathBuf;
    use std::process::Command;

    struct Repo(PathBuf);

    impl Repo {
        fn new(name: &str, files: &[(&str, &str)]) -> Self {
            let root = std::env::temp_dir().join(format!("checks-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            for (path, text) in files {
                let path = root.join(path);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                if let Some(target) = text.strip_prefix("-> ") {
                    std::os::unix::fs::symlink(target, &path).unwrap();
                    continue;
                }
                fs::write(&path, text).unwrap();
                if text.starts_with("#!") {
                    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
                }
            }
            for args in [
                vec!["init", "--quiet", "-b", "main"],
                vec!["add", "-A"],
                vec!["commit", "--quiet", "--allow-empty", "-m", "base"],
            ] {
                let done = Command::new("git")
                    .arg("-C")
                    .arg(&root)
                    .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
                    .args(args)
                    .status();
                assert!(done.unwrap().success());
            }
            Self(root)
        }

        fn checks(&self, test: &str) -> CheckFiles {
            of(&self.0, "main", &policy(test)).unwrap()
        }
    }

    fn policy(test: &str) -> ProjectConfig {
        serde_json::from_value(json!({"commands": {"test": test}})).unwrap()
    }

    fn among(checks: &CheckFiles, paths: &[&str]) -> Vec<String> {
        let paths: Vec<String> = paths.iter().map(|path| path.to_string()).collect();
        checks.among(&paths)
    }

    #[track_caller]
    fn known(checks: &CheckFiles) {
        assert!(checks.unknown.is_empty(), "{:?}", checks.unknown);
    }

    #[test]
    fn checkfiles_knows_this_repository_and_what_init_writes() {
        let repo = Repo::new("own", &[("Cargo.toml", ""), ("src/lib.rs", "")]);
        for command in [
            "cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings",
            "cargo test --locked",
            "cargo check",
            "cargo +nightly test",
            "npm run test",
            "npm test",
            "pnpm test",
            "yarn test",
            "bun run test",
            "bun test",
            "python3 -m pytest",
            "uv run --with x pytest -q",
            "timeout 60 env A=b go test ./...",
            "npx --yes eslint@9 .",
            "bash -c 'cargo test'",
        ] {
            let checks = repo.checks(command);
            // `npm run test` where no package has such a script runs nothing.
            if !command.contains("run test") && !command.contains("yarn") {
                known(&checks);
            }
        }
        let checks = repo.checks("cargo test --locked");
        let steer = [
            "Cargo.toml",
            "crates/a/build.rs",
            ".cargo/config.toml",
            "web/clippy.toml",
            "cargo.LOCK",
            ".gitattributes",
            "a/.gitmodules",
            "rust-toolchain.toml",
        ];
        assert_eq!(among(&checks, &steer), steer);
        // Tests, sources, and the settings of tools that are not used.
        let others = [
            "tests/a.rs",
            "src/lib.rs",
            "package.json",
            "go.mod",
            "Makefile",
        ];
        assert!(among(&checks, &others).is_empty());
    }

    #[test]
    fn checkfiles_follows_scripts_until_nothing_new_turns_up() {
        let repo = Repo::new(
            "scripts",
            &[
                ("check.sh", "#!/bin/sh\nset -e\n. \"$(dirname \"$0\")/ci/lib.sh\"\nrun_all\n"),
                (
                    "ci/lib.sh",
                    "run_all() { \"$DIR/more\"; }\ncase \"$1\" in\n  a|b) echo x ;;\n  *) true ;;\nesac\nfor f in a b; do echo \"$f\"; done\n",
                ),
                ("ci/more", "#!/usr/bin/env bash\nif [[ -n $X && ( $Y ) ]]; then node tools/run.mjs --list=data/cases.txt; fi\n"),
                ("tools/run.mjs", "import { x } from \"./helper.mjs\";\n"),
                ("tools/helper.mjs", "import y from \"../src/app.mjs\";\n"),
                ("src/app.mjs", ""),
                ("data/cases.txt", ""),
                ("README.md", ""),
            ],
        );
        let checks = repo.checks("./check.sh");
        known(&checks);
        let files = [
            "check.sh",
            "ci/lib.sh",
            "ci/more",
            "tools/run.mjs",
            "data/cases.txt",
            "tools/helper.mjs",
        ];
        assert_eq!(among(&checks, &files), files);
        assert!(among(&checks, &["README.md", "src/app.mjs", "ci/other.sh"]).is_empty());
    }

    /// v1 of T-22: a word of the command had marked the wrapper as read, so it
    /// was never followed as the shell script it is.
    #[test]
    fn checkfiles_follows_a_script_an_interpreter_is_given_whatever_its_name() {
        let repo = Repo::new(
            "given",
            &[
                ("ci/run.sh", "sh ci/tests.sh\n"),
                ("ci/run", "sh ci/tests.sh\n"),
                ("ci/run.txt", "sh ci/tests.sh\n"),
                ("ci/other", "#!/usr/bin/env python3\nsh ci/tests.sh\n"),
                ("ci/twice", "sh ci/run\n"),
                ("ci/tests.sh", "echo base-check\n"),
                ("ci/python", "open('ci/tests.sh')\n"),
                ("run", "sh ci/tests.sh\n"),
            ],
        );
        for command in [
            "sh ci/run.sh",
            "sh ci/run",
            "sh ./ci/run",
            "sh run",
            "sh ci/run.txt",
            "sh ci/other",
            "sh ci/twice",
            "/bin/sh ci/run",
            "ci/run",
            ". ci/run",
            "bash -eu ci/run",
            "bash -eo pipefail ci/run",
            "bash -o pipefail -- ci/run",
            "bash --norc ci/run",
            "sh -ec 'sh ci/run'",
            "timeout 60 sh ci/run",
            "cd ci && sh run",
            "S=ci/run; sh $S",
            "sh \"${S:-ci/run}\"",
            "sh \"$(pwd)/ci/run\"",
            "python3 ci/python",
            "python3 -W error ci/python",
            "node --require ./x.js ci/python",
        ] {
            let checks = repo.checks(command);
            known(&checks);
            let found = among(&checks, &["ci/tests.sh"]);
            assert_eq!(found, ["ci/tests.sh"], "{command}");
        }
        // One that only the branch has.
        let checks = repo.checks("sh check");
        known(&checks);
        assert_eq!(among(&checks, &["check"]), ["check"]);
    }

    #[test]
    fn checkfiles_asks_when_it_cannot_tell_which_script_runs() {
        let repo = Repo::new(
            "unresolved",
            &[("ci/run", "mystery\n"), ("ci/a.sh", "true\n")],
        );
        for (command, program) in [
            ("sh $X", "sh $"),
            ("sh \"$@\"", "sh $"),
            ("sh ci/$X", "sh ci/$"),
            (". \"$X/lib.sh\"", ". $/lib.sh"),
            ("sh ci/*.sh", "sh ci/*.sh"),
            ("find ci -exec sh {} \\;", "sh {}"),
            ("cat ci/a.sh | sh", "sh"),
            ("bash -s < ci/a.sh", "bash"),
            ("python3 $X", "python3 $"),
            // Followed as shell, its unknown program shows.
            ("sh ci/run", "mystery"),
            ("ci/run", "mystery"),
        ] {
            let unknown = repo.checks(command).unknown;
            assert_eq!(unknown, [program.to_string()].into(), "{command}");
        }
        for command in ["bash --version", "python3 --version", "python3 -c 'x' $Y"] {
            known(&repo.checks(command));
        }
    }

    #[test]
    fn checkfiles_sees_paths_from_the_folder_a_command_goes_to() {
        let repo = Repo::new(
            "cd",
            &[("web/check.sh", "exec node test.js\n"), ("web/test.js", "")],
        );
        let checks = repo.checks("cd web && sh check.sh");
        known(&checks);
        assert_eq!(
            among(&checks, &["web/check.sh", "web/test.js", "test.sh"]).len(),
            2
        );
        // One that only the branch has.
        let checks = repo.checks("cargo test && sh ci/new.sh");
        assert_eq!(among(&checks, &["ci/new.sh"]), ["ci/new.sh"]);
    }

    /// v2 of T-22: a wrapper was followed without the folder it is run from.
    #[test]
    fn checkfiles_carries_the_folder_into_the_scripts_a_script_runs() {
        let repo = Repo::new(
            "carried",
            &[
                ("ci/run", "sh tests.sh\n"),
                ("ci/scripts/run", "sh tests.sh\n"),
                ("ci/scripts/deep/run", "sh scripts/run\n"),
                ("ci/scripts/marked", "#!/bin/sh\nsh tests.sh\n"),
                ("ci/scripts/read.py", "open('tests.sh')\n"),
                ("ci/scripts/up", "cd .. && sh tests.sh\n"),
                ("ci/tests.sh", "echo base-check\n"),
                ("ci/rules/x.mk", "test:\n\tsh tests.sh\n"),
                ("run", "sh tests.sh\n"),
                ("both", "sh run\ncd ci\nsh ../run\n"),
                ("enter", "cd ci\n"),
                ("sources", ". ./enter\nsh tests.sh\n"),
                ("lib", "enter_it() { cd ci; }\n"),
                ("calls", ". ./lib\nenter_it\nsh ../run\n"),
                ("own/go", "cd \"$(dirname \"$0\")/../ci\" && sh scripts/run\n"),
                ("own/root", "ROOT=\"$(cd \"$(dirname \"${BASH_SOURCE[0]}\")/..\" && pwd)\"\ncd \"$ROOT/ci\"\nsh scripts/run\n"),
                ("own/loop", "cd ci\nsh ../own/loop\nsh ../run\n"),
            ],
        );
        for command in [
            "cd ci && sh run",
            "cd ci && sh scripts/run",
            "cd ci && sh scripts/deep/run",
            "cd ci && scripts/marked",
            "cd ci && . scripts/run",
            "cd ci && python3 scripts/read.py",
            "cd ci && make -f rules/x.mk test",
            "make -C ci -f rules/x.mk test",
            "env -C ci sh scripts/run",
            "cd ci && sh -c 'sh scripts/run'",
            "cd ci/scripts && sh up",
            "cd ci; cd scripts; sh up",
            "pushd ci && sh scripts/run && popd",
            "cd -P ci && sh scripts/run",
            "D=ci; cd $D && sh scripts/run",
            "cd \"${D:-ci}\" && sh scripts/run",
            "cd \"$(dirname ci/run)\" && sh scripts/run",
            "cd \"$(git rev-parse --show-toplevel)/ci\" && sh scripts/run",
            // The same file, first from one folder and then from another.
            "sh run; cd ci && sh ../run",
            "cd ci && sh ../run; cd .. && sh run",
            "sh both",
            // What a sourced file does to the folder, its caller sees.
            "sh sources",
            "sh calls",
            "sh own/go",
            "sh own/root",
            "sh own/loop",
        ] {
            let checks = repo.checks(command);
            known(&checks);
            let found = among(&checks, &["ci/tests.sh"]);
            assert_eq!(found, ["ci/tests.sh"], "{command}");
        }
        // Where nothing goes to the folder, its file is none.
        let checks = repo.checks("sh run");
        assert!(among(&checks, &["ci/tests.sh"]).is_empty());
    }

    #[test]
    fn checkfiles_asks_when_it_cannot_tell_the_folder() {
        let repo = Repo::new(
            "folder",
            &[
                ("run", "sh tests.sh\n"),
                ("goes", "cd \"$1\" && sh ../run\n"),
                ("ci/tests.sh", "true\n"),
                ("tests.sh", "true\n"),
            ],
        );
        for (command, shown) in [
            ("cd $X && sh ../run", "cd $"),
            ("cd \"$X/ci\" && sh ../run", "cd $/ci"),
            ("cd c$X && sh ../run", "cd c$"),
            ("cd c* && sh ../run", "cd c*"),
            ("cd \"$(cat where)\" && sh ../run", "cd $"),
            ("D=$X; cd $D && sh ../run", "cd $"),
            ("D=ci; D=$X; cd $D && sh ../run", "cd $"),
            ("cd new && sh ../run", "cd new"),
            ("sh goes ci", "cd $"),
            ("make -C $X test", "make -C $"),
            ("make -Cci test", "make -Cci"),
            ("env --chdir=$X sh run", "env -C $"),
            ("find ci -execdir sh tests.sh \\;", "find -execdir"),
            ("sh \"$X/run\"", "sh $/run"),
        ] {
            let unknown = repo.checks(command).unknown;
            assert_eq!(unknown, [shown.to_string()].into(), "{command}");
        }
        for command in ["cd / && ls", "cd ci && cd - && sh run", "cd ci && cd .."] {
            known(&repo.checks(command));
        }
    }

    #[test]
    fn checkfiles_follows_links_and_counts_link_and_target() {
        let repo = Repo::new(
            "links",
            &[
                ("ci/tests.sh", "sh ./more.sh\nsh ../top.sh\n"),
                ("ci/more.sh", "true\n"),
                ("ci/run", "sh tests.sh\n"),
                ("top.sh", "true\n"),
                ("checks", "-> ci"),
                ("deep/checks", "-> ../checks"),
                ("deep/top.sh", "true\n"),
                ("one.sh", "-> ci/run"),
                ("ci/Main", "test:\n\tsh checks/tests.sh\n"),
                ("Makefile", "-> ci/Main"),
                ("src/a.rs", ""),
            ],
        );
        let all = ["checks", "ci/tests.sh", "ci/more.sh"];
        for command in [
            "sh checks/tests.sh",
            "cd checks && sh tests.sh",
            "cd checks && sh run",
            "sh deep/../checks/tests.sh",
            "D=checks; sh $D/tests.sh",
            "bash -c 'cd deep/checks; . ./tests.sh'",
            "sh deep/checks/tests.sh",
            "make test",
            "make -C checks/.. test",
        ] {
            let checks = repo.checks(command);
            known(&checks);
            assert_eq!(among(&checks, &all), all, "{command}");
            assert!(among(&checks, &["src/a.rs"]).is_empty(), "{command}");
        }
        let checks = repo.checks("sh deep/checks/tests.sh");
        assert_eq!(among(&checks, &["deep/checks", "top.sh"]).len(), 2);
        // `..` leaves the folder a link leads to, or the one it is in.
        let checks = repo.checks("cd deep/checks && sh ../top.sh");
        let tops = ["top.sh", "deep/top.sh"];
        assert_eq!(among(&checks, &tops), tops);
        let checks = repo.checks("cd ci && sh ../one.sh");
        assert_eq!(among(&checks, &["one.sh", "ci/run"]).len(), 2);
        let checks = repo.checks("make test");
        assert_eq!(among(&checks, &["Makefile", "ci/Main"]).len(), 2);
    }

    #[test]
    fn checkfiles_sees_settings_and_listed_files_through_links() {
        let repo = Repo::new(
            "link-settings",
            &[
                ("clippy.toml", "-> conf/lint"),
                ("conf/lint", ""),
                (".cargo", "-> conf/cargo"),
                ("conf/cargo/x", ""),
                ("conf/other", ""),
                ("checks", "-> ci"),
                ("ci/a", ""),
            ],
        );
        let checks = repo.checks("cargo test");
        known(&checks);
        let files = ["clippy.toml", "conf/lint", ".cargo", "conf/cargo/x"];
        assert_eq!(among(&checks, &files), files);
        assert!(among(&checks, &["conf/other", "checks", "ci/a"]).is_empty());
        let mut policy = policy("cargo test");
        policy.check_files = Some(vec!["checks/**".to_string()]);
        let checks = of(&repo.0, "main", &policy).unwrap();
        assert_eq!(among(&checks, &["checks", "ci/a"]).len(), 2);
    }

    #[test]
    fn checkfiles_counts_what_a_branch_puts_in_the_place_of_a_folder() {
        let repo = Repo::new("place", &[("ci/a.sh", ""), ("src/a.rs", "")]);
        let checks = repo.checks("cargo test; [ -f ci/b/t.sh ] && sh ci/b/t.sh");
        let links = ["ci/b", "ci", ".cargo"];
        assert_eq!(among(&checks, &links), links);
        assert!(among(&checks, &["src", "c"]).is_empty());
    }

    #[test]
    fn checkfiles_asks_when_a_link_cannot_be_resolved() {
        for (name, target) in [
            ("away", "/opt/checks"),
            ("above", "../../checks"),
            ("gone", "nowhere"),
            ("itself", "checks"),
        ] {
            let repo = Repo::new(name, &[("checks", &format!("-> {target}")), ("a.sh", "")]);
            for command in [
                "sh checks/tests.sh",
                "cd checks && sh tests.sh",
                "sh checks",
            ] {
                let checks = repo.checks(command);
                assert!(!checks.unknown.is_empty(), "{command} {target}");
                assert_eq!(among(&checks, &["checks"]), ["checks"]);
            }
            // One the checks do not use is no reason to ask.
            known(&repo.checks("sh a.sh"));
        }
        let gone = Repo::new("gone-lint", &[("clippy.toml", "-> /opt/clippy.toml")]);
        assert!(!gone.checks("cargo clippy").unknown.is_empty());
        // What is in a submodule is not at the base; the change names its folder.
        let repo = Repo::new("module", &[("a.sh", "")]);
        let entry = format!("160000,{},vendor/ci", "1".repeat(40));
        for args in [
            vec!["update-index", "--add", "--cacheinfo", &entry],
            vec!["commit", "--quiet", "-m", "module"],
        ] {
            let mut git = Command::new("git");
            git.arg("-C").arg(&repo.0);
            git.args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"]);
            assert!(git.args(args).status().unwrap().success());
        }
        known(&repo.checks("sh a.sh"));
        let checks = repo.checks("sh vendor/ci/tests.sh");
        assert_eq!(checks.unknown, ["vendor/ci".to_string()].into());
        assert_eq!(among(&checks, &["vendor/ci"]), ["vendor/ci"]);
        // A link to a folder above it has no end, but following it has one.
        let repo = Repo::new("round", &[("ci/up", "-> .."), ("ci/t.sh", "cd ci/up/ci\n")]);
        let checks = repo.checks("sh ci/up/ci/t.sh");
        assert_eq!(among(&checks, &["ci/up", "ci/t.sh"]).len(), 2);
    }

    #[test]
    fn checkfiles_reads_package_scripts() {
        let repo = Repo::new(
            "node",
            &[
                (
                    "package.json",
                    r#"{"scripts": {"test": "pnpm lint && vitest run", "pretest": "node scripts/pre.js", "lint": "eslint . --max-warnings=0", "deploy": "ship-it scripts/deploy.sh"}}"#,
                ),
                ("scripts/pre.js", ""),
                ("scripts/deploy.sh", "ship-it now\n"),
            ],
        );
        let checks = repo.checks("npm test");
        let files = [
            "package.json",
            "web/package.json",
            "tsconfig.build.json",
            "eslint.config.mjs",
            "vitest.config.ts",
            "scripts/pre.js",
            "scripts/deploy.sh",
            ".yarnrc.yml",
        ];
        assert_eq!(among(&checks, &files), files);
        assert!(among(&checks, &["src/a.ts", "a.test.ts"]).is_empty());
        let repo = Repo::new(
            "node2",
            &[("package.json", r#"{"scripts": {"test": "mystery ."}}"#)],
        );
        assert_eq!(
            repo.checks("npm test").unknown,
            ["mystery".to_string()].into()
        );
    }

    #[test]
    fn checkfiles_reads_make_and_just_recipes() {
        let make = "CARGO ?= cargo\n.PHONY: test lint\ntest: lint\n\t@$(CARGO) test\n\t./ci/run.sh\nlint:\n\t$(MAKE) shell\nshell:\n\tshellcheck ci/run.sh\ndeploy:\n\tship-it\n";
        let repo = Repo::new(
            "make",
            &[
                ("Makefile", make),
                ("ci/run.sh", "echo ok\n"),
                ("justfile", "test: lint\n    cargo test {{args}}\n\nlint:\n    ./ci/run.sh\n\ndeploy:\n    ship-it\n"),
            ],
        );
        let checks = repo.checks("make test");
        known(&checks);
        let files = [
            "Makefile",
            "ci/run.sh",
            "x/rules.mk",
            "Cargo.toml",
            ".shellcheckrc",
        ];
        assert_eq!(among(&checks, &files), files);
        let checks = repo.checks("just test");
        known(&checks);
        assert_eq!(
            among(&checks, &["justfile", "ci/run.sh", "Cargo.lock"]).len(),
            3
        );
        assert_eq!(repo.checks("make deploy").unknown.len(), 1);
        assert_eq!(repo.checks("just deploy").unknown.len(), 1);
    }

    #[test]
    fn checkfiles_names_a_program_it_does_not_know() {
        let repo = Repo::new(
            "unknown",
            &[("x.sh", "helper --all\n"), ("bin/tool", "#!/bin/sh\n")],
        );
        for (command, program) in [
            ("bazel test //...", "bazel"),
            ("cargo xtask ci", "cargo xtask"),
            ("cargo test && sh x.sh", "helper"),
            ("./target/debug/tool", "./target/debug/tool"),
            ("$RUNNER test", "$RUNNER"),
            ("python3 -m mystery", "python3 -m mystery"),
            ("A=1 timeout 5 bazel", "bazel"),
            ("echo $(bazel info)", "bazel"),
            ("bash -c 'cargo test; bazel test'", "bazel"),
        ] {
            let unknown = repo.checks(command).unknown;
            assert_eq!(unknown, [program.to_string()].into(), "{command}");
        }
        known(&repo.checks("bin/tool --fast 2>&1 | tee log > /dev/null"));
        // The project's own list settles it.
        let mut policy = policy("bazel test //...");
        policy.check_files = Some(vec!["BUILD".to_string(), "tools/".to_string()]);
        let checks = of(&repo.0, "main", &policy).unwrap();
        known(&checks);
        assert_eq!(
            among(&checks, &["BUILD", "tools/a/b", "src/BUILD"]).len(),
            2
        );
    }

    #[test]
    fn checkfiles_survives_text_that_is_cut_off_or_no_shell() {
        let text = "case $x in (a|b) f() { x=(1 2); };; esac\n[[ a && b ]] <<-'E' cat\n x $(y `z` ${A:-\"b\"})\nE\n$((1+(2))) \\\n{{ v }} 2>&1 &>f <(g) \"$Q\\\"'\" 'é'";
        let chars: Vec<char> = text.chars().collect();
        for from in 0..chars.len() {
            for to in from..=chars.len() {
                Script::parse(&chars[from..to].iter().collect::<String>());
            }
        }
        // A variable that names itself, and one that names another.
        let repo = Repo::new(
            "loops",
            &[("Makefile", "A = $(B)\nB = $(A)\ntest:\n\t$(A) x\n")],
        );
        assert_eq!(repo.checks("make test").unknown.len(), 1);
        assert_eq!(repo.checks("X=$X; $X").unknown.len(), 1);
    }

    #[test]
    fn checkfiles_field_changes_nothing_while_it_is_absent() {
        let text = serde_json::to_string(&policy("true")).unwrap();
        assert!(!text.contains("check_files"), "{text}");
        assert!(of(Path::new("/nowhere"), "main", &policy("true")).is_err());
    }
}
