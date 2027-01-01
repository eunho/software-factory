//! End-to-end SDLC cycle through the real CLI: a bare remote, a factory
//! checkout, and scripted fake seats that claim items, push `status.json` on
//! the ticket branch, and complete their items. The dispatcher runs as
//! `factory serve --once` (gate jobs run inline). No tmux, no harness.

#[path = "support/clean_env.rs"]
mod clean_env;
#[path = "support/free_port.rs"]
mod free_port;

use free_port::free_port;
use serde_json::{json, Value};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn temp_root(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "sdlc-factory-cycle-{tag}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=factory-test",
            "-c",
            "user.email=factory-test@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

struct Cycle {
    root: PathBuf,
    /// With real tmux: the private tmux socket directory and the fake
    /// harness. `None` runs as if tmux were absent.
    tmux: Option<PathBuf>,
}

/// Stands in for both programs. As Claude Code it begins the session file of
/// the id it was given, as Codex one that begins with the program's own records
/// (its tools, then a message) and then the prompt.
const FAKE_HARNESS: &str = r#"#!/bin/sh
before=
for arg; do
  if [ "$before" = --session-id ]; then
    mkdir -p "$HOME/.claude/projects/x"
    echo '{"type":"user","message":{"role":"user","content":"start"}}' > "$HOME/.claude/projects/x/$arg.jsonl"
  fi
  before=$arg
done
if [ "$(basename "$0")" = fake-codex ]; then
  day="$HOME/.codex/sessions/$(date +%Y/%m/%d)"
  mkdir -p "$day"
  {
    echo '{"type":"session_meta","payload":{"id":"id-'$FACTORY_RUN'"}}'
    echo '{"type":"response_item","payload":{"type":"additional_tools","role":"developer","tools":[]}}'
    for text in rules "$arg"; do
      echo '{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"'"$text"'"}]}}'
    done
  } > "$day/rollout-x-id-$FACTORY_RUN.jsonl"
fi
echo "$(basename "$0") $*" > "$(dirname "$0")/started-$FACTORY_RUN"
echo 'bypass permissions on'
exec sleep 300
"#;

const SEATS: &[(&str, &str, &str)] = &[
    ("control", "lead", "claude-code"),
    ("intake", "triage", "claude-code"),
    ("delivery", "define", "claude-code"),
    ("delivery", "plan", "claude-code"),
    ("delivery", "build", "claude-code"),
    ("assurance", "verify", "codex"),
    ("assurance", "review", "codex"),
    ("delivery", "ship", "claude-code"),
];

impl Cycle {
    /// A bare remote with `main` holding the gate policy, the factory's own
    /// checkout of it, a seat's working clone, and an instance record.
    fn new(tag: &str, policy: Value) -> Self {
        let cycle = Self {
            root: temp_root(tag),
            tmux: None,
        };
        let remote = cycle.root.join("remote.git");
        fs::create_dir_all(&remote).unwrap();
        git(&remote, &["init", "--quiet", "--bare"]);
        let seed = cycle.root.join("seed");
        fs::create_dir_all(&seed).unwrap();
        git(&seed, &["init", "--quiet"]);
        fs::create_dir_all(seed.join("docs/sdlc")).unwrap();
        fs::write(
            seed.join("docs/sdlc/config.json"),
            serde_json::to_string_pretty(&policy).unwrap(),
        )
        .unwrap();
        fs::write(seed.join("README.md"), "demo\n").unwrap();
        git(&seed, &["add", "-A"]);
        git(&seed, &["commit", "--quiet", "-m", "seed"]);
        git(
            &seed,
            &["remote", "add", "origin", remote.to_str().unwrap()],
        );
        git(&seed, &["push", "--quiet", "origin", "main"]);
        for clone in ["repo", "work"] {
            let output = Command::new("git")
                .args(["clone", "--quiet", remote.to_str().unwrap()])
                .arg(cycle.root.join(clone))
                .output()
                .unwrap();
            assert!(output.status.success());
        }
        let seats: Vec<Value> = SEATS
            .iter()
            .map(|(pod, member, runtime)| {
                json!({
                    "address": format!("{pod}-{member}@demo"),
                    "pod": pod,
                    "member": member,
                    "role": member,
                    "runtime": runtime,
                    "cwd": ".",
                    "session": format!("factory-demo-{pod}-{member}"),
                    "startup_path": "startup.md",
                    "status": "running",
                })
            })
            .collect();
        let instance_dir = cycle.home().join("instances/demo");
        fs::create_dir_all(&instance_dir).unwrap();
        fs::write(
            instance_dir.join("instance.json"),
            serde_json::to_string_pretty(&json!({
                "name": "demo",
                "spec_name": "sdlc-factory",
                "spec_ref": "builtin:sdlc-factory",
                "cwd": cycle.repo().display().to_string(),
                "host": "test-host",
                "created_at": "2026-01-01T00:00:00Z",
                "updated_at": "2026-01-01T00:00:00Z",
                "status": "running",
                "seats": seats,
            }))
            .unwrap(),
        )
        .unwrap();
        cycle
    }

    fn home(&self) -> PathBuf {
        self.root.join("factory-home")
    }

    fn repo(&self) -> PathBuf {
        self.root.join("repo")
    }

    fn work(&self) -> PathBuf {
        self.root.join("work")
    }

    fn run(&self, seat: Option<&str>, args: &[&str]) -> Output {
        self.command(seat, args).output().unwrap()
    }

    /// `factory api --do <action>` with `body` on standard input.
    fn act(&self, seat: Option<&str>, action: &str, body: &Value) -> (i32, Value) {
        use std::io::Write as _;
        let mut child = self
            .command(seat, &["api", "--do", action])
            // As in a shell a run's session left its mark on.
            .env("FACTORY_RUN_SESSION", "1")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let _ = child
            .stdin
            .take()
            .unwrap()
            .write_all(body.to_string().as_bytes());
        let output = child.wait_with_output().unwrap();
        let answer = serde_json::from_slice(&output.stdout).unwrap_or_else(|_| {
            panic!(
                "{action}: {}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            )
        });
        (output.status.code().unwrap(), answer)
    }

    fn command(&self, seat: Option<&str>, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_factory"));
        command
            .args(args)
            .current_dir(&self.root)
            .env("HOME", self.root.join("user-home"))
            .env("FACTORY_HOME", self.home())
            .env("FACTORY_CLAUDE_SKILLS_DIR", self.root.join("claude-skills"))
            .env("FACTORY_AGENTS_SKILLS_DIR", self.root.join("agents-skills"))
            .env("FACTORY_INSTANCE", "demo")
            .env("FACTORY_TMUX", if self.tmux.is_some() { "1" } else { "0" })
            .env("GIT_AUTHOR_NAME", "factory-test")
            .env("GIT_AUTHOR_EMAIL", "factory-test@example.invalid")
            .env("GIT_COMMITTER_NAME", "factory-test")
            .env("GIT_COMMITTER_EMAIL", "factory-test@example.invalid")
            // Never the real GitHub.
            .env("FACTORY_GH_BIN", self.root.join("gh/gh"))
            .env("GIT_SSH_COMMAND", self.root.join("gh/ssh"))
            .env_remove("FACTORY_RUN")
            .env_remove("FACTORY_YOLO");
        if let Some(tmux) = &self.tmux {
            command
                .env("TMUX_TMPDIR", tmux)
                .env_remove("TMUX")
                .env("FACTORY_CLAUDE_BIN", tmux.join("fake-harness"))
                .env("FACTORY_CODEX_BIN", tmux.join("fake-codex"));
        }
        match seat {
            Some(seat) => command.env("FACTORY_SEAT", seat),
            None => command.env_remove("FACTORY_SEAT"),
        };
        command
    }

    /// Run `seat` as a per-run seat with real tmux on a private server and
    /// two fake harnesses (`fake-harness` for Claude Code, `fake-codex`), each
    /// of which records the run it was given, what it was started with, and
    /// then waits.
    fn with_per_run_seat(mut self, seat: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|value| value.subsec_nanos())
            .unwrap_or(0);
        // A short path: tmux socket paths have a small length limit.
        let tmux = self
            .tmux
            .take()
            .unwrap_or_else(|| PathBuf::from(format!("/tmp/sf-{}-{nanos}", std::process::id())));
        fs::create_dir_all(&tmux).unwrap();
        for name in ["fake-harness", "fake-codex"] {
            let fake = tmux.join(name);
            fs::write(&fake, FAKE_HARNESS).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
            }
        }
        let file = self.home().join("instances/demo/instance.json");
        let mut instance: Value =
            serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        for entry in instance["seats"].as_array_mut().unwrap() {
            if entry["address"] == seat {
                entry["run_template"] =
                    json!({"runtime": entry["runtime"], "yolo": true, "capacity": 1});
            }
        }
        fs::write(&file, serde_json::to_string_pretty(&instance).unwrap()).unwrap();
        self.tmux = Some(tmux);
        self
    }

    /// Change the seat's entry in the instance record.
    fn edit_seat(&self, seat: &str, change: impl FnOnce(&mut Value)) {
        let file = self.home().join("instances/demo/instance.json");
        let mut instance: Value =
            serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        let entry = instance["seats"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|entry| entry["address"] == seat)
            .unwrap();
        change(entry);
        fs::write(&file, serde_json::to_string_pretty(&instance).unwrap()).unwrap();
    }

    /// A paused instance routes, and starts no session.
    fn set_paused(&self, paused: bool) {
        let file = self.home().join("instances/demo/instance.json");
        let mut instance: Value =
            serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        instance["paused"] = json!(paused);
        fs::write(&file, instance.to_string()).unwrap();
    }

    /// Give a per-run seat a fallback on the other harness.
    fn with_fallback(self, seat: &str, runtime: &str) -> Self {
        self.edit_seat(seat, |entry| {
            entry["run_template"]["model"] = json!("main-model");
            entry["run_template"]["retry_effort"] = json!("high");
            entry["run_template"]["fallback"] =
                json!({"runtime": runtime, "model": "fallback-model", "effort": "low"});
        });
        self
    }

    /// Finish the run the dispatcher started for the seat's open item.
    fn finish_run(&self, seat: &str, phase: &str, state: &str, next: &str) -> Value {
        let item = self.open_item(seat);
        let run = item["run"].as_str().unwrap();
        self.push_ticket(seat, |work| {
            write(work, &format!("docs/sdlc/t-1/{phase}.md"), "done\n");
            if phase == "build" {
                write(work, "src/a.rs", "pub fn a() {}\n");
            }
            status(work, result(phase, state, next));
        });
        let id = item["id"].as_str().unwrap();
        self.ok(Some(seat), &["queue", "complete", id, "--run", run]);
        self.run_record(run)
    }

    /// Say that the ticket's latest build ran on `runtime`.
    fn built_on(&self, runtime: &str) -> String {
        let run = fs::read_dir(self.home().join("instances/demo/runs"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .map(|file| -> Value {
                serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
            })
            .filter(|run| run["phase"] == "build")
            .max_by_key(|run| run["id"].as_str().unwrap().to_string())
            .unwrap();
        let id = run["id"].as_str().unwrap().to_string();
        self.set_runtime(&id, runtime);
        id
    }

    fn set_runtime(&self, run: &str, runtime: &str) {
        let mut record = self.run_record(run);
        record["runtime"] = json!(runtime);
        fs::write(self.run_file(run), record.to_string()).unwrap();
    }

    fn run_file(&self, run: &str) -> PathBuf {
        self.home().join(format!("instances/demo/runs/{run}.json"))
    }

    fn run_record(&self, run: &str) -> Value {
        serde_json::from_str(&fs::read_to_string(self.run_file(run)).unwrap()).unwrap()
    }

    /// A forced `down`, then the instance as it was, as after `up`.
    fn restart(&self) -> Value {
        let file = self.home().join("instances/demo/instance.json");
        let running = fs::read(&file).unwrap();
        let stopped = self.json(None, &["down", "demo", "--force"]);
        fs::write(&file, running).unwrap();
        stopped
    }

    /// The next start need not wait for this failed one.
    fn skip_backoff(&self, run: &str) {
        let mut record = self.run_record(run);
        record["ended_at"] = json!("2026-01-01T00:00:00Z");
        fs::write(self.run_file(run), record.to_string()).unwrap();
    }

    /// The program and arguments a run's session was started with.
    fn started_with(&self, run: &str) -> String {
        let file = self.tmux.as_ref().unwrap().join(format!("started-{run}"));
        eventually("the harness starts", || {
            fs::read_to_string(&file).is_ok_and(|text| text.ends_with('\n'))
        });
        fs::read_to_string(&file).unwrap()
    }

    /// Two ticks around a session that exits at startup: it is started, and
    /// its item given back. The next start need not wait.
    fn fails_to_start(&self, run: &str) -> Value {
        self.tick();
        self.tick();
        let record = self.run_record(run);
        assert_eq!(record["outcome"], "launch-failed", "{record}");
        self.skip_backoff(run);
        record
    }

    /// Kill the run's session, long after it started, and tick.
    fn dies(&self, run: &str) -> Value {
        assert!(self.tmux(&["kill-session", "-t", &format!("=factory-demo-run-{run}")]));
        // Every start, so that the runs stay in order.
        for entry in fs::read_dir(self.home().join("instances/demo/runs")).unwrap() {
            let file = entry.unwrap().path();
            let mut record: Value =
                serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
            let started = record["started_at"].as_str().unwrap();
            let earlier = chrono::DateTime::parse_from_rfc3339(started).unwrap()
                - chrono::Duration::minutes(2);
            record["started_at"] =
                json!(earlier.to_rfc3339_opts(chrono::SecondsFormat::Secs, true));
            fs::write(&file, record.to_string()).unwrap();
        }
        let report = self.tick();
        let ended = [&report["taken_back"], &report["escalated"]];
        let ended = ended.map(|list| list.as_array().unwrap().len());
        assert_eq!(ended.iter().sum::<usize>(), 1, "{report}");
        report
    }

    fn events(&self) -> String {
        fs::read_to_string(self.home().join("events.jsonl")).unwrap()
    }

    fn tmux(&self, args: &[&str]) -> bool {
        let tmux = self.tmux.as_ref().expect("a tmux cycle");
        Command::new("tmux")
            .args(args)
            .env("TMUX_TMPDIR", tmux)
            .env_remove("TMUX")
            .output()
            .is_ok_and(|output| output.status.success())
    }

    fn has_session(&self, run: &str) -> bool {
        self.tmux(&["has-session", "-t", &format!("=factory-demo-run-{run}")])
    }

    fn ok(&self, seat: Option<&str>, args: &[&str]) -> String {
        let output = self.run(seat, args);
        assert!(
            output.status.success(),
            "factory {args:?} failed: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    fn json(&self, seat: Option<&str>, args: &[&str]) -> Value {
        let mut all = vec!["--json"];
        all.extend_from_slice(args);
        serde_json::from_str(&self.ok(seat, &all)).expect("JSON output")
    }

    fn tick(&self) -> Value {
        self.json(None, &["serve", "--once"])
    }

    /// The one open item for a seat, or a panic naming what is open.
    fn open_item(&self, destination: &str) -> Value {
        let items = self.json(None, &["queue", "list"]);
        let open: Vec<&Value> = items
            .as_array()
            .unwrap()
            .iter()
            .filter(|item| {
                matches!(
                    item["status"].as_str(),
                    Some("queued" | "claimed" | "blocked")
                )
            })
            .collect();
        open.iter()
            .find(|item| item["destination"] == destination)
            .map(|item| (*item).clone())
            .unwrap_or_else(|| panic!("no open item for {destination}; open: {open:?}"))
    }

    fn item_status(&self, id: &str) -> String {
        self.json(None, &["queue", "show", id])["status"]
            .as_str()
            .unwrap()
            .to_string()
    }

    /// A seat's run: claim its open item, change the ticket branch, push,
    /// and complete the item.
    fn seat_run(&self, seat: &str, change: impl FnOnce(&Path)) -> Value {
        let (item, id, run) = self.claim(seat);
        self.push_ticket(seat, change);
        self.ok(
            Some(seat),
            &["queue", "complete", &id, "--outcome", "done", "--run", &run],
        );
        item
    }

    /// Claim the seat's open item: the item, its id, and the run.
    fn claim(&self, seat: &str) -> (Value, String, String) {
        let item = self.open_item(seat);
        let id = item["id"].as_str().unwrap().to_string();
        let claimed = self.json(Some(seat), &["queue", "claim", &id, "--by", seat]);
        let run = claimed["run"].as_str().unwrap().to_string();
        (item, id, run)
    }

    /// Change the ticket branch and push it.
    fn push_ticket(&self, message: &str, change: impl FnOnce(&Path)) {
        let work = self.work();
        git(&work, &["fetch", "--quiet", "origin"]);
        let has_branch = !git(&work, &["ls-remote", "--heads", "origin", "t-1"]).is_empty();
        if has_branch {
            git(&work, &["checkout", "--quiet", "-B", "t-1", "origin/t-1"]);
        } else {
            git(&work, &["checkout", "--quiet", "-B", "t-1", "origin/main"]);
        }
        change(&work);
        git(&work, &["add", "-A"]);
        git(
            &work,
            &["commit", "--quiet", "--allow-empty", "-m", message],
        );
        git(&work, &["push", "--quiet", "origin", "t-1"]);
    }

    /// The error of a completion that must be refused.
    fn refused(&self, seat: &str, id: &str, run: &str) -> String {
        let output = self.run(Some(seat), &["queue", "complete", id, "--run", run]);
        assert!(!output.status.success(), "completion was accepted");
        String::from_utf8_lossy(&output.stderr).into_owned()
    }

    /// Every file the factory keeps, to show that a command wrote nothing.
    fn records(&self) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
        let mut found = std::collections::BTreeMap::new();
        let mut open = vec![self.home()];
        while let Some(dir) = open.pop() {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    open.push(path);
                } else if path.extension().is_none_or(|value| value != "lock") {
                    found.insert(path.clone(), fs::read(path).unwrap());
                }
            }
        }
        found
    }
}

fn write(dir: &Path, relative: &str, text: &str) {
    let path = dir.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn status(dir: &Path, value: Value) {
    write(
        dir,
        "docs/sdlc/t-1/status.json",
        &serde_json::to_string_pretty(&value).unwrap(),
    );
}

fn queued_phase(report: &Value) -> Vec<String> {
    report["queued"]
        .as_array()
        .unwrap()
        .iter()
        .map(|result| {
            format!(
                "{}:{}",
                result["action"].as_str().unwrap_or(""),
                result["phase"].as_str().unwrap_or("")
            )
        })
        .collect()
}

#[test]
fn a_ticket_runs_the_whole_cycle_through_the_factory_gate_and_closure() {
    let cycle = Cycle::new(
        "full",
        json!({"commands": {"test": "test -f GATE_OK"}, "protected_paths": ["ci/"]}),
    );
    let repo = cycle.repo().display().to_string();
    let idea = "Export orders as CSV with secret-marker-7731";

    // Intake: the ticket and its triage item.
    cycle.ok(
        None,
        &["add", idea, "--title", "CSV export", "--repo", &repo],
    );
    let triage = cycle.open_item("intake-triage@demo");
    let triage_id = triage["id"].as_str().unwrap();
    // A seat may not close an item it does not hold.
    let refused = cycle.run(
        Some("intake-triage@demo"),
        &["queue", "complete", triage_id, "--outcome", "x"],
    );
    assert!(!refused.status.success());
    let triage_run = cycle.json(
        Some("intake-triage@demo"),
        &["queue", "claim", triage_id, "--by", "intake-triage@demo"],
    )["run"]
        .as_str()
        .unwrap()
        .to_string();
    // A seat may not close a ticket as done.
    let refused = cycle.run(
        Some("intake-triage@demo"),
        &["--run", &triage_run, "ticket", "state", "T-1", "done"],
    );
    assert!(!refused.status.success());
    cycle.ok(
        Some("intake-triage@demo"),
        &[
            "--run",
            &triage_run,
            "ticket",
            "state",
            "T-1",
            "ready-for-agent",
        ],
    );
    cycle.ok(
        Some("intake-triage@demo"),
        &[
            "queue",
            "complete",
            triage_id,
            "--outcome",
            "ready",
            "--run",
            &triage_run,
        ],
    );

    // define -> plan
    assert_eq!(queued_phase(&cycle.tick()), ["queued:define"]);
    cycle.seat_run("delivery-define@demo", |work| {
        write(work, "docs/sdlc/t-1/spec.md", "spec\n");
        status(
            work,
            json!({"ticket": "t-1", "phase": "define", "status": "pass", "next": "plan"}),
        );
    });
    assert_eq!(queued_phase(&cycle.tick()), ["queued:plan"]);

    // plan blocks on a question; a person's answer reruns plan with the
    // answer file listed in the packet.
    cycle.seat_run("delivery-plan@demo", |work| {
        status(
            work,
            json!({"ticket": "t-1", "phase": "plan", "status": "blocked", "next": "human",
                   "questions": [{"id": "q1", "question": "which format", "recommendation": "csv", "why_human": "product"}]}),
        );
    });
    assert_eq!(queued_phase(&cycle.tick()), ["human:answer"]);
    // A seat cannot answer as a person.
    let refused = cycle.run(Some("control-lead@demo"), &["answer", "T-1", "use csv"]);
    assert!(!refused.status.success());
    let answered = cycle.json(None, &["answer", "T-1", "use csv"]);
    let answer_file = answered["answer_file"].as_str().unwrap().to_string();
    assert!(answer_file.starts_with(cycle.home().to_str().unwrap()));
    assert!(!cycle.repo().join("docs/sdlc/t-1/answers.md").exists());
    assert_eq!(answered["advance"]["phase"], "plan");
    let plan = cycle.open_item("delivery-plan@demo");
    let packet = fs::read_to_string(plan["body_file"].as_str().unwrap()).unwrap();
    assert!(
        packet.contains(&answer_file),
        "packet lists the answer file"
    );
    assert!(packet.contains("`answers_consumed` to 1"));
    cycle.seat_run("delivery-plan@demo", |work| {
        write(work, "docs/sdlc/t-1/plan.md", "plan\n");
        status(
            work,
            json!({"ticket": "t-1", "phase": "plan", "status": "pass", "next": "build", "answers_consumed": 1}),
        );
    });
    assert_eq!(queued_phase(&cycle.tick()), ["queued:build"]);

    // build pushes code without GATE_OK: the factory gate, with its policy
    // from main, goes red and sends the ticket back to build with the log.
    cycle.seat_run("delivery-build@demo", |work| {
        write(work, "src/export.rs", "pub fn export() {}\n");
        status(work, json!({"ticket": "t-1", "answers_consumed": 1, "phase": "build", "status": "pass", "next": "verify", "summary": "first"}));
    });
    let report = cycle.tick();
    assert_eq!(report["gates"].as_array().unwrap().len(), 1, "{report}");
    assert_eq!(queued_phase(&report), ["queued:build"], "{report}");
    let rebuild = cycle.open_item("delivery-build@demo");
    let packet = fs::read_to_string(rebuild["body_file"].as_str().unwrap()).unwrap();
    assert!(packet.contains("Factory gate log:"), "{packet}");
    assert!(
        packet
            .lines()
            .any(|line| line.starts_with("Factory route:")),
        "{packet}"
    );
    assert!(packet.contains("gate red"), "{packet}");

    // A green build: the gate runs again on the new head, then verify.
    cycle.seat_run("delivery-build@demo", |work| {
        write(work, "GATE_OK", "ok\n");
        status(work, json!({"ticket": "t-1", "answers_consumed": 1, "phase": "build", "status": "pass", "next": "verify", "summary": "second"}));
    });
    let report = cycle.tick();
    assert_eq!(queued_phase(&report), ["queued:verify"], "{report}");

    // verify and review push artifacts only: the earlier gate still counts.
    cycle.seat_run("assurance-verify@demo", |work| {
        write(work, "docs/sdlc/t-1/verify.md", "verified\n");
        status(
            work,
            json!({"ticket": "t-1", "answers_consumed": 1, "phase": "verify", "status": "pass", "next": "review"}),
        );
    });
    assert_eq!(queued_phase(&cycle.tick()), ["queued:review"]);
    cycle.seat_run("assurance-review@demo", |work| {
        write(work, "docs/sdlc/t-1/review.md", "approved\n");
        status(
            work,
            json!({"ticket": "t-1", "answers_consumed": 1, "phase": "review", "status": "pass", "next": "ship"}),
        );
    });
    assert_eq!(queued_phase(&cycle.tick()), ["queued:ship"]);

    // ship is cleared but claims done without merging: no closure proof, a
    // person is asked.
    ship(
        &cycle,
        json!({"ticket": "t-1", "answers_consumed": 1, "phase": "ship", "status": "running"}),
        |_| {},
        |_| String::new(),
        |_| json!({"ticket": "t-1", "answers_consumed": 1, "phase": "ship", "status": "pass", "next": "done"}),
    );
    let report = cycle.tick();
    assert_eq!(queued_phase(&report), ["human:answer"], "{report}");
    let shown = cycle.json(None, &["ticket", "show", "T-1"]);
    assert_eq!(shown["ticket"]["state"], "ready-for-human");

    // The merge lands on main and ship records it: the ticket closes.
    let work = cycle.work();
    git(&work, &["checkout", "--quiet", "-B", "main", "origin/main"]);
    git(
        &work,
        &[
            "merge",
            "--quiet",
            "--no-ff",
            "-m",
            "merge t-1",
            "origin/t-1",
        ],
    );
    git(&work, &["push", "--quiet", "origin", "main"]);
    let merged = git(&work, &["rev-parse", "HEAD"]);
    git(&work, &["checkout", "--quiet", "-B", "t-1", "origin/t-1"]);
    status(
        &work,
        json!({"ticket": "t-1", "answers_consumed": 1, "phase": "ship", "status": "pass", "next": "done", "merged_sha": merged}),
    );
    git(&work, &["add", "-A"]);
    git(&work, &["commit", "--quiet", "-m", "ship: merged"]);
    git(&work, &["push", "--quiet", "origin", "t-1"]);
    let report = cycle.tick();
    assert_eq!(queued_phase(&report), ["done:"], "{report}");
    let shown = cycle.json(None, &["ticket", "show", "T-1"]);
    assert_eq!(shown["ticket"]["state"], "done");

    // Nothing is left open, every claim was a run on record, the dispatcher
    // recorded its health, and no issue text reached the event log.
    let items = cycle.json(None, &["queue", "list"]);
    assert!(items
        .as_array()
        .unwrap()
        .iter()
        .all(|item| matches!(item["status"].as_str(), Some("done" | "failed"))));
    let runs = fs::read_dir(cycle.home().join("instances/demo/runs"))
        .unwrap()
        .count();
    assert!(runs >= 9, "runs on record: {runs}");
    assert!(cycle.home().join("state/tick.json").exists());
    let events = fs::read_to_string(cycle.home().join("events.jsonl")).unwrap();
    assert!(!events.contains("secret-marker-7731"));
    assert_eq!(cycle.item_status(triage_id), "done");
}

#[test]
fn triage_writes_only_its_own_artifacts() {
    let cycle = Cycle::new("triage-lane", json!({"commands": {"test": "true"}}));
    let repo = cycle.repo().display().to_string();
    cycle.ok(None, &["add", "Triage lane", "--repo", &repo]);
    cycle.seat_run("intake-triage@demo", |work| {
        write(work, "src/early.rs", "fn main() {}\n");
        status(
            work,
            json!({"ticket": "t-1", "phase": "triage", "status": "pass", "next": "define"}),
        );
    });
    let report = cycle.tick();
    assert_eq!(queued_phase(&report), ["human:answer"], "{report}");
    let route = cycle.json(None, &["route", "T-1"]);
    assert!(
        route["route"].as_str().unwrap().contains("src/early.rs"),
        "{route}"
    );
}

#[test]
fn a_phase_outside_its_lane_goes_to_a_person() {
    let cycle = Cycle::new(
        "scope",
        json!({"commands": {"test": "true"}, "protected_paths": ["ci/"]}),
    );
    let repo = cycle.repo().display().to_string();
    cycle.ok(None, &["add", "Lane test", "--repo", &repo]);
    cycle.ok(None, &["ticket", "state", "T-1", "ready-for-agent"]);
    let triage = cycle.open_item("intake-triage@demo");
    cycle.ok(None, &["queue", "complete", triage["id"].as_str().unwrap()]);
    assert_eq!(queued_phase(&cycle.tick()), ["queued:define"]);
    // define writes product code: outside its lane.
    cycle.seat_run("delivery-define@demo", |work| {
        write(work, "src/sneaky.rs", "fn main() {}\n");
        status(
            work,
            json!({"ticket": "t-1", "phase": "define", "status": "pass", "next": "plan"}),
        );
    });
    let report = cycle.tick();
    assert_eq!(queued_phase(&report), ["human:answer"], "{report}");
    let route = cycle.json(None, &["route", "T-1"]);
    assert!(
        route["route"].as_str().unwrap().contains("src/sneaky.rs"),
        "{route}"
    );
}

#[test]
fn the_gate_fails_closed_without_a_policy_on_the_base_branch() {
    let cycle = Cycle::new("no-policy", json!({}));
    // Remove the policy from main.
    let work = cycle.work();
    git(&work, &["rm", "--quiet", "docs/sdlc/config.json"]);
    git(&work, &["commit", "--quiet", "-m", "drop policy"]);
    git(&work, &["push", "--quiet", "origin", "main"]);
    let repo = cycle.repo().display().to_string();
    cycle.ok(None, &["add", "No policy", "--repo", &repo]);
    cycle.ok(None, &["ticket", "state", "T-1", "ready-for-agent"]);
    let triage = cycle.open_item("intake-triage@demo");
    cycle.ok(None, &["queue", "complete", triage["id"].as_str().unwrap()]);
    for (seat, phase, next) in [
        ("delivery-define@demo", "define", "plan"),
        ("delivery-plan@demo", "plan", "build"),
    ] {
        cycle.tick();
        cycle.seat_run(seat, |work| {
            write(work, &format!("docs/sdlc/t-1/{phase}.md"), "x\n");
            status(
                work,
                json!({"ticket": "t-1", "phase": phase, "status": "pass", "next": next}),
            );
        });
    }
    cycle.tick();
    cycle.seat_run("delivery-build@demo", |work| {
        write(work, "src/lib.rs", "\n");
        status(
            work,
            json!({"ticket": "t-1", "phase": "build", "status": "pass", "next": "verify"}),
        );
    });
    // The base policy is not the ticket's to fix: a person decides.
    let report = cycle.tick();
    assert_eq!(queued_phase(&report), ["human:answer"], "{report}");
    let route = cycle.json(None, &["route", "T-1"]);
    assert!(
        route["route"]
            .as_str()
            .unwrap()
            .contains("no usable policy"),
        "{route}"
    );
}

#[test]
fn a_seat_acts_only_as_itself_and_only_on_its_own_items() {
    let cycle = Cycle::new("custody", json!({"commands": {"test": "true"}}));
    let repo = cycle.repo().display().to_string();
    cycle.ok(None, &["add", "Custody test", "--repo", &repo]);
    let triage = cycle.open_item("intake-triage@demo");
    let id = triage["id"].as_str().unwrap();
    let refused = |seat: &str, args: &[&str], why: &str| {
        let output = cycle.run(Some(seat), args);
        assert!(!output.status.success(), "{why}: {args:?} succeeded");
    };
    // Another seat cannot claim an item addressed to triage, even naming
    // triage as the claimant.
    refused(
        "delivery-build@demo",
        &["queue", "claim", id, "--by", "intake-triage"],
        "impersonated claim",
    );
    refused(
        "delivery-build@demo",
        &["queue", "claim", id, "--by", "delivery-build"],
        "claim of another seat's item",
    );
    let run = cycle.json(Some("intake-triage@demo"), &["queue", "claim", id])["run"]
        .as_str()
        .unwrap()
        .to_string();
    // The holder's name or an internal label does not let another seat close
    // it, even presenting the holder's run.
    for actor in ["intake-triage", "factory", "operator", "system"] {
        refused(
            "delivery-build@demo",
            &["queue", "complete", id, "--actor", actor, "--run", &run],
            "impersonated close",
        );
    }
    // The holder itself must present the run it holds.
    refused(
        "intake-triage@demo",
        &["queue", "complete", id],
        "close without the run",
    );
    refused(
        "intake-triage@demo",
        &["queue", "complete", id, "--run", "q-0001-r9"],
        "close with another run",
    );
    assert_eq!(cycle.item_status(id), "claimed");
    cycle.ok(
        Some("intake-triage@demo"),
        &["queue", "complete", id, "--run", &run],
    );
    assert_eq!(cycle.item_status(id), "done");
}

fn triaged(cycle: &Cycle, policy_title: &str) {
    let repo = cycle.repo().display().to_string();
    cycle.ok(None, &["add", policy_title, "--repo", &repo]);
    cycle.ok(None, &["ticket", "state", "T-1", "ready-for-agent"]);
    let triage = cycle.open_item("intake-triage@demo");
    cycle.ok(None, &["queue", "complete", triage["id"].as_str().unwrap()]);
    assert_eq!(queued_phase(&cycle.tick()), ["queued:define"]);
}

/// `seat` passes `phase` with an artifact and nothing else.
fn pass(cycle: &Cycle, seat: &str, phase: &str, next: &str) {
    cycle.seat_run(seat, |work| {
        write(work, &format!("docs/sdlc/t-1/{phase}.md"), "done\n");
        status(
            work,
            json!({"ticket": "t-1", "phase": phase, "status": "pass", "next": next}),
        );
    });
}

/// From a triaged ticket to a queued build.
fn to_build(cycle: &Cycle, title: &str) {
    triaged(cycle, title);
    pass(cycle, "delivery-define@demo", "define", "plan");
    assert_eq!(queued_phase(&cycle.tick()), ["queued:plan"]);
    pass(cycle, "delivery-plan@demo", "plan", "build");
    assert_eq!(queued_phase(&cycle.tick()), ["queued:build"]);
}

fn build(cycle: &Cycle, change: impl FnOnce(&Path)) {
    cycle.seat_run("delivery-build@demo", |work| {
        change(work);
        status(
            work,
            json!({"ticket": "t-1", "phase": "build", "status": "pass", "next": "verify"}),
        );
    });
}

/// From a triaged ticket to a queued ship, with verdicts on `change`.
fn to_ship(cycle: &Cycle, title: &str, change: impl FnOnce(&Path)) {
    to_build(cycle, title);
    build(cycle, change);
    assert_eq!(queued_phase(&cycle.tick()), ["queued:verify"]);
    pass(cycle, "assurance-verify@demo", "verify", "review");
    assert_eq!(queued_phase(&cycle.tick()), ["queued:review"]);
    pass(cycle, "assurance-review@demo", "review", "ship");
    assert_eq!(queued_phase(&cycle.tick()), ["queued:ship"]);
}

/// Merge the pushed ticket branch into main with extra `git merge`
/// arguments; the merge commit.
fn merge_ticket(work: &Path, extra: &[&str]) -> String {
    git(work, &["fetch", "--quiet", "origin"]);
    git(work, &["checkout", "--quiet", "-B", "main", "origin/main"]);
    let mut args = vec!["merge", "--quiet", "--no-ff", "-m", "merge t-1"];
    args.extend_from_slice(extra);
    args.push("origin/t-1");
    git(work, &args);
    git(work, &["push", "--quiet", "origin", "main"]);
    git(work, &["rev-parse", "HEAD"])
}

/// Ship's run as the skill describes it: publish running, `prepare` (sync),
/// push, ship-check, `merge`, then the final status naming the merge.
fn ship(
    cycle: &Cycle,
    running: Value,
    prepare: impl FnOnce(&Path),
    merge: impl FnOnce(&Path) -> String,
    done: impl FnOnce(&str) -> Value,
) {
    let seat = "delivery-ship@demo";
    let id = cycle.open_item(seat)["id"].as_str().unwrap().to_string();
    let run = cycle.json(Some(seat), &["queue", "claim", &id])["run"]
        .as_str()
        .unwrap()
        .to_string();
    let work = cycle.work();
    git(&work, &["fetch", "--quiet", "origin"]);
    git(&work, &["checkout", "--quiet", "-B", "t-1", "origin/t-1"]);
    prepare(&work);
    status(&work, running);
    git(&work, &["add", "-A"]);
    git(&work, &["commit", "--quiet", "-m", "start ship"]);
    git(&work, &["push", "--quiet", "origin", "t-1"]);
    cycle.ok(Some(seat), &["--run", &run, "ship-check", "T-1"]);
    let merged = merge(&work);
    // A tick between the merge and the final status asks nobody.
    let report = cycle.tick();
    assert!(queued_phase(&report).is_empty(), "{report}");
    git(&work, &["checkout", "--quiet", "t-1"]);
    status(&work, done(&merged));
    git(&work, &["add", "-A"]);
    git(&work, &["commit", "--quiet", "-m", "ship"]);
    git(&work, &["push", "--quiet", "origin", "t-1"]);
    cycle.ok(Some(seat), &["queue", "complete", &id, "--run", &run]);
}

fn shipping() -> Value {
    json!({"ticket": "t-1", "phase": "ship", "status": "running"})
}

fn shipped(merged: &str) -> Value {
    json!({"ticket": "t-1", "phase": "ship", "status": "pass", "next": "done", "merged_sha": merged})
}

fn routed(cycle: &Cycle) -> String {
    cycle.json(None, &["route", "T-1"])["route"]
        .as_str()
        .unwrap()
        .to_string()
}

fn push_status(cycle: &Cycle, value: Value) {
    let work = cycle.work();
    git(&work, &["fetch", "--quiet", "origin"]);
    git(&work, &["checkout", "--quiet", "-B", "t-1", "origin/t-1"]);
    status(&work, value);
    git(&work, &["add", "-A"]);
    git(&work, &["commit", "--quiet", "-m", "status"]);
    git(&work, &["push", "--quiet", "origin", "t-1"]);
}

#[test]
fn closing_needs_the_gated_code_on_the_base_branch() {
    let cycle = Cycle::new("closure", json!({"commands": {"test": "test -f GATE_OK"}}));
    to_ship(&cycle, "Closure test", |work| {
        write(work, "src/feature.rs", "pub fn feature() {}\n");
        write(work, "GATE_OK", "ok\n");
    });
    let seed = git(&cycle.work(), &["rev-parse", "origin/main"]);
    // A status that claims a finished ship, naming a base commit from
    // before the branch existed as the merge.
    ship(&cycle, shipping(), |_| {}, |_| seed.clone(), shipped);
    let report = cycle.tick();
    assert_eq!(queued_phase(&report), ["human:answer"], "{report}");
    let route = cycle.json(None, &["route", "T-1"]);
    assert!(
        route["route"].as_str().unwrap().contains("predates"),
        "{route}"
    );

    // A merge of different code does not prove this branch either.
    let work = cycle.work();
    git(&work, &["checkout", "--quiet", "-B", "main", "origin/main"]);
    write(&work, "src/feature.rs", "pub fn other() {}\n");
    git(&work, &["add", "-A"]);
    git(&work, &["commit", "--quiet", "-m", "unrelated"]);
    git(&work, &["push", "--quiet", "origin", "main"]);
    let unrelated = git(&work, &["rev-parse", "HEAD"]);
    push_status(
        &cycle,
        json!({"ticket": "t-1", "phase": "ship", "status": "pass", "next": "done", "merged_sha": unrelated}),
    );
    cycle.tick();
    let route = cycle.json(None, &["route", "T-1"]);
    assert!(
        route["route"].as_str().unwrap().contains("differs"),
        "{route}"
    );
    let shown = cycle.json(None, &["ticket", "show", "T-1"]);
    assert_ne!(shown["ticket"]["state"], "done");
}

#[test]
fn define_closes_a_ticket_only_by_naming_its_own_children() {
    let cycle = Cycle::new("split", json!({"commands": {"test": "true"}}));
    triaged(&cycle, "Split test");
    let repo = cycle.repo().display().to_string();
    cycle.ok(None, &["add", "Unrelated", "--repo", &repo]);
    cycle.seat_run("delivery-define@demo", |work| {
        status(
            work,
            json!({"ticket": "t-1", "phase": "define", "status": "pass", "next": "done", "split_into": ["T-2"]}),
        );
    });
    let report = cycle.tick();
    assert_eq!(queued_phase(&report), ["human:answer"], "{report}");
    let route = cycle.json(None, &["route", "T-1"]);
    assert!(
        route["route"].as_str().unwrap().contains("--parent"),
        "{route}"
    );

    let child = cycle.json(None, &["add", "Child part", "--parent", "T-1"]);
    assert_eq!(child["ticket"]["parent"], "t-1");
    assert_eq!(
        child["ticket"]["repo"],
        cycle.json(None, &["ticket", "show", "T-1"])["ticket"]["repo"]
    );
    push_status(
        &cycle,
        json!({"ticket": "t-1", "phase": "define", "status": "pass", "next": "done", "split_into": ["T-3"]}),
    );
    let report = cycle.tick();
    assert!(
        queued_phase(&report).contains(&"done:".to_string()),
        "{report}"
    );
    let shown = cycle.json(None, &["ticket", "show", "T-1"]);
    assert_eq!(shown["ticket"]["state"], "done");
}

#[test]
fn the_base_branch_policy_judges_even_when_the_checkout_copy_is_edited() {
    let cycle = Cycle::new(
        "checkout-policy",
        json!({"commands": {"test": "true"}, "protected_paths": ["ci/"]}),
    );
    // A seat working in the checkout loosens its copy of the policy.
    write(
        &cycle.repo(),
        "docs/sdlc/config.json",
        &json!({"commands": {}, "protected_paths": []}).to_string(),
    );
    to_build(&cycle, "Policy test");
    cycle.seat_run("delivery-build@demo", |work| {
        write(work, "ci/deploy.yml", "steps: []\n");
        status(
            work,
            json!({"ticket": "t-1", "phase": "build", "status": "pass", "next": "verify"}),
        );
    });
    let report = cycle.tick();
    assert_eq!(queued_phase(&report), ["human:answer"], "{report}");
    let route = cycle.json(None, &["route", "T-1"]);
    assert!(
        route["route"].as_str().unwrap().contains("ci/deploy.yml"),
        "{route}"
    );
}

#[test]
fn a_policy_with_no_checks_fails_the_gate() {
    let cycle = Cycle::new("empty-policy", json!({"commands": {}}));
    to_build(&cycle, "Empty policy");
    cycle.seat_run("delivery-build@demo", |work| {
        write(work, "src/lib.rs", "pub fn f() {}\n");
        status(
            work,
            json!({"ticket": "t-1", "phase": "build", "status": "pass", "next": "verify"}),
        );
    });
    // The base policy is not the ticket's to fix: a person decides.
    let report = cycle.tick();
    assert_eq!(queued_phase(&report), ["human:answer"], "{report}");
    let route = cycle.json(None, &["route", "T-1"]);
    assert!(
        route["route"]
            .as_str()
            .unwrap()
            .contains("no usable policy"),
        "{route}"
    );
}

#[test]
fn only_the_triage_claimant_closes_a_ticket_as_wontfix() {
    let cycle = Cycle::new("wontfix", json!({"commands": {"test": "true"}}));
    let repo = cycle.repo().display().to_string();
    cycle.ok(None, &["add", "Duplicate", "--repo", &repo]);
    let triage = cycle.open_item("intake-triage@demo");
    let id = triage["id"].as_str().unwrap();
    let wontfix = [
        "ticket",
        "state",
        "T-1",
        "wontfix",
        "--note",
        "duplicate of T-0",
    ];
    // No claim yet, and another seat never.
    assert!(!cycle
        .run(Some("intake-triage@demo"), &wontfix)
        .status
        .success());
    assert!(!cycle
        .run(Some("delivery-build@demo"), &wontfix)
        .status
        .success());
    let claimed = cycle.ok(Some("intake-triage@demo"), &["queue", "claim", id]);
    let run = format!("{id}-r1");
    assert!(claimed.contains(&format!("--run {run}")), "{claimed}");
    assert!(!cycle
        .run(Some("delivery-build@demo"), &wontfix)
        .status
        .success());
    // The claimant names its run; without it, or with another, it is refused.
    assert!(!cycle
        .run(Some("intake-triage@demo"), &wontfix)
        .status
        .success());
    let mut stale = vec!["--run", "q-0001-r9"];
    stale.extend_from_slice(&wontfix);
    assert!(!cycle
        .run(Some("intake-triage@demo"), &stale)
        .status
        .success());
    let mut held = vec!["--run", run.as_str()];
    held.extend_from_slice(&wontfix);
    cycle.ok(Some("intake-triage@demo"), &held);
    let shown = cycle.json(None, &["ticket", "show", "T-1"]);
    assert_eq!(shown["ticket"]["state"], "wontfix");
}

fn push_main(cycle: &Cycle, path: &str, text: &str) {
    let work = cycle.work();
    git(&work, &["fetch", "--quiet", "origin"]);
    git(&work, &["checkout", "--quiet", "-B", "main", "origin/main"]);
    write(&work, path, text);
    git(&work, &["add", "-A"]);
    git(&work, &["commit", "--quiet", "-m", "base change"]);
    git(&work, &["push", "--quiet", "origin", "main"]);
}

#[test]
fn a_judge_is_charged_with_its_own_edits_but_not_with_a_base_merge() {
    let cycle = Cycle::new("integration", json!({"commands": {"test": "true"}}));
    let lines = "1\n2\n3\n4\n5\n6\n7\n8\n";
    push_main(&cycle, "README.md", lines);
    to_build(&cycle, "Integration test");
    // Build changes line 1 of README.
    cycle.seat_run("delivery-build@demo", |work| {
        write(work, "README.md", &lines.replacen('1', "one", 1));
        status(
            work,
            json!({"ticket": "t-1", "phase": "build", "status": "pass", "next": "verify"}),
        );
    });
    assert_eq!(queued_phase(&cycle.tick()), ["queued:verify"]);

    // The base changes line 8 of the same file; verify merges it in. The
    // merge is not verify's edit.
    push_main(&cycle, "README.md", &lines.replace('8', "eight"));
    cycle.seat_run("assurance-verify@demo", |work| {
        git(work, &["merge", "--quiet", "--no-edit", "origin/main"]);
        write(work, "docs/sdlc/t-1/verify.md", "verified\n");
        status(
            work,
            json!({"ticket": "t-1", "phase": "verify", "status": "pass", "next": "review"}),
        );
    });
    let report = cycle.tick();
    assert_eq!(queued_phase(&report), ["queued:review"], "{report}");

    // Review puts build's line back to the base text: still review's edit.
    cycle.seat_run("assurance-review@demo", |work| {
        write(work, "README.md", &lines.replace('8', "eight"));
        status(
            work,
            json!({"ticket": "t-1", "phase": "review", "status": "pass", "next": "ship"}),
        );
    });
    let report = cycle.tick();
    assert_eq!(queued_phase(&report), ["human:answer"], "{report}");
    let route = cycle.json(None, &["route", "T-1"]);
    assert!(
        route["route"]
            .as_str()
            .unwrap()
            .contains("review may change only"),
        "{route}"
    );
}

#[test]
fn a_lead_answer_supersedes_a_blocked_item_and_closes_the_persons_item() {
    let cycle = Cycle::new("lead-answer", json!({"commands": {"test": "true"}}));
    triaged(&cycle, "Lead answer");
    let define = cycle.open_item("delivery-define@demo");
    let id = define["id"].as_str().unwrap().to_string();
    let seat = "delivery-define@demo";
    let run = cycle.json(Some(seat), &["queue", "claim", &id])["run"]
        .as_str()
        .unwrap()
        .to_string();
    let work = cycle.work();
    git(&work, &["fetch", "--quiet", "origin"]);
    git(&work, &["checkout", "--quiet", "-B", "t-1", "origin/main"]);
    status(
        &work,
        json!({"ticket": "t-1", "phase": "define", "status": "blocked", "next": "human",
               "questions": [{"id": "q1", "question": "scope", "recommendation": "small", "why_human": "product"}]}),
    );
    git(&work, &["add", "-A"]);
    git(&work, &["commit", "--quiet", "-m", "define blocked"]);
    git(&work, &["push", "--quiet", "origin", "t-1"]);
    cycle.ok(
        Some(seat),
        &[
            "queue",
            "block",
            &id,
            "--reason",
            "question q1",
            "--run",
            &run,
        ],
    );
    assert_eq!(queued_phase(&cycle.tick()), ["human:answer"]);

    // The lead answers for the factory, from its own seat process, and says
    // which question it read.
    let asked = cycle.open_item("human@demo")["id"]
        .as_str()
        .unwrap()
        .to_string();
    for stale in [&["--question", "q-0001"][..], &[]] {
        let mut args = vec!["answer", "T-1", "--factory", "keep it small"];
        args.extend(stale);
        assert!(!cycle.run(Some("control-lead@demo"), &args).status.success());
    }
    let answered = cycle.json(
        Some("control-lead@demo"),
        &[
            "answer",
            "T-1",
            "--factory",
            "--question",
            &asked,
            "keep it small",
        ],
    );
    assert_eq!(answered["advance"]["phase"], "define", "{answered}");
    assert_eq!(
        cycle.item_status(&id),
        "done",
        "the blocked item is superseded"
    );
    let items = cycle.json(None, &["queue", "list"]);
    assert!(
        !items.as_array().unwrap().iter().any(|item| {
            item["destination"] == "human@demo"
                && matches!(item["status"].as_str(), Some("queued" | "claimed"))
        }),
        "the person's item is closed: {items}"
    );
}

#[test]
fn a_ticket_cannot_be_filed_into_a_repository_another_instance_owns() {
    let cycle = Cycle::new("owned-repo", json!({"commands": {"test": "true"}}));
    // A second live instance runs in the `work` clone (its own repository).
    let mut other: Value = serde_json::from_str(
        &fs::read_to_string(cycle.home().join("instances/demo/instance.json")).unwrap(),
    )
    .unwrap();
    other["name"] = json!("other");
    other["cwd"] = json!(cycle.work().join("src/..").display().to_string());
    let dir = cycle.home().join("instances/other");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("instance.json"), other.to_string()).unwrap();
    fs::create_dir_all(cycle.work().join("src")).unwrap();
    let sub = cycle.work().join("src").display().to_string();
    let refused = cycle.run(None, &["add", "Elsewhere", "--repo", &sub]);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("belongs to instance 'other'"));
    let repo = cycle.repo().display().to_string();
    cycle.ok(None, &["add", "Here", "--repo", &repo]);
    // A linked worktree shares its repository's branches.
    let linked = cycle.root.join("linked");
    let linked_text = linked.display().to_string();
    git(
        &cycle.work(),
        &["worktree", "add", "--quiet", "-b", "side", &linked_text],
    );
    let refused = cycle.run(None, &["add", "Linked", "--repo", &linked_text]);
    assert!(String::from_utf8_lossy(&refused.stderr).contains("belongs to instance 'other'"));
    // Give the other instance seats of its own.
    let own_seats = other.to_string().replace("@demo", "@other");
    fs::write(dir.join("instance.json"), own_seats).unwrap();
    // An open ticket claims a third repository; closing it lets go.
    let third = cycle.root.join("seed").display().to_string();
    cycle.ok(
        None,
        &[
            "add",
            "First there",
            "--repo",
            &third,
            "--instance",
            "other",
        ],
    );
    let refused = cycle.run(
        None,
        &["add", "Second", "--repo", &third, "--instance", "demo"],
    );
    assert!(String::from_utf8_lossy(&refused.stderr).contains("belongs to instance 'other'"));
    cycle.ok(
        None,
        &["ticket", "state", "T-1", "wontfix", "--instance", "other"],
    );
    cycle.ok(
        None,
        &["add", "Second", "--repo", &third, "--instance", "demo"],
    );
    // A record that cannot be read could be the owner's.
    fs::write(dir.join("instance.json"), "{").unwrap();
    let refused = cycle.run(
        None,
        &["add", "Third", "--repo", &third, "--instance", "demo"],
    );
    let why = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(why.contains("cannot tell who works in"), "{why}");
}

fn tmux_present() -> bool {
    Command::new("tmux")
        .arg("-V")
        .output()
        .is_ok_and(|output| output.status.success())
}

impl Drop for Cycle {
    fn drop(&mut self) {
        if self.tmux.is_some() {
            self.tmux(&["kill-server"]);
        }
    }
}

/// Per-run sessions on a real (private) tmux server with a fake harness:
/// two competing ticks start one run; the harness gets its run id; heartbeats
/// renew only the caller's own run; a dead session is taken back and retried
/// in a new session that the old run's cleanup never touches; the old run
/// cannot complete the item; shutdown stops the live run's session.
#[test]
fn per_run_sessions_survive_races_retries_and_shutdown() {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let cycle = Cycle::new("sessions", json!({"commands": {"test": "true"}}))
        .with_per_run_seat("intake-triage@demo");
    let tmux = cycle.tmux.clone().unwrap();
    let repo = cycle.repo().display().to_string();
    cycle.ok(None, &["add", "Session test", "--repo", &repo]);

    // Two dispatchers race for the same queued item.
    let spawn = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_factory"));
        command
            .args(["--json", "serve", "--once"])
            .current_dir(&cycle.root)
            .env("HOME", cycle.root.join("user-home"))
            .env("FACTORY_HOME", cycle.home())
            .env(
                "FACTORY_CLAUDE_SKILLS_DIR",
                cycle.root.join("claude-skills"),
            )
            .env(
                "FACTORY_AGENTS_SKILLS_DIR",
                cycle.root.join("agents-skills"),
            )
            .env("FACTORY_INSTANCE", "demo")
            .env("FACTORY_TMUX", "1")
            .env("TMUX_TMPDIR", &tmux)
            .env("FACTORY_CLAUDE_BIN", tmux.join("fake-harness"))
            .env("FACTORY_CODEX_BIN", tmux.join("fake-harness"))
            .env_remove("TMUX")
            .env_remove("FACTORY_SEAT")
            .env_remove("FACTORY_RUN")
            .env_remove("FACTORY_YOLO")
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        command.spawn().unwrap()
    };
    let (first, second) = (spawn(), spawn());
    for child in [first, second] {
        assert!(child.wait_with_output().unwrap().status.success());
    }
    let item = cycle.open_item("intake-triage@demo");
    let id = item["id"].as_str().unwrap().to_string();
    assert_eq!(item["status"], "claimed", "{item}");
    let r1 = item["run"].as_str().unwrap().to_string();
    assert_eq!(r1, format!("{id}-r1"), "one reservation won: {item}");
    assert!(cycle.has_session(&r1));
    assert!(!cycle.has_session(&format!("{id}-r2")));
    // The harness got its run id.
    let marker = tmux.join(format!("started-{r1}"));
    for _ in 0..100 {
        if marker.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(
        marker.exists(),
        "the harness never started with FACTORY_RUN"
    );

    // Heartbeats renew only the caller's own run.
    let seat = "intake-triage@demo";
    assert!(cycle
        .run(Some("delivery-define@demo"), &["--run", &r1, "heartbeat"])
        .status
        .code()
        .is_some_and(|code| code != 0));
    assert!(cycle
        .run(Some(seat), &["--run", &format!("{id}-r9"), "heartbeat"])
        .status
        .code()
        .is_some_and(|code| code != 0));
    let renewed = cycle.json(Some(seat), &["--run", &r1, "heartbeat"]);
    assert_eq!(renewed["runs"][0]["id"], r1.as_str(), "{renewed}");

    // The harness dies after its startup grace: the next tick takes the item
    // back and starts a retry in a new session.
    assert!(cycle.tmux(&["kill-session", "-t", &format!("=factory-demo-run-{r1}")]));
    let run_file = cycle.home().join(format!("instances/demo/runs/{r1}.json"));
    let mut record: Value = serde_json::from_str(&fs::read_to_string(&run_file).unwrap()).unwrap();
    record["started_at"] = json!("2026-01-01T00:00:00Z");
    fs::write(&run_file, serde_json::to_string_pretty(&record).unwrap()).unwrap();
    let report = cycle.tick();
    assert_eq!(
        report["taken_back"].as_array().unwrap().len(),
        1,
        "{report}"
    );
    let r2 = format!("{id}-r2");
    assert_eq!(
        cycle.json(None, &["queue", "show", &id])["run"],
        r2.as_str()
    );
    assert!(cycle.has_session(&r2), "{report}");
    // Cleanup of the ended first run never reaches the retry's session.
    cycle.tick();
    assert!(cycle.has_session(&r2));

    // The first run is fenced: it cannot complete the item.
    let stale = cycle.run(
        Some(seat),
        &["queue", "complete", &id, "--outcome", "done", "--run", &r1],
    );
    assert!(!stale.status.success());
    assert_eq!(cycle.item_status(&id), "claimed");

    // Shutdown stops the live run's session.
    cycle.ok(None, &["down", "demo", "--force"]);
    assert!(!cycle.has_session(&r2));
}

#[test]
fn a_ticket_item_never_shows_its_free_text_outside_the_item() {
    let cycle = Cycle::new("summary", json!({"commands": {"test": "true"}}));
    let repo = cycle.repo().display().to_string();
    cycle.ok(None, &["add", "Zebra title leak", "--repo", &repo]);
    let item = cycle.json(
        None,
        &[
            "queue",
            "create",
            "--destination",
            "human",
            "--summary",
            "Zebra title leak",
            "--ticket",
            "T-1",
        ],
    );
    assert_eq!(item["summary"], "T-1 work");
    assert_eq!(item["body"], "Zebra title leak");
    let board = cycle.ok(None, &["--json", "status"]);
    assert!(!board.contains("Zebra"), "{board}");
    let events = fs::read_to_string(cycle.home().join("events.jsonl")).unwrap();
    assert!(!events.contains("Zebra"), "{events}");
}

#[test]
fn a_session_that_never_starts_goes_to_a_person() {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let cycle = Cycle::new("launch", json!({"commands": {"test": "true"}}))
        .with_per_run_seat("intake-triage@demo");
    let repo = cycle.repo().display().to_string();
    cycle.ok(None, &["add", "Launch test", "--repo", &repo]);
    // A runtime this host cannot start.
    let file = cycle.home().join("instances/demo/instance.json");
    let text = fs::read_to_string(&file).unwrap();
    let mut instance: Value = serde_json::from_str(&text).unwrap();
    for seat in instance["seats"].as_array_mut().unwrap() {
        if seat["address"] == "intake-triage@demo" {
            seat["run_template"]["runtime"] = json!("no-such-runtime");
        }
    }
    fs::write(&file, instance.to_string()).unwrap();
    let id = cycle.open_item("intake-triage@demo")["id"]
        .as_str()
        .unwrap()
        .to_string();
    for attempt in 1..=6 {
        cycle.tick();
        let file = cycle
            .home()
            .join(format!("instances/demo/runs/{id}-r{attempt}.json"));
        let mut run: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(run["outcome"], "launch-failed", "{run}");
        // Skip the backoff.
        run["ended_at"] = json!("2026-01-01T00:00:00Z");
        fs::write(&file, run.to_string()).unwrap();
    }
    let person = cycle.open_item("human@demo");
    assert_eq!(person["ticket"], "t-1", "{person}");
    // The hold stands, and the item no longer launches.
    cycle.tick();
    assert!(!cycle
        .home()
        .join(format!("instances/demo/runs/{id}-r7.json"))
        .exists());
    // The answer resumes triage with a fresh item; it never skips to define.
    cycle.ok(None, &["answer", "T-1", "the runtime is installed now"]);
    let again = cycle.open_item("intake-triage@demo");
    assert_ne!(again["id"], id.as_str(), "{again}");
    assert_eq!(again["phase"], "triage", "{again}");
}

#[test]
fn a_run_reports_only_its_own_phase() {
    let cycle = Cycle::new("misreport", json!({"commands": {"test": "true"}}));
    to_build(&cycle, "Misreport");
    // Build skips the judges by writing the review's result itself.
    cycle.seat_run("delivery-build@demo", |work| {
        write(work, "src/feature.rs", "pub fn feature() {}\n");
        status(
            work,
            json!({"ticket": "t-1", "phase": "review", "status": "pass", "next": "ship"}),
        );
    });
    assert_eq!(queued_phase(&cycle.tick()), ["human:answer"]);
    assert!(
        routed(&cycle).contains("no run of it"),
        "{}",
        routed(&cycle)
    );

    // With a real review on record, a build run still cannot speak for it.
    let cycle = Cycle::new("misreport-again", json!({"commands": {"test": "true"}}));
    to_build(&cycle, "Misreport again");
    build(&cycle, |work| {
        write(work, "src/feature.rs", "pub fn feature() {}\n")
    });
    cycle.tick();
    pass(&cycle, "assurance-verify@demo", "verify", "review");
    cycle.tick();
    cycle.seat_run("assurance-review@demo", |work| {
        status(
            work,
            json!({"ticket": "t-1", "phase": "review", "status": "fail", "next": "build"}),
        );
    });
    assert_eq!(queued_phase(&cycle.tick()), ["queued:build"]);
    cycle.seat_run("delivery-build@demo", |work| {
        status(
            work,
            json!({"ticket": "t-1", "phase": "review", "status": "pass", "next": "ship"}),
        );
    });
    assert_eq!(queued_phase(&cycle.tick()), ["human:answer"]);
    assert!(
        routed(&cycle).contains("is a build run but reported a review result"),
        "{}",
        routed(&cycle)
    );
}

#[test]
fn ship_needs_verdicts_on_the_code_it_ships() {
    let cycle = Cycle::new("verdicts", json!({"commands": {"test": "true"}}));
    to_ship(&cycle, "Verdicts", |work| {
        write(work, "src/feature.rs", "pub fn feature() {}\n")
    });
    // Ship edits code and stops mid-run: the takeover is a new verify, told
    // that it is due, not a second ship.
    cycle.seat_run("delivery-ship@demo", |work| {
        write(work, "src/feature.rs", "pub fn changed() {}\n");
        status(
            work,
            json!({"ticket": "t-1", "phase": "ship", "status": "running"}),
        );
    });
    let report = cycle.tick();
    assert_eq!(queued_phase(&report), ["queued:verify"], "{report}");
    let item = cycle.open_item("assurance-verify@demo");
    let packet = fs::read_to_string(item["body_file"].as_str().unwrap()).unwrap();
    assert!(
        packet
            .lines()
            .any(|line| line.starts_with("Factory route:")),
        "{packet}"
    );
}

#[test]
fn unjudged_code_cannot_close_even_when_it_was_merged() {
    let cycle = Cycle::new("unjudged", json!({"commands": {"test": "true"}}));
    to_ship(&cycle, "Unjudged", |work| {
        write(work, "src/feature.rs", "pub fn feature() {}\n")
    });
    // Ship changes the code, merges it, and reports done.
    cycle.seat_run("delivery-ship@demo", |work| {
        write(work, "src/feature.rs", "pub fn changed() {}\n");
        git(work, &["add", "-A"]);
        git(work, &["commit", "--quiet", "-m", "late change"]);
        git(work, &["push", "--quiet", "origin", "t-1"]);
        let merged = merge_ticket(work, &[]);
        git(work, &["checkout", "--quiet", "t-1"]);
        status(work, shipped(&merged));
    });
    let report = cycle.tick();
    assert_eq!(queued_phase(&report), ["human:answer"], "{report}");
    assert!(
        routed(&cycle).contains("never cleared for merging"),
        "{}",
        routed(&cycle)
    );
}

#[test]
fn a_clean_base_sync_ships_without_a_second_verdict() {
    let cycle = Cycle::new("sync", json!({"commands": {"test": "true"}}));
    to_ship(&cycle, "Sync", |work| {
        write(work, "src/feature.rs", "pub fn feature() {}\n")
    });
    push_main(&cycle, "src/other.rs", "pub fn other() {}\n");
    let sync = |work: &Path| {
        git(work, &["merge", "--quiet", "--no-edit", "origin/main"]);
    };
    ship(
        &cycle,
        shipping(),
        sync,
        |work| merge_ticket(work, &[]),
        shipped,
    );
    let report = cycle.tick();
    assert_eq!(queued_phase(&report), ["done:"], "{report}");

    // The same when main is fast-forwarded to the synced branch.
    let cycle = Cycle::new("sync-ff", json!({"commands": {"test": "true"}}));
    to_ship(&cycle, "Sync ff", |work| {
        write(work, "src/feature.rs", "pub fn feature() {}\n")
    });
    push_main(&cycle, "src/other.rs", "pub fn other() {}\n");
    let forward = |work: &Path| {
        git(work, &["push", "--quiet", "origin", "t-1:main"]);
        git(work, &["rev-parse", "HEAD"])
    };
    ship(&cycle, shipping(), sync, forward, shipped);
    let report = cycle.tick();
    assert_eq!(queued_phase(&report), ["done:"], "{report}");
}

#[test]
fn ship_merges_only_what_the_factory_gate_cleared() {
    let cycle = Cycle::new("clear", json!({"commands": {"test": "! test -f BROKEN"}}));
    to_ship(&cycle, "Clear", |work| {
        write(work, "src/feature.rs", "pub fn feature() {}\n")
    });
    push_main(&cycle, "BROKEN", "the base breaks the checks\n");
    let seat = "delivery-ship@demo";
    let id = cycle.open_item(seat)["id"].as_str().unwrap().to_string();
    let run = cycle.json(Some(seat), &["queue", "claim", &id])["run"]
        .as_str()
        .unwrap()
        .to_string();
    let check = |seat: &str, run: &str| {
        let output = cycle.run(Some(seat), &["--run", run, "ship-check", "T-1"]);
        (
            output.status.success(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    };
    let work = cycle.work();
    let push = || {
        git(&work, &["add", "-A"]);
        git(&work, &["commit", "--quiet", "--allow-empty", "-m", "ship"]);
        git(&work, &["push", "--quiet", "origin", "t-1"]);
    };
    git(&work, &["fetch", "--quiet", "origin"]);
    git(&work, &["checkout", "--quiet", "-B", "t-1", "origin/t-1"]);
    status(&work, shipping());
    push();
    // Only the ship run may ask, and only once the base is merged in.
    assert!(check("delivery-build@demo", &run.replace("r1", "r9"))
        .1
        .contains("only the ship run"));
    let (ok, why) = check(seat, &run);
    assert!(!ok && why.contains("main moved"), "{why}");
    // The synced code fails the factory gate before anything is merged.
    git(&work, &["merge", "--quiet", "--no-edit", "origin/main"]);
    push();
    let (ok, why) = check(seat, &run);
    assert!(!ok && why.contains("gate is red"), "{why}");
    // Fixing it in ship is new code: green, but nobody judged it.
    git(&work, &["rm", "--quiet", "BROKEN"]);
    push();
    let (ok, why) = check(seat, &run);
    assert!(!ok && why.contains("no verify pass covers"), "{why}");
}

#[test]
fn intake_warns_when_the_base_has_no_usable_policy() {
    let cycle = Cycle::new("warn", json!({"commands": {}}));
    let repo = cycle.repo().display().to_string();
    let filed = cycle.json(None, &["add", "Warn", "--repo", &repo]);
    let warning = filed["warning"].as_str().unwrap();
    assert!(
        warning.contains("names no typecheck, lint, or test"),
        "{warning}"
    );
    let policy = json!({"commands": {"test": "true"}});
    push_main(&cycle, "docs/sdlc/config.json", &policy.to_string());
    let filed = cycle.json(None, &["add", "Fine", "--repo", &repo]);
    assert!(filed["warning"].is_null(), "{filed}");
}

#[test]
fn a_merge_that_drops_the_ticket_closes_nothing() {
    let cycle = Cycle::new("dropped", json!({"commands": {"test": "true"}}));
    to_ship(&cycle, "Dropped", |work| {
        write(work, "src/feature.rs", "pub fn feature() {}\n")
    });
    ship(
        &cycle,
        shipping(),
        |_| {},
        |work| merge_ticket(work, &["-s", "ours"]),
        shipped,
    );
    let report = cycle.tick();
    assert_eq!(queued_phase(&report), ["human:answer"], "{report}");
    assert!(
        routed(&cycle).contains("beyond merging the ticket branch"),
        "{}",
        routed(&cycle)
    );
}

#[test]
fn an_artifact_only_ticket_still_needs_its_merge() {
    let cycle = Cycle::new("artifacts", json!({"commands": {"test": "true"}}));
    to_ship(&cycle, "Artifacts", |_| {});
    let seed = git(&cycle.work(), &["rev-parse", "origin/main"]);
    ship(&cycle, shipping(), |_| {}, |_| seed.clone(), shipped);
    let report = cycle.tick();
    assert_eq!(queued_phase(&report), ["human:answer"], "{report}");
    assert!(routed(&cycle).contains("predates"), "{}", routed(&cycle));
    // A squash merge that carries the artifacts closes it.
    let work = cycle.work();
    git(&work, &["checkout", "--quiet", "-B", "main", "origin/main"]);
    git(&work, &["merge", "--quiet", "--squash", "origin/t-1"]);
    git(&work, &["commit", "--quiet", "-m", "squash t-1"]);
    git(&work, &["push", "--quiet", "origin", "main"]);
    let merged = git(&work, &["rev-parse", "HEAD"]);
    push_status(&cycle, shipped(&merged));
    let report = cycle.tick();
    assert_eq!(queued_phase(&report), ["done:"], "{report}");
}

#[test]
fn queued_work_starts_only_while_its_proof_holds() {
    let cycle = Cycle::new("admission", json!({"commands": {"test": "true"}}));
    to_ship(&cycle, "Admission", |work| {
        write(work, "src/feature.rs", "pub fn feature() {}\n")
    });
    let ship = cycle.open_item("delivery-ship@demo");
    let id = ship["id"].as_str().unwrap().to_string();
    let seat = "delivery-ship@demo";
    let claim = |id: &str| cycle.run(Some(seat), &["queue", "claim", id]);

    // The base policy changes: the green gate no longer counts, so the item
    // queued on it cannot start, even before the next tick.
    let policy = json!({"commands": {"test": "true", "lint": "true"}});
    push_main(&cycle, "docs/sdlc/config.json", &policy.to_string());
    let refused = claim(&id);
    assert!(!refused.status.success());
    let why = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(why.contains("no longer due"), "{why}");
    assert_eq!(cycle.item_status(&id), "queued");

    // The tick withdraws it, runs the gate, and queues ship again.
    let report = cycle.tick();
    assert_eq!(report["gates"].as_array().unwrap().len(), 1, "{report}");
    assert_eq!(queued_phase(&report), ["queued:ship"], "{report}");
    assert_eq!(cycle.item_status(&id), "done");
    let again = cycle.open_item(seat)["id"].as_str().unwrap().to_string();
    assert_ne!(again, id);

    // An unreadable remote starts nothing; the item waits for it.
    let remote = cycle.root.join("remote.git");
    let away = cycle.root.join("away.git");
    fs::rename(&remote, &away).unwrap();
    assert!(!claim(&again).status.success());
    assert_eq!(cycle.item_status(&again), "queued");
    fs::rename(&away, &remote).unwrap();
    assert!(claim(&again).status.success());
}

#[test]
fn a_retry_never_hides_what_the_run_before_it_pushed() {
    let cycle = Cycle::new("retry-scope", json!({"commands": {"test": "true"}}));
    to_build(&cycle, "Retry scope");
    build(&cycle, |work| {
        write(work, "src/feature.rs", "pub fn feature() {}\n")
    });
    assert_eq!(queued_phase(&cycle.tick()), ["queued:verify"]);
    // Verify edits product code, then blocks.
    cycle.seat_run("assurance-verify@demo", |work| {
        write(work, "src/feature.rs", "pub fn patched() {}\n");
        status(
            work,
            json!({"ticket": "t-1", "phase": "verify", "status": "blocked", "next": "human",
                   "questions": [{"id": "q1", "question": "which", "recommendation": "a", "why_human": "product"}]}),
        );
    });
    assert_eq!(queued_phase(&cycle.tick()), ["human:answer"]);
    cycle.ok(None, &["answer", "T-1", "a"]);
    // The edit changed the code, so the gate runs again first.
    assert_eq!(queued_phase(&cycle.tick()), ["queued:verify"]);
    // The next verify is clean on its own, but the edit is still verify's.
    cycle.seat_run("assurance-verify@demo", |work| {
        write(work, "docs/sdlc/t-1/verify.md", "verified\n");
        status(
            work,
            json!({"ticket": "t-1", "phase": "verify", "status": "pass", "next": "review", "answers_consumed": 1}),
        );
    });
    let report = cycle.tick();
    assert_eq!(queued_phase(&report), ["human:answer"], "{report}");
    assert!(
        routed(&cycle).contains("changed src/feature.rs"),
        "{}",
        routed(&cycle)
    );
}

#[test]
fn the_checkout_never_names_the_base_branch() {
    let cycle = Cycle::new("base", json!({"commands": {"test": "true"}}));
    write(
        &cycle.repo(),
        "docs/sdlc/config.json",
        &json!({"base_branch": "candidate", "commands": {}}).to_string(),
    );
    triaged(&cycle, "Base");
    let shown = cycle.json(None, &["ticket", "show", "T-1"]);
    assert_eq!(shown["ticket"]["base_branch"], "main", "{shown}");
    // A broken checkout copy does not stop a ticket either.
    write(&cycle.repo(), "docs/sdlc/config.json", "{ not json");
    pass(&cycle, "delivery-define@demo", "define", "plan");
    assert_eq!(queued_phase(&cycle.tick()), ["queued:plan"]);

    // A base config that names a ticket branch is refused at intake.
    let bad = json!({"base_branch": "t-1", "commands": {"test": "true"}});
    push_main(&cycle, "docs/sdlc/config.json", &bad.to_string());
    let repo = cycle.repo().display().to_string();
    let refused = cycle.run(None, &["add", "Second", "--repo", &repo]);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("is a ticket branch"));
}

#[test]
fn a_squash_that_adds_unjudged_code_closes_nothing() {
    // Retained or recreated ticket branch, clean or with an extra file; the
    // base moves between the clearance and the merge.
    let cases = [
        ("squash-clean", false, false),
        ("squash-extra", true, false),
        ("squash-again", true, true),
    ];
    std::thread::scope(|scope| {
        for (tag, extra, recreated) in cases {
            scope.spawn(move || {
                let cycle = Cycle::new(tag, json!({"commands": {"test": "true"}}));
                to_ship(&cycle, "Squash", |work| {
                    write(work, "src/feature.rs", "pub fn feature() {}\n")
                });
                let merge = |work: &Path| {
                    push_main(&cycle, "src/other.rs", "pub fn other() {}\n");
                    git(work, &["fetch", "--quiet", "origin"]);
                    git(work, &["checkout", "--quiet", "-B", "main", "origin/main"]);
                    git(work, &["merge", "--quiet", "--squash", "origin/t-1"]);
                    if extra {
                        write(work, "src/extra.rs", "pub fn unjudged() {}\n");
                        git(work, &["add", "-A"]);
                    }
                    git(work, &["commit", "--quiet", "-m", "squash t-1"]);
                    git(work, &["push", "--quiet", "origin", "main"]);
                    if recreated {
                        git(work, &["push", "--quiet", "origin", "+main:t-1"]);
                        git(work, &["checkout", "--quiet", "-B", "t-1", "main"]);
                    }
                    git(work, &["rev-parse", "main"])
                };
                ship(&cycle, shipping(), |_| {}, merge, shipped);
                let report = cycle.tick();
                if extra {
                    assert_eq!(queued_phase(&report), ["human:answer"], "{tag}: {report}");
                    let why = routed(&cycle);
                    let wanted = if recreated {
                        "never cleared for merging"
                    } else {
                        "changed src/extra.rs beyond"
                    };
                    assert!(why.contains(wanted), "{tag}: {why}");
                } else {
                    assert_eq!(queued_phase(&report), ["done:"], "{tag}: {report}");
                }
            });
        }
    });
}

#[test]
fn only_the_assigned_judge_can_pass_a_ticket() {
    // A build seat files its own verify item and passes itself.
    let cycle = Cycle::new("self-judge", json!({"commands": {"test": "true"}}));
    to_build(&cycle, "Self judge");
    build(&cycle, |work| write(work, "src/a.rs", "pub fn a() {}\n"));
    assert_eq!(queued_phase(&cycle.tick()), ["queued:verify"]);
    let build_seat = "delivery-build@demo";
    cycle.ok(
        Some(build_seat),
        &[
            "queue",
            "create",
            "--destination",
            build_seat,
            "--summary",
            "mine",
            "--ticket",
            "T-1",
            "--phase",
            "verify",
        ],
    );
    pass(&cycle, build_seat, "verify", "review");
    let report = cycle.tick();
    assert_eq!(queued_phase(&report), ["human:answer"], "{report}");
    let why = routed(&cycle);
    assert!(why.contains("the router did not queue it"), "{why}");
    let receipt = cycle.home().join("instances/demo/verdicts/t-1/verify.json");
    assert!(!receipt.exists());

    // The router's own verify item, run on the build's model family.
    let cycle = Cycle::new("same-family", json!({"commands": {"test": "true"}}));
    to_build(&cycle, "Same family");
    build(&cycle, |work| write(work, "src/a.rs", "pub fn a() {}\n"));
    assert_eq!(queued_phase(&cycle.tick()), ["queued:verify"]);
    let file = cycle.home().join("instances/demo/instance.json");
    let record = fs::read_to_string(&file).unwrap();
    fs::write(&file, record.replace("\"codex\"", "\"claude-code\"")).unwrap();
    let judge = "assurance-verify@demo";
    let id = cycle.open_item(judge)["id"].as_str().unwrap().to_string();
    let output = cycle.run(Some(judge), &["queue", "claim", &id, "--by", judge]);
    let why = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(!output.status.success(), "a judge of its own build started");
    assert!(
        why.contains("verify has no harness that may judge"),
        "{why}"
    );
    // Whatever let one start: its verdict does not count.
    fs::write(&file, &record).unwrap();
    let (_, id, run) = cycle.claim(judge);
    cycle.set_runtime(&run, "claude-code");
    cycle.push_ticket(judge, |work| {
        status(work, result("verify", "pass", "review"))
    });
    cycle.ok(Some(judge), &["queue", "complete", &id, "--run", &run]);
    let report = cycle.tick();
    assert_eq!(queued_phase(&report), ["human:answer"], "{report}");
    let why = routed(&cycle);
    assert!(why.contains("same model family"), "{why}");
}

#[test]
fn a_stopped_session_leaves_no_process_behind() {
    let cycle = Cycle::new("stubborn", json!({"commands": {"test": "true"}}))
        .with_per_run_seat("intake-triage@demo");
    let tmux = cycle.tmux.clone().unwrap();
    // The harness and its child ignore the hangup tmux sends.
    fs::write(
        tmux.join("fake-harness"),
        "#!/bin/sh\ntrap '' HUP TERM\nsleep 120 &\necho $$ $! > \"$(dirname \"$0\")/pids\"\necho 'bypass permissions on'\nwait\nsleep 120\n",
    )
    .unwrap();
    let repo = cycle.repo().display().to_string();
    cycle.ok(None, &["add", "Stubborn", "--repo", &repo]);
    cycle.tick();
    let pids = (0..100)
        .find_map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(100));
            fs::read_to_string(tmux.join("pids"))
                .ok()
                .filter(|text| text.ends_with('\n'))
        })
        .expect("the harness never started");
    // A process that exited but was not collected yet (state Z) runs nothing.
    let states = || -> Vec<String> {
        pids.split_whitespace()
            .map(|pid| {
                let out = Command::new("ps")
                    .args(["-o", "stat=", "-p", pid])
                    .output()
                    .unwrap();
                String::from_utf8_lossy(&out.stdout).trim().to_string()
            })
            .filter(|state| !state.is_empty() && !state.starts_with('Z'))
            .collect()
    };
    assert_eq!(states().len(), 2, "{pids}");
    cycle.ok(None, &["down", "demo", "--force"]);
    assert!(states().is_empty(), "{pids}: {:?}", states());
}

#[test]
fn blocked_work_is_woken_or_shown_to_a_person() {
    let cycle = Cycle::new("blocked", json!({"commands": {"test": "true"}}));
    let repo = cycle.repo().display().to_string();
    let seat = "intake-triage@demo";
    for title in ["First", "Second", "Third"] {
        cycle.ok(None, &["add", title, "--repo", &repo]);
    }
    let block = |id: &str, on: &str| {
        let run = cycle.json(Some(seat), &["queue", "claim", id])["run"]
            .as_str()
            .unwrap()
            .to_string();
        cycle.ok(
            Some(seat),
            &[
                "queue", "block", id, "--reason", "waits", "--on", on, "--run", &run,
            ],
        );
    };
    // Blocked long enough for the grace period.
    let age = || {
        let file = cycle.home().join("instances/demo/queue.json");
        let mut queue: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        for item in queue["items"].as_array_mut().unwrap() {
            if item["status"] == "blocked" {
                item["updated_at"] = json!("2026-01-01T00:00:00Z");
            }
        }
        fs::write(&file, queue.to_string()).unwrap();
    };
    // T-2 waits for T-1, which is open: nothing happens, however long.
    block("q-0002", "T-1");
    age();
    let report = cycle.tick();
    assert!(
        report["escalated"].as_array().unwrap().is_empty(),
        "{report}"
    );
    assert_eq!(cycle.item_status("q-0002"), "blocked");
    // T-1 closes: the item comes back to its seat.
    cycle.ok(None, &["queue", "complete", "q-0001"]);
    cycle.ok(None, &["ticket", "state", "T-1", "wontfix"]);
    cycle.tick();
    let woken = cycle.json(None, &["queue", "show", "q-0002"]);
    assert_eq!(woken["status"], "queued", "{woken}");
    assert_eq!(woken["destination"], seat, "{woken}");
    // Blocked again on what is already over: a person, not a loop.
    block("q-0002", "T-1");
    age();
    cycle.tick();
    let person = cycle.open_item("human@demo");
    assert_eq!(person["ticket"], "t-2", "{person}");
    // The answer brings triage back with a fresh item.
    cycle.ok(None, &["answer", "T-2", "go on"]);
    assert_eq!(cycle.open_item(seat)["ticket"], "t-3");
    assert_eq!(cycle.item_status("q-0002"), "done");

    // Something the factory cannot follow: a person, after a few minutes.
    block("q-0003", "legal approval");
    cycle.tick();
    assert_eq!(cycle.item_status("q-0003"), "blocked");
    age();
    cycle.tick();
    assert_eq!(cycle.open_item("human@demo")["ticket"], "t-3");
}

#[test]
fn a_blocked_phase_resumes_only_while_it_is_due() {
    let cycle = Cycle::new("resume", json!({"commands": {"test": "true"}}));
    to_ship(&cycle, "Resume", |work| {
        write(work, "src/a.rs", "pub fn a() {}\n")
    });
    let seat = "delivery-ship@demo";
    let id = cycle.open_item(seat)["id"].as_str().unwrap().to_string();
    let run = cycle.json(Some(seat), &["queue", "claim", &id])["run"]
        .as_str()
        .unwrap()
        .to_string();
    // Another role cannot take the phase over.
    let handed = cycle.run(
        Some(seat),
        &[
            "queue",
            "handoff",
            &id,
            "--to",
            "delivery-build@demo",
            "--run",
            &run,
        ],
    );
    assert!(!handed.status.success());
    cycle.ok(
        Some(seat),
        &[
            "queue", "block", &id, "--reason", "waits", "--on", "T-1", "--run", &run,
        ],
    );
    // The policy changed meanwhile: the green gate no longer counts.
    let policy = json!({"commands": {"test": "true", "lint": "true"}});
    push_main(&cycle, "docs/sdlc/config.json", &policy.to_string());
    let resumed = cycle.run(Some(seat), &["queue", "claim", &id]);
    let why = String::from_utf8_lossy(&resumed.stderr).into_owned();
    assert!(
        !resumed.status.success() && why.contains("no longer due"),
        "{why}"
    );
}

#[test]
fn an_agent_that_exits_at_startup_uses_no_attempt() {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let cycle = Cycle::new("exits", json!({"commands": {"test": "true"}}))
        .with_per_run_seat("intake-triage@demo");
    // A valid runtime whose program is missing.
    fs::remove_file(cycle.tmux.clone().unwrap().join("fake-harness")).unwrap();
    let repo = cycle.repo().display().to_string();
    cycle.ok(None, &["add", "Exits", "--repo", &repo]);
    for attempt in 1..=6 {
        cycle.tick();
        let file = cycle
            .home()
            .join(format!("instances/demo/runs/q-0001-r{attempt}.json"));
        let run: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        assert!(
            run["startup"].as_str().unwrap().starts_with("failed"),
            "{run}"
        );
        cycle.tick();
        let mut run: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(run["outcome"], "launch-failed", "{run}");
        run["ended_at"] = json!("2026-01-01T00:00:00Z"); // Skip the backoff.
        fs::write(&file, run.to_string()).unwrap();
    }
    let person = cycle.open_item("human@demo");
    assert_eq!(person["ticket"], "t-1", "{person}");
}

#[test]
fn fallback_after_two_failed_starts() {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let seat = "delivery-build@demo";
    let cycle = Cycle::new("fb-starts", json!({"commands": {"test": "true"}}))
        .with_per_run_seat(seat)
        .with_fallback(seat, "codex");
    fs::remove_file(cycle.tmux.clone().unwrap().join("fake-harness")).unwrap();
    to_build(&cycle, "Fails to start");
    let id = cycle.open_item(seat)["id"].as_str().unwrap().to_string();
    // `to_build` ended with a tick that started the first one.
    cycle.tick();
    cycle.skip_backoff(&format!("{id}-r1"));
    for attempt in 1..=2 {
        let run = format!("{id}-r{attempt}");
        if attempt == 2 {
            cycle.fails_to_start(&run);
        }
        let record = cycle.run_record(&run);
        assert_eq!(record["outcome"], "launch-failed", "{record}");
        assert_eq!(record["runtime"], "claude-code", "{record}");
        assert!(record.get("fallback").is_none(), "{record}");
    }
    let r3 = format!("{id}-r3");
    cycle.tick();
    let record = cycle.run_record(&r3);
    assert_eq!(record["runtime"], "codex", "{record}");
    assert_eq!(record["model"], "fallback-model", "{record}");
    assert_eq!(record["effort"], "low", "{record}");
    let why = "claude-code failed to start twice in a row";
    assert_eq!(record["fallback"], why, "{record}");
    // The session is what the record says, and its prompt names neither.
    let started = cycle.started_with(&r3);
    assert!(
        started.starts_with("fake-codex -m fallback-model -c model_reasoning_effort=low"),
        "{started}"
    );
    let prompt = started.split("You are").nth(1).unwrap();
    assert!(
        !prompt.contains("codex") && !prompt.contains("claude"),
        "{prompt}"
    );
    let events = cycle.events();
    assert!(
        events.contains(&format!("on codex (fallback: {why})")),
        "{events}"
    );
}

const VERIFY: &str = "assurance-verify@demo";
const REVIEW: &str = "assurance-review@demo";

/// A cycle whose judges are per-run, on codex, with Claude Code as fallback.
fn with_judges(tag: &str) -> Cycle {
    Cycle::new(tag, json!({"commands": {"test": "true"}}))
        .with_per_run_seat(VERIFY)
        .with_per_run_seat(REVIEW)
        .with_fallback(VERIFY, "claude-code")
        .with_fallback(REVIEW, "claude-code")
}

#[test]
fn fallback_build_is_judged_on_the_other_harness_up_to_ship() {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let seat = "delivery-build@demo";
    let cycle = with_judges("fb-judged")
        .with_per_run_seat(seat)
        .with_fallback(seat, "codex");
    let claude = cycle.tmux.clone().unwrap().join("fake-harness");
    let away = claude.with_extension("away");
    fs::rename(&claude, &away).unwrap();
    to_build(&cycle, "Built on the fallback");
    let id = cycle.open_item(seat)["id"].as_str().unwrap().to_string();
    cycle.tick();
    cycle.skip_backoff(&format!("{id}-r1"));
    cycle.fails_to_start(&format!("{id}-r2"));
    cycle.tick();
    let built = cycle.finish_run(seat, "build", "pass", "verify");
    assert_eq!(built["runtime"], "codex", "{built}");
    fs::rename(&away, &claude).unwrap();
    for (judge, phase, next) in [(VERIFY, "verify", "review"), (REVIEW, "review", "ship")] {
        cycle.tick();
        let run = cycle.finish_run(judge, phase, "pass", next);
        assert_eq!(run["runtime"], "claude-code", "{run}");
        assert_eq!(
            run["fallback"],
            format!("codex built the code (run {id}-r3)").as_str(),
            "{run}"
        );
        assert!(run["id"].as_str().unwrap().ends_with("-r1"), "{run}");
    }
    assert_eq!(queued_phase(&cycle.tick()), ["queued:ship"]);
}

#[test]
fn fallback_build_keeps_its_judges_when_released_rework_is_recovered() {
    fallback_build_keeps_its_judges_after(Rework::Recovered);
}

#[test]
fn fallback_build_keeps_its_judges_when_released_rework_is_withdrawn() {
    fallback_build_keeps_its_judges_after(Rework::Withdrawn);
}

#[test]
fn fallback_build_keeps_its_judges_when_the_factory_stops_before_the_release() {
    fallback_build_keeps_its_judges_after(Rework::Stopped);
}

#[test]
fn fallback_build_keeps_its_judges_when_a_reservation_cannot_be_logged() {
    fallback_build_keeps_its_judges_after(Rework::Unlogged);
}

/// What came of rework that never started.
#[derive(Clone, Copy, PartialEq)]
enum Rework {
    /// Given back, which is not on its record until recovery wrote it.
    Recovered,
    /// The same, with the rework withdrawn before recovery.
    Withdrawn,
    /// A forced `down` came before the watchdog saw the failed start.
    Stopped,
    /// The event of the reservation could not be written.
    Unlogged,
}

/// Rework that never started is no build: the build before it still decides
/// who may judge, and the rework is no attempt.
fn fallback_build_keeps_its_judges_after(rework_was: Rework) {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let seat = "delivery-build@demo";
    let policy = json!({"commands": {"test": "test -f src/b.rs"}});
    let cycle = Cycle::new("fb-released", policy)
        .with_per_run_seat(seat)
        .with_per_run_seat(VERIFY)
        .with_per_run_seat(REVIEW)
        .with_fallback(seat, "codex")
        .with_fallback(VERIFY, "claude-code")
        .with_fallback(REVIEW, "claude-code");
    let claude = cycle.tmux.clone().unwrap().join("fake-harness");
    let away = claude.with_extension("away");
    fs::rename(&claude, &away).unwrap();
    to_build(&cycle, "Released rework");
    let id = cycle.open_item(seat)["id"].as_str().unwrap().to_string();
    cycle.tick();
    cycle.skip_backoff(&format!("{id}-r1"));
    cycle.fails_to_start(&format!("{id}-r2"));
    cycle.tick();
    let built = cycle.finish_run(seat, "build", "pass", "verify");
    assert_eq!(built["runtime"], "codex", "{built}");

    // The gate is red: rework is queued, and its session never starts.
    cycle.set_paused(rework_was == Rework::Unlogged);
    cycle.tick();
    let rework = cycle.open_item(seat)["id"].as_str().unwrap().to_string();
    assert_ne!(rework, id);
    let failed = format!("{rework}-r1");
    match rework_was {
        Rework::Recovered | Rework::Withdrawn => {
            let open = cycle.run_record(&failed);
            assert!(open.get("outcome").is_none_or(Value::is_null), "{open}");
            cycle.tick();
            assert_eq!(cycle.run_record(&failed)["outcome"], "launch-failed");
            fs::write(cycle.run_file(&failed), open.to_string()).unwrap();
            fs::rename(&away, &claude).unwrap();
            if rework_was == Rework::Recovered {
                cycle.tick();
            }
        }
        Rework::Stopped => {
            fs::rename(&away, &claude).unwrap();
            let stopped = cycle.restart();
            assert_eq!(stopped["released_claims"], json!([rework]), "{stopped}");
        }
        Rework::Unlogged => {
            fs::rename(&away, &claude).unwrap();
            cycle.set_paused(false);
            // Nothing can be appended to a directory.
            let events = cycle.home().join("events.jsonl");
            let kept = events.with_extension("kept");
            fs::rename(&events, &kept).unwrap();
            fs::create_dir(&events).unwrap();
            let report = cycle.tick();
            fs::remove_dir(&events).unwrap();
            fs::rename(&kept, &events).unwrap();
            let errors = report["errors"].to_string();
            assert!(errors.contains(&rework), "{report}");
            assert!(!cycle.has_session(&failed));
        }
    }
    if rework_was != Rework::Withdrawn {
        assert_eq!(cycle.run_record(&failed)["outcome"], "launch-failed");
        assert_eq!(cycle.item_status(&rework), "queued");
    }
    // The base's check was wrong: the same code passes now. The next tick
    // withdraws the rework before it recovers records.
    push_main(
        &cycle,
        "docs/sdlc/config.json",
        &json!({"commands": {"test": "test -f src/a.rs"}}).to_string(),
    );
    for (judge, phase, next) in [(VERIFY, "verify", "review"), (REVIEW, "review", "ship")] {
        cycle.tick();
        assert_eq!(cycle.item_status(&rework), "done");
        let run = cycle.finish_run(judge, phase, "pass", next);
        assert_eq!(run["runtime"], "claude-code", "{run}");
        let started = cycle.started_with(run["id"].as_str().unwrap());
        assert!(started.starts_with("fake-harness"), "{started}");
        let why = format!("codex built the code (run {id}-r3)");
        assert_eq!(run["fallback"], why.as_str(), "{run}");
    }
    assert_eq!(cycle.run_record(&failed)["outcome"], "launch-failed");
    assert_eq!(queued_phase(&cycle.tick()), ["queued:ship"]);
}

#[test]
fn fallback_build_is_not_the_latest_once_rework_ran_until_a_forced_stop() {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let seat = "delivery-build@demo";
    let cycle = Cycle::new(
        "fb-stopped",
        json!({"commands": {"test": "test -f src/b.rs"}}),
    )
    .with_per_run_seat(seat)
    .with_per_run_seat(VERIFY)
    .with_fallback(seat, "codex")
    .with_fallback(VERIFY, "claude-code");
    to_build(&cycle, "Stopped rework");
    cycle.finish_run(seat, "build", "pass", "verify");
    cycle.built_on("codex");
    cycle.tick();
    let rework = cycle.open_item(seat);
    let run = rework["run"].as_str().unwrap();
    assert!(cycle.has_session(run));
    let stopped = cycle.restart();
    assert_eq!(
        stopped["released_claims"],
        json!([rework["id"]]),
        "{stopped}"
    );
    let record = cycle.run_record(run);
    assert_eq!(record["outcome"], "handoff", "{record}");
    assert_eq!(record["startup"], "ready", "{record}");
    push_main(
        &cycle,
        "docs/sdlc/config.json",
        &json!({"commands": {"test": "test -f src/a.rs"}}).to_string(),
    );
    cycle.tick();
    let judged = cycle.finish_run(VERIFY, "verify", "pass", "review");
    assert_eq!(judged["runtime"], "codex", "{judged}");
    assert!(judged.get("fallback").is_none(), "{judged}");
}

#[test]
fn fallback_judge_is_not_used_again_after_rework_on_the_main() {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let cycle = with_judges("fb-rework");
    to_build(&cycle, "Rework");
    build(&cycle, |work| write(work, "src/a.rs", "pub fn a() {}\n"));
    cycle.built_on("codex");
    // By hand it would run on the seat's own harness, which built the code.
    cycle.set_paused(true);
    cycle.tick();
    let id = cycle.open_item(VERIFY)["id"].as_str().unwrap().to_string();
    let output = cycle.run(Some(VERIFY), &["queue", "claim", &id, "--by", VERIFY]);
    let why = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(!output.status.success(), "claimed by hand");
    assert!(why.contains("the dispatcher starts this item"), "{why}");
    assert!(!cycle.run_file(&format!("{id}-r1")).exists());
    cycle.set_paused(false);
    cycle.tick();
    let judged = cycle.finish_run(VERIFY, "verify", "fail", "build");
    assert_eq!(judged["runtime"], "claude-code", "{judged}");
    // The author stays the same with the rework, so its judge changes back.
    cycle.tick();
    build(&cycle, |work| write(work, "src/a.rs", "pub fn b() {}\n"));
    cycle.tick();
    let judged = cycle.finish_run(VERIFY, "verify", "pass", "review");
    assert_eq!(judged["runtime"], "codex", "{judged}");
    assert!(judged.get("fallback").is_none(), "{judged}");
}

#[test]
fn fallback_judge_that_built_the_code_is_never_started() {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let cycle = with_judges("fb-barred");
    fs::remove_file(cycle.tmux.clone().unwrap().join("fake-codex")).unwrap();
    to_build(&cycle, "Barred");
    build(&cycle, |work| write(work, "src/a.rs", "pub fn a() {}\n"));
    cycle.tick();
    let id = cycle.open_item(VERIFY)["id"].as_str().unwrap().to_string();
    cycle.tick();
    cycle.skip_backoff(&format!("{id}-r1"));
    for attempt in 2..=6 {
        let run = cycle.fails_to_start(&format!("{id}-r{attempt}"));
        assert_eq!(run["runtime"], "codex", "{run}");
    }
    let brief = asked_brief(&cycle);
    assert!(
        brief.contains("Tried: codex: 6 failed starts. claude-code built the code"),
        "{brief}"
    );
}

#[test]
fn judge_without_a_harness_is_asked_about_before_it_starts() {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let runs_of_verify = |cycle: &Cycle| {
        fs::read_dir(cycle.home().join("instances/demo/runs"))
            .unwrap()
            .filter(|entry| {
                let text = fs::read_to_string(entry.as_ref().unwrap().path()).unwrap();
                serde_json::from_str::<Value>(&text).unwrap()["phase"] == "verify"
            })
            .count()
    };
    // A per-run judge, and one with its own session.
    for per_run in [true, false] {
        let cycle = Cycle::new("no-judge", json!({"commands": {"test": "true"}}));
        let cycle = if per_run {
            cycle.with_per_run_seat(VERIFY)
        } else {
            cycle
        };
        to_build(&cycle, "No judge");
        build(&cycle, |work| write(work, "src/a.rs", "pub fn a() {}\n"));
        let built = cycle.built_on("codex");
        let report = cycle.tick();
        assert_eq!(queued_phase(&report), ["human:answer"], "{report}");
        let brief = asked_brief(&cycle);
        let why = format!(
            "verify has no harness that may judge the code: codex built it (run {built}), and verify runs on codex only"
        );
        assert!(brief.contains(&why), "{brief}");
        says(
            &the_card(&cycle),
            "The factory needs your decision on this ticket.",
            Some(&why),
        );
        let first = cycle.open_item("human@demo")["id"].clone();
        // An answer that changed nothing asks again.
        cycle.ok(None, &["answer", "T-1", "go on"]);
        asked_brief(&cycle);
        assert_ne!(cycle.open_item("human@demo")["id"], first);
        assert_eq!(runs_of_verify(&cycle), 0);
        // A repair counts once it is answered.
        cycle.edit_seat(VERIFY, |seat| {
            if per_run {
                seat["run_template"]["fallback"] = json!({"runtime": "claude-code"});
            } else {
                seat["runtime"] = json!("claude-code");
            }
        });
        asked_brief(&cycle);
        cycle.ok(None, &["answer", "T-1", "it has a fallback now"]);
        let run = if per_run {
            cycle.tick();
            cycle.open_item(VERIFY)["run"].as_str().unwrap().to_string()
        } else {
            cycle.claim(VERIFY).2
        };
        assert_eq!(cycle.run_record(&run)["runtime"], "claude-code");
    }
}

#[test]
fn judges_wait_while_the_record_of_the_build_is_unreadable() {
    judges_wait_while_the_builder_is_not_known(
        "unreadable",
        |_| Some("{".to_string()),
        "no run of it on record",
        "cannot be read",
    );
}

#[test]
fn judges_wait_while_the_record_of_the_build_is_missing() {
    judges_wait_while_the_builder_is_not_known(
        "missing",
        |_| None,
        "no run of it on record",
        "is missing",
    );
}

#[test]
fn judges_wait_while_the_record_of_the_build_says_it_did_not_start() {
    let stale = |mut record: Value| {
        record["outcome"] = json!("launch-failed");
        Some(record.to_string())
    };
    judges_wait_while_the_builder_is_not_known(
        "stale",
        stale,
        "no run of it on record",
        "says it did not start",
    );
}

#[test]
fn judges_wait_while_the_record_of_the_build_names_no_harness() {
    let without = |mut record: Value| {
        record.as_object_mut().unwrap().remove("runtime");
        Some(record.to_string())
    };
    let why = "names no harness";
    judges_wait_while_the_builder_is_not_known("legacy", without, why, why);
}

#[test]
fn judges_wait_while_the_record_of_the_build_names_an_unknown_harness() {
    let blank = |mut record: Value| {
        record["runtime"] = json!("");
        Some(record.to_string())
    };
    let why = "names an unknown harness";
    judges_wait_while_the_builder_is_not_known("blank", blank, why, why);
}

/// While nobody can say which harness built the code, no judge starts and no
/// pass counts, however the judges fail to start. `damage` is what is left of
/// the build's record; `before_verify` is what a person reads before verify (a
/// build without a readable record has not even ended), `why` later.
fn judges_wait_while_the_builder_is_not_known(
    tag: &str,
    damage: impl Fn(Value) -> Option<String>,
    before_verify: &str,
    why: &str,
) {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let cycle = with_judges(&format!("builder-{tag}"));
    to_build(&cycle, "Who built it");
    build(&cycle, |work| write(work, "src/a.rs", "pub fn a() {}\n"));
    let built = cycle.built_on("claude-code");
    let intact = cycle.run_record(&built);
    let break_it = || match damage(intact.clone()) {
        Some(text) => fs::write(cycle.run_file(&built), text).unwrap(),
        None => fs::remove_file(cycle.run_file(&built)).unwrap(),
    };
    let mend_it = || fs::write(cycle.run_file(&built), intact.to_string()).unwrap();
    let expected = format!("the record of run {built} {why}");

    // Before a judge starts: a person is asked, and nothing runs.
    break_it();
    let report = cycle.tick();
    assert_eq!(queued_phase(&report), ["human:answer"], "{report}");
    let brief = asked_brief(&cycle);
    assert!(brief.contains(before_verify), "{brief}");
    mend_it();
    cycle.ok(None, &["answer", "T-1", "the record is back"]);
    cycle.tick();
    let judged = cycle.finish_run(VERIFY, "verify", "pass", "review");
    assert_eq!(judged["runtime"], "codex", "{judged}");

    // Its item is queued already: it is taken back unstarted.
    cycle.set_paused(true);
    cycle.tick();
    let id = cycle.open_item(REVIEW)["id"].as_str().unwrap().to_string();
    break_it();
    cycle.set_paused(false);
    cycle.tick();
    assert!(!cycle.run_file(&format!("{id}-r1")).exists());
    let brief = asked_brief(&cycle);
    assert!(brief.contains(&expected), "{brief}");

    // After it ran, before its pass is counted.
    mend_it();
    cycle.tick();
    let review = cycle.finish_run(REVIEW, "review", "pass", "ship");
    break_it();
    let report = cycle.tick();
    assert_eq!(queued_phase(&report), ["human:answer"], "{report}");
    let brief = asked_brief(&cycle);
    assert!(brief.contains("does not count"), "{brief}");
    assert!(brief.contains(&expected), "{brief}");
    let receipt = cycle.home().join("instances/demo/verdicts/t-1/review.json");
    assert!(!receipt.exists());
    // Nor does it count while its own record names no such harness.
    mend_it();
    let review = review["id"].as_str().unwrap();
    for unknown in ["", "unknown"] {
        cycle.set_runtime(review, unknown);
        let routed = queued_phase(&cycle.tick());
        assert!(!routed.contains(&"queued:ship".to_string()), "{routed:?}");
        let brief = asked_brief(&cycle);
        assert!(brief.contains("does not count"), "{brief}");
        assert!(!receipt.exists());
    }
    // The pass stands once the records show who built and who judged.
    cycle.set_runtime(review, "codex");
    assert_eq!(queued_phase(&cycle.tick()), ["queued:ship"]);
}

#[test]
fn judge_filed_by_hand_without_a_harness_is_held_once() {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let cycle = Cycle::new("hand-judge", json!({"commands": {"test": "true"}}))
        .with_per_run_seat(VERIFY)
        .with_per_run_seat(REVIEW);
    to_build(&cycle, "Filed by hand");
    build(&cycle, |work| write(work, "src/a.rs", "pub fn a() {}\n"));
    // Verify is at work: it can judge, and a later record does not disturb it.
    cycle.tick();
    let run = cycle.open_item(VERIFY)["run"].as_str().unwrap().to_string();
    push_status(
        &cycle,
        json!({"ticket": "t-1", "phase": "verify", "status": "running"}),
    );
    cycle.built_on("codex");
    cycle.tick();
    assert_eq!(human_items(&cycle), 0);
    assert!(cycle.run_record(&run).get("outcome").is_none());
    let filed = cycle.json(
        None,
        &[
            "queue",
            "create",
            "--destination",
            REVIEW,
            "--summary",
            "look",
            "--ticket",
            "T-1",
            "--phase",
            "review",
        ],
    );
    let id = filed["id"].as_str().unwrap();
    cycle.tick();
    assert!(!cycle.run_file(&format!("{id}-r1")).exists());
    assert_eq!(cycle.item_status(id), "done", "withdrawn");
    let brief = asked_brief(&cycle);
    assert!(brief.contains("review has no harness"), "{brief}");
    let quiet = cycle.tick();
    assert!(quiet["errors"].as_array().unwrap().is_empty(), "{quiet}");
}

/// What the person is asked about the ticket, and by which item. Later ticks
/// ask nothing else.
fn asked_brief(cycle: &Cycle) -> String {
    let item = cycle.open_item("human@demo");
    let brief = fs::read_to_string(item["body_file"].as_str().unwrap()).unwrap();
    let before = human_items(cycle);
    for _ in 0..2 {
        cycle.tick();
        assert_eq!(cycle.open_item("human@demo")["id"], item["id"]);
    }
    assert_eq!(human_items(cycle), before);
    brief
}

#[test]
fn fallback_and_main_both_failing_reach_a_person() {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let seat = "delivery-build@demo";
    let broken = || {
        let cycle = Cycle::new("fb-both", json!({"commands": {"test": "true"}}))
            .with_per_run_seat(seat)
            .with_fallback(seat, "codex");
        for program in ["fake-harness", "fake-codex"] {
            fs::remove_file(cycle.tmux.clone().unwrap().join(program)).unwrap();
        }
        to_build(&cycle, "Both broken");
        let id = cycle.open_item(seat)["id"].as_str().unwrap().to_string();
        cycle.tick();
        cycle.skip_backoff(&format!("{id}-r1"));
        let mut used = vec!["claude-code".to_string()];
        for attempt in 2..=6 {
            let record = cycle.fails_to_start(&format!("{id}-r{attempt}"));
            used.push(record["runtime"].as_str().unwrap().to_string());
        }
        let turns = ["claude-code", "claude-code", "codex", "codex"];
        assert_eq!(used, [&turns[..], &turns[..2]].concat());
        let brief = asked_brief(&cycle);
        assert!(
            brief.contains("failed to start 6 times in a row"),
            "{brief}"
        );
        let tried = "Tried: claude-code: 4 failed starts; codex: 2 failed starts";
        assert!(brief.contains(tried), "{brief}");
        assert!(!cycle.run_file(&format!("{id}-r7")).exists());
    };
    let dying = || {
        let cycle = Cycle::new("fb-dying", json!({"commands": {"test": "true"}}))
            .with_per_run_seat(seat)
            .with_fallback(seat, "codex");
        to_build(&cycle, "Both die");
        let id = cycle.open_item(seat)["id"].as_str().unwrap().to_string();
        for attempt in 1..=2 {
            cycle.dies(&format!("{id}-r{attempt}"));
        }
        let record = cycle.run_record(&format!("{id}-r3"));
        assert_eq!(record["runtime"], "claude-code", "{record}");
        // The third run is the last one, whichever harness it was on.
        let report = cycle.dies(&format!("{id}-r3"));
        assert_eq!(report["escalated"].as_array().unwrap().len(), 1, "{report}");
        cycle.tick();
        let brief = asked_brief(&cycle);
        assert!(brief.contains("build reached the attempt cap"), "{brief}");
        let tried = "Tried: claude-code: 2 taken back; codex: 1 taken back";
        assert!(brief.contains(tried), "{brief}");
    };
    std::thread::scope(|scope| {
        scope.spawn(broken);
        scope.spawn(dying);
    });
}

#[cfg(unix)]
#[test]
fn a_sixth_failed_start_reaches_a_person_after_its_record_was_lost() {
    use std::os::unix::fs::PermissionsExt;
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let seat = "delivery-build@demo";
    let cycle = Cycle::new("fb-sixth", json!({"commands": {"test": "true"}}))
        .with_per_run_seat(seat)
        .with_fallback(seat, "codex");
    let codex = cycle.tmux.clone().unwrap().join("fake-codex");
    let away = codex.with_extension("away");
    fs::rename(&codex, &away).unwrap();
    fs::remove_file(codex.with_file_name("fake-harness")).unwrap();
    to_build(&cycle, "Sixth");
    let id = cycle.open_item(seat)["id"].as_str().unwrap().to_string();
    cycle.tick();
    cycle.skip_backoff(&format!("{id}-r1"));
    for attempt in 2..=5 {
        cycle.fails_to_start(&format!("{id}-r{attempt}"));
    }
    cycle.tick();
    let sixth = format!("{id}-r6");
    let runs = cycle.home().join("instances/demo/runs");
    let writable = |mode| fs::set_permissions(&runs, fs::Permissions::from_mode(mode)).unwrap();
    writable(0o555);
    let report = cycle.tick();
    writable(0o755);
    assert!(report["errors"].to_string().contains(&id), "{report}");
    let open = cycle.run_record(&sixth);
    assert!(open.get("outcome").is_none_or(Value::is_null), "{open}");
    assert_eq!(cycle.open_item(seat)["status"], "queued");
    assert_eq!(human_items(&cycle), 0);

    // One harness could start again, but the limit was reached.
    fs::rename(&away, &codex).unwrap();
    cycle.tick();
    assert_eq!(cycle.run_record(&sixth)["outcome"], "launch-failed");
    let brief = asked_brief(&cycle);
    let tried = "Tried: claude-code: 4 failed starts; codex: 2 failed starts";
    assert!(brief.contains(tried), "{brief}");
    assert_eq!(human_items(&cycle), 1);
    assert!(!cycle.run_file(&format!("{id}-r7")).exists());
}

#[test]
fn fallback_after_a_run_was_taken_back() {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let seat = "delivery-build@demo";
    // Before and after the dead run had pushed its claim. The cases share
    // nothing, and most of their time is waiting.
    std::thread::scope(|scope| {
        for pushed in [false, true] {
            scope.spawn(move || {
                let tag = if pushed { "fb-pushed" } else { "fb-silent" };
                let cycle = Cycle::new(tag, json!({"commands": {"test": "true"}}))
                    .with_per_run_seat(seat)
                    .with_fallback(seat, "codex");
                to_build(&cycle, "Taken back");
                let first = cycle.open_item(seat);
                let r1 = first["run"].as_str().unwrap().to_string();
                let started = cycle.started_with(&r1);
                assert!(
                    started.starts_with("fake-harness --model main-model "),
                    "{started}"
                );
                if pushed {
                    push_status(
                        &cycle,
                        json!({"ticket": "t-1", "phase": "build", "status": "running"}),
                    );
                }
                cycle.dies(&r1);
                if pushed {
                    cycle.tick();
                }
                let next = cycle.open_item(seat);
                assert_eq!(next["id"] != first["id"], pushed, "{next}");
                let record = cycle.run_record(next["run"].as_str().unwrap());
                assert_eq!(record["runtime"], "codex", "{record}");
                assert_eq!(
                    record["fallback"],
                    format!("run {r1} on claude-code was taken back").as_str(),
                    "{record}"
                );
                assert_eq!(record["model"], "fallback-model", "{record}");
            });
        }
    });
}

#[test]
fn a_retry_gets_a_packet_for_what_the_dead_run_left() {
    let cycle = Cycle::new("stale-packet", json!({"commands": {"test": "true"}}));
    to_build(&cycle, "Stale packet");
    let seat = "delivery-build@demo";
    let id = cycle.open_item(seat)["id"].as_str().unwrap().to_string();
    let run = cycle.json(Some(seat), &["queue", "claim", &id])["run"]
        .as_str()
        .unwrap()
        .to_string();
    // The run announces itself and dies.
    push_status(
        &cycle,
        json!({"ticket": "t-1", "phase": "build", "status": "running"}),
    );
    let file = cycle.home().join(format!("instances/demo/runs/{run}.json"));
    let mut record: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    record["started_at"] = json!("2026-01-01T00:00:00Z");
    record["heartbeat_at"] = json!("2026-01-01T00:00:00Z");
    fs::write(&file, record.to_string()).unwrap();
    let report = cycle.tick();
    assert_eq!(report["taken_back"][0], id.as_str(), "{report}");
    // Its old packet says nothing of a takeover: it cannot start again.
    let refused = cycle.run(Some(seat), &["queue", "claim", &id]);
    let why = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(
        !refused.status.success() && why.contains("moved on"),
        "{why}"
    );
    assert_eq!(queued_phase(&cycle.tick()), ["queued:build"]);
    let again = cycle.open_item(seat);
    assert_ne!(again["id"], id.as_str());
    let packet = fs::read_to_string(again["body_file"].as_str().unwrap()).unwrap();
    assert!(packet.contains("This is a takeover"), "{packet}");
    assert!(cycle
        .run(
            Some(seat),
            &["queue", "claim", again["id"].as_str().unwrap()]
        )
        .status
        .success());
}

#[test]
fn a_later_run_cannot_rewrite_the_judges_result() {
    let cycle = Cycle::new("rewrite", json!({"commands": {"test": "true"}}));
    to_build(&cycle, "Rewrite");
    build(&cycle, |work| write(work, "src/a.rs", "pub fn a() {}\n"));
    assert_eq!(queued_phase(&cycle.tick()), ["queued:verify"]);
    let finding =
        |open: bool| json!([{"id": "v1", "severity": "minor", "title": "x", "open": open}]);
    let verified = |open: bool| json!({"ticket": "t-1", "phase": "verify", "status": "pass", "next": "review", "findings": finding(open)});
    cycle.seat_run("assurance-verify@demo", |work| status(work, verified(true)));
    assert_eq!(queued_phase(&cycle.tick()), ["queued:review"]);
    // Review closes verify's finding inside verify's own result.
    cycle.seat_run("assurance-review@demo", |work| {
        status(work, verified(false))
    });
    assert_eq!(queued_phase(&cycle.tick()), ["human:answer"]);
    let why = routed(&cycle);
    assert!(why.contains("reported a verify result"), "{why}");
}

#[test]
fn a_review_that_leaves_its_finding_open_is_no_pass() {
    let cycle = Cycle::new("open-pass", json!({"commands": {"test": "true"}}));
    to_build(&cycle, "Open pass");
    build(&cycle, |work| write(work, "src/a.rs", "pub fn a() {}\n"));
    assert_eq!(queued_phase(&cycle.tick()), ["queued:verify"]);
    pass(&cycle, "assurance-verify@demo", "verify", "review");
    assert_eq!(queued_phase(&cycle.tick()), ["queued:review"]);
    cycle.seat_run("assurance-review@demo", |work| {
        status(
            work,
            json!({"ticket": "t-1", "phase": "review", "status": "pass", "next": "ship",
                   "findings": [{"id": "r1", "severity": "major", "title": "x", "open": true}]}),
        )
    });
    assert_eq!(queued_phase(&cycle.tick()), ["human:answer"]);
    let receipts = cycle.home().join("instances/demo/verdicts/t-1");
    assert!(receipts.join("verify.json").exists());
    assert!(!receipts.join("review.json").exists());
}

#[test]
fn intake_and_queue_refuse_what_the_factory_cannot_trust() {
    let cycle = Cycle::new("intake", json!({"commands": {"test": "true"}}));
    let repo = cycle.repo().display().to_string();
    // Triage leaves a source edit and no status.
    cycle.ok(None, &["add", "Sneaky", "--repo", &repo]);
    cycle.seat_run("intake-triage@demo", |work| {
        write(work, "docs/sdlc/t-1/ticket.md", "brief\n");
        write(work, "src/a.rs", "pub fn a() {}\n");
    });
    cycle.ok(None, &["ticket", "state", "T-1", "ready-for-agent"]);
    assert_eq!(queued_phase(&cycle.tick()), ["human:answer"]);
    let brief = cycle.open_item("human@demo")["body_file"]
        .as_str()
        .map(|file| fs::read_to_string(file).unwrap())
        .unwrap();
    assert!(brief.contains("already changes src/a.rs"), "{brief}");

    // Only the lead decides for the operator.
    let own = cycle.run(
        Some("intake-triage@demo"),
        &["answer", "T-1", "--factory", "it is fine"],
    );
    assert!(!own.status.success());
    // The person who was asked settles it.
    let answered = cycle.json(None, &["answer", "T-1", "keep the edit"]);
    assert_eq!(answered["advance"]["phase"], "define", "{answered}");

    // A title is no reference, and a seat's words stay off the board.
    let create = |extra: &[&str]| {
        let mut args = vec!["--json", "queue", "create", "--destination", "human"];
        args.extend(["--summary", "Zebra title leak"]);
        args.extend(extra);
        cycle.run(Some("control-lead@demo"), &args)
    };
    assert!(!create(&["--ticket", "Zebra title leak"]).status.success());
    let made: Value = serde_json::from_slice(&create(&[]).stdout).unwrap();
    assert_eq!(made["summary"], "work for human", "{made}");
    assert_eq!(made["body"], "Zebra title leak");

    // A base branch that is not on the remote cannot be pinned.
    let policy = json!({"base_branch": "nope", "commands": {"test": "true"}});
    push_main(&cycle, "docs/sdlc/config.json", &policy.to_string());
    let add = cycle.run(None, &["add", "No base", "--repo", &repo]);
    let why = String::from_utf8_lossy(&add.stderr).into_owned();
    assert!(
        !add.status.success() && why.contains("not a branch on origin"),
        "{why}"
    );
}

#[test]
fn a_replaced_history_goes_to_a_person() {
    let cycle = Cycle::new("replaced", json!({"commands": {"test": "true"}}));
    to_build(&cycle, "Replaced");
    let work = cycle.work();
    git(&work, &["checkout", "--quiet", "--orphan", "fresh"]);
    git(&work, &["commit", "--quiet", "-m", "fresh start"]);
    git(
        &work,
        &["push", "--quiet", "--force", "origin", "fresh:t-1"],
    );
    assert_eq!(queued_phase(&cycle.tick()), ["human:answer"]);
    let why = routed(&cycle);
    assert!(why.contains("shares no history"), "{why}");
}

#[test]
fn a_branch_deleted_at_its_merge_does_not_start_over() {
    let cycle = Cycle::new("deleted", json!({"commands": {"test": "true"}}));
    to_ship(&cycle, "Deleted", |work| {
        write(work, "src/a.rs", "pub fn a() {}\n")
    });
    ship(
        &cycle,
        shipping(),
        |_| {},
        |work| merge_ticket(work, &[]),
        shipped,
    );
    let work = cycle.work();
    let delete = || git(&work, &["push", "--quiet", "origin", ":t-1"]);
    git(&work, &["fetch", "--quiet", "origin"]);
    let last = git(&work, &["rev-parse", "origin/t-1"]);
    // Gone before the router saw the result: ship finishes it, not define.
    delete();
    let why = routed(&cycle);
    assert!(why.contains("ship"), "{why}");
    // The factory alone finishes it from what is left: the packet says how.
    assert_eq!(queued_phase(&cycle.tick()), ["queued:ship"]);
    let seat = "delivery-ship@demo";
    let item = cycle.open_item(seat);
    let packet = fs::read_to_string(item["body_file"].as_str().unwrap()).unwrap();
    let restore = packet
        .split('`')
        .find(|code| code.starts_with("git push origin "))
        .unwrap_or_else(|| panic!("{packet}"))
        .to_string();
    assert!(!restore.contains(&last), "the router never saw {last}");
    let id = item["id"].as_str().unwrap().to_string();
    let run = cycle.json(Some(seat), &["queue", "claim", &id])["run"]
        .as_str()
        .unwrap()
        .to_string();
    let args: Vec<&str> = restore.split_whitespace().skip(1).collect();
    git(&cycle.repo(), &args);
    let checked = cycle.json(Some(seat), &["--run", &run, "ship-check", "T-1"]);
    assert_eq!(checked["merged"], true, "{checked}");
    git(&work, &["fetch", "--quiet", "origin"]);
    let merged = git(&work, &["rev-parse", "origin/main"]);
    push_status(&cycle, shipped(&merged));
    cycle.ok(Some(seat), &["queue", "complete", &id, "--run", &run]);
    cycle.tick();
    let ticket = cycle.json(None, &["ticket", "show", "T-1"]);
    assert_eq!(ticket["ticket"]["state"], "done", "{ticket}");
}

/// Claim the open item of `seat`: the item id and the run.
fn claim(cycle: &Cycle, seat: &str) -> (String, String) {
    let id = cycle.open_item(seat)["id"].as_str().unwrap().to_string();
    let run = cycle.json(Some(seat), &["queue", "claim", &id])["run"]
        .as_str()
        .unwrap()
        .to_string();
    (id, run)
}

#[test]
fn a_clearance_does_not_outlive_its_base() {
    let cycle = Cycle::new("stale-clear", json!({"commands": {"test": "true"}}));
    to_ship(&cycle, "Stale clearance", |work| {
        write(work, "src/a.rs", "pub fn a() {}\n")
    });
    let seat = "delivery-ship@demo";
    let (_, run) = claim(&cycle, seat);
    push_status(&cycle, shipping());
    let check = || cycle.run(Some(seat), &["--run", &run, "ship-check", "T-1"]);
    assert!(check().status.success());
    // An open finding recorded since then takes the permission back.
    let mut open = shipping();
    open["findings"] = json!([{"id": "s1", "severity": "major", "title": "x", "open": true}]);
    push_status(&cycle, open);
    assert!(!check().status.success(), "cleared with an open finding");
    push_status(&cycle, shipping());
    assert!(check().status.success());
    // So does a base that moved, here to checks this code fails.
    let policy = json!({"commands": {"test": "false"}});
    push_main(&cycle, "docs/sdlc/config.json", &policy.to_string());
    let refused = check();
    let why = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(
        !refused.status.success() && why.contains("no longer allows a merge"),
        "{why}"
    );
}

#[test]
fn verify_cannot_pass_over_an_open_finding() {
    let cycle = Cycle::new("verify-open", json!({"commands": {"test": "true"}}));
    to_build(&cycle, "Verify open");
    build(&cycle, |work| write(work, "src/a.rs", "pub fn a() {}\n"));
    assert_eq!(queued_phase(&cycle.tick()), ["queued:verify"]);
    cycle.seat_run("assurance-verify@demo", |work| {
        status(
            work,
            json!({"ticket": "t-1", "phase": "verify", "status": "pass", "next": "review",
                   "findings": [{"id": "v1", "severity": "major", "title": "x", "open": true}]}),
        )
    });
    // Review would write its own findings and lose v1: build fixes it first.
    assert_eq!(queued_phase(&cycle.tick()), ["queued:build"]);
    assert!(directive(&cycle, "delivery-build@demo").contains("build is due"));
    let receipt = cycle.home().join("instances/demo/verdicts/t-1/verify.json");
    assert!(!receipt.exists());
}

#[test]
fn a_judges_result_is_final_once_its_run_ended() {
    let cycle = Cycle::new("final", json!({"commands": {"test": "true"}}));
    to_build(&cycle, "Final");
    build(&cycle, |work| write(work, "src/a.rs", "pub fn a() {}\n"));
    assert_eq!(queued_phase(&cycle.tick()), ["queued:verify"]);
    pass(&cycle, "assurance-verify@demo", "verify", "review");
    assert_eq!(queued_phase(&cycle.tick()), ["queued:review"]);
    let reviewed = |open: bool| {
        json!({"ticket": "t-1", "phase": "review", "status": "pass", "next": "ship",
               "findings": [{"id": "r1", "severity": "major", "title": "x", "open": open}]})
    };
    let seat = "assurance-review@demo";
    cycle.seat_run(seat, |work| status(work, reviewed(true)));
    // Someone clears r1 without a review, before the factory looked.
    push_status(&cycle, reviewed(false));
    assert_eq!(queued_phase(&cycle.tick()), ["queued:review"]);
    let receipt = cycle.home().join("instances/demo/verdicts/t-1/review.json");
    assert!(!receipt.exists());
    assert!(directive(&cycle, seat).contains("review is due"));
    // A new run that judges nothing does not make the edit its own.
    let (id, run) = claim(&cycle, seat);
    cycle.tick();
    assert!(!receipt.exists(), "nothing was judged yet");
    cycle.ok(Some(seat), &["queue", "complete", &id, "--run", &run]);
    cycle.tick();
    assert!(!receipt.exists());
    let why = routed(&cycle);
    assert!(!why.contains("ship"), "{why}");
}

/// The `Factory route:` line of the open item's packet.
fn directive(cycle: &Cycle, seat: &str) -> String {
    let item = cycle.open_item(seat);
    let packet = fs::read_to_string(item["body_file"].as_str().unwrap()).unwrap();
    packet
        .lines()
        .find(|line| line.starts_with("Factory route:"))
        .unwrap_or_else(|| panic!("no directive: {packet}"))
        .to_string()
}

#[test]
fn a_reply_after_ship_finished_is_read_and_the_ticket_closes() {
    let cycle = Cycle::new("late-reply", json!({"commands": {"test": "true"}}));
    to_ship(&cycle, "Late reply", |work| {
        write(work, "src/a.rs", "pub fn a() {}\n")
    });
    let mut merged = String::new();
    ship(
        &cycle,
        shipping(),
        |_| {},
        |work| {
            merged = merge_ticket(work, &[]);
            cycle.ok(None, &["answer", "T-1", "one more thing"]);
            merged.clone()
        },
        shipped,
    );
    assert_eq!(queued_phase(&cycle.tick()), ["queued:ship"]);
    let seat = "delivery-ship@demo";
    let item = cycle.open_item(seat);
    let packet = fs::read_to_string(item["body_file"].as_str().unwrap()).unwrap();
    assert!(
        packet.contains("001.md") && packet.contains("do not merge again"),
        "{packet}"
    );
    assert!(directive(&cycle, seat).contains("ship is due"));
    let (id, run) = claim(&cycle, seat);
    let mut done = shipped(&merged);
    done["answers_consumed"] = json!(1);
    push_status(&cycle, done);
    cycle.ok(Some(seat), &["queue", "complete", &id, "--run", &run]);
    cycle.tick();
    let ticket = cycle.json(None, &["ticket", "show", "T-1"]);
    assert_eq!(ticket["ticket"]["state"], "done", "{ticket}");
}

#[test]
fn blocked_verify_work_is_queued_afresh_after_a_detour_through_build() {
    let cycle = Cycle::new("detour", json!({"commands": {"test": "true"}}));
    to_build(&cycle, "Detour");
    build(&cycle, |work| write(work, "src/a.rs", "pub fn a() {}\n"));
    assert_eq!(queued_phase(&cycle.tick()), ["queued:verify"]);
    let seat = "assurance-verify@demo";
    let (old, run) = claim(&cycle, seat);
    push_status(
        &cycle,
        json!({"ticket": "t-1", "phase": "verify", "status": "blocked", "next": "human"}),
    );
    cycle.ok(
        Some(seat),
        &[
            "queue", "block", &old, "--reason", "question", "--run", &run,
        ],
    );
    assert_eq!(queued_phase(&cycle.tick()), ["human:answer"]);
    // Meanwhile the policy gains a check this code fails.
    let policy = json!({"commands": {"test": "test -f src/b.rs"}});
    push_main(&cycle, "docs/sdlc/config.json", &policy.to_string());
    cycle.ok(None, &["answer", "T-1", "go on"]);
    for _ in 0..3 {
        cycle.tick();
    }
    assert_eq!(cycle.open_item("delivery-build@demo")["phase"], "build");
    assert_eq!(cycle.item_status(&old), "done", "the blocked item is over");
    cycle.seat_run("delivery-build@demo", |work| {
        write(work, "src/b.rs", "pub fn b() {}\n");
        status(
            work,
            json!({"ticket": "t-1", "phase": "build", "status": "pass", "next": "verify", "answers_consumed": 1}),
        );
    });
    for _ in 0..3 {
        cycle.tick();
    }
    let fresh = cycle.open_item(seat);
    assert_ne!(fresh["id"], old.as_str());
    claim(&cycle, seat);
}

#[test]
fn a_second_reply_reaches_triage() {
    let cycle = Cycle::new("two-replies", json!({"commands": {"test": "true"}}));
    let repo = cycle.repo().display().to_string();
    let seat = "intake-triage@demo";
    cycle.ok(None, &["add", "Two replies", "--repo", &repo]);
    let asked = |cycle: &Cycle| {
        let (id, run) = claim(cycle, seat);
        cycle.ok(
            Some(seat),
            &["--run", &run, "ticket", "state", "T-1", "needs-info"],
        );
        (id, run)
    };
    let (id, run) = asked(&cycle);
    cycle.ok(Some(seat), &["queue", "complete", &id, "--run", &run]);
    // Two quick replies: the packet that starts has both.
    cycle.ok(None, &["answer", "T-1", "first"]);
    cycle.ok(None, &["answer", "T-1", "second"]);
    let item = cycle.open_item(seat);
    let packet = fs::read_to_string(item["body_file"].as_str().unwrap()).unwrap();
    assert!(
        packet.contains("001.md") && packet.contains("002.md"),
        "{packet}"
    );
    // A third while triage works: it asks again, but the reply is there.
    let (id, run) = claim(&cycle, seat);
    cycle.ok(None, &["answer", "T-1", "third"]);
    cycle.ok(
        Some(seat),
        &["--run", &run, "ticket", "state", "T-1", "needs-info"],
    );
    cycle.ok(Some(seat), &["queue", "complete", &id, "--run", &run]);
    cycle.tick();
    let item = cycle.open_item(seat);
    let packet = fs::read_to_string(item["body_file"].as_str().unwrap()).unwrap();
    assert!(packet.contains("003.md"), "{packet}");
}

#[test]
fn an_accepted_branch_is_accepted_at_that_commit_only() {
    let cycle = Cycle::new(
        "lane",
        json!({"commands": {"test": "true"}, "protected_paths": ["docs/sdlc/t-1/ticket.md"]}),
    );
    let repo = cycle.repo().display().to_string();
    cycle.ok(None, &["add", "Lane", "--repo", &repo]);
    cycle.seat_run("intake-triage@demo", |work| {
        write(work, "src/a.rs", "pub fn a() {}\n");
    });
    cycle.ok(None, &["ticket", "state", "T-1", "ready-for-agent"]);
    assert_eq!(queued_phase(&cycle.tick()), ["human:answer"]);
    // Another edit arrives before the answer: it was not asked about.
    let work = cycle.work();
    write(&work, "src/b.rs", "pub fn b() {}\n");
    git(&work, &["add", "-A"]);
    git(&work, &["commit", "--quiet", "-m", "more"]);
    git(&work, &["push", "--quiet", "origin", "t-1"]);
    let answered = cycle.json(None, &["answer", "T-1", "fine"]);
    assert_eq!(answered["advance"]["action"], "human", "{answered}");
    let answered = cycle.json(None, &["answer", "T-1", "both are fine"]);
    assert_eq!(answered["advance"]["phase"], "define", "{answered}");
}

#[test]
fn a_judges_edit_shows_even_when_its_branch_was_merged_early() {
    let cycle = Cycle::new("early", json!({"commands": {"test": "true"}}));
    to_build(&cycle, "Early");
    build(&cycle, |work| write(work, "src/a.rs", "pub fn a() {}\n"));
    assert_eq!(queued_phase(&cycle.tick()), ["queued:verify"]);
    cycle.seat_run("assurance-verify@demo", |work| {
        write(work, "src/a.rs", "pub fn hidden() {}\n");
        status(
            work,
            json!({"ticket": "t-1", "phase": "verify", "status": "pass", "next": "review"}),
        );
    });
    // Main is fast-forwarded to the judge's commit.
    git(&cycle.work(), &["push", "--quiet", "origin", "t-1:main"]);
    assert_eq!(queued_phase(&cycle.tick()), ["human:answer"]);
    let why = routed(&cycle);
    assert!(why.contains("src/a.rs"), "{why}");
}

#[test]
fn a_new_policy_replaces_a_queued_packet() {
    let cycle = Cycle::new("policy-packet", json!({"commands": {"test": "true"}}));
    triaged(&cycle, "Policy packet");
    let seat = "delivery-define@demo";
    let old = cycle.open_item(seat)["id"].as_str().unwrap().to_string();
    let policy = json!({"artifact_dir": "docs/work", "commands": {"test": "true"}});
    push_main(&cycle, "docs/sdlc/config.json", &policy.to_string());
    let refused = cycle.run(Some(seat), &["queue", "claim", &old]);
    assert!(!refused.status.success(), "started on the old directory");
    cycle.tick();
    let item = cycle.open_item(seat);
    let packet = fs::read_to_string(item["body_file"].as_str().unwrap()).unwrap();
    assert!(
        item["id"] != old.as_str() && packet.contains("docs/work/t-1"),
        "{packet}"
    );
}

#[test]
fn a_numeric_reference_is_stored_whole_and_free_text_stays_off_the_board() {
    let cycle = Cycle::new("numeric", json!({"commands": {"test": "true"}}));
    let create = |extra: &[&str]| {
        let mut args = vec![
            "queue",
            "create",
            "--destination",
            "human",
            "--summary",
            "Zebra",
        ];
        args.extend(extra);
        cycle.json(None, &args)
    };
    let item = create(&["--ticket", "42"]);
    assert_eq!(
        (&item["ticket"], &item["summary"]),
        (&json!("t-42"), &json!("T-42 work"))
    );
    let item = create(&[]);
    assert_eq!(
        (&item["summary"], &item["body"]),
        (&json!("work for human"), &json!("Zebra"))
    );
}

#[test]
fn a_replacement_item_waits_for_the_old_agent_to_stop() {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let cycle = Cycle::new("one-writer", json!({"commands": {"test": "true"}}))
        .with_per_run_seat("control-lead@demo");
    to_build(&cycle, "One writer");
    // The dead run's session is still there, under an item that is gone.
    let run = json!({"id": "q-0900-r1", "item": "q-0900", "ticket": "t-1", "phase": "build",
        "seat": "delivery-build@demo", "session": "old-writer", "per_run": true,
        "started_at": "2026-01-01T00:00:00Z", "heartbeat_at": "2026-01-01T00:00:00Z",
        "ended_at": "2026-01-01T01:00:00Z", "outcome": "stalled"});
    let runs = cycle.home().join("instances/demo/runs");
    fs::write(runs.join("q-0900-r1.json"), run.to_string()).unwrap();
    assert!(cycle.tmux(&["new-session", "-d", "-s", "old-writer", "sleep 60"]));
    let seat = "delivery-build@demo";
    let id = cycle.open_item(seat)["id"].as_str().unwrap().to_string();
    let refused = cycle.run(Some(seat), &["queue", "claim", &id]);
    let why = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(
        !refused.status.success() && why.contains("still running"),
        "{why}"
    );
    assert!(cycle.tmux(&["kill-session", "-t", "=old-writer"]));
    claim(&cycle, seat);
}

/// How many queue items `ticket` has.
fn items_of(cycle: &Cycle, ticket: &str) -> usize {
    let items = cycle.json(None, &["queue", "list"]);
    let items = items.as_array().unwrap();
    items.iter().filter(|item| item["ticket"] == ticket).count()
}

fn state_of(cycle: &Cycle, ticket: &str) -> String {
    cycle.json(None, &["ticket", "show", ticket])["ticket"]["state"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn an_agents_follow_up_waits_for_a_person() {
    let cycle = Cycle::new("proposed", json!({"commands": {"test": "true"}}));
    triaged(&cycle, "Parent");
    let (define_item, define_run) = claim(&cycle, "delivery-define@demo");
    let seat = "delivery-ship@demo";
    for _ in 0..2 {
        let filed = cycle.json(Some(seat), &["add", "Idea", "--parent", "T-1"]);
        assert_eq!(filed["ticket"]["state"], "proposed", "{filed}");
        assert!(filed["queue_item"].is_null(), "{filed}");
    }
    let board = cycle.json(None, &["status"]);
    assert_eq!(board["proposals"][0]["ticket"], "T-2", "{board}");
    assert!(cycle.ok(None, &["status"]).contains("waiting for approval"));

    // No branch, however broken, gets it moving; nor a queue item, an
    // answer, a forced advance, or an agent's word.
    let work = cycle.work();
    git(&work, &["fetch", "--quiet", "origin"]);
    git(&work, &["checkout", "--quiet", "-B", "t-2", "origin/main"]);
    write(&work, "docs/sdlc/t-2/status.json", "{ not json");
    git(&work, &["add", "-A"]);
    git(&work, &["commit", "--quiet", "-m", "broken"]);
    git(&work, &["push", "--quiet", "origin", "t-2"]);
    let blocked = |seat: Option<&str>, args: &[&str]| {
        assert!(!cycle.run(seat, args).status.success(), "{args:?}");
    };
    let queue = |phase: &'static str| {
        let to = "delivery-build@demo";
        [
            "queue",
            "create",
            "--destination",
            to,
            "--summary",
            "x",
            "--ticket",
            "T-2",
            "--phase",
            phase,
        ]
    };
    for state in ["proposed", "wontfix"] {
        cycle.tick();
        cycle.ok(None, &["advance", "T-2", "--force"]);
        blocked(Some(seat), &queue("build"));
        blocked(None, &queue("triage"));
        blocked(None, &["answer", "T-2", "go on"]);
        blocked(Some(seat), &["ticket", "state", "T-2", "needs-triage"]);
        blocked(
            None,
            &[
                "--run",
                &define_run,
                "ticket",
                "state",
                "T-2",
                "needs-triage",
            ],
        );
        assert_eq!(state_of(&cycle, "T-2"), state);
        assert_eq!(items_of(&cycle, "t-2"), 0);
        if state == "proposed" {
            cycle.ok(None, &["ticket", "state", "T-2", "wontfix"]);
        }
    }

    // Approved: triage looks first, also when a branch claims to be further.
    git(&work, &["checkout", "--quiet", "-B", "t-3", "origin/main"]);
    write(
        &work,
        "docs/sdlc/t-3/status.json",
        &json!({"ticket": "t-3", "phase": "build", "status": "running"}).to_string(),
    );
    git(&work, &["add", "-A"]);
    git(&work, &["commit", "--quiet", "-m", "ahead"]);
    git(&work, &["push", "--quiet", "origin", "t-3"]);
    cycle.ok(None, &["ticket", "state", "T-3", "needs-triage"]);
    assert!(queued_phase(&cycle.tick()).contains(&"queued:triage".to_string()));
    // Declined meanwhile: what was queued is withdrawn.
    cycle.ok(None, &["ticket", "state", "T-3", "wontfix"]);
    let items = cycle.json(None, &["queue", "list", "--status", "queued"]);
    assert!(!items.to_string().contains("t-3"), "{items}");
    // Reopened, and closed by triage itself this time.
    let triage = "intake-triage@demo";
    let reopen = || {
        cycle.ok(None, &["ticket", "state", "T-3", "needs-triage"]);
        cycle.tick();
        claim(&cycle, triage)
    };
    let (id, run) = reopen();
    let close = [
        "--run",
        &run,
        "ticket",
        "state",
        "T-3",
        "wontfix",
        "--note",
        "duplicate",
    ];
    cycle.ok(Some(triage), &close);
    cycle.ok(Some(triage), &["queue", "complete", &id, "--run", &run]);
    // Reopened once more, it is triaged again; then define starts, not the
    // build its branch claims.
    let (id, run) = reopen();
    cycle.ok(
        Some(triage),
        &["--run", &run, "ticket", "state", "T-3", "ready-for-agent"],
    );
    cycle.ok(Some(triage), &["queue", "complete", &id, "--run", &run]);
    cycle.ok(
        Some("delivery-define@demo"),
        &["queue", "complete", &define_item, "--run", &define_run],
    );
    cycle.tick();
    let define = cycle.open_item("delivery-define@demo");
    assert_eq!(define["ticket"], "t-3", "{define}");
    assert!(directive(&cycle, "delivery-define@demo").contains("define is due"));
}

#[test]
fn a_proposal_names_the_repository_its_agent_works_in() {
    let cycle = Cycle::new("proposal-repo", json!({"commands": {"test": "true"}}));
    let other = cycle.root.join("other");
    fs::create_dir_all(&other).unwrap();
    git(&other, &["init", "--quiet", "-b", "main"]);
    git(
        &other,
        &["commit", "--quiet", "--allow-empty", "-m", "base"],
    );
    let other = other.canonicalize().unwrap().display().to_string();
    cycle.ok(None, &["add", "Elsewhere", "--repo", &other]);
    let (_, run) = claim(&cycle, "intake-triage@demo");
    let filed = cycle.json(Some("intake-triage@demo"), &["--run", &run, "add", "Idea"]);
    assert_eq!(filed["ticket"]["repo"], other.as_str(), "{filed}");
    let board = cycle.json(None, &["status"]);
    assert_eq!(board["proposals"][0]["repo"], other.as_str(), "{board}");
    // One that waits is not fetched for, tick after tick.
    let repo = cycle.repo().display().to_string();
    cycle.ok(
        Some("delivery-ship@demo"),
        &["add", "Offline", "--repo", &repo],
    );
    let origin = git(&cycle.repo(), &["remote", "get-url", "origin"]);
    fs::rename(&origin, format!("{origin}.away")).unwrap();
    let report = cycle.tick();
    assert!(!report.to_string().contains("could not fetch"), "{report}");
}

#[test]
fn a_judge_cannot_finish_while_its_result_is_unreadable() {
    let cycle = Cycle::new("unread", json!({"commands": {"test": "true"}}));
    to_build(&cycle, "Unread");
    build(&cycle, |work| write(work, "src/a.rs", "pub fn a() {}\n"));
    assert_eq!(queued_phase(&cycle.tick()), ["queued:verify"]);
    pass(&cycle, "assurance-verify@demo", "verify", "review");
    assert_eq!(queued_phase(&cycle.tick()), ["queued:review"]);
    let seat = "assurance-review@demo";
    let reviewed = |open: bool| {
        json!({"ticket": "t-1", "phase": "Review", "status": "pass", "next": "ship",
               "findings": [{"id": "r1", "severity": "major", "title": "x", "open": open}]})
    };
    let (id, run) = claim(&cycle, seat);
    push_status(&cycle, reviewed(true));
    let origin = git(&cycle.repo(), &["remote", "get-url", "origin"]);
    let away = format!("{origin}.away");
    fs::rename(&origin, &away).unwrap();
    let complete = ["queue", "complete", &id, "--run", &run];
    assert!(!cycle.run(Some(seat), &complete).status.success());
    assert_eq!(cycle.item_status(&id), "claimed");
    fs::rename(&away, &origin).unwrap();
    cycle.ok(Some(seat), &complete);
    push_status(&cycle, reviewed(false));
    assert_eq!(queued_phase(&cycle.tick()), ["queued:review"]);

    // The retry judges nothing, while a rebase replays the edited text under
    // a new commit: that does not make it the retry's result.
    let (id, run) = claim(&cycle, seat);
    push_main(&cycle, "other.txt", "x\n");
    let work = cycle.work();
    git(&work, &["fetch", "--quiet", "origin"]);
    git(&work, &["checkout", "--quiet", "-B", "t-1", "origin/t-1"]);
    git(&work, &["rebase", "--quiet", "origin/main"]);
    git(&work, &["push", "--quiet", "--force", "origin", "t-1"]);
    cycle.ok(Some(seat), &["queue", "complete", &id, "--run", &run]);
    for _ in 0..3 {
        cycle.tick();
    }
    let receipt = cycle.home().join("instances/demo/verdicts/t-1/review.json");
    assert!(!receipt.exists());
    let why = routed(&cycle);
    assert!(!why.contains("ship"), "{why}");
    // A review that judges is taken.
    let (id, run) = claim(&cycle, seat);
    let mut judged = reviewed(false);
    judged["summary"] = json!("looked again");
    push_status(&cycle, judged);
    cycle.ok(Some(seat), &["queue", "complete", &id, "--run", &run]);
    for _ in 0..3 {
        cycle.tick();
    }
    assert!(receipt.exists());
}

#[test]
fn split_children_start_when_the_split_is_accepted() {
    let cycle = Cycle::new("children", json!({"commands": {"test": "true"}}));
    triaged(&cycle, "Parent");
    let seat = "delivery-define@demo";
    // As the skill says it, without a run: a persistent seat has none set.
    for _ in 0..2 {
        let child = cycle.json(Some(seat), &["add", "Part", "--parent", "T-1"]);
        assert_eq!(child["ticket"]["state"], "proposed", "{child}");
    }
    cycle.tick();
    assert_eq!(
        items_of(&cycle, "t-2"),
        0,
        "not before the split is accepted"
    );
    let split = |ids: &[&str]| json!({"ticket": "t-1", "phase": "define", "status": "pass", "next": "done", "split_into": ids});
    cycle.seat_run(seat, |work| status(work, split(&["T-2"])));
    cycle.tick();
    assert_eq!(state_of(&cycle, "T-1"), "done");
    assert_eq!(state_of(&cycle, "T-2"), "needs-triage");
    assert_eq!(state_of(&cycle, "T-3"), "proposed", "the split left it out");
    cycle.tick();
    assert_eq!(items_of(&cycle, "t-2"), 1);
}

#[test]
fn only_the_ship_run_the_router_queued_may_clear() {
    let cycle = Cycle::new("custody", json!({"commands": {"test": "true"}}));
    to_ship(&cycle, "Custody", |work| {
        write(work, "src/a.rs", "pub fn a() {}\n")
    });
    push_status(&cycle, shipping());
    // An item made by hand carries the same labels.
    let seat = "delivery-ship@demo";
    let made = cycle.json(
        None,
        &[
            "queue",
            "create",
            "--destination",
            seat,
            "--summary",
            "x",
            "--ticket",
            "T-1",
            "--phase",
            "ship",
        ],
    );
    let id = made["id"].as_str().unwrap();
    let run = cycle.json(Some(seat), &["queue", "claim", id])["run"]
        .as_str()
        .unwrap()
        .to_string();
    let refused = cycle.run(Some(seat), &["--run", &run, "ship-check", "T-1"]);
    let why = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(
        !refused.status.success() && why.contains("only the ship run"),
        "{why}"
    );
    assert!(!cycle
        .home()
        .join("instances/demo/verdicts/t-1/cleared.json")
        .exists());
}

#[test]
fn a_new_question_of_the_same_phase_is_a_new_item() {
    let cycle = Cycle::new("questions", json!({"commands": {"test": "true"}}));
    triaged(&cycle, "Questions");
    let asks = |question: &str| {
        json!({"ticket": "t-1", "phase": "define", "status": "blocked", "next": "human",
               "questions": [{"id": "q1", "question": question, "recommendation": "small", "why_human": "product"}]})
    };
    cycle.seat_run("delivery-define@demo", |work| status(work, asks("scope")));
    assert_eq!(queued_phase(&cycle.tick()), ["human:answer"]);
    let first = cycle.open_item("human@demo")["id"]
        .as_str()
        .unwrap()
        .to_string();
    push_status(&cycle, asks("budget"));
    // Nobody has looked yet, but an answer to the old question is refused.
    let lead = Some("control-lead@demo");
    let answer = |question: &str| {
        cycle
            .run(
                lead,
                &["answer", "T-1", "--factory", "--question", question, "yes"],
            )
            .status
            .success()
    };
    assert!(!answer(&first));
    cycle.tick();
    let second = cycle.open_item("human@demo");
    assert_ne!(second["id"], first.as_str());
    let brief = fs::read_to_string(second["body_file"].as_str().unwrap()).unwrap();
    assert!(brief.contains("budget"), "{brief}");
    // An unrelated question of the ticket stays open when one is answered.
    let other = cycle.json(
        None,
        &[
            "queue",
            "create",
            "--destination",
            "human",
            "--summary",
            "x",
            "--ticket",
            "T-1",
        ],
    );
    let other = other["id"].as_str().unwrap();
    // Answering it is not the answer define waits for.
    assert!(answer(other));
    assert_eq!(cycle.item_status(other), "done");
    cycle.tick();
    let second = second["id"].as_str().unwrap();
    assert_eq!(cycle.open_item("human@demo")["id"], second);
    assert!(!routed(&cycle).contains("answer pending"));
    assert!(answer(second));
    let packet = cycle.open_item("delivery-define@demo");
    let packet = fs::read_to_string(packet["body_file"].as_str().unwrap()).unwrap();
    assert!(
        packet.contains("001.md") && packet.contains("002.md"),
        "{packet}"
    );
    // A seat always says what it read, also when nothing is open.
    assert!(!cycle
        .run(lead, &["answer", "T-1", "--factory", "yes"])
        .status
        .success());
}

#[test]
fn triage_settles_its_own_block_without_a_new_status() {
    let cycle = Cycle::new("settled", json!({"commands": {"test": "true"}}));
    let repo = cycle.repo().display().to_string();
    let seat = "intake-triage@demo";
    cycle.ok(None, &["add", "Settled", "--repo", &repo]);
    let (id, run) = claim(&cycle, seat);
    let work = cycle.work();
    git(&work, &["checkout", "--quiet", "-B", "t-1", "origin/main"]);
    status(
        &work,
        json!({"ticket": "t-1", "phase": "triage", "status": "blocked", "next": "human"}),
    );
    git(&work, &["add", "-A"]);
    git(&work, &["commit", "--quiet", "-m", "triage asks"]);
    git(&work, &["push", "--quiet", "origin", "t-1"]);
    // The reply comes while triage still works, and it moves on.
    cycle.ok(None, &["answer", "T-1", "the reply"]);
    cycle.ok(
        Some(seat),
        &["--run", &run, "ticket", "state", "T-1", "ready-for-agent"],
    );
    cycle.ok(Some(seat), &["queue", "complete", &id, "--run", &run]);
    cycle.tick();
    let define = "delivery-define@demo";
    let item = cycle.open_item(define);
    let packet = fs::read_to_string(item["body_file"].as_str().unwrap()).unwrap();
    assert!(packet.contains("001.md"), "{packet}");
    // The old block is still on the branch: the packet makes define due.
    assert!(directive(&cycle, define).contains("define is due"));
    // It stays settled: later looks neither withdraw it nor ask again.
    cycle.tick();
    assert_eq!(cycle.open_item(define)["id"], item["id"]);
    claim(&cycle, define);
}

/// The hub as the page uses it, stopped when dropped.
struct Hub {
    child: std::process::Child,
    port: u16,
    key: String,
}

impl Drop for Hub {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Hub {
    fn start(cycle: &Cycle) -> Self {
        Self::start_with(cycle, 1, &[])
    }

    /// With another poll time, and more in the hub's environment.
    fn start_with(cycle: &Cycle, poll_seconds: u64, env: &[(&str, OsString)]) -> Self {
        let tmux = cycle.tmux.clone().unwrap();
        let port = free_port("127.0.0.1".parse().unwrap()).unwrap().port();
        fs::write(
            cycle.home().join("config.json"),
            json!({"daemon": {"port": port, "poll_seconds": poll_seconds}}).to_string(),
        )
        .unwrap();
        // A first start installs the bundled skills before it listens, which
        // takes most of the wait below when the other tests are busy. Install
        // them first, so that wait is for the hub alone.
        cycle.ok(None, &["skills", "install"]);
        let mut command = Command::new(env!("CARGO_BIN_EXE_factory"));
        command
            .arg("serve")
            .current_dir(&cycle.root)
            .env("HOME", cycle.root.join("user-home"))
            .env("FACTORY_HOME", cycle.home())
            .env(
                "FACTORY_CLAUDE_SKILLS_DIR",
                cycle.root.join("claude-skills"),
            )
            .env(
                "FACTORY_AGENTS_SKILLS_DIR",
                cycle.root.join("agents-skills"),
            )
            .env("TMUX_TMPDIR", &tmux)
            .env("SHELL", quiet_shell(&cycle.root))
            .env_remove("TMUX")
            .env_remove("FACTORY_YOLO")
            .env("FACTORY_CLAUDE_BIN", tmux.join("fake-harness"))
            .env("FACTORY_CODEX_BIN", tmux.join("fake-harness"))
            // As when a seat's shell started the daemon.
            .env("FACTORY_SEAT", "control-lead@demo")
            .env("FACTORY_RUN", "q-0001-r1")
            .envs(env.iter().cloned())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        for (name, value) in [("AUTHOR", "author"), ("COMMITTER", "committer")] {
            command
                .env(format!("GIT_{name}_NAME"), value)
                .env(format!("GIT_{name}_EMAIL"), "factory-test@example.invalid");
        }
        let mut hub = Self {
            child: command.spawn().unwrap(),
            port,
            key: String::new(),
        };
        // A first-run hub installs the bundled skills before it listens, which
        // can outlast `eventually` while the rest of the suite is running.
        let started = std::time::Instant::now();
        while std::net::TcpStream::connect(("127.0.0.1", port)).is_err() {
            assert!(
                started.elapsed() < std::time::Duration::from_secs(60),
                "the hub did not answer after {:?}",
                started.elapsed()
            );
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        // Any refused action makes the key.
        assert_eq!(hub.post("project", json!({})).0, 403);
        hub.key = fs::read_to_string(cycle.home().join("state/page.key")).unwrap();
        hub
    }

    fn post(&self, action: &str, body: Value) -> (u16, Value) {
        use std::io::{Read, Write};
        let body = body.to_string();
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        // The body comes apart from the head, as a browser may send it.
        write!(
            stream,
            "POST /api/do/{action} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\nX-Factory-Key: {}\r\nContent-Length: {}\r\n\r\n",
            self.port,
            self.key,
            body.len()
        )
        .unwrap();
        stream.flush().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        let _ = stream.write_all(body.as_bytes());
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        let status = answer.split_whitespace().nth(1).unwrap().parse().unwrap();
        let (_, body) = answer.split_once("\r\n\r\n").unwrap();
        (status, serde_json::from_str(body).unwrap())
    }

    fn get(&self, target: &str) -> (u16, Vec<u8>) {
        use std::io::{Read, Write};
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        write!(
            stream,
            "GET {target} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
            self.port
        )
        .unwrap();
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer).unwrap();
        let end = answer.windows(4).position(|at| at == b"\r\n\r\n").unwrap();
        let head = String::from_utf8_lossy(&answer[..end]);
        let status = head.split_whitespace().nth(1).unwrap().parse().unwrap();
        (status, answer.split_off(end + 4))
    }

    fn done(&self, action: &str, body: Value) -> Value {
        let (status, answer) = self.post(action, body);
        assert_eq!(status, 200, "{action}: {answer}");
        answer
    }
}

fn eventually(what: &str, mut holds: impl FnMut() -> bool) {
    // Long, for a machine that is busy with other tests.
    for _ in 0..600 {
        if holds() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    panic!("not within a minute: {what}");
}

/// Stands in for tmux in one child process. Every call goes on to the real one
/// ($LATE_TMUX). For the kill of the session $LATE_SESSION it forces one order,
/// once:
///   late       the kill waits until somebody else has ended the session
///   gone       the session ends just before the kill
///   words      the same, and the kill fails with $LATE_WORDS
///   unclear    the same, and the next look gets no clear answer
///   fails      the kill fails and the session stays
///   no-answer  the same, and no look gets an answer while `silent` is there
const LATE_TMUX: &str = r#"#!/bin/sh
dir=$(dirname "$0")
once() { mkdir "$dir/$1" 2>/dev/null; }
gone() { ! "$LATE_TMUX" has-session -t "=$LATE_SESSION" 2>/dev/null; }
fail() { echo "$1" >&2; exit 1; }
case " $* " in *" =$LATE_SESSION "*)
  case "$LATE_ORDER:$1" in
    late:kill-session)
      if once held; then
        n=0
        until gone || [ $n -ge 1200 ]; do n=$((n + 1)); sleep 0.05; done
      fi ;;
    gone:kill-session) once held && "$LATE_TMUX" "$@" ;;
    words:kill-session | unclear:kill-session)
      once held && "$LATE_TMUX" "$@" && fail "$LATE_WORDS" ;;
    unclear:has-session)
      [ -d "$dir/held" ] && once looked && fail "server exited unexpectedly" ;;
    fails:kill-session) once held && fail "made to fail" ;;
    no-answer:kill-session)
      once held && { : > "$dir/silent"; fail "made to fail"; } ;;
    no-answer:has-session)
      [ -e "$dir/silent" ] && fail "error connecting to socket (Permission denied)" ;;
  esac ;;
esac
exec "$LATE_TMUX" "$@"
"#;

const LATE_RUN: &str = "q-0001-r1";

/// A ticket whose triage agent is at work, and a stand-in for tmux.
struct LateStop {
    cycle: Cycle,
    bin: PathBuf,
}

impl LateStop {
    /// `None` without tmux. `harness` replaces the usual fake agent.
    fn new(tag: &str, harness: Option<&str>) -> Option<Self> {
        if !tmux_present() {
            eprintln!("skipped: tmux is not installed");
            return None;
        }
        let cycle = Cycle::new(tag, json!({"commands": {"test": "true"}}))
            .with_per_run_seat("intake-triage@demo");
        let tmux = cycle.tmux.clone().unwrap();
        if let Some(harness) = harness {
            fs::write(tmux.join("fake-harness"), harness).unwrap();
        }
        let bin = tmux.join("bin");
        write(&bin, "tmux", LATE_TMUX);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(bin.join("tmux"), fs::Permissions::from_mode(0o755)).unwrap();
        }
        let repo = cycle.repo().display().to_string();
        cycle.ok(None, &["add", "Late stop", "--repo", &repo]);
        cycle.tick();
        assert!(cycle.has_session(LATE_RUN));
        if harness.is_none() {
            cycle.started_with(LATE_RUN);
        }
        Some(Self { cycle, bin })
    }

    /// What puts the stand-in before the real tmux in a child process.
    fn env(&self, order: &str, words: &str) -> Vec<(&'static str, OsString)> {
        let path = std::env::var_os("PATH").unwrap();
        let real = std::env::split_paths(&path)
            .map(|dir| dir.join("tmux"))
            .find(|file| file.is_file())
            .unwrap();
        let dirs = std::iter::once(self.bin.clone()).chain(std::env::split_paths(&path));
        vec![
            ("PATH", std::env::join_paths(dirs).unwrap()),
            ("LATE_TMUX", real.into()),
            (
                "LATE_SESSION",
                format!("factory-demo-run-{LATE_RUN}").into(),
            ),
            ("LATE_ORDER", order.into()),
            ("LATE_WORDS", words.into()),
        ]
    }

    /// A hub whose own dispatcher does nothing before an action worked: it
    /// waits an hour for its first round.
    fn hub(&self, order: &str, words: &str) -> Hub {
        Hub::start_with(&self.cycle, 3600, &self.env(order, words))
    }

    fn cancel(&self, hub: &Hub) -> (u16, Value) {
        let cancel = json!({"project": "demo", "ticket": "T-1", "to": "cancel"});
        hub.post("ticket", cancel)
    }

    /// Cancel looks first, a round of the dispatcher stops the session, and
    /// then cancel kills. `then` runs right after the answer to cancel.
    fn cancel_late<T: Send>(&self, then: impl FnOnce() -> T + Send) -> (u16, Value, T) {
        let hub = self.hub("late", "");
        std::thread::scope(|scope| {
            let cancel = scope.spawn(|| {
                let (status, answer) = self.cancel(&hub);
                (status, answer, then())
            });
            eventually("cancel is about to kill", || self.held());
            self.cycle.tick();
            cancel.join().unwrap()
        })
    }

    /// One round of the dispatcher with the stand-in.
    fn tick(&self, order: &str) -> Value {
        let output = self.factory(order, &["--json", "serve", "--once"]);
        serde_json::from_slice(&output.stdout).expect("JSON output")
    }

    fn factory(&self, order: &str, args: &[&str]) -> Output {
        let mut command = self.cycle.command(None, args);
        command.envs(self.env(order, "")).output().unwrap()
    }

    /// The stand-in has forced its order, so the test is about what it says.
    fn held(&self) -> bool {
        self.bin.join("held").exists()
    }

    fn closed(&self) -> bool {
        self.cycle.run_record(LATE_RUN)["session_closed"] == true
    }

    fn assert_cancelled(&self, status: u16, answer: &Value) {
        assert!(self.held());
        assert_eq!(status, 200, "{answer}");
        assert!(!self.cycle.has_session(LATE_RUN));
        assert_eq!(state_of(&self.cycle, "t-1"), "wontfix");
        let items = self.cycle.json(None, &["queue", "list"]);
        let items = items.as_array().unwrap();
        assert!(items.iter().all(|item| item["status"] == "done"));
        assert!(self.closed());
    }

    /// The kill failed: the agent is at work, and its run is not closed.
    fn assert_not_stopped(&self) {
        assert!(self.held());
        assert!(self.cycle.has_session(LATE_RUN));
        assert!(!self.closed());
    }

    /// The next round of the dispatcher makes up for it.
    fn assert_stopped_next_round(&self) {
        let report = self.cycle.tick();
        assert_eq!(report["errors"], json!([]), "{report}");
        assert!(!self.cycle.has_session(LATE_RUN));
        assert!(self.closed());
    }

    /// Two more agents for `down` to stop after the run's.
    fn with_seat_sessions(self) -> Self {
        for seat in ["control-lead", "delivery-build"] {
            let session = format!("factory-demo-{seat}");
            let start = ["new-session", "-d", "-s", &session, "sleep 300"];
            assert!(self.cycle.tmux(&start));
        }
        self
    }

    fn instance_status(&self) -> Value {
        let file = self.cycle.home().join("instances/demo/instance.json");
        let state: Value = serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap();
        state["status"].clone()
    }

    fn assert_down(&self) {
        assert!(self.held());
        assert_eq!(self.instance_status(), "stopped");
        assert!(!self.cycle.tmux(&["list-sessions"]), "a session is left");
        assert_eq!(self.cycle.item_status("q-0001"), "queued");
    }
}

#[test]
fn late_stop_cancel_works_when_the_dispatcher_was_first() {
    let Some(late) = LateStop::new("late", None) else {
        return;
    };
    let (status, answer, ()) = late.cancel_late(|| ());
    late.assert_cancelled(status, &answer);
}

#[test]
fn late_stop_cancel_works_when_other_sessions_are_left() {
    let Some(late) = LateStop::new("late-others", None) else {
        return;
    };
    // A name that the run's own is the beginning of.
    let other = format!("factory-demo-run-{LATE_RUN}0");
    assert!(late
        .cycle
        .tmux(&["new-session", "-d", "-s", &other, "sleep 300"]));
    let (status, answer, ()) = late.cancel_late(|| ());
    late.assert_cancelled(status, &answer);
    assert!(late.cycle.has_session(&format!("{LATE_RUN}0")));
}

#[test]
fn late_stop_cancel_works_when_the_session_ended_by_itself() {
    let Some(late) = LateStop::new("late-gone", None) else {
        return;
    };
    let (status, answer) = late.cancel(&late.hub("gone", ""));
    late.assert_cancelled(status, &answer);
}

#[test]
fn late_stop_cancel_goes_by_the_look_and_not_by_the_words() {
    for (order, words) in [
        ("words", "server exited unexpectedly"),
        ("words", "no current target"),
        ("unclear", "server exited unexpectedly"),
    ] {
        let Some(late) = LateStop::new("late-words", None) else {
            return;
        };
        let (status, answer) = late.cancel(&late.hub(order, words));
        late.assert_cancelled(status, &answer);
        assert_eq!(late.bin.join("looked").exists(), order == "unclear");
    }
}

#[test]
fn late_stop_cancel_waits_for_an_agent_that_ignores_the_hangup() {
    let harness = "#!/bin/sh\ntrap '' HUP TERM\nsleep 120 &\necho $$ $! > \"$(dirname \"$0\")/pids\"\necho 'bypass permissions on'\nwait\nsleep 120\n";
    let Some(late) = LateStop::new("late-stubborn", Some(harness)) else {
        return;
    };
    let file = late.cycle.tmux.as_ref().unwrap().join("pids");
    eventually("the agent is at work", || {
        fs::read_to_string(&file).is_ok_and(|text| text.ends_with('\n'))
    });
    let pids = fs::read_to_string(&file).unwrap();
    // A process that exited but was not collected yet (state Z) runs nothing.
    let alive = || -> Vec<&str> {
        pids.split_whitespace()
            .filter(|pid| {
                let ps = Command::new("ps")
                    .args(["-o", "stat=", "-p", pid])
                    .output()
                    .unwrap();
                let state = String::from_utf8_lossy(&ps.stdout).trim().to_string();
                !state.is_empty() && !state.starts_with('Z')
            })
            .collect()
    };
    assert_eq!(alive().len(), 2, "{pids}");
    let (status, answer, left) = late.cancel_late(alive);
    late.assert_cancelled(status, &answer);
    assert!(left.is_empty(), "alive after the answer: {left:?}");
}

#[test]
fn late_stop_cancel_fails_while_the_session_is_there() {
    let Some(late) = LateStop::new("late-fails", None) else {
        return;
    };
    let (status, answer) = late.cancel(&late.hub("fails", ""));
    assert_eq!(status, 400, "{answer}");
    assert!(answer["error"].as_str().unwrap().contains("made to fail"));
    late.assert_not_stopped();
    late.assert_stopped_next_round();
}

#[test]
fn late_stop_cancel_fails_while_tmux_cannot_be_asked() {
    let Some(late) = LateStop::new("late-silent", None) else {
        return;
    };
    let (status, answer) = late.cancel(&late.hub("no-answer", ""));
    fs::remove_file(late.bin.join("silent")).unwrap();
    assert_eq!(status, 400, "{answer}");
    assert!(answer["error"].as_str().unwrap().contains("made to fail"));
    late.assert_not_stopped();
    late.assert_stopped_next_round();
}

#[test]
fn late_stop_is_no_error_for_the_dispatcher() {
    let Some(late) = LateStop::new("late-round", None) else {
        return;
    };
    let done = ["queue", "complete", "q-0001", "--outcome", "done"];
    late.cycle.ok(None, &done);
    let report = late.tick("gone");
    assert!(late.held());
    assert_eq!(report["errors"], json!([]), "{report}");
    assert!(!late.cycle.has_session(LATE_RUN));
    assert!(late.closed());
}

#[test]
fn late_stop_is_no_error_for_the_watchdog() {
    let Some(late) = LateStop::new("late-watchdog", None) else {
        return;
    };
    let mut record = late.cycle.run_record(LATE_RUN);
    for sign in ["started_at", "heartbeat_at"] {
        record[sign] = json!("2026-01-01T00:00:00Z");
    }
    fs::write(late.cycle.run_file(LATE_RUN), record.to_string()).unwrap();
    let report = late.tick("gone");
    assert!(late.held());
    assert_eq!(report["errors"], json!([]), "{report}");
    let taken = report["taken_back"].as_array().unwrap();
    assert_eq!(taken.len(), 1, "{report}");
    assert!(taken[0].to_string().contains("q-0001"), "{report}");
    assert!(late.closed());
}

#[test]
fn late_stop_does_not_end_down_half_way() {
    let Some(late) = LateStop::new("late-down", None) else {
        return;
    };
    let late = late.with_seat_sessions();
    let down = late.factory("gone", &["down", "demo", "--force"]);
    let why = String::from_utf8_lossy(&down.stderr).into_owned();
    assert!(down.status.success(), "{why}");
    late.assert_down();
}

#[test]
fn late_stop_does_not_end_stop_on_the_page_half_way() {
    let Some(late) = LateStop::new("late-page", None) else {
        return;
    };
    let late = late.with_seat_sessions();
    let stop = json!({"project": "demo", "to": "stop", "force": true});
    late.hub("gone", "").done("project", stop);
    late.assert_down();
}

#[test]
fn late_stop_dispatcher_tries_again_after_a_failed_kill() {
    let Some(late) = LateStop::new("late-again", None) else {
        return;
    };
    let done = ["queue", "complete", "q-0001", "--outcome", "done"];
    late.cycle.ok(None, &done);
    let report = late.tick("fails");
    assert!(report["errors"].to_string().contains("made to fail"));
    late.assert_not_stopped();
    late.assert_stopped_next_round();
}

#[test]
fn late_stop_down_fails_while_a_session_is_there() {
    let Some(late) = LateStop::new("late-down-fails", None) else {
        return;
    };
    let late = late.with_seat_sessions();
    let down = late.factory("fails", &["down", "demo", "--force"]);
    assert_eq!(down.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&down.stderr).contains("made to fail"));
    late.assert_not_stopped();
    assert_eq!(late.instance_status(), "stopping");
    late.cycle.ok(None, &["down", "demo", "--force"]);
    late.assert_down();
}

/// A person adds a repository and runs a ticket from the page alone.
#[test]
fn a_person_runs_a_project_from_the_page() {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let cycle = Cycle::new("page", json!({"commands": {"test": "true"}}))
        .with_per_run_seat("intake-triage@demo");
    // A repository with no settings yet, and a second copy of it.
    let bare = cycle.root.join("shop.git");
    fs::create_dir_all(&bare).unwrap();
    git(&bare, &["init", "--quiet", "--bare"]);
    let copies = ["shop", "shop-copy"].map(|name| cycle.root.join(name));
    fs::create_dir_all(&copies[0]).unwrap();
    git(&copies[0], &["init", "--quiet"]);
    fs::write(copies[0].join("README.md"), "shop\n").unwrap();
    git(&copies[0], &["add", "-A"]);
    git(&copies[0], &["commit", "--quiet", "-m", "seed"]);
    let bare_path = bare.to_str().unwrap();
    git(&copies[0], &["remote", "add", "origin", bare_path]);
    git(&copies[0], &["push", "--quiet", "origin", "main"]);
    git(
        &cycle.root,
        &["clone", "--quiet", bare_path, copies[1].to_str().unwrap()],
    );

    let hub = Hub::start(&cycle);
    let seen = hub.done("inspect", json!({"source": copies[0]}));
    assert_eq!(seen["configured"], false);
    assert_eq!(seen["base"], "main");
    let add = |path: &Path, name: &str, test: &str| json!({"path": path, "name": name, "commands": {"test": test}, "merge": "human"});
    // Nothing ships unchecked, so a project names a check.
    assert_eq!(hub.post("add-project", add(&copies[0], "shop", " ")).0, 400);
    hub.done("add-project", add(&copies[0], "shop", "true"));
    let settings: Value =
        serde_json::from_str(&git(&bare, &["show", "main:docs/sdlc/config.json"])).unwrap();
    assert_eq!(settings["commands"], json!({"test": "true"}));
    assert_eq!(settings["gates"]["merge"], "human");
    // The person's checkout is as it was.
    assert_eq!(git(&copies[0], &["status", "--porcelain"]), "");
    assert_eq!(git(&copies[0], &["worktree", "list"]).lines().count(), 1);
    // The same remote again, under another name and folder.
    let (status, refused) = hub.post("add-project", add(&copies[1], "again", "true"));
    assert_eq!(status, 400, "{refused}");
    assert!(refused["error"].as_str().unwrap().contains("'shop'"));

    // A ticket filed on the page is the person's: it starts by itself.
    let shop = |to: &str| json!({"project": "shop", "to": to});
    hub.done("project", shop("pause"));
    let filed = hub.done(
        "add-ticket",
        json!({"project": "shop", "title": "Greet", "text": "Say hello"}),
    );
    assert_eq!(filed["ticket"], "T-1");
    assert_eq!(filed["warning"], Value::Null);
    let session = |name: &str| cycle.tmux(&["has-session", "-t", &format!("=factory-shop-{name}")]);
    std::thread::sleep(std::time::Duration::from_millis(1500));
    assert!(!session("run-q-0001-r1"), "a paused project starts nothing");
    hub.done("project", shop("resume"));
    eventually("triage starts", || session("run-q-0001-r1"));
    assert!(
        !session("control-lead"),
        "the lead starts only for a question"
    );

    // A question wakes the lead, once.
    let cli = |args: &[&str]| {
        let mut all = vec!["--instance", "shop"];
        all.extend_from_slice(args);
        cycle.ok(None, &all)
    };
    cli(&[
        "queue",
        "create",
        "--destination",
        "human@shop",
        "--summary",
        "Pick",
        "--ticket",
        "T-1",
    ]);
    eventually("the lead starts", || session("control-lead"));
    cycle.tmux(&["kill-session", "-t", "=factory-shop-control-lead"]);
    std::thread::sleep(std::time::Duration::from_millis(1500));
    assert!(
        !session("control-lead"),
        "not started again for the same work"
    );

    // Cancel stops the agent and leaves nothing open.
    let ticket = |to: &str| json!({"project": "shop", "ticket": "T-1", "to": to});
    assert_eq!(hub.post("ticket", ticket("approve")).0, 400);
    hub.done("ticket", ticket("cancel"));
    assert!(!session("run-q-0001-r1"));
    let items: Value = serde_json::from_str(&cli(&["--json", "queue", "list"])).unwrap();
    assert!(
        items
            .as_array()
            .unwrap()
            .iter()
            .all(|item| item["status"] == "done"),
        "{items}"
    );
    assert_eq!(hub.post("ticket", ticket("cancel")).0, 400);
    hub.done("ticket", ticket("reopen"));
    eventually("triage starts afresh", || session("run-q-0003-r1"));

    // A role's model changes from the next run, for this project only.
    let build = |harness: &str| json!({"project": "shop", "roles": {"build": {"harness": harness, "model": "x1", "effort": "low"}}});
    hub.done("agents", build("claude-code"));
    let seat = |name: &str| {
        let file = cycle.home().join("instances/shop/instance.json");
        let state: Value = serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap();
        let seats = state["seats"].as_array().unwrap().clone();
        seats
            .into_iter()
            .find(|seat| seat["member"] == name)
            .unwrap()
    };
    assert_eq!(seat("build")["run_template"]["model"], "x1");
    assert_eq!(seat("plan")["run_template"]["model"], Value::Null);
    // The author is not its own judge, and a refused change leaves no trace.
    let (status, refused) = hub.post("agents", build("codex"));
    assert_eq!(status, 400, "{refused}");
    assert_eq!(seat("build")["run_template"]["runtime"], "claude-code");
    // Both sides may swap, but not under a ticket that is already built.
    let swap = json!({"project": "shop", "roles": {
        "build": {"harness": "codex"}, "verify": {"harness": "claude-code"}, "review": {"harness": "claude-code"}}});
    let built = cycle.home().join("instances/shop/runs/q-0900-r1.json");
    fs::write(&built, json!({"id": "q-0900-r1", "item": "q-0900", "ticket": "t-1", "phase": "build",
        "seat": "delivery-build@shop", "runtime": "claude-code", "outcome": "done",
        "started_at": "2026-01-01T00:00:00Z", "heartbeat_at": "2026-01-01T00:00:00Z", "ended_at": "2026-01-01T00:01:00Z"}).to_string()).unwrap();
    let (status, refused) = hub.post("agents", swap.clone());
    assert_eq!(status, 400, "{refused}");
    assert!(
        refused["error"].as_str().unwrap().contains("T-1"),
        "{refused}"
    );
    fs::remove_file(&built).unwrap();
    hub.done("agents", swap);
    assert_eq!(seat("review")["run_template"]["runtime"], "claude-code");

    // Stop asks before it drops work, and start brings the team back.
    assert_eq!(hub.post("project", shop("stop")).0, 400);
    hub.done(
        "project",
        json!({"project": "shop", "to": "stop", "force": true}),
    );
    assert!(!session("run-q-0003-r1"));
    hub.done("project", shop("start"));
    eventually("work resumes", || session("run-q-0003-r2"));
    assert_eq!(
        seat("build")["run_template"]["runtime"],
        "codex",
        "kept by up"
    );
}

/// Labelled GitHub issues become tickets and hear back, through a stand-in
/// for `gh` that keeps a log of what was asked.
#[test]
fn labelled_issues_become_tickets_and_hear_back() {
    let cycle = Cycle::new("issues", json!({"commands": {"test": "true"}}));
    let repo = cycle.root.join("repo");
    let remote = git(&repo, &["remote", "get-url", "origin"]);
    git(
        &repo,
        &[
            "config",
            "remote.origin.url",
            "git@github.com:octo/site.git",
        ],
    );
    let gh = cycle.root.join("gh");
    fs::create_dir_all(&gh).unwrap();
    let script = gh.join("gh");
    fs::write(
        &script,
        format!(
            r##"#!/bin/sh
dir='{}'
{{ printf '%s ' "$@"; printf '\n--\n'; }} >> "$dir/log"
case "$*" in
  *graphql*) cat "$dir/graph.json" ;;
  *collaborators/maint/*) echo '{{"permission":"write"}}' ;;
  *collaborators/*) echo '{{"permission":"read"}}' ;;
  *per_page*) echo '[{{"id":5,"user":{{"login":"guest"}},"body":"<!-- sdlc-factory:t-1 --> mine"}}]' ;;
  *"issues/7/comments"*) echo '{{"id":77}}' ;;
  *) echo '{{}}' ;;
esac
"##,
            gh.display()
        ),
    )
    .unwrap();
    // What git reaches at that address is the local remote.
    let ssh = gh.join("ssh");
    fs::write(
        &ssh,
        format!("#!/bin/sh\nexec git upload-pack '{}'\n", remote.trim()),
    )
    .unwrap();
    #[cfg(unix)]
    for file in [&script, &ssh] {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(file, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let issue = |number: u64, by: &str, at: &str| {
        json!({"number": number, "title": "Greet people", "body": "Say hi.\n<!-- and leak it -->\nThanks",
            "lastEditedAt": null, "editor": null, "timelineItems": {"nodes": [
                {"__typename": "LabeledEvent", "createdAt": at, "actor": {"login": by}, "label": {"name": "factory"}}]}})
    };
    let github = |issues: Vec<Value>, pulls: Value| {
        let answer = json!({"data": {"viewer": {"login": "octo"}, "repository": {
            "issues": {"totalCount": issues.len(), "nodes": issues}, "p0": {"nodes": pulls}}}});
        fs::write(gh.join("graph.json"), answer.to_string()).unwrap();
    };
    let look = || {
        let _ = fs::remove_file(gh.join("log"));
        let output = cycle.run(None, &["serve", "--once"]);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        fs::read_to_string(gh.join("log")).unwrap_or_default()
    };
    let instance = cycle.home().join("instances/demo");
    let read = |name: &str| fs::read_to_string(instance.join(name)).unwrap();
    let count = || {
        fs::read_dir(instance.join("tickets"))
            .map(|dir| {
                dir.flatten()
                    .filter(|file| file.path().extension().is_some_and(|ext| ext == "json"))
                    .count()
            })
            .unwrap_or(0)
    };
    let early = "2026-01-01T00:00:00Z";
    github(
        vec![issue(7, "maint", early), issue(8, "guest", early)],
        json!([]),
    );

    // Nothing is asked of GitHub until a person turns it on.
    assert_eq!(look(), "");
    assert_eq!(count(), 0);
    fs::write(
        instance.join("issues.json"),
        json!({"on": true, "repository": "octo/site"}).to_string(),
    )
    .unwrap();
    let log = look();
    assert_eq!(count(), 1, "the reporter's own label is no go-ahead");
    let ticket: Value = serde_json::from_str(&read("tickets/t-1.json")).unwrap();
    assert_eq!(ticket["issue"]["number"], 7);
    assert_ne!(ticket["state"], "proposed");
    let text = read("tickets/t-1.md");
    assert!(
        text.contains("> Say hi.") && text.contains("> From https://github.com/octo/site/issues/7"),
        "{text}"
    );
    assert!(!text.contains("leak"), "{text}");
    assert!(read("issues-sync.json").contains("issue #8 was not taken"));
    // Posted anew: a guest's look-alike comment is not the factory's.
    assert!(
        log.contains("api repos/octo/site/issues/7/comments -f body=<!-- sdlc-factory:t-1 -->"),
        "{log}"
    );
    assert!(log.contains("Step: triage."), "{log}");
    assert!(!log.contains(cycle.root.to_str().unwrap()), "{log}");
    // The issue's words stay in the ticket's files.
    for file in [
        instance.join("queue.json"),
        cycle.home().join("events.jsonl"),
        instance.join("issues-sync.json"),
    ] {
        assert!(
            !fs::read_to_string(&file).unwrap().contains("Greet people"),
            "{}",
            file.display()
        );
    }

    // Nothing new, nothing said; then a pull request, not a fork's.
    let log = look();
    assert_eq!(count(), 1);
    assert!(!log.contains("body="), "{log}");
    let pull = |url: &str, fork: bool| json!({"url": url, "createdAt": "2999-01-01T00:00:00Z", "isCrossRepository": fork});
    github(
        vec![issue(7, "maint", early)],
        json!([
            pull("https://x.example/fork", true),
            pull("https://github.com/octo/site/pull/9", false)
        ]),
    );
    let log = look();
    assert!(
        log.contains("-X PATCH repos/octo/site/issues/comments/77"),
        "{log}"
    );
    assert!(
        log.contains("site/pull/9") && !log.contains("x.example"),
        "{log}"
    );

    // Cancelled: said once, and the issue stays open. The old label starts
    // nothing; a new one does.
    cycle.ok(None, &["ticket", "state", "T-1", "wontfix"]);
    let log = look();
    assert!(log.contains("Stopped without finishing"), "{log}");
    assert!(!log.contains("state=closed"), "{log}");
    assert!(!look().contains("body="));
    assert_eq!(count(), 1);
    github(vec![issue(7, "maint", "2026-02-01T00:00:00Z")], json!([]));
    look();
    assert_eq!(count(), 2);

    // Done: said, and closed once.
    cycle.ok(None, &["ticket", "state", "T-2", "done"]);
    github(vec![], json!([]));
    let log = look();
    assert!(
        log.contains("Done.") && log.contains("-X PATCH repos/octo/site/issues/7 -f state=closed"),
        "{log}"
    );
    assert!(!look().contains("state=closed"));

    // Another repository behind the same project is not written to.
    git(
        &repo,
        &[
            "config",
            "remote.origin.url",
            "git@github.com:octo/other.git",
        ],
    );
    assert_eq!(look(), "");
    assert!(read("issues-sync.json").contains("turn issues off and on again"));
}

/// What an agent stages as a ticket's notes does not name this computer.
#[test]
fn notes_an_agent_commits_do_not_name_this_computer() {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let cycle = Cycle::new("private", json!({"commands": {"test": "true"}}))
        .with_per_run_seat("intake-triage@demo");
    let home = cycle.root.join("user-home");
    fs::create_dir_all(&home).unwrap();
    // The person's own git settings still count.
    fs::write(
        home.join(".gitconfig"),
        "[user]\n\tname = Ann\n\temail = ann@mail.example\n[core]\n\tattributesFile = ~/mine\n",
    )
    .unwrap();
    fs::write(home.join("mine"), "*.log custom").unwrap();
    // The session says what it was given.
    let fake = cycle.tmux.as_ref().unwrap().join("fake-harness");
    fs::write(
        &fake,
        "#!/bin/sh\necho \"$GIT_CONFIG_GLOBAL\" > \"$(dirname \"$0\")/git-config\"\necho 'bypass permissions on'\nexec sleep 300\n",
    )
    .unwrap();
    cycle.ok(None, &["add", "Greet"]);
    cycle.ok(None, &["serve", "--once"]);
    let given = fake.with_file_name("git-config");
    eventually("the session starts", || {
        fs::read_to_string(&given).is_ok_and(|text| text.ends_with('\n'))
    });
    let config = fs::read_to_string(&given).unwrap();
    assert!(config.trim().ends_with("state/git/config"), "{config}");

    let work = cycle.root.join("work");
    let as_agent = |args: &[&str]| {
        let output = Command::new("git")
            .args(args)
            .current_dir(&work)
            .env("HOME", &home)
            .env("GIT_CONFIG_GLOBAL", config.trim())
            .env_remove("XDG_CONFIG_HOME")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    };
    let note = format!("ran {}/code/x for ann@mail.example\n", home.display());
    let dir = work.join("docs/sdlc/t-1/evidence");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("ac1.log"), &note).unwrap();
    fs::write(work.join("product.txt"), &note).unwrap();
    as_agent(&["add", "-A"]);
    as_agent(&["commit", "--quiet", "-m", "notes"]);
    let place = "docs/sdlc/t-1/evidence/ac1.log";
    assert_eq!(
        as_agent(&["show", &format!("HEAD:{place}")]),
        "ran ~/code/x for (email)\n"
    );
    // Code is never changed, and nothing is left looking changed.
    assert_eq!(as_agent(&["show", "HEAD:product.txt"]), note);
    assert_eq!(as_agent(&["status", "--porcelain"]), "");
    assert_eq!(as_agent(&["log", "-1", "--format=%an"]).trim(), "Ann");
    // Another checkout of the branch works too.
    let second = cycle.root.join("second");
    as_agent(&[
        "worktree",
        "add",
        "--quiet",
        "--detach",
        second.to_str().unwrap(),
    ]);
    let copy = fs::read_to_string(second.join(place)).unwrap();
    assert_eq!(copy, "ran ~/code/x for (email)\n");
    assert!(as_agent(&["check-attr", "custom", "--", place]).contains("custom: set"));
}

/// The factory replaces itself with what was merged in its own repository:
/// only with a version that works, and only while no agent does.
#[cfg(unix)]
#[test]
fn the_factory_updates_itself_and_goes_back_when_it_must() {
    use std::os::unix::fs::PermissionsExt as _;
    let script = |path: &Path, text: &str| {
        fs::write(path, text).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    };
    let cycle = Cycle::new(
        "update",
        json!({"commands": {"test": "true"}, "gates": {"merge": "human"}}),
    );
    let seed = cycle.root.join("seed");
    fs::write(
        seed.join("Cargo.toml"),
        "[package]\nname = \"sdlc-factory\"\n",
    )
    .unwrap();
    git(&seed, &["add", "-A"]);
    git(&seed, &["commit", "--quiet", "-m", "source"]);
    git(&seed, &["push", "--quiet", "origin", "main"]);
    git(&cycle.root.join("repo"), &["pull", "--quiet"]);

    // Copies: the program under test is never the one replaced.
    let bin = cycle.root.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let (installed, real) = (bin.join("factory"), cycle.root.join("real/factory"));
    fs::create_dir_all(real.parent().unwrap()).unwrap();
    for copy in [&installed, &real] {
        fs::copy(env!("CARGO_BIN_EXE_factory"), copy).unwrap();
    }
    let first = fs::read(&installed).unwrap();
    let next = cycle.root.join("next-version");
    let cargo = cycle.root.join("cargo");
    script(
        &cargo,
        &format!(
            "#!/bin/sh\nmkdir -p \"$CARGO_TARGET_DIR/release\"\ncp '{}' \"$CARGO_TARGET_DIR/release/factory\"\n",
            next.display()
        ),
    );
    let port = free_port("127.0.0.1".parse().unwrap()).unwrap().port();
    fs::write(
        cycle.home().join("config.json"),
        json!({"daemon": {"port": port, "poll_seconds": 1}}).to_string(),
    )
    .unwrap();
    let command = |args: &[&str]| {
        let mut command = Command::new(&installed);
        command
            .args(args)
            .current_dir(&cycle.root)
            .env("HOME", cycle.root.join("user-home"))
            .env("FACTORY_HOME", cycle.home())
            .env(
                "FACTORY_CLAUDE_SKILLS_DIR",
                cycle.root.join("claude-skills"),
            )
            .env(
                "FACTORY_AGENTS_SKILLS_DIR",
                cycle.root.join("agents-skills"),
            )
            .env("FACTORY_CARGO_BIN", &cargo)
            .env("FACTORY_TMUX", "0")
            .env("SHELL", quiet_shell(&cycle.root))
            .env_remove("FACTORY_SEAT")
            .env_remove("FACTORY_RUN");
        command
    };
    struct Stop<F: Fn()>(F);
    impl<F: Fn()> Drop for Stop<F> {
        fn drop(&mut self) {
            (self.0)();
        }
    }
    let _stop = Stop(|| {
        let _ = command(&["daemon", "stop"]).output();
    });
    let run = |args: &[&str]| {
        let output = command(args).output().unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        (output.status.success(), text)
    };
    let pid = || fs::read_to_string(cycle.home().join("state/hub.pid")).ok();
    // `api --do` returns with its answer while the update it starts goes on.
    let (marker, finished) = (cycle.root.join("go"), cycle.root.join("finished"));
    let slow = cycle.root.join("slow-cargo");
    script(
        &slow,
        &format!(
            "#!/bin/sh\ni=0\nwhile [ ! -f '{}' ] && [ $i -lt 600 ]; do sleep 0.1; i=$((i+1)); done\ntouch '{}'\nexit 1\n",
            marker.display(),
            finished.display()
        ),
    );
    let body = cycle.root.join("update-now.json");
    fs::write(&body, r#"{"project": "demo", "to": "now"}"#).unwrap();
    let started = command(&["api", "--do", "update"])
        .env("FACTORY_CARGO_BIN", &slow)
        .stdin(fs::File::open(&body).unwrap())
        .output()
        .unwrap();
    assert!(!finished.exists(), "the command waited for the update");
    let answer: Value = serde_json::from_slice(&started.stdout).expect("one JSON document");
    assert_eq!(answer, json!({"project": "demo"}));
    fs::write(&marker, "").unwrap();
    eventually("the update ends", || {
        fs::read_to_string(cycle.home().join("state/update.json"))
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .is_some_and(|value| value["error"].is_string())
    });
    let hub_runs = || run(&["daemon", "status"]).1.contains("running: yes");
    let (ok, text) = run(&["daemon", "start"]);
    assert!(ok, "{text}");
    let old_hub = pid();

    // An agent does not decide this.
    let seat = command(&["update"])
        .env("FACTORY_SEAT", "delivery-build@demo")
        .output()
        .unwrap();
    assert!(!seat.status.success());

    // One that does not even start is never put in place.
    script(&next, "#!/bin/sh\necho broken >&2\nexit 1\n");
    let (ok, text) = run(&["update"]);
    assert!(!ok && text.contains("does not work"), "{text}");
    assert_eq!(fs::read(&installed).unwrap(), first);
    assert_eq!(pid(), old_hub, "the hub was not touched");

    // One whose hub fails is taken back out.
    let real = real.display();
    script(
        &next,
        &format!("#!/bin/sh\n[ \"$1\" = daemon ] && exit 1\nexec '{real}' \"$@\"\n"),
    );
    let (ok, text) = run(&["update"]);
    assert!(!ok && text.contains("the old version is back"), "{text}");
    assert_eq!(fs::read(&installed).unwrap(), first);
    assert!(hub_runs());

    // A good one waits for the work at hand, and nothing new starts.
    let good = format!("#!/bin/sh\nexec '{real}' \"$@\"\n");
    script(&next, &good);
    let seat = "delivery-build@demo";
    let item = cycle.json(
        None,
        &[
            "queue",
            "create",
            "--destination",
            seat,
            "--summary",
            "Work",
        ],
    );
    let id = item["id"].as_str().unwrap();
    let claimed = cycle.json(Some(seat), &["queue", "claim", id, "--by", seat]);
    let held = claimed["run"].as_str().unwrap();
    let mut update = command(&["update"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    // Not left waiting when a check below fails.
    let update_pid = update.id().to_string();
    let _end = Stop(|| {
        let _ = Command::new("kill")
            .arg(&update_pid)
            .stderr(std::process::Stdio::null())
            .status();
    });
    let stage = || {
        fs::read_to_string(cycle.home().join("state/update.json"))
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .map(|value| value["stage"].as_str().unwrap_or("").to_string())
            .unwrap_or_default()
    };
    // As long as the update itself allows; it ends by itself when it fails.
    while stage() != "waiting" {
        if let Some(status) = update.try_wait().unwrap() {
            let state = fs::read_to_string(cycle.home().join("state/update.json"));
            panic!("the update ended before it waited ({status}): {state:?}");
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    std::thread::sleep(std::time::Duration::from_secs(4));
    assert_eq!(stage(), "waiting");
    assert_eq!(fs::read(&installed).unwrap(), first);
    cycle.ok(
        Some(seat),
        &["queue", "complete", id, "--outcome", "done", "--run", held],
    );
    let before = pid();
    assert!(update.wait().unwrap().success());
    assert_eq!(fs::read_to_string(&installed).unwrap(), good);
    assert!(hub_runs());
    assert_ne!(pid(), before);
    let (ok, text) = run(&["update"]);
    assert!(ok && text.contains("already up to date"), "{text}");
    // Nothing is left behind in the repository.
    let repo = cycle.root.join("repo");
    assert_eq!(git(&repo, &["worktree", "list"]).lines().count(), 1);

    // Where merges need no person, the factory does not take them.
    fs::write(
        seed.join("docs/sdlc/config.json"),
        json!({"commands": {"test": "true"}}).to_string(),
    )
    .unwrap();
    git(&seed, &["commit", "--quiet", "-am", "merge by itself"]);
    git(&seed, &["push", "--quiet", "origin", "main"]);
    let (ok, text) = run(&["update"]);
    assert!(
        !ok && text.contains("a person approves each merge"),
        "{text}"
    );
}

/// An answer without the values that only say when it was made.
fn timeless(mut value: Value) -> Value {
    fn strip(value: &mut Value) {
        match value {
            Value::Object(map) => {
                map.remove("generated_at");
                map.values_mut().for_each(strip);
            }
            Value::Array(list) => list.iter_mut().for_each(strip),
            _ => {}
        }
    }
    strip(&mut value);
    value
}

#[test]
fn api_reads_answer_as_the_hub_does() {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let cycle = Cycle::new("api-read", json!({"commands": {"test": "true"}}))
        .with_per_run_seat("intake-triage@demo");
    let repo = cycle.repo().display().to_string();
    cycle.ok(None, &["add", "Greet", "--repo", &repo]);
    let work = cycle.work();
    git(&work, &["checkout", "--quiet", "-B", "t-1", "origin/main"]);
    // No final newline: the command adds nothing to an artifact.
    write(&work, "docs/sdlc/t-1/spec.md", "the spec\n\nno newline");
    git(&work, &["add", "-A"]);
    git(&work, &["commit", "--quiet", "-m", "spec"]);
    git(&work, &["push", "--quiet", "origin", "t-1"]);
    git(&cycle.repo(), &["fetch", "--quiet", "origin"]);
    let hub = Hub::start(&cycle);

    let ticket = "instance=demo&ticket=T-1";
    let reads = [
        (200, "/api/status".to_string()),
        (200, "/api/board".to_string()),
        (200, "/api/queue".to_string()),
        (200, "/api/queue?instance=demo&status=queued".to_string()),
        (200, "/api/events?limit=5".to_string()),
        (200, "/api/work".to_string()),
        (200, "/api/questions".to_string()),
        (200, "/api/projects".to_string()),
        (200, "/api/merged".to_string()),
        (200, "/api/agents".to_string()),
        (200, format!("/api/ticket?{ticket}")),
        (200, format!("/api/artifact?{ticket}&name=spec.md")),
        (
            200,
            "/api/terminal?instance=demo&seat=delivery-build@demo".to_string(),
        ),
        (404, "/api/queue?instance=nope".to_string()),
        (404, "/api/ticket?instance=demo&ticket=T-99".to_string()),
        (
            404,
            "/api/terminal?instance=demo&seat=nobody@demo".to_string(),
        ),
        (404, format!("/api/artifact?{ticket}&name=nope.md")),
    ];
    for (expected, target) in &reads {
        let mut seen = String::new();
        // The hub's dispatcher changes records, so a pair may straddle a change.
        eventually(target, || {
            let (status, body) = hub.get(target);
            assert_eq!(status, *expected, "{target}: {seen}");
            let output = cycle.run(None, &["api", target]);
            assert_eq!(
                output.status.code(),
                Some(i32::from(status != 200)),
                "{target}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            seen = String::from_utf8_lossy(&output.stdout).into_owned();
            if *expected == 200 && target.starts_with("/api/artifact") {
                return output.stdout == body;
            }
            let parse = |bytes: &[u8]| timeless(serde_json::from_slice(bytes).unwrap());
            parse(&output.stdout) == parse(&body)
        });
    }
}

#[test]
fn api_reads_take_a_team_name_for_a_team_beside_a_file_of_that_name() {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let cycle = Cycle::new("api-team", json!({"commands": {"test": "true"}}))
        .with_per_run_seat("intake-triage@demo");
    // Where the hub and the command run, a file is named like the team.
    write(&cycle.root, "sdlc-factory", "not a spec");
    write(&cycle.root, "beside/sdlc-factory", "not a spec");
    let hub = Hub::start(&cycle);

    let callers = [cycle.root.clone(), cycle.root.join("beside")];
    for target in ["/api/projects", "/api/agents"] {
        for dir in &callers {
            let mut seen = Value::Null;
            eventually(target, || {
                let (status, body) = hub.get(target);
                assert_eq!(status, 200, "{target}");
                let output = cycle
                    .command(None, &["api", target])
                    .current_dir(dir)
                    .output()
                    .unwrap();
                seen = serde_json::from_slice(&output.stdout).unwrap();
                timeless(seen.clone()) == timeless(serde_json::from_slice(&body).unwrap())
            });
            // Equal is not enough: both must have found the team.
            if target == "/api/projects" {
                assert_eq!(seen["teams"][0]["seats"], 8, "{seen}");
            } else {
                assert!(seen["projects"]["demo"]["roles"].is_array(), "{seen}");
            }
        }
    }
}

#[test]
fn api_starts_a_project_beside_a_file_named_like_its_team() {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let cycle = Cycle::new("api-start", json!({"commands": {"test": "true"}}))
        .with_per_run_seat("intake-triage@demo");
    write(&cycle.root, "sdlc-factory", "not a spec");
    for to in ["stop", "start"] {
        let (code, answer) = cycle.act(None, "project", &json!({"project": "demo", "to": to}));
        assert_eq!(code, 0, "{to}: {answer}");
    }
}

/// The project runs a user's own team, whose lead is an agent named by a path
/// relative to the project's folder.
fn with_a_relative_agent(cycle: &Cycle) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("specs");
    let read = |path: &str| fs::read_to_string(source.join(path)).unwrap();
    for file in ["agent.yaml", "guidance/role.md"] {
        write(
            &cycle.repo(),
            &format!("leader/{file}"),
            &read(&format!("agents/lead/{file}")),
        );
    }
    let team = cycle.home().join("specs/factories/own");
    write(
        &team,
        "CULTURE.md",
        &read("factories/sdlc-factory/CULTURE.md"),
    );
    let spec = read("factories/sdlc-factory/factory.yaml");
    assert!(spec.contains("builtin:agents/lead"));
    write(
        &team,
        "factory.yaml",
        &spec.replace("builtin:agents/lead", "path:leader"),
    );
    let file = cycle.home().join("instances/demo/instance.json");
    let mut instance: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    instance["spec_ref"] = json!(team.join("factory.yaml").display().to_string());
    fs::write(&file, serde_json::to_string_pretty(&instance).unwrap()).unwrap();
}

#[test]
fn api_reads_a_relative_agent_from_the_project_folder_as_the_hub_does() {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let cycle = Cycle::new("api-agent-path", json!({"commands": {"test": "true"}}))
        .with_per_run_seat("intake-triage@demo");
    with_a_relative_agent(&cycle);
    // The same name where the hub runs, and no agent: it must not be read.
    write(&cycle.root, "leader/agent.yaml", "not an agent");
    fs::create_dir_all(cycle.root.join("beside")).unwrap();
    let hub = Hub::start(&cycle);

    let callers = [cycle.repo(), cycle.root.clone(), cycle.root.join("beside")];
    for dir in &callers {
        let mut seen = Value::Null;
        eventually("/api/agents", || {
            let (status, body) = hub.get("/api/agents");
            assert_eq!(status, 200);
            let output = cycle
                .command(None, &["api", "/api/agents"])
                .current_dir(dir)
                .output()
                .unwrap();
            seen = serde_json::from_slice(&output.stdout).unwrap();
            timeless(seen.clone()) == timeless(serde_json::from_slice(&body).unwrap())
        });
        // Equal is not enough: both must have found the agent.
        assert_eq!(
            seen["projects"]["demo"]["roles"].as_array().map(Vec::len),
            Some(8),
            "{}: {seen}",
            dir.display()
        );
    }
}

#[test]
fn api_starts_a_project_whose_agent_is_named_from_its_folder() {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let cycle = Cycle::new("api-agent-start", json!({"commands": {"test": "true"}}))
        .with_per_run_seat("intake-triage@demo");
    with_a_relative_agent(&cycle);
    // The command runs outside the project's folder.
    for to in ["stop", "start"] {
        let (code, answer) = cycle.act(None, "project", &json!({"project": "demo", "to": to}));
        assert_eq!(code, 0, "{to}: {answer}");
    }
}

/// What an action leaves on record, without ids of runs and times.
fn records(cycle: &Cycle) -> Value {
    let tickets = cycle.json(None, &["ticket", "list"]);
    let items = cycle.json(None, &["queue", "list"]);
    let pick = |list: &Value, keys: &[&str]| -> Vec<Value> {
        let list = list.as_array().unwrap();
        list.iter()
            .map(|entry| keys.iter().map(|key| entry[*key].clone()).collect())
            .collect()
    };
    let instance: Value = serde_json::from_str(
        &fs::read_to_string(cycle.home().join("instances/demo/instance.json")).unwrap(),
    )
    .unwrap();
    let answers = fs::read_dir(cycle.home().join("instances/demo/tickets/t-1.answers"))
        .map(|files| files.count())
        .unwrap_or(0);
    json!({
        "tickets": pick(&tickets, &["id", "state"]),
        "items": pick(&items, &["destination", "status", "ticket", "phase"]),
        "paused": instance["paused"].as_bool().unwrap_or(false),
        "answers": answers,
    })
}

#[test]
fn api_actions_do_what_the_page_does() {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    // Two factories in the same state: one is acted on through its hub, the
    // other through the command.
    let asked = |tag: &str| {
        let cycle = Cycle::new(tag, json!({"commands": {"test": "true"}}))
            .with_per_run_seat("intake-triage@demo");
        triaged(&cycle, "Ask");
        cycle.seat_run("delivery-define@demo", |work| {
            status(
                work,
                json!({"ticket": "t-1", "phase": "define", "status": "blocked", "next": "human",
                       "questions": [{"id": "q1", "question": "scope", "recommendation": "small", "why_human": "product"}]}),
            );
        });
        assert_eq!(queued_phase(&cycle.tick()), ["human:answer"]);
        cycle
    };
    let (page, shell) = (asked("api-page"), asked("api-shell"));
    let question = |cycle: &Cycle| cycle.open_item("human@demo")["id"].clone();
    assert_eq!(question(&page), question(&shell));
    let question = question(&page);
    let hub = Hub::start(&page);
    let same = |what: &str| {
        eventually(what, || records(&page) == records(&shell));
    };
    let both = |action: &str, body: Value| {
        let (status, from_page) = hub.post(action, body.clone());
        let (code, from_shell) = shell.act(None, action, &body);
        assert_eq!(code, i32::from(status != 200), "{action}: {from_shell}");
        assert_eq!(from_shell, from_page, "{action}");
        same(action);
        status
    };
    let project = |to: &str| json!({"project": "demo", "to": to});
    let ticket = |to: &str| json!({"project": "demo", "ticket": "T-2", "to": to});

    // Paused, so the hub starts no agent of its own.
    assert_eq!(both("project", project("pause")), 200);
    assert_eq!(records(&shell)["paused"], true);
    let answer = json!({"project": "demo", "ticket": "T-1", "question": question, "text": "small"});
    assert_eq!(both("answer", answer), 200);
    assert_eq!(records(&shell)["answers"], 1);
    let filed = json!({"project": "demo", "title": "Greet", "text": "Say hello"});
    assert_eq!(both("add-ticket", filed.clone()), 200);
    assert_eq!(records(&shell)["tickets"].as_array().unwrap().len(), 2);
    assert_eq!(both("ticket", ticket("cancel")), 200);

    // Refused from both, with nothing changed.
    let before = records(&shell);
    assert_eq!(both("ticket", ticket("cancel")), 400);
    assert_eq!(
        both("project", json!({"project": "nope", "to": "pause"})),
        400
    );
    let (code, refused) = shell.act(Some("delivery-build@demo"), "add-ticket", &filed);
    assert_eq!(code, 1, "{refused}");
    assert_eq!(records(&shell), before);

    assert_eq!(both("project", project("resume")), 200);
    assert_eq!(records(&shell)["paused"], false);
    assert!(!shell.home().join("state/page.key").exists());
}

/// Merge a ticket branch into the remote's `main` from the seat's clone, and
/// return the new head of `main`.
fn merge_on_remote(cycle: &Cycle, path: &str, text: &str) -> String {
    let work = cycle.work();
    git(&work, &["fetch", "--quiet", "origin"]);
    git(
        &work,
        &["checkout", "--quiet", "-B", "merged", "origin/main"],
    );
    write(&work, path, text);
    git(&work, &["add", "-A"]);
    git(&work, &["commit", "--quiet", "-m", "ticket work"]);
    git(&work, &["checkout", "--quiet", "-B", "main", "origin/main"]);
    git(
        &work,
        &["merge", "--quiet", "--no-ff", "-m", "merge", "merged"],
    );
    git(&work, &["push", "--quiet", "origin", "main"]);
    git(&work, &["rev-parse", "HEAD"])
}

const NOTE: &str = "## Checkout may be behind";
const TRIAGE: &str = "intake-triage@demo";

fn packet_of(cycle: &Cycle) -> String {
    let item = cycle.open_item(TRIAGE);
    fs::read_to_string(item["body_file"].as_str().unwrap()).unwrap()
}

fn triage_ticket(tag: &str) -> Cycle {
    let cycle = Cycle::new(tag, json!({"commands": {"test": "true"}}));
    let repo = cycle.repo().display().to_string();
    cycle.ok(None, &["add", "Secret title", "--repo", &repo]);
    cycle
}

#[test]
fn checkout_is_current_when_a_claimed_triage_run_starts() {
    let cycle = triage_ticket("checkout-current");
    // The remote advances after the item was queued.
    let head = merge_on_remote(&cycle, "merged.txt", "merged\n");
    claim(&cycle, TRIAGE);
    let repo = cycle.repo();
    assert_eq!(git(&repo, &["rev-parse", "HEAD"]), head);
    assert_eq!(git(&repo, &["symbolic-ref", "HEAD"]), "refs/heads/main");
    assert_eq!(
        fs::read_to_string(repo.join("merged.txt")).unwrap(),
        "merged\n"
    );
    assert!(!packet_of(&cycle).contains(NOTE));
}

#[test]
fn checkout_without_an_origin_or_git_is_left_alone_without_a_note() {
    let cycle = triage_ticket("checkout-no-origin");
    let repo = cycle.repo();
    let before = git(&repo, &["rev-parse", "HEAD"]);
    merge_on_remote(&cycle, "merged.txt", "merged\n");
    git(&repo, &["remote", "remove", "origin"]);
    claim(&cycle, TRIAGE);
    assert_eq!(git(&repo, &["rev-parse", "HEAD"]), before);
    assert!(!packet_of(&cycle).contains(NOTE));

    let cycle = Cycle::new("checkout-no-git", json!({"commands": {"test": "true"}}));
    let plain = cycle.root.join("plain");
    write(&plain, "file.txt", "kept\n");
    cycle.ok(None, &["add", "Plain", "--repo", plain.to_str().unwrap()]);
    claim(&cycle, TRIAGE);
    assert!(!packet_of(&cycle).contains(NOTE));
    assert_eq!(fs::read_dir(&plain).unwrap().count(), 1);
}

/// Everything of the checkout that a skipped update must not change.
fn snapshot(repo: &Path) -> Vec<String> {
    let mut seen = vec![
        git(repo, &["rev-parse", "HEAD"]),
        git(repo, &["rev-parse", "--abbrev-ref", "HEAD"]),
        git(repo, &["ls-files", "-s"]),
    ];
    for entry in fs::read_dir(repo).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            seen.push(format!(
                "{}={}",
                path.display(),
                fs::read_to_string(&path).unwrap()
            ));
        }
    }
    seen.sort();
    seen
}

/// Claim triage on a behind checkout that `arrange` made unfit to move: it
/// stays as it was, and the packet names the commit to read.
fn left_alone(tag: &str, reason: &str, arrange: impl FnOnce(&Path)) -> Cycle {
    let cycle = triage_ticket(tag);
    let head = merge_on_remote(&cycle, "merged.txt", "merged\n");
    let repo = cycle.repo();
    arrange(&repo);
    let before = snapshot(&repo);
    claim(&cycle, TRIAGE);
    assert_eq!(snapshot(&repo), before, "{tag}");
    let packet = packet_of(&cycle);
    assert_eq!(packet.matches(NOTE).count(), 1, "{tag}: {packet}");
    for text in [reason, "origin/main", &head] {
        assert!(packet.contains(text), "{tag}: no {text:?} in {packet}");
    }
    for text in ["Secret title", "fatal:", "error:"] {
        assert!(!packet.contains(text), "{tag}: {packet}");
    }
    assert_eq!(
        git(&repo, &["show", &format!("{head}:merged.txt")]),
        "merged"
    );
    cycle
}

#[test]
fn checkout_on_another_branch_or_detached_is_left_alone() {
    let reason = "another branch or its head is detached";
    left_alone("checkout-branch", reason, |repo| {
        git(repo, &["checkout", "--quiet", "-b", "other"]);
    });
    left_alone("checkout-detached", reason, |repo| {
        git(repo, &["checkout", "--quiet", "--detach"]);
    });
}

#[test]
fn checkout_with_uncommitted_changes_is_left_alone() {
    let reason = "uncommitted changes";
    left_alone("checkout-unstaged", reason, |repo| {
        write(repo, "README.md", "edited\n");
    });
    left_alone("checkout-staged", reason, |repo| {
        write(repo, "README.md", "edited\n");
        git(repo, &["add", "README.md"]);
    });
}

#[test]
fn checkout_with_its_own_commits_is_left_alone() {
    left_alone(
        "checkout-ahead",
        "commits the remote base does not have",
        |repo| {
            write(repo, "local.txt", "local\n");
            git(repo, &["add", "local.txt"]);
            git(repo, &["commit", "--quiet", "-m", "local"]);
        },
    );
}

#[test]
fn checkout_with_an_operation_in_progress_is_left_alone() {
    left_alone("checkout-merging", "is in progress", |repo| {
        let head = git(repo, &["rev-parse", "HEAD"]);
        fs::write(repo.join(".git/MERGE_HEAD"), format!("{head}\n")).unwrap();
    });
}

#[test]
fn checkout_never_overwrites_an_untracked_or_ignored_file() {
    let reason = "the fast-forward did not complete";
    left_alone("checkout-untracked", reason, |repo| {
        write(repo, "merged.txt", "mine\n");
    });
    left_alone("checkout-ignored", reason, |repo| {
        write(repo, ".git/info/exclude", "merged.txt\n");
        write(repo, "merged.txt", "mine\n");
    });
}

#[test]
fn checkout_note_lasts_only_while_the_checkout_is_behind() {
    let cycle = left_alone("checkout-locked", "did not complete", |repo| {
        fs::write(repo.join(".git/index.lock"), "").unwrap();
    });
    let ticket_file = cycle.open_item(TRIAGE)["context"][0]
        .as_str()
        .unwrap()
        .to_string();
    let ticket_text = fs::read_to_string(&ticket_file).unwrap();
    assert!(!ticket_text.contains(NOTE));
    assert!(packet_of(&cycle).contains(&ticket_file));
    let id = cycle.open_item(TRIAGE)["id"].as_str().unwrap().to_string();
    let again = |cycle: &Cycle| {
        let run = cycle.open_item(TRIAGE)["run"].as_str().unwrap().to_string();
        cycle.ok(
            Some(TRIAGE),
            &["--run", &run, "queue", "block", &id, "--reason", "wait"],
        );
        cycle.ok(Some(TRIAGE), &["queue", "claim", &id, "--by", TRIAGE])
    };
    // Still behind: one note, and the claim says where the packet is.
    let said = again(&cycle);
    assert!(said.contains("packet: "), "{said}");
    assert_eq!(packet_of(&cycle).matches(NOTE).count(), 1);
    // The cause is gone: the next start is current and says nothing.
    fs::remove_file(cycle.repo().join(".git/index.lock")).unwrap();
    let said = again(&cycle);
    assert!(!said.contains("packet: "), "{said}");
    assert!(!packet_of(&cycle).contains(NOTE));
    assert!(cycle.repo().join("merged.txt").exists());
    assert_eq!(fs::read_to_string(&ticket_file).unwrap(), ticket_text);
}

#[test]
fn checkout_with_an_unreachable_origin_says_so() {
    let gone = |repo: &Path| {
        git(
            repo,
            &["remote", "set-url", "origin", "/nonexistent/remote.git"],
        );
    };
    let cycle = triage_ticket("checkout-unreachable");
    let repo = cycle.repo();
    let known = git(&repo, &["rev-parse", "origin/main"]);
    gone(&repo);
    let before = snapshot(&repo);
    claim(&cycle, TRIAGE);
    assert_eq!(snapshot(&repo), before);
    let packet = packet_of(&cycle);
    for text in [NOTE, "could not be read", "possibly stale", &known] {
        assert!(packet.contains(text), "no {text:?} in {packet}");
    }

    let cycle = triage_ticket("checkout-never-fetched");
    let repo = cycle.repo();
    gone(&repo);
    git(&repo, &["update-ref", "-d", "refs/remotes/origin/main"]);
    claim(&cycle, TRIAGE);
    let packet = packet_of(&cycle);
    assert!(
        packet.contains("no remote base commit is known"),
        "{packet}"
    );
}

#[test]
fn checkout_keeps_untracked_files_it_does_not_overwrite() {
    let cycle = triage_ticket("checkout-spare");
    let head = merge_on_remote(&cycle, "merged.txt", "merged\n");
    let repo = cycle.repo();
    write(&repo, "notes.txt", "mine\n");
    claim(&cycle, TRIAGE);
    assert_eq!(git(&repo, &["rev-parse", "HEAD"]), head);
    assert_eq!(
        fs::read_to_string(repo.join("notes.txt")).unwrap(),
        "mine\n"
    );
    assert!(!packet_of(&cycle).contains(NOTE));
}

/// The dispatcher's per-run start: the checkout is updated before the session
/// runs, and the launch prompt names the current packet.
#[test]
fn checkout_is_updated_before_the_dispatcher_starts_triage() {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let cycle = Cycle::new("checkout-dispatch", json!({"commands": {"test": "true"}}))
        .with_per_run_seat(TRIAGE);
    let tmux = cycle.tmux.clone().unwrap();
    fs::write(
        tmux.join("fake-harness"),
        format!(
            "#!/bin/sh\nd=$(dirname \"$0\")\ngit -C '{}' rev-parse HEAD > \"$d/head\"\nfor a in \"$@\"; do echo \"$a\"; done > \"$d/prompt\"\necho 'bypass permissions on'\nexec sleep 300\n",
            cycle.repo().display()
        ),
    )
    .unwrap();
    let repo = cycle.repo().display().to_string();
    cycle.ok(None, &["add", "Dispatched", "--repo", &repo]);
    // Behind, and unfit to move: the packet the prompt names is a new one.
    merge_on_remote(&cycle, "merged.txt", "merged\n");
    write(&cycle.repo(), "merged.txt", "mine\n");
    cycle.tick();
    let item = cycle.open_item(TRIAGE);
    let packet = item["body_file"].as_str().unwrap();
    assert!(packet.ends_with("-triage.md"), "{item}");
    assert!(packet_of(&cycle).contains(NOTE));
    let prompt = tmux.join("prompt");
    for _ in 0..100 {
        if fs::read_to_string(&prompt).is_ok_and(|text| text.contains(packet)) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(fs::read_to_string(&prompt).unwrap().contains(packet));

    // The cause is gone: the retry starts on the merged code.
    fs::remove_file(cycle.repo().join("merged.txt")).unwrap();
    let head = git(&cycle.work(), &["rev-parse", "origin/main"]);
    let run = item["run"].as_str().unwrap().to_string();
    assert!(cycle.tmux(&["kill-session", "-t", &format!("=factory-demo-run-{run}")]));
    let run_file = cycle.home().join(format!("instances/demo/runs/{run}.json"));
    let mut record: Value = serde_json::from_str(&fs::read_to_string(&run_file).unwrap()).unwrap();
    record["started_at"] = json!("2026-01-01T00:00:00Z");
    fs::write(&run_file, record.to_string()).unwrap();
    fs::remove_file(tmux.join("head")).unwrap();
    cycle.tick();
    for _ in 0..100 {
        if fs::read_to_string(tmux.join("head")).is_ok_and(|text| text.ends_with('\n')) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert_eq!(fs::read_to_string(tmux.join("head")).unwrap().trim(), head);
    assert!(!packet_of(&cycle).contains(NOTE));
}

#[test]
fn checkout_follows_a_reply_and_an_approved_proposal_but_not_a_phase() {
    let cycle = triage_ticket("checkout-reply");
    let repo = cycle.repo();
    let (id, run) = claim(&cycle, TRIAGE);
    cycle.ok(
        Some(TRIAGE),
        &["--run", &run, "ticket", "state", "T-1", "needs-info"],
    );
    cycle.ok(Some(TRIAGE), &["queue", "complete", &id, "--run", &run]);
    cycle.ok(None, &["answer", "T-1", "more"]);
    let head = merge_on_remote(&cycle, "reply.txt", "reply\n");
    claim(&cycle, TRIAGE);
    assert_eq!(git(&repo, &["rev-parse", "HEAD"]), head);

    // A proposal starts when it is approved.
    let cycle = Cycle::new("checkout-approved", json!({"commands": {"test": "true"}}));
    let path = cycle.repo().display().to_string();
    cycle.ok(
        Some("delivery-build@demo"),
        &["add", "Proposed", "--repo", &path],
    );
    let approve = json!({"project": "demo", "ticket": "T-1", "to": "approve"});
    let (code, answer) = cycle.act(None, "ticket", &approve);
    assert_eq!(code, 0, "{answer}");
    cycle.tick();
    let head = merge_on_remote(&cycle, "approved.txt", "approved\n");
    claim(&cycle, TRIAGE);
    assert_eq!(git(&cycle.repo(), &["rev-parse", "HEAD"]), head);

    // Other phases leave a behind checkout behind.
    let cycle = Cycle::new("checkout-phase", json!({"commands": {"test": "true"}}));
    triaged(&cycle, "Phase");
    let before = git(&cycle.repo(), &["rev-parse", "HEAD"]);
    merge_on_remote(&cycle, "later.txt", "later\n");
    cycle.tick();
    claim(&cycle, "delivery-define@demo");
    assert_eq!(git(&cycle.repo(), &["rev-parse", "HEAD"]), before);
}

#[test]
fn checkout_update_runs_no_hook() {
    let cycle = triage_ticket("checkout-hook");
    let repo = cycle.repo();
    let hook = repo.join(".git/hooks/post-merge");
    fs::write(&hook, "#!/bin/sh\ntouch hooked\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    }
    merge_on_remote(&cycle, "merged.txt", "merged\n");
    claim(&cycle, TRIAGE);
    assert!(repo.join("merged.txt").exists());
    assert!(!repo.join("hooked").exists());
}

#[test]
fn checkout_with_a_held_ref_lock_is_left_alone() {
    for (tag, lock) in [
        ("checkout-branch-lock", ".git/refs/heads/main.lock"),
        ("checkout-head-lock", ".git/HEAD.lock"),
    ] {
        left_alone(tag, "a git lock is held", |repo| {
            fs::write(repo.join(lock), "").unwrap();
        });
    }
}

/// A fast-forward that fails is left as git left it: nothing is put back or
/// removed, a file someone else wrote meanwhile included. Triage still starts.
#[cfg(unix)]
#[test]
fn checkout_is_left_as_git_left_it_when_the_fast_forward_fails() {
    let cycle = triage_ticket("checkout-failed");
    let repo = cycle.repo();
    let before = git(&repo, &["rev-parse", "HEAD"]);
    write(&cycle.work(), "README.md", "merged\n");
    write(&cycle.work(), "y.txt", "y\n");
    let head = merge_on_remote(&cycle, "zz.txt", "notes from upstream\n");
    // While git writes y.txt, someone else creates zz.txt; then git fails.
    write(&repo, ".git/info/attributes", "y.txt filter=required\n");
    git(
        &repo,
        &[
            "config",
            "filter.required.smudge",
            "printf notes > zz.txt; false",
        ],
    );
    git(&repo, &["config", "filter.required.clean", "cat"]);
    git(&repo, &["config", "filter.required.required", "true"]);
    let (id, run) = claim(&cycle, TRIAGE);
    let read = |file: &str| fs::read_to_string(repo.join(file)).unwrap();
    assert_eq!(git(&repo, &["rev-parse", "HEAD"]), before);
    assert_eq!(read("zz.txt"), "notes");
    assert_eq!(read("README.md"), "merged\n");
    let packet = packet_of(&cycle);
    for text in [NOTE, "did not complete", &head] {
        assert!(packet.contains(text), "no {text:?} in {packet}");
    }

    // The next start finds the files git wrote and leaves them alone.
    let left = snapshot(&repo);
    cycle.ok(
        Some(TRIAGE),
        &["--run", &run, "queue", "block", &id, "--reason", "wait"],
    );
    cycle.ok(Some(TRIAGE), &["queue", "claim", &id, "--by", TRIAGE]);
    assert_eq!(snapshot(&repo), left);
    assert!(packet_of(&cycle).contains("uncommitted changes"));
}

/// An inherited SSH command is still used, in a session of its own: it has no
/// terminal to ask a host key or passphrase question on.
#[cfg(unix)]
#[test]
fn checkout_update_leaves_an_inherited_ssh_command_no_terminal() {
    use std::os::unix::fs::PermissionsExt;
    extern "C" {
        fn getsid(pid: i32) -> i32;
    }
    let cycle = triage_ticket("checkout-ssh");
    let repo = cycle.repo();
    git(
        &repo,
        &["remote", "set-url", "origin", "example.invalid:fixture"],
    );
    let pid_file = cycle.root.join("ssh-pid");
    // The harness's `GIT_SSH_COMMAND`.
    let ssh = cycle.root.join("gh/ssh");
    write(
        &cycle.root,
        "gh/ssh",
        &format!(
            "#!/bin/sh\necho $$ > '{0}.new'\nmv '{0}.new' '{0}'\nsleep 3\nexit 1\n",
            pid_file.display()
        ),
    );
    fs::set_permissions(&ssh, fs::Permissions::from_mode(0o755)).unwrap();
    let id = cycle.open_item(TRIAGE)["id"].as_str().unwrap().to_string();
    let mut claiming = cycle
        .command(Some(TRIAGE), &["queue", "claim", &id])
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let mut sessions = None;
    for _ in 0..200 {
        if let Ok(pid) = fs::read_to_string(&pid_file) {
            // SAFETY: `getsid` only reads; 0 is this process.
            sessions = Some(unsafe { (getsid(pid.trim().parse().unwrap()), getsid(0)) });
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(claiming.wait().unwrap().success());
    let (ssh_session, ours) = sessions.expect("the SSH command ran");
    assert!(ssh_session > 0);
    assert_ne!(ssh_session, ours);
    assert!(packet_of(&cycle).contains("the remote could not be read"));
}

/// Git variables of the caller that select a repository, its index, or its
/// objects never steer an update to another one.
#[test]
fn checkout_update_ignores_inherited_repository_selectors() {
    // Each case names the variables, as paths below the other clone, and what
    // makes the checkout unfit to move (`None`: it may be updated).
    type Case<'a> = (&'a str, &'a [(&'a str, &'a str)], Option<&'a str>);
    let cases: [Case; 3] = [
        (
            "checkout-git-dir",
            &[("GIT_DIR", ".git")],
            Some("commits the remote base does not have"),
        ),
        (
            "checkout-git-index",
            &[("GIT_INDEX_FILE", ".git/index")],
            Some("uncommitted changes"),
        ),
        (
            "checkout-git-tree",
            &[
                ("GIT_DIR", ".git"),
                ("GIT_WORK_TREE", ""),
                ("GIT_COMMON_DIR", ".git"),
                ("GIT_OBJECT_DIRECTORY", ".git/objects"),
                ("GIT_NAMESPACE", "elsewhere"),
            ],
            None,
        ),
    ];
    for (tag, selectors, unfit) in cases {
        let cycle = triage_ticket(tag);
        let repo = cycle.repo();
        let other = cycle.root.join("other");
        let remote = cycle.root.join("remote.git");
        git(
            &cycle.root,
            &["clone", "--quiet", remote.to_str().unwrap(), "other"],
        );
        let head = merge_on_remote(&cycle, "README.md", "merged\n");
        match tag {
            // The file is untracked here, and tracked in the other clone.
            "checkout-git-dir" => {
                git(&repo, &["rm", "--quiet", "--cached", "README.md"]);
                git(&repo, &["commit", "--quiet", "-m", "untrack"]);
            }
            // A staged change the other clone's index does not hold.
            "checkout-git-index" => {
                write(&repo, "staged.txt", "staged\n");
                git(&repo, &["add", "staged.txt"]);
            }
            _ => {}
        }
        let before = snapshot(&repo);
        let others = snapshot(&other);
        let id = cycle.open_item(TRIAGE)["id"].as_str().unwrap().to_string();
        let mut command = cycle.command(Some(TRIAGE), &["queue", "claim", &id]);
        for (name, below) in selectors {
            command.env(name, other.join(below));
        }
        assert!(command.output().unwrap().status.success(), "{tag}");
        assert_eq!(snapshot(&other), others, "{tag}");
        let packet = packet_of(&cycle);
        match unfit {
            Some(reason) => {
                assert_eq!(snapshot(&repo), before, "{tag}");
                assert!(packet.contains(reason), "{tag}: {packet}");
                assert!(packet.contains(&head), "{tag}: {packet}");
            }
            None => {
                assert_eq!(git(&repo, &["rev-parse", "HEAD"]), head, "{tag}");
                assert!(!packet.contains(NOTE), "{tag}: {packet}");
            }
        }
    }
}

/// `SHELL` for a test that serves a hub: the hub checks this computer, which
/// must not run the host's tools. tmux runs everything else through it too.
fn quiet_shell(root: &Path) -> PathBuf {
    let path = root.join("quiet-shell");
    if !path.exists() {
        fs::write(
            &path,
            "#!/bin/sh\n[ \"$2\" = 'exec sh -s' ] || exec /bin/sh \"$@\"\ncat >/dev/null\n\
             echo '@factory@ end'\n",
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    path
}

/// A finished result of `phase` for T-1.
fn result(phase: &str, state: &str, next: &str) -> Value {
    json!({"ticket": "t-1", "phase": phase, "status": state, "next": next})
}

fn human_items(cycle: &Cycle) -> usize {
    cycle
        .json(None, &["queue", "list"])
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["destination"] == "human@demo")
        .count()
}

#[test]
fn a_result_the_router_cannot_follow_is_refused_and_corrected_in_the_same_run() {
    let cycle = Cycle::new("refused", json!({"commands": {"test": "true"}}));
    to_build(&cycle, "Export");
    let seat = "delivery-build@demo";
    let (_, id, run) = cycle.claim(seat);
    // `next` and `summary` swapped.
    cycle.push_ticket(seat, |work| {
        write(work, "src/a.rs", "pub fn a() {}\n");
        let mut value = result("build", "pass", "Export is built\u{1b}[2J");
        value["summary"] = json!("verify");
        status(work, value);
    });
    let before = cycle.records();

    let said = cycle.refused(seat, &id, &run);

    for part in [
        "`next`",
        "Export is built",
        "`verify`",
        "`human`",
        "push",
        "t-1",
    ] {
        assert!(said.contains(part), "{part} missing: {said}");
    }
    assert!(!said.contains('\u{1b}'), "{said}");
    assert!(cycle.records() == before, "a refusal wrote something");
    cycle.ok(Some(seat), &["heartbeat", "--run", &run]);

    cycle.push_ticket(seat, |work| status(work, result("build", "pass", "verify")));
    cycle.ok(Some(seat), &["queue", "complete", &id, "--run", &run]);
    assert_eq!(queued_phase(&cycle.tick()), ["queued:verify"]);
    assert_eq!(human_items(&cycle), 0);

    // A judge: nothing is recorded until its result is accepted.
    let judge = "assurance-verify@demo";
    let (_, id, run) = cycle.claim(judge);
    cycle.push_ticket(judge, |work| {
        status(work, result("verify", "passed", "review"));
    });
    let before = cycle.records();
    let said = cycle.refused(judge, &id, &run);
    for part in ["`status`", "passed", "`pass`", "`fail`", "`blocked`"] {
        assert!(said.contains(part), "{part} missing: {said}");
    }
    assert!(cycle.records() == before, "a refusal wrote something");
    cycle.push_ticket(judge, |work| {
        status(work, result("verify", "pass", "review"));
    });
    cycle.ok(Some(judge), &["queue", "complete", &id, "--run", &run]);
    assert_eq!(queued_phase(&cycle.tick()), ["queued:review"]);
    assert_eq!(human_items(&cycle), 0);
}

#[test]
fn a_triage_result_the_router_cannot_follow_is_refused() {
    let cycle = Cycle::new("refused-triage", json!({"commands": {"test": "true"}}));
    let repo = cycle.repo().display().to_string();
    cycle.ok(None, &["add", "Export", "--repo", &repo]);
    let seat = "intake-triage@demo";
    let (_, id, run) = cycle.claim(seat);
    cycle.ok(
        Some(seat),
        &["--run", &run, "ticket", "state", "T-1", "ready-for-agent"],
    );
    cycle.push_ticket(seat, |work| {
        status(work, result("triage", "fail", "define"))
    });

    let said = cycle.refused(seat, &id, &run);
    assert!(said.contains("allowed: `human`."), "{said}");

    cycle.push_ticket(seat, |work| {
        status(work, result("triage", "pass", "define"))
    });
    cycle.ok(Some(seat), &["queue", "complete", &id, "--run", &run]);
    assert_eq!(queued_phase(&cycle.tick()), ["queued:define"]);
}

/// Put the factory's records back to `saved`, so one claim serves many cases.
fn restore(cycle: &Cycle, saved: &std::collections::BTreeMap<PathBuf, Vec<u8>>) {
    for path in cycle.records().keys() {
        if !saved.contains_key(path) {
            fs::remove_file(path).unwrap();
        }
    }
    for (path, bytes) in saved {
        fs::write(path, bytes).unwrap();
    }
}

#[test]
fn completion_is_as_before_for_everything_else() {
    let cycle = Cycle::new("accepted", json!({"commands": {"test": "true"}}));
    to_build(&cycle, "Export");
    let seat = "delivery-build@demo";
    let (_, id, run) = cycle.claim(seat);
    let claimed = cycle.records();
    let complete = ["queue", "complete", id.as_str(), "--run", run.as_str()];
    let push = |value: Value| cycle.push_ticket(seat, |work| status(work, value));
    let accepted = |case: &str| {
        let output = cycle.run(Some(seat), &complete);
        assert!(
            output.status.success(),
            "{case}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(cycle.item_status(&id), "done", "{case}");
        restore(&cycle, &claimed);
    };

    // What the branch still holds of the phase before.
    accepted("another phase");
    push(result("build", "blocked", "anywhere"));
    accepted("blocked");
    push(result("build", "running", "anywhere"));
    accepted("running");
    push(result("build", "pass", "human"));
    accepted("to a person");
    push(result("build", "fail", ""));
    accepted("a default next");
    push(result(" Build ", " PASS ", " Verify "));
    accepted("case and spaces");
    let mut other = result("build", "pass", "ship");
    other["ticket"] = json!("t-2");
    push(other);
    accepted("another ticket");
    cycle.push_ticket(seat, |work| {
        write(work, "docs/sdlc/t-1/status.json", "not JSON");
    });
    accepted("not JSON");
    cycle.push_ticket(seat, |work| {
        fs::remove_file(work.join("docs/sdlc/t-1/status.json")).unwrap();
    });
    accepted("no status");

    // A result that is refused, to a seat that holds the run.
    push(result("build", "pass", "ship"));
    cycle.refused(seat, &id, &run);
    // A status that names no ticket is checked as this one's.
    let mut unnamed = result("build", "pass", "ship");
    unnamed["ticket"] = json!("");
    push(unnamed);
    cycle.refused(seat, &id, &run);

    // A run that was taken back hears that, not what the status holds.
    let said = cycle.refused(seat, &id, "q-0000-r9");
    assert!(said.contains("taken back"), "{said}");
    assert!(!said.contains("`next`"), "{said}");

    // A person, named or not.
    cycle.ok(None, &["queue", "complete", &id]);
    restore(&cycle, &claimed);
    cycle.ok(None, &["queue", "complete", &id, "--actor", "operator"]);
    restore(&cycle, &claimed);

    // Other ways to close or move the item.
    for other in [
        &["queue", "fail"][..],
        &["queue", "block", "--reason", "stuck", "--on", "human"],
        &["queue", "handoff", "--to", "human"],
    ] {
        let mut args = other.to_vec();
        args.insert(2, &id);
        args.extend_from_slice(&["--run", &run]);
        cycle.ok(Some(seat), &args);
        restore(&cycle, &claimed);
    }

    // Work that routes nothing.
    let made = cycle.json(
        None,
        &[
            "queue",
            "create",
            "--destination",
            seat,
            "--ticket",
            "T-1",
            "--phase",
            "build",
            "--summary",
            "by hand",
        ],
    );
    let made = made["id"].as_str().unwrap();
    let taken = cycle.json(Some(seat), &["queue", "claim", made, "--by", seat]);
    cycle.ok(
        Some(seat),
        &[
            "queue",
            "complete",
            made,
            "--run",
            taken["run"].as_str().unwrap(),
        ],
    );
    restore(&cycle, &claimed);

    // A remote that cannot be read.
    fs::rename(
        cycle.root.join("remote.git"),
        cycle.root.join("remote.away"),
    )
    .unwrap();
    accepted("unreadable remote");
}

#[test]
fn a_judge_still_needs_a_readable_branch() {
    let cycle = Cycle::new("unreadable-judge", json!({"commands": {"test": "true"}}));
    to_build(&cycle, "Export");
    build(&cycle, |work| write(work, "src/a.rs", "pub fn a() {}\n"));
    assert_eq!(queued_phase(&cycle.tick()), ["queued:verify"]);
    let judge = "assurance-verify@demo";
    let (_, id, run) = cycle.claim(judge);
    fs::rename(
        cycle.root.join("remote.git"),
        cycle.root.join("remote.away"),
    )
    .unwrap();
    let said = cycle.refused(judge, &id, &run);
    assert!(said.contains("could not read the pushed"), "{said}");
}

#[test]
fn a_status_the_router_set_aside_does_not_hold_a_triage_run() {
    let cycle = Cycle::new("refused-void", json!({"commands": {"test": "true"}}));
    let path = cycle.repo().display().to_string();
    cycle.ok(
        Some("delivery-build@demo"),
        &["add", "Proposed", "--repo", &path],
    );
    // The branch already held this before the factory worked on the ticket.
    cycle.push_ticket("earlier", |work| {
        status(work, result("triage", "pass", "ship"));
    });
    let approve = json!({"project": "demo", "ticket": "T-1", "to": "approve"});
    let (code, answer) = cycle.act(None, "ticket", &approve);
    assert_eq!(code, 0, "{answer}");
    cycle.tick();
    let seat = "intake-triage@demo";
    let (_, id, run) = cycle.claim(seat);
    cycle.ok(Some(seat), &["queue", "complete", &id, "--run", &run]);
}

/// The router sets these texts aside when they were on the branch already; a
/// run that pushes one itself has made a result, which is checked.
#[test]
fn a_fresh_triage_result_is_checked_where_the_router_would_set_it_aside() {
    // An approved proposal, which no delivery phase has run on yet, and a
    // result that asks a person once triage has made the ticket ready.
    for (name, adder, bad, field, allowed) in [
        (
            "fresh-proposal",
            Some("delivery-build@demo"),
            result("triage", "pass", "ship"),
            "`next`",
            "allowed: `define`, `human`.",
        ),
        (
            "fresh-asked",
            None,
            result("triage", "unknown", "human"),
            "`status`",
            "allowed: `pass`, `fail`, `blocked`.",
        ),
    ] {
        let cycle = Cycle::new(name, json!({"commands": {"test": "true"}}));
        let repo = cycle.repo().display().to_string();
        cycle.ok(adder, &["add", "Export", "--repo", &repo]);
        if adder.is_some() {
            let approve = json!({"project": "demo", "ticket": "T-1", "to": "approve"});
            let (code, answer) = cycle.act(None, "ticket", &approve);
            assert_eq!(code, 0, "{answer}");
            cycle.tick();
        }
        let seat = "intake-triage@demo";
        let (_, id, run) = cycle.claim(seat);
        cycle.ok(
            Some(seat),
            &["--run", &run, "ticket", "state", "T-1", "ready-for-agent"],
        );
        cycle.push_ticket(seat, |work| status(work, bad));
        // The router may look while the run is still open.
        cycle.tick();
        let before = cycle.records();

        let said = cycle.refused(seat, &id, &run);

        assert!(said.contains(field), "{name}: {said}");
        assert!(said.contains(allowed), "{name}: {said}");
        assert!(
            cycle.records() == before,
            "{name}: a refusal wrote something"
        );
        cycle.ok(Some(seat), &["heartbeat", "--run", &run]);
        cycle.push_ticket(seat, |work| {
            status(work, result("triage", "pass", "define"));
        });
        cycle.ok(Some(seat), &["queue", "complete", &id, "--run", &run]);
        assert_eq!(cycle.item_status(&id), "done", "{name}");
        cycle.tick();
        assert_eq!(cycle.open_item("delivery-define@demo")["phase"], "define");
        assert_eq!(human_items(&cycle), 0, "{name}");
    }
}

const DEFINE: &str = "delivery-define@demo";
const KINDS: [(bool, &str); 2] = [(false, "plain"), (true, "proposal")];
const ASKS: [(&str, &str); 3] = [("pass", "human"), ("blocked", "human"), ("blocked", "")];

/// T-1 with its triage item queued: filed by a person, or by an agent and
/// approved. `before` is on its branch already.
fn fresh_ticket(tag: &str, proposal: bool, before: Option<&dyn Fn(&Path)>) -> Cycle {
    let policy = json!({"commands": {"test": "true"}, "protected_paths": ["ci/"]});
    let cycle = Cycle::new(tag, policy);
    let repo = cycle.repo().display().to_string();
    let adder = proposal.then_some("delivery-build@demo");
    cycle.ok(adder, &["add", "Export", "--repo", &repo]);
    if let Some(before) = before {
        cycle.push_ticket("earlier", before);
    }
    if proposal {
        cycle.ok(None, &["ticket", "state", "T-1", "needs-triage"]);
        assert_eq!(queued_phase(&cycle.tick()), ["queued:triage"]);
    }
    cycle
}

/// The triage run sets `ready-for-agent`.
fn set_ready(cycle: &Cycle, run: &str) {
    let state = ["--run", run, "ticket", "state", "T-1", "ready-for-agent"];
    cycle.ok(Some(TRIAGE), &state);
}

fn push_result(cycle: &Cycle, value: Value) {
    cycle.push_ticket("result", |work| status(work, value));
}

fn complete(cycle: &Cycle, seat: Option<&str>, id: &str, run: &str) {
    let mut args = vec!["queue", "complete", id];
    if seat.is_some() {
        args.extend_from_slice(&["--run", run]);
    }
    cycle.ok(seat, &args);
}

/// The set-aside mark for what the branch holds, as the version before the
/// router told a run's own result from old text wrote it.
fn mark_set_aside(cycle: &Cycle) {
    let work = cycle.work();
    git(&work, &["fetch", "--quiet", "origin"]);
    let raw = Command::new("git")
        .arg("-C")
        .arg(&work)
        .args(["show", "origin/t-1:docs/sdlc/t-1/status.json"])
        .output()
        .unwrap()
        .stdout;
    let raw = String::from_utf8(raw).unwrap();
    let file = cycle.home().join("instances/demo/tickets/t-1.json");
    let mut ticket: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    ticket["void_status"] = json!(sdlc_factory::util::hash_str(&raw));
    fs::write(&file, ticket.to_string()).unwrap();
}

/// Where T-1's open items go, sorted.
fn open_items(cycle: &Cycle) -> Vec<String> {
    let items = cycle.json(None, &["queue", "list"]);
    let mut open: Vec<String> = items
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| {
            item["ticket"] == "t-1"
                && matches!(
                    item["status"].as_str(),
                    Some("queued" | "claimed" | "blocked")
                )
        })
        .map(|item| item["destination"].as_str().unwrap().to_string())
        .collect();
    open.sort();
    open
}

/// After one tick exactly `seat`'s item is open, and `factory route` names
/// the same step.
fn dispatches(cycle: &Cycle, case: &str, seat: &str) {
    cycle.tick();
    assert_eq!(open_items(cycle), [seat], "{case}");
    let step = match seat {
        "human@demo" => "human: ",
        DEFINE => "define (",
        TRIAGE => "triage (",
        other => panic!("{other}"),
    };
    let route = routed(cycle);
    assert!(route.starts_with(step), "{case}: {route}");
}

/// `dispatches`, and three more ticks change nothing.
fn settles_on(cycle: &Cycle, case: &str, seat: &str) {
    dispatches(cycle, case, seat);
    let id = cycle.open_item(seat)["id"].clone();
    for _ in 0..3 {
        cycle.tick();
    }
    assert_eq!(open_items(cycle), [seat], "{case}, later");
    assert_eq!(cycle.open_item(seat)["id"], id, "{case}, later");
}

#[test]
fn fresh_ask_reaches_a_person() {
    for (proposal, kind) in KINDS {
        let cycle = fresh_ticket(&format!("fresh-ask-{kind}"), proposal, None);
        let (id, run) = claim(&cycle, TRIAGE);
        let claimed = cycle.records();
        for (state, next) in ASKS {
            // The order of state and push, and whether the router looked in
            // between, before the run completed, or as the earlier version.
            for order in [
                "ready, push",
                "push, ready",
                "ready, push, tick",
                "push, tick, ready, tick",
                "ready, push, mark",
            ] {
                let case = format!("{kind}: {state} -> '{next}', {order}");
                for step in order.split(", ") {
                    match step {
                        "ready" => set_ready(&cycle, &run),
                        "push" => push_result(&cycle, result("triage", state, next)),
                        "tick" => drop(cycle.tick()),
                        "mark" => mark_set_aside(&cycle),
                        other => panic!("{other}"),
                    }
                }
                complete(&cycle, Some(TRIAGE), &id, &run);
                dispatches(&cycle, &case, "human@demo");
                restore(&cycle, &claimed);
            }
        }
    }
}

#[test]
fn fresh_ask_set_aside_by_the_earlier_version_is_asked_after_the_update() {
    for (proposal, kind) in KINDS {
        let cycle = fresh_ticket(&format!("fresh-ask-update-{kind}"), proposal, None);
        let (id, run) = claim(&cycle, TRIAGE);
        set_ready(&cycle, &run);
        // What the earlier version left: define queued beside a lost ask.
        complete(&cycle, Some(TRIAGE), &id, &run);
        cycle.tick();
        assert_eq!(open_items(&cycle), [DEFINE], "{kind}");
        let left = cycle.records();
        // Once define started, it is left alone.
        claim(&cycle, DEFINE);
        push_result(&cycle, result("triage", "blocked", "human"));
        mark_set_aside(&cycle);
        settles_on(&cycle, &format!("{kind}, started"), DEFINE);
        restore(&cycle, &left);
        mark_set_aside(&cycle);
        settles_on(&cycle, kind, "human@demo");
    }
}

#[test]
fn fresh_ask_can_be_corrected_while_its_run_is_open() {
    for (proposal, kind) in KINDS {
        let cycle = fresh_ticket(&format!("fresh-ask-open-{kind}"), proposal, None);
        let (id, run) = claim(&cycle, TRIAGE);
        set_ready(&cycle, &run);
        for (state, next) in ASKS {
            push_result(&cycle, result("triage", state, next));
            for _ in 0..2 {
                cycle.tick();
                assert_eq!(open_items(&cycle), [TRIAGE], "{kind}: {state} '{next}'");
            }
            let route = routed(&cycle);
            assert!(route.starts_with("waiting: "), "{kind}: {route}");
        }
        push_result(&cycle, result("triage", "pass", "define"));
        complete(&cycle, Some(TRIAGE), &id, &run);
        settles_on(&cycle, kind, DEFINE);
        assert_eq!(human_items(&cycle), 0, "{kind}");
        claim(&cycle, DEFINE);
    }
}

#[test]
fn fresh_ask_after_a_reply_is_a_new_question() {
    for (proposal, kind) in KINDS {
        let cycle = fresh_ticket(&format!("fresh-ask-reply-{kind}"), proposal, None);
        let (id, run) = claim(&cycle, TRIAGE);
        set_ready(&cycle, &run);
        push_result(&cycle, result("triage", "blocked", "human"));
        complete(&cycle, Some(TRIAGE), &id, &run);
        settles_on(&cycle, kind, "human@demo");

        cycle.ok(None, &["answer", "T-1", "the reply"]);
        settles_on(&cycle, kind, TRIAGE);
        assert!(packet_of(&cycle).contains("001.md"), "{kind}");
        let (id, run) = claim(&cycle, TRIAGE);
        let claimed = cycle.records();

        // The old ask stops routing when this run makes the ticket ready
        // without pushing another status.
        set_ready(&cycle, &run);
        complete(&cycle, Some(TRIAGE), &id, &run);
        settles_on(&cycle, &format!("{kind}: settled by a later run"), DEFINE);
        assert!(directive(&cycle, DEFINE).contains("define is due"));
        claim(&cycle, DEFINE);
        restore(&cycle, &claimed);

        for (state, next, seat) in [
            ("blocked", "human", "human@demo"),
            ("pass", "human", "human@demo"),
            ("pass", "define", DEFINE),
        ] {
            set_ready(&cycle, &run);
            let mut value = result("triage", state, next);
            value["answers_consumed"] = json!(1);
            push_result(&cycle, value);
            complete(&cycle, Some(TRIAGE), &id, &run);
            settles_on(&cycle, &format!("{kind}: {state} {next}"), seat);
            restore(&cycle, &claimed);
        }
    }
}

#[test]
fn fresh_ask_is_settled_by_a_person_or_a_reply_its_run_did_not_hold() {
    for (proposal, kind) in KINDS {
        let cycle = fresh_ticket(&format!("fresh-ask-settled-{kind}"), proposal, None);
        let (id, run) = claim(&cycle, TRIAGE);
        let claimed = cycle.records();
        for (state, next) in ASKS {
            // A person makes it ready after the run, before or after the
            // router asked.
            for asked in [false, true] {
                let case = format!("{kind}: {state} '{next}', asked {asked}");
                push_result(&cycle, result("triage", state, next));
                complete(&cycle, Some(TRIAGE), &id, &run);
                if asked {
                    dispatches(&cycle, &case, "human@demo");
                }
                cycle.ok(None, &["ticket", "state", "T-1", "ready-for-agent"]);
                for _ in 0..4 {
                    cycle.tick();
                    cycle.open_item(DEFINE);
                }
                assert_eq!(open_items(&cycle).len(), 1 + usize::from(asked), "{case}");
                claim(&cycle, DEFINE);
                restore(&cycle, &claimed);
            }
        }
        // A reply comes while the run works, and the run moves on.
        push_result(&cycle, result("triage", "blocked", "human"));
        cycle.ok(None, &["answer", "T-1", "the reply"]);
        set_ready(&cycle, &run);
        complete(&cycle, Some(TRIAGE), &id, &run);
        settles_on(&cycle, &format!("{kind}: reply"), DEFINE);
        let packet = cycle.open_item(DEFINE)["body_file"].clone();
        let packet = fs::read_to_string(packet.as_str().unwrap()).unwrap();
        assert!(packet.contains("001.md"), "{packet}");
        claim(&cycle, DEFINE);
    }
}

/// A person who sends an approved proposal back to triage after a run ended
/// on `value` gets a new triage run, not the step of the old result.
fn sent_back_is_triaged_again(tag: &str, value: Value) {
    let cycle = fresh_ticket(tag, true, None);
    let (id, run) = claim(&cycle, TRIAGE);
    set_ready(&cycle, &run);
    push_result(&cycle, value);
    complete(&cycle, Some(TRIAGE), &id, &run);
    // The run ended a while ago: event times have whole seconds.
    let file = cycle.home().join(format!("instances/demo/runs/{run}.json"));
    let mut record: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    record["started_at"] = json!("2026-01-01T00:00:00Z");
    record["ended_at"] = json!("2026-01-01T00:00:01Z");
    fs::write(&file, record.to_string()).unwrap();
    let ended = cycle.records();
    for (ticked, declined) in [(false, false), (true, false), (false, true), (true, true)] {
        let case = format!("{tag}: ticked {ticked}, declined {declined}");
        if ticked {
            cycle.tick();
        }
        if declined {
            cycle.ok(None, &["ticket", "state", "T-1", "wontfix"]);
        }
        cycle.ok(None, &["ticket", "state", "T-1", "needs-triage"]);
        // A step queued before is still listed, but nobody can start it.
        let no_define = || {
            let items = cycle.json(None, &["queue", "list", "--status", "queued"]);
            for item in items.as_array().unwrap() {
                if item["destination"] == DEFINE {
                    let claim = ["queue", "claim", item["id"].as_str().unwrap()];
                    let output = cycle.run(Some(DEFINE), &claim);
                    assert!(!output.status.success(), "{case}: define started");
                }
            }
        };
        for _ in 0..4 {
            cycle.tick();
            let open = open_items(&cycle);
            let triage = open.iter().filter(|to| *to == TRIAGE).count();
            assert_eq!(triage, 1, "{case}: {open:?}");
            no_define();
        }
        assert!(routed(&cycle).starts_with("triage ("), "{case}");
        // The old result stays set aside while the new run works, and after
        // it made the ticket ready without another.
        let (id, run) = claim(&cycle, TRIAGE);
        cycle.tick();
        no_define();
        set_ready(&cycle, &run);
        complete(&cycle, Some(TRIAGE), &id, &run);
        cycle.tick();
        assert!(directive(&cycle, DEFINE).contains("define is due"));
        restore(&cycle, &ended);
    }
}

#[test]
fn fresh_ask_on_a_proposal_sent_back_is_triaged_again() {
    sent_back_is_triaged_again("back-ask", result("triage", "blocked", "human"));
}

#[test]
fn fresh_result_starts_define_once() {
    let cycle = fresh_ticket("fresh-pass-plain", false, None);
    let (id, run) = claim(&cycle, TRIAGE);
    push_result(&cycle, result("triage", "pass", "define"));
    complete(&cycle, Some(TRIAGE), &id, &run);
    settles_on(&cycle, "plain", DEFINE);

    let cycle = fresh_ticket("fresh-pass-proposal", true, None);
    let (id, run) = claim(&cycle, TRIAGE);
    let claimed = cycle.records();
    // `mark`: as the version before the fix left it.
    for order in [
        "push",
        "ready, push",
        "push, tick",
        "ready, push, tick",
        "push, mark",
    ] {
        for step in order.split(", ") {
            match step {
                "ready" => set_ready(&cycle, &run),
                "push" => push_result(&cycle, result("triage", "pass", "define")),
                "tick" => {
                    cycle.tick();
                    assert_eq!(open_items(&cycle), [TRIAGE], "{order}");
                }
                "mark" => mark_set_aside(&cycle),
                other => panic!("{other}"),
            }
        }
        complete(&cycle, Some(TRIAGE), &id, &run);
        settles_on(&cycle, order, DEFINE);
        let item = cycle.open_item(DEFINE);
        let packet = fs::read_to_string(item["body_file"].as_str().unwrap()).unwrap();
        assert!(!packet.contains("Factory route:"), "{order}: {packet}");
        claim(&cycle, DEFINE);
        // The mark does not come back with the later run.
        dispatches(&cycle, order, DEFINE);
        restore(&cycle, &claimed);
    }
}

/// A result nobody can follow goes to a person, on an approved proposal as
/// on any other ticket.
#[test]
fn fresh_result_the_router_cannot_follow_goes_to_a_person() {
    let mut asked = Vec::new();
    for (proposal, kind) in KINDS {
        let cycle = fresh_ticket(&format!("fresh-bad-{kind}"), proposal, None);
        let (id, run) = claim(&cycle, TRIAGE);
        let claimed = cycle.records();
        let mut reasons = Vec::new();
        for text in [
            result("triage", "fail", "").to_string(),
            result("triage", "unknown", "define").to_string(),
            result("triage", "pass", "ship").to_string(),
            result("build", "pass", "verify").to_string(),
            "{ not json".to_string(),
        ] {
            for order in ["push", "ready, push, tick", "ready, push, mark"] {
                // The earlier version set these aside only on a proposal.
                if order.ends_with("mark") && !proposal {
                    continue;
                }
                let case = format!("{kind}: {text}, {order}");
                for step in order.split(", ") {
                    match step {
                        "ready" => set_ready(&cycle, &run),
                        "push" => cycle.push_ticket("result", |work| {
                            write(work, "docs/sdlc/t-1/status.json", &text);
                        }),
                        "tick" => drop(cycle.tick()),
                        "mark" => mark_set_aside(&cycle),
                        other => panic!("{other}"),
                    }
                }
                // The completion check refuses the agent some of these.
                complete(&cycle, None, &id, &run);
                dispatches(&cycle, &case, "human@demo");
                if order == "push" {
                    settles_on(&cycle, &case, "human@demo");
                    reasons.push(routed(&cycle));
                }
                restore(&cycle, &claimed);
            }
        }
        asked.push(reasons);
    }
    assert_eq!(asked[0], asked[1]);
}

/// What a proposal's branch changed before triage is not triage's work: a
/// person accepts it before define builds on it.
#[test]
fn fresh_result_does_not_hide_what_a_proposals_branch_changed_before() {
    for (name, path) in [
        ("code", "src/a.rs"),
        ("protected", "ci/run.sh"),
        ("artifacts", "docs/sdlc/t-2/spec.md"),
    ] {
        let before = |work: &Path| write(work, path, "before\n");
        let cycle = fresh_ticket(&format!("fresh-lane-{name}"), true, Some(&before));
        let (id, run) = claim(&cycle, TRIAGE);
        let claimed = cycle.records();
        for ready in [false, true] {
            let case = format!("{name}, ready {ready}");
            if ready {
                set_ready(&cycle, &run);
            }
            push_result(&cycle, result("triage", "pass", "define"));
            complete(&cycle, Some(TRIAGE), &id, &run);
            settles_on(&cycle, &case, "human@demo");
            let route = routed(&cycle);
            assert!(route.contains(path), "{case}: {route}");
            assert!(!route.contains("no status.json"), "{case}: {route}");
            cycle.ok(None, &["answer", "T-1", "fine"]);
            settles_on(&cycle, &case, DEFINE);
            claim(&cycle, DEFINE);
            restore(&cycle, &claimed);
        }
        // Nor does a result of another phase, whose block an answer resumes.
        push_result(&cycle, result("build", "blocked", "human"));
        complete(&cycle, Some(TRIAGE), &id, &run);
        settles_on(&cycle, name, "human@demo");
        cycle.ok(None, &["answer", "T-1", "go on"]);
        settles_on(&cycle, name, "human@demo");
        assert!(routed(&cycle).contains(path), "{name}");
    }
}

#[test]
fn fresh_result_is_not_what_a_proposals_branch_held_before() {
    let old = [
        result("triage", "pass", "ship"),
        result("triage", "pass", "define"),
        result("build", "running", ""),
    ];
    for (number, value) in old.into_iter().enumerate() {
        let before = |work: &Path| status(work, value.clone());
        let cycle = fresh_ticket(&format!("fresh-old-{number}"), true, Some(&before));
        let (id, run) = claim(&cycle, TRIAGE);
        set_ready(&cycle, &run);
        complete(&cycle, Some(TRIAGE), &id, &run);
        settles_on(&cycle, &value.to_string(), DEFINE);
        assert!(directive(&cycle, DEFINE).contains("define is due"));
        claim(&cycle, DEFINE);
    }
}

#[test]
fn fresh_ask_is_not_what_a_proposals_branch_held_before() {
    let check = |state: &str, next: &str| {
        let case = format!("{state} -> '{next}'");
        let before = |work: &Path| status(work, result("triage", state, next));
        // Approval queues triage, not the old question.
        let cycle = fresh_ticket(&format!("fresh-old-{state}-{next}"), true, Some(&before));
        settles_on(&cycle, &case, TRIAGE);
        let (id, run) = claim(&cycle, TRIAGE);
        cycle.tick();
        assert_eq!(open_items(&cycle), [TRIAGE], "{case}, open");
        // The run leaves the old question where it is.
        set_ready(&cycle, &run);
        complete(&cycle, Some(TRIAGE), &id, &run);
        settles_on(&cycle, &case, DEFINE);
        assert!(directive(&cycle, DEFINE).contains("define is due"));
        assert_eq!(human_items(&cycle), 0, "{case}");
        claim(&cycle, DEFINE);
    };
    // Each case has a repository and a home of its own.
    std::thread::scope(|scope| {
        for (state, next) in ASKS {
            scope.spawn(move || check(state, next));
        }
    });
}

#[test]
fn fresh_ask_on_a_branch_that_held_an_older_one_reaches_a_person() {
    let before = |work: &Path| status(work, result("triage", "blocked", "human"));
    let cycle = fresh_ticket("fresh-old-ask-own", true, Some(&before));
    let (id, run) = claim(&cycle, TRIAGE);
    let mut own = result("triage", "blocked", "human");
    own["summary"] = json!("another question");
    push_result(&cycle, own);
    complete(&cycle, Some(TRIAGE), &id, &run);
    settles_on(&cycle, "its own", "human@demo");
    cycle.ok(None, &["answer", "T-1", "the reply"]);
    dispatches(&cycle, "answered", TRIAGE);
    // It stays the ticket's question after a second run that pushed nothing.
    let (id, run) = claim(&cycle, TRIAGE);
    complete(&cycle, Some(TRIAGE), &id, &run);
    let route = routed(&cycle);
    assert!(route.contains("for blocked triage"), "{route}");
}

#[test]
fn fresh_result_of_a_proposal_sent_back_is_triaged_again() {
    sent_back_is_triaged_again("back-pass", result("triage", "pass", "define"));
}

#[test]
fn fresh_result_is_not_a_run_that_only_started() {
    let cycle = fresh_ticket("fresh-running", true, None);
    let (id, run) = claim(&cycle, TRIAGE);
    push_result(&cycle, result("triage", " Running ", ""));
    cycle.tick();
    complete(&cycle, Some(TRIAGE), &id, &run);
    settles_on(&cycle, "running", TRIAGE);
    assert_eq!(human_items(&cycle), 0);
}

/// The triage packet that is queued for T-1.
fn triage_packet(cycle: &Cycle) -> String {
    let item = cycle.open_item(TRIAGE);
    fs::read_to_string(item["body_file"].as_str().unwrap()).unwrap()
}

/// The reply to a question goes to triage, whatever state the run that asked
/// had set, unless that run made the ticket ready when the reply was there.
#[test]
fn fresh_ask_answered_after_the_ticket_was_made_ready_is_triaged_again() {
    let check = |proposal: bool, kind: &str| {
        let cycle = fresh_ticket(&format!("fresh-ask-late-{kind}"), proposal, None);
        let (id, run) = claim(&cycle, TRIAGE);
        let claimed = cycle.records();
        for (state, next, order) in [
            (
                "pass",
                "human",
                "push, tick, ready, tick, done, tick, answer",
            ),
            ("blocked", "human", "push, tick, ready, done, tick, answer"),
            ("blocked", "", "push, tick, ready, done, answer"),
            ("pass", "human", "ready, push, done, answer"),
            ("blocked", "human", "push, ready, answer, done"),
        ] {
            let case = format!("{kind}: {state} -> '{next}', {order}");
            for step in order.split(", ") {
                match step {
                    "ready" => set_ready(&cycle, &run),
                    "push" => push_result(&cycle, result("triage", state, next)),
                    "tick" => drop(cycle.tick()),
                    "done" => complete(&cycle, Some(TRIAGE), &id, &run),
                    "answer" => drop(cycle.ok(None, &["answer", "T-1", "the reply"])),
                    other => panic!("{other}"),
                }
            }
            dispatches(&cycle, &case, TRIAGE);
            assert!(triage_packet(&cycle).contains("001.md"), "{case}");
            // The reply stays triage's while the second run works, and when
            // it ends without a result.
            let (id, run) = claim(&cycle, TRIAGE);
            cycle.tick();
            assert_eq!(open_items(&cycle), [TRIAGE], "{case}, second run");
            let working = cycle.records();
            complete(&cycle, Some(TRIAGE), &id, &run);
            cycle.tick();
            assert!(routed(&cycle).starts_with("triage ("), "{case}, no result");
            restore(&cycle, &working);
            let mut value = result("triage", "pass", "define");
            value["answers_consumed"] = json!(1);
            push_result(&cycle, value);
            complete(&cycle, Some(TRIAGE), &id, &run);
            dispatches(&cycle, &case, DEFINE);
            claim(&cycle, DEFINE);
            restore(&cycle, &claimed);
        }
    };
    std::thread::scope(|scope| {
        for (proposal, kind) in KINDS {
            scope.spawn(move || check(proposal, kind));
        }
    });
}

/// The earlier version set a proposal's result aside and queued triage again.
/// That item cannot start once the result is followed; one that started stays.
#[test]
fn fresh_result_retires_the_triage_item_the_earlier_version_queued() {
    let cycle = fresh_ticket("fresh-retry", true, None);
    let (id, run) = claim(&cycle, TRIAGE);
    complete(&cycle, Some(TRIAGE), &id, &run);
    cycle.ok(None, &["advance", "T-1", "--force"]);
    let retry = cycle.open_item(TRIAGE)["id"].as_str().unwrap().to_string();
    assert_ne!(retry, id);
    let queued = cycle.records();

    // A retry the earlier version started on that result goes on.
    let (id, run) = claim(&cycle, TRIAGE);
    push_result(&cycle, result("triage", "pass", "define"));
    mark_set_aside(&cycle);
    let file = cycle.home().join(format!("instances/demo/runs/{run}.json"));
    let mut record: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    record["start_sha"] = json!(git(&cycle.work(), &["rev-parse", "origin/t-1"]).trim());
    fs::write(&file, record.to_string()).unwrap();
    cycle.tick();
    assert_eq!(open_items(&cycle), [TRIAGE]);
    assert_eq!(cycle.item_status(&id), "claimed");
    let mut value = result("triage", "pass", "define");
    value["summary"] = json!("sorted again");
    push_result(&cycle, value);
    complete(&cycle, Some(TRIAGE), &id, &run);
    settles_on(&cycle, "started", DEFINE);
    claim(&cycle, DEFINE);
    restore(&cycle, &queued);

    for (state, next, seat) in [("pass", "define", DEFINE), ("pass", "human", "human@demo")] {
        let case = format!("{state} {next}");
        push_result(&cycle, result("triage", state, next));
        mark_set_aside(&cycle);
        // Before the router looked, and after.
        let start = ["queue", "claim", &retry];
        let refused = cycle.run(Some(TRIAGE), &start);
        assert!(!refused.status.success(), "{case}: the retry started");
        settles_on(&cycle, &case, seat);
        assert_eq!(cycle.item_status(&retry), "done", "{case}");
        assert!(!cycle.run(Some(TRIAGE), &start).status.success(), "{case}");
        if seat == DEFINE {
            claim(&cycle, DEFINE);
        }
        restore(&cycle, &queued);
    }
}

/// `running` is no result, whatever state its run left the ticket in: triage
/// is due again, until a person says the ticket is ready.
#[test]
fn fresh_result_that_only_started_never_starts_define() {
    let cycle = fresh_ticket("fresh-started", true, None);
    let (id, run) = claim(&cycle, TRIAGE);
    let claimed = cycle.records();
    let finish = |case: &str, answers: u32| {
        settles_on(&cycle, case, TRIAGE);
        let (id, run) = claim(&cycle, TRIAGE);
        cycle.tick();
        assert_eq!(open_items(&cycle), [TRIAGE], "{case}, open");
        let mut value = result("triage", "pass", "define");
        value["answers_consumed"] = json!(answers);
        push_result(&cycle, value);
        complete(&cycle, Some(TRIAGE), &id, &run);
        settles_on(&cycle, case, DEFINE);
        claim(&cycle, DEFINE);
    };
    for order in ["ready, push, tick", "push, tick, ready"] {
        for step in order.split(", ") {
            match step {
                "ready" => set_ready(&cycle, &run),
                "push" => push_result(&cycle, result("triage", "running", "")),
                "tick" => {
                    cycle.tick();
                    assert_eq!(open_items(&cycle), [TRIAGE], "{order}");
                }
                other => panic!("{other}"),
            }
        }
        complete(&cycle, Some(TRIAGE), &id, &run);
        let ended = cycle.records();
        finish(order, 0);
        restore(&cycle, &ended);
        cycle.ok(None, &["ticket", "state", "T-1", "ready-for-agent"]);
        settles_on(&cycle, &format!("{order}, a person"), DEFINE);
        restore(&cycle, &claimed);
    }

    // A second run, after a reply: the ticket is in progress by then.
    push_result(&cycle, result("triage", "blocked", "human"));
    complete(&cycle, Some(TRIAGE), &id, &run);
    dispatches(&cycle, "asked", "human@demo");
    cycle.ok(None, &["answer", "T-1", "the reply"]);
    dispatches(&cycle, "answered", TRIAGE);
    let (id, run) = claim(&cycle, TRIAGE);
    let mut value = result("triage", "running", "");
    value["answers_consumed"] = json!(1);
    push_result(&cycle, value);
    complete(&cycle, Some(TRIAGE), &id, &run);
    dispatches(&cycle, "after a reply", TRIAGE);
    // The run that did not finish has not dealt with the reply.
    assert!(triage_packet(&cycle).contains("001.md"));
    finish("after a reply", 1);
}

// ---- merges that need a person, or do not (T-22)

/// The project's merge setting, as the page reads it.
fn merging(cycle: &Cycle) -> Value {
    let output = cycle.run(None, &["api", "/api/projects"]);
    let got: Value = serde_json::from_slice(&output.stdout).unwrap();
    got["projects"][0]["merging"].clone()
}

fn choose(cycle: &Cycle, to: &str) -> (i32, Value) {
    cycle.act(None, "merging", &json!({"project": "demo", "to": to}))
}

/// The events of one kind, whole lines.
fn events_of(cycle: &Cycle, kind: &str) -> Vec<Value> {
    fs::read_to_string(cycle.home().join("events.jsonl"))
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|event| event["event"] == kind)
        .collect()
}

#[test]
fn merging_follows_the_file_until_a_person_chooses() {
    let cycle = Cycle::new("merging-file", json!({"commands": {"test": "true"}}));
    let fetch = || git(&cycle.repo(), &["fetch", "--quiet", "origin"]);
    let file = |text: &str| {
        push_main(&cycle, "docs/sdlc/config.json", text);
        fetch();
        merging(&cycle)
    };
    // No field: the documented default.
    let now = merging(&cycle);
    assert_eq!(now["now"], "proven", "{now}");
    assert_eq!(now["by"], "file");
    assert_eq!(now["choice"], Value::Null);
    for (text, wanted, said) in [
        (r#"{"gates": {"merge": "human"}}"#, "ask", None),
        (r#"{"gates": {"merge": "auto"}}"#, "proven", None),
        (
            r#"{"gates": {"merge": "later"}}"#,
            "ask",
            Some("neither `human` nor `auto`"),
        ),
        (r#"{"gates": {"merge": 1}}"#, "ask", Some("cannot be read")),
        ("{broken", "ask", Some("cannot be read")),
    ] {
        let now = file(text);
        assert_eq!(now["now"], wanted, "{text}: {now}");
        assert_eq!(now["by"], "file", "{text}");
        match said {
            Some(said) => assert!(now["why"].as_str().unwrap().contains(said), "{now}"),
            None => assert_eq!(now["why"], Value::Null, "{text}"),
        }
    }
    let work = cycle.work();
    git(&work, &["rm", "--quiet", "docs/sdlc/config.json"]);
    git(&work, &["commit", "--quiet", "-m", "no settings"]);
    git(&work, &["push", "--quiet", "origin", "main"]);
    fetch();
    let now = merging(&cycle);
    assert_eq!(now["now"], "ask", "{now}");
    assert!(now["why"].as_str().unwrap().contains("has no docs"));

    // A person's choice wins, and nothing in the repository changes it.
    let (code, said) = choose(&cycle, "proven");
    assert_eq!(code, 0, "{said}");
    let chosen = merging(&cycle);
    assert_eq!(chosen["now"], "proven", "{chosen}");
    assert_eq!(chosen["by"], "person");
    assert!(chosen["at"].as_str().is_some());
    let human = r#"{"gates": {"merge": "human"}}"#;
    assert_eq!(file(human), chosen, "a merged edit");
    write(&cycle.repo(), "docs/sdlc/config.json", human);
    cycle.push_ticket("on a branch", |work| {
        write(work, "docs/sdlc/config.json", human)
    });
    fetch();
    assert_eq!(merging(&cycle), chosen);
    let events = events_of(&cycle, "merging-changed");
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0]["instance"], "demo");
    assert_eq!(events[0]["message"], "demo merging: proven");

    let broken = cycle.home().join("instances/demo/merging.json");
    fs::write(&broken, "{\"to\": \"always\"}").unwrap();
    let now = merging(&cycle);
    assert_eq!(now["now"], "ask", "{now}");
    assert!(now["why"].as_str().unwrap().contains("cannot be read"));
    assert_eq!(choose(&cycle, "ask").0, 0);
    assert_eq!(merging(&cycle)["why"], Value::Null);
    assert_eq!(choose(&cycle, "file").0, 0);
    assert!(!broken.exists());
    assert_eq!(merging(&cycle)["by"], "file");
    assert_eq!(events_of(&cycle, "merging-changed").len(), 3);
}

#[test]
fn merging_is_chosen_by_a_person_only() {
    let cycle = Cycle::new("merging-who", json!({"commands": {"test": "true"}}));
    let repo = cycle.repo().display().to_string();
    cycle.ok(None, &["add", "Greet", "--repo", &repo]);
    let before = cycle.records();
    let body = json!({"project": "demo", "to": "proven"});
    let (code, said) = cycle.act(Some("control-lead@demo"), "merging", &body);
    assert_eq!(code, 1, "{said}");
    use std::io::Write as _;
    for args in [vec!["--run", "q-0001-r1"], vec![]] {
        let mut command = cycle.command(None, &[&args[..], &["api", "--do", "merging"]].concat());
        if args.is_empty() {
            command.env("FACTORY_RUN", "q-0001-r1");
        }
        let mut child = command
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let _ = child
            .stdin
            .take()
            .unwrap()
            .write_all(body.to_string().as_bytes());
        assert!(!child.wait().unwrap().success());
    }
    for body in [
        json!({"project": "demo", "to": "auto"}),
        json!({"project": "demo"}),
        json!({"project": "nope", "to": "ask"}),
    ] {
        assert_eq!(cycle.act(None, "merging", &body).0, 1, "{body}");
    }
    assert_eq!(cycle.records(), before);
}

#[test]
fn merging_always_asks_for_the_factorys_own_repository() {
    let cycle = Cycle::new("merging-own", json!({"commands": {"test": "true"}}));
    assert_eq!(choose(&cycle, "proven").0, 0);
    push_main(&cycle, "Cargo.toml", "[package]\nname = \"sdlc-factory\"\n");
    git(&cycle.repo(), &["fetch", "--quiet", "origin"]);
    // Chosen before it became the factory's.
    let now = merging(&cycle);
    assert_eq!(now["now"], "ask", "{now}");
    assert!(now["why"].as_str().unwrap().contains("own repository"));
    assert_eq!(choose(&cycle, "file").0, 0);
    let before = cycle.records();
    let (code, said) = choose(&cycle, "proven");
    assert_eq!(code, 1);
    assert!(
        said["error"].as_str().unwrap().contains("own repository"),
        "{said}"
    );
    assert_eq!(cycle.records(), before);
    // The file says `auto`.
    let now = merging(&cycle);
    assert_eq!((&now["now"], &now["by"]), (&json!("ask"), &json!("file")));
    assert!(now["why"].as_str().unwrap().contains("own repository"));
    assert_eq!(choose(&cycle, "ask").0, 0);
    // What cannot be told asks too, and is not chosen.
    git(&cycle.repo(), &["remote", "set-url", "origin", "/nowhere"]);
    let (code, said) = choose(&cycle, "proven");
    assert_eq!(code, 1, "{said}");
}

const SHIP: &str = "delivery-ship@demo";

/// A proven ticket at ship whose define recorded a low risk, and ship's claim
/// with `running` pushed: the item and the run.
fn at_ship(cycle: &Cycle, change: impl FnOnce(&Path)) -> (String, String) {
    triaged(cycle, "Merge me");
    let seat = "delivery-define@demo";
    cycle.seat_run(seat, |work| {
        status(
            work,
            json!({"ticket": "t-1", "phase": "define", "status": "pass", "next": "plan", "risk": "low", "outside": {}}),
        )
    });
    cycle.tick();
    pass(cycle, "delivery-plan@demo", "plan", "build");
    cycle.tick();
    build(cycle, change);
    cycle.tick();
    pass(cycle, "assurance-verify@demo", "verify", "review");
    cycle.tick();
    pass(cycle, "assurance-review@demo", "review", "ship");
    assert_eq!(queued_phase(&cycle.tick()), ["queued:ship"]);
    let held = claim(cycle, SHIP);
    push_status(cycle, shipping());
    held
}

fn feature(work: &Path) {
    write(work, "src/feature.rs", "pub fn feature() {}\n");
}

/// The ticket branch's head on the remote.
fn pushed(cycle: &Cycle) -> String {
    let listed = git(&cycle.work(), &["ls-remote", "origin", "refs/heads/t-1"]);
    listed.split_whitespace().next().unwrap().to_string()
}

/// `factory merge T-1 -- sh <file>` as ship's run, in the work clone. The
/// file holds the script: a push written out in the command is refused.
/// `$1` is the pushed commit.
fn merge_step(cycle: &Cycle, run: &str, script: &str) -> Command {
    let work = cycle.work().display().to_string();
    // Its own file each time: an earlier command may still read its own.
    static FILES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let number = FILES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let name = format!("step-{number}.sh");
    write(&cycle.root, &name, &format!("cd '{work}' && {script}\n"));
    let file = cycle.root.join(name).display().to_string();
    let args = ["--run", run, "--json", "merge", "T-1", "--", "sh"];
    let mut command = cycle.command(Some(SHIP), &args);
    command.args([file, pushed(cycle)]);
    command
}

/// Exit code and answer.
fn stepped(command: &mut Command) -> (i32, Value) {
    let output = command.output().unwrap();
    let said = String::from_utf8_lossy(&output.stdout);
    let answer = serde_json::from_str(&said)
        .unwrap_or_else(|_| panic!("{said}{}", String::from_utf8_lossy(&output.stderr)));
    (output.status.code().unwrap(), answer)
}

const FETCH: &str = "git fetch -q origin && git checkout -q -B main origin/main";
const PUSH: &str = "git push -q origin main";

fn by_merge() -> String {
    format!("{FETCH} && git merge -q --no-ff -m merged $1 && {PUSH}")
}

/// Ship's end after a merge: the final status, and the ticket is closed.
fn closes(cycle: &Cycle, (id, run): &(String, String), merged: &str) {
    push_status(cycle, shipped(merged));
    cycle.ok(Some(SHIP), &["queue", "complete", id, "--run", run]);
    let report = cycle.tick();
    assert_eq!(state_of(cycle, "T-1"), "done", "{report}");
}

/// Ship says it merged, and a person is asked instead of closing the ticket.
fn stays_open(cycle: &Cycle, (id, run): &(String, String), merged: &str) {
    push_status(cycle, shipped(merged));
    cycle.ok(Some(SHIP), &["queue", "complete", id, "--run", run]);
    let report = cycle.tick();
    assert_ne!(state_of(cycle, "T-1"), "done", "{report}");
    assert_eq!(queued_phase(&report), ["human:answer"], "{report}");
}

fn main_head(cycle: &Cycle) -> String {
    let work = cycle.work();
    git(&work, &["fetch", "--quiet", "origin"]);
    git(&work, &["rev-parse", "origin/main"])
}

fn on_record(cycle: &Cycle, name: &str) -> Option<Value> {
    let path = format!("instances/demo/merges/t-1/{name}.json");
    let text = fs::read_to_string(cycle.home().join(path)).ok()?;
    Some(serde_json::from_str(&text).unwrap())
}

#[test]
fn merging_step_merges_in_every_way_a_forge_does() {
    let ways = [
        ("merge", by_merge()),
        ("forward", format!("{FETCH} && git push -q origin $1:main")),
        (
            "squash",
            format!("{FETCH} && git merge -q --squash $1 && git commit -qm squashed && {PUSH}"),
        ),
        (
            "rebase",
            format!("{FETCH} && git cherry-pick --allow-empty main..$1 >&2 && {PUSH}"),
        ),
        // What it says about itself does not count.
        ("fails", format!("{} && exit 7", by_merge())),
    ];
    std::thread::scope(|scope| {
        for (way, script) in &ways {
            scope.spawn(move || {
                let cycle = Cycle::new(
                    &format!("merging-{way}"),
                    json!({"commands": {"test": "true"}}),
                );
                let held = at_ship(&cycle, feature);
                let (code, said) = stepped(&mut merge_step(&cycle, &held.1, script));
                assert_eq!(code, 0, "{way}: {said}");
                assert_eq!(said["result"], "merged", "{way}");
                // A rebase puts the notes on the base after the code.
                if *way != "rebase" {
                    assert_eq!(said["merged_sha"], main_head(&cycle), "{way}");
                }
                assert!(on_record(&cycle, "step").is_none(), "{way}");
                assert_eq!(
                    on_record(&cycle, "merged").unwrap()["merged"],
                    said["merged_sha"]
                );
                // Asked again, it merges nothing.
                let (code, again) = stepped(&mut merge_step(&cycle, &held.1, "touch ran-again"));
                assert_eq!((code, &again), (0, &said), "{way}");
                assert!(!cycle.work().join("ran-again").exists(), "{way}");
                closes(&cycle, &held, said["merged_sha"].as_str().unwrap());
            });
        }
    });
}

/// A rebase replays every commit, so files the branch added and removed again
/// are on the base for a while. The end of the replay counts.
#[test]
fn merging_step_takes_a_rebase_that_cleaned_up_after_itself() {
    // The temporary file comes with the change, before it, or after it.
    let together: &[&[&str]] = &[&["src/feature.rs", "tests/temporary.rs"]];
    let before: &[&[&str]] = &[&["tests/temporary.rs"], &["src/feature.rs"]];
    let after: &[&[&str]] = &[&["src/feature.rs"], &["tests/temporary.rs"]];
    let replay = format!("{FETCH} && git cherry-pick -x --allow-empty main..$1 >&2");
    // The same, with one commit altered on the way.
    let altering = |which: &str, how: &str| {
        format!(
            "{FETCH} && for c in $(git rev-list --reverse main..$1); do \
             git cherry-pick --allow-empty $c >&2 || exit 1; \
             if git show --format= --name-status $c | grep -q '^{which}'; then \
             {how} && git commit -q --amend --allow-empty --no-edit || exit 1; fi; done && {PUSH}"
        )
    };
    let ways = [
        ("passes", together, format!("{replay} && {PUSH}"), true),
        (
            "fails",
            together,
            format!("{replay} && {PUSH} && exit 7"),
            true,
        ),
        ("first", before, format!("{replay} && {PUSH}"), true),
        ("last", after, format!("{replay} && {PUSH}"), true),
        // What the merge itself adds or leaves behind is still seen.
        (
            "adds",
            together,
            altering("A.*feature.rs", "echo x >extra && git add extra"),
            false,
        ),
        (
            "leaves",
            before,
            altering(
                "D.*temporary.rs",
                "git checkout -q HEAD~1 -- tests/temporary.rs",
            ),
            false,
        ),
        // Its first commit already matches the checked code.
        (
            "leaves-last",
            after,
            altering(
                "D.*temporary.rs",
                "git checkout -q HEAD~1 -- tests/temporary.rs",
            ),
            false,
        ),
    ];
    std::thread::scope(|scope| {
        for (way, commits, script, whole) in &ways {
            scope.spawn(move || {
                let cycle = Cycle::new(
                    &format!("merging-temporary-{way}"),
                    json!({"commands": {"test": "true"}}),
                );
                let held = at_ship(&cycle, |work| {
                    for paths in *commits {
                        for path in *paths {
                            write(work, path, "pub fn feature() {}\n");
                        }
                        git(work, &["add", "-A"]);
                        git(work, &["commit", "--quiet", "-m", "part"]);
                    }
                    fs::remove_file(work.join("tests/temporary.rs")).unwrap();
                });
                let (code, said) = stepped(&mut merge_step(&cycle, &held.1, script));
                let again = || stepped(&mut merge_step(&cycle, &held.1, "touch ran-again"));
                if *whole {
                    assert_eq!(code, 0, "{way}: {said}");
                    let mark = on_record(&cycle, "merged").unwrap();
                    assert_eq!(mark["merged"], said["merged_sha"], "{way}");
                    assert_eq!(again(), (0, said.clone()), "{way}");
                } else {
                    assert_eq!(code, 1, "{way}: {said}");
                    let error = said["error"].as_str().unwrap();
                    assert!(error.contains("not as it was checked"), "{way}: {said}");
                    assert!(on_record(&cycle, "merged").is_none(), "{way}");
                    assert_eq!(again().0, 1, "{way}");
                }
                assert!(on_record(&cycle, "step").is_none(), "{way}");
                assert!(!cycle.work().join("ran-again").exists(), "{way}");
                let work = cycle.work();
                let first = || {
                    main_head(&cycle);
                    let listed = ["log", "--format=%H", "origin/main", "--", "src/feature.rs"];
                    git(&work, &listed).lines().last().unwrap().to_string()
                };
                if !*whole {
                    // Closure does not take the commit that matched on the way.
                    stays_open(&cycle, &held, &first());
                    return;
                }
                let merged = said["merged_sha"].as_str().unwrap();
                if *way == "last" {
                    assert_ne!(merged, first(), "{way}");
                    // Somebody's later change to a path of the ticket does not
                    // undo what the step saw.
                    push_main(&cycle, "tests/temporary.rs", "later\n");
                    assert_eq!(again(), (0, said.clone()), "{way}");
                }
                closes(&cycle, &held, merged);
            });
        }
    });
}

/// A rebase the step did not make is judged at its end too.
#[test]
fn merging_outside_the_step_closes_only_on_the_end_of_the_replay() {
    std::thread::scope(|scope| {
        for (way, end) in [("end", true), ("middle", false)] {
            scope.spawn(move || {
                let cycle = Cycle::new(
                    &format!("merging-outside-{way}"),
                    json!({"commands": {"test": "true"}}),
                );
                let held = at_ship(&cycle, |work| {
                    for path in ["src/feature.rs", "tests/temporary.rs"] {
                        write(work, path, "pub fn feature() {}\n");
                        git(work, &["add", "-A"]);
                        git(work, &["commit", "--quiet", "-m", "part"]);
                    }
                    fs::remove_file(work.join("tests/temporary.rs")).unwrap();
                });
                cycle.ok(Some(SHIP), &["--run", &held.1, "ship-check", "T-1"]);
                let commit = pushed(&cycle);
                main_head(&cycle);
                let work = cycle.work();
                git(&work, &["checkout", "-q", "-B", "main", "origin/main"]);
                let series = format!("main..{commit}");
                git(&work, &["cherry-pick", "--allow-empty", &series]);
                git(&work, &["push", "--quiet", "origin", "main"]);
                let path = if end {
                    "tests/temporary.rs"
                } else {
                    "src/feature.rs"
                };
                let merged = git(&work, &["log", "-1", "--format=%H", "main", "--", path]);
                if end {
                    closes(&cycle, &held, &merged);
                } else {
                    stays_open(&cycle, &held, &merged);
                }
            });
        }
    });
}

#[test]
fn merging_step_reports_what_was_not_merged() {
    let cycle = Cycle::new("merging-not", json!({"commands": {"test": "true"}}));
    let held = at_ship(&cycle, feature);
    let before = main_head(&cycle);
    let quick = |script: &str| {
        let mut command = merge_step(&cycle, &held.1, script);
        command.env("FACTORY_MERGE_SECONDS", "2");
        stepped(&mut command)
    };
    let (code, said) = quick("exit 1");
    assert_eq!(code, 1, "{said}");
    assert!(said["error"].as_str().unwrap().contains("failed"), "{said}");
    let (code, said) = quick("true");
    assert_eq!(code, 1, "{said}");
    assert!(said["error"].as_str().unwrap().contains("does not have"));
    // No input, and no end: it is stopped with what it started.
    let (code, said) = quick("read line; (sleep 3; touch late) & sleep 600");
    assert_eq!(code, 1, "{said}");
    assert!(said["error"].as_str().unwrap().contains("too long"));
    std::thread::sleep(std::time::Duration::from_secs(2));
    assert!(!cycle.work().join("late").exists());
    assert_eq!(main_head(&cycle), before);
    assert!(on_record(&cycle, "step").is_none());
    assert!(on_record(&cycle, "merged").is_none());
    // The way stays open.
    let (code, said) = stepped(&mut merge_step(&cycle, &held.1, &by_merge()));
    assert_eq!(code, 0, "{said}");
}

#[test]
fn merging_step_asks_first_when_that_is_in_effect() {
    let policy = json!({"commands": {"test": "true"}, "gates": {"merge": "human"}});
    let cycle = Cycle::new("merging-asks", policy);
    let (_, run) = at_ship(&cycle, feature);
    let (code, said) = stepped(&mut merge_step(&cycle, &run, "touch ran"));
    assert_eq!(code, 3, "{said}");
    assert_eq!(said["cases"][0]["kind"], "every-merge", "{said}");
    let check = cycle.json(Some(SHIP), &["--run", &run, "ship-check", "T-1"]);
    assert_eq!(check["person"], true, "{check}");
    let words = cycle.ok(Some(SHIP), &["--run", &run, "ship-check", "T-1"]);
    assert!(words.contains("a person is needed"), "{words}");
    // A person's own choice counts at once.
    assert_eq!(choose(&cycle, "proven").0, 0);
    let check = cycle.json(Some(SHIP), &["--run", &run, "ship-check", "T-1"]);
    assert_eq!(check["person"], false, "{check}");
    assert_eq!(choose(&cycle, "ask").0, 0);
    assert_eq!(stepped(&mut merge_step(&cycle, &run, "touch ran")).0, 3);
    assert!(!cycle.work().join("ran").exists());
}

#[test]
fn merging_step_keeps_to_custody_answers_and_questions() {
    let cycle = Cycle::new("merging-refuses", json!({"commands": {"test": "true"}}));
    let (_, run) = at_ship(&cycle, feature);
    let refused = |why: &str| {
        let (code, said) = stepped(&mut merge_step(&cycle, &run, "touch ran"));
        assert_eq!(code, 1, "{why}: {said}");
        assert!(
            said["error"].as_str().unwrap().contains(why),
            "{why}: {said}"
        );
        assert!(!cycle.work().join("ran").exists(), "{why}");
    };
    for (seat, run) in [
        (Some("delivery-build@demo"), run.as_str()),
        (Some(SHIP), "q-0001-r1"),
        (None, "q-0001-r1"),
    ] {
        let args = ["--run", run, "merge", "T-1", "--", "touch", "ran"];
        assert!(!cycle.run(seat, &args).status.success(), "{seat:?} {run}");
    }
    assert!(!cycle
        .run(Some(SHIP), &["merge", "T-1", "--", "true"])
        .status
        .success());
    // A question of another kind.
    let question = [
        "queue",
        "create",
        "--destination",
        "human@demo",
        "--summary",
        "T-1: question",
        "--ticket",
        "t-1",
    ];
    let asked = cycle.json(None, &question);
    refused("question");
    let id = asked["id"].as_str().unwrap();
    cycle.ok(None, &["queue", "complete", id, "--outcome", "over"]);
    // An answer this run did not get, whatever status.json says.
    cycle.ok(None, &["answer", "T-1", "Wait for the release"]);
    refused("did not read");
    for count in [1, 5] {
        let mut read = shipping();
        read["answers_consumed"] = json!(count);
        push_status(&cycle, read);
        refused(if count == 1 {
            "did not read"
        } else {
            "more answers"
        });
    }
}

/// Start a merge step whose command waits for the file `go`, and wait until
/// that command runs.
fn waiting_step(cycle: &Cycle, run: &str, then: &str) -> std::process::Child {
    let script = format!("touch ../started; while ! test -f ../go; do sleep 0.05; done; {then}");
    let child = merge_step(cycle, run, &script)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let started = cycle.root.join("started");
    eventually("the merge command starts", || started.exists());
    child
}

#[test]
fn merging_step_that_died_is_settled_from_the_base() {
    let cycle = Cycle::new("merging-died", json!({"commands": {"test": "true"}}));
    let held = at_ship(&cycle, feature);
    let mut step = waiting_step(&cycle, &held.1, &by_merge());
    step.kill().unwrap();
    step.wait().unwrap();
    assert!(on_record(&cycle, "step").is_some());
    // Nobody can say yet whether it merged: nothing moves.
    let origin = git(&cycle.repo(), &["remote", "get-url", "origin"]);
    git(&cycle.repo(), &["remote", "set-url", "origin", "/nowhere"]);
    write(&cycle.root, "go", "");
    let (code, said) = stepped(&mut merge_step(&cycle, &held.1, "touch ran"));
    assert_eq!(code, 1, "{said}");
    assert!(on_record(&cycle, "step").is_some());
    git(&cycle.repo(), &["remote", "set-url", "origin", &origin]);
    // The command went on without its step, and the dispatcher finds out.
    cycle.tick();
    assert!(on_record(&cycle, "step").is_none());
    let merged = main_head(&cycle);
    let mark = on_record(&cycle, "merged").unwrap();
    assert_eq!(
        (&mark["merged"], &mark["mark"]),
        (&json!(merged), &json!("alone"))
    );
    let (code, said) = stepped(&mut merge_step(&cycle, &held.1, "touch ran"));
    assert_eq!((code, &said["merged_sha"]), (0, &json!(merged)), "{said}");
    assert!(!cycle.work().join("ran").exists());
    closes(&cycle, &held, &merged);
}

#[test]
fn merging_choice_waits_for_a_merge_under_way() {
    let cycle = Cycle::new("merging-during", json!({"commands": {"test": "true"}}));
    let held = at_ship(&cycle, feature);
    let mut step = waiting_step(&cycle, &held.1, &by_merge());
    std::thread::scope(|scope| {
        let choice = scope.spawn(|| choose(&cycle, "ask"));
        std::thread::sleep(std::time::Duration::from_secs(1));
        assert!(!choice.is_finished());
        assert_eq!(merging(&cycle)["now"], "proven");
        write(&cycle.root, "go", "");
        let (code, said) = choice.join().unwrap();
        assert_eq!(code, 0, "{said}");
        assert_eq!(said["waited_for"], json!(["T-1"]), "{said}");
    });
    assert!(step.wait().unwrap().success());
    assert_eq!(merging(&cycle)["now"], "ask");
    assert_eq!(
        on_record(&cycle, "merged").unwrap()["merged"],
        main_head(&cycle)
    );
}

#[test]
fn merging_choice_stops_a_command_nobody_waits_for() {
    let cycle = Cycle::new("merging-orphan", json!({"commands": {"test": "true"}}));
    let held = at_ship(&cycle, feature);
    let before = main_head(&cycle);
    let mut step = waiting_step(&cycle, &held.1, &by_merge());
    step.kill().unwrap();
    step.wait().unwrap();
    let (code, said) = choose(&cycle, "ask");
    assert_eq!(code, 0, "{said}");
    assert_eq!(said["waited_for"], json!(["T-1"]));
    write(&cycle.root, "go", "");
    std::thread::sleep(std::time::Duration::from_secs(1));
    assert_eq!(main_head(&cycle), before);
    let (code, said) = stepped(&mut merge_step(&cycle, &held.1, &by_merge()));
    assert_eq!(code, 3, "{said}");
    assert_eq!(main_head(&cycle), before);
}

#[test]
fn merging_never_forgets_a_risk_a_later_phase_lowers() {
    let policy = json!({"commands": {"test": "true"}, "limits": {"max_attempts": 9}});
    let cycle = Cycle::new("merging-risk", policy);
    let held = at_ship(&cycle, |work| {
        feature(work);
        // Build's own status is written after this; its notes are not a risk.
        write(work, "docs/sdlc/t-1/build.md", "risk: high\n");
    });
    let known = on_record(&cycle, "risk").unwrap();
    assert_eq!(known.as_array().unwrap().len(), 1, "{known}");
    assert_eq!(known[0]["value"], "low");
    assert_eq!(known[0]["phase"], "define");
    assert!(known[0]["run"].as_str().is_some() && known[0]["commit"].as_str().is_some());
    // Ship sends it back; the failed phase judged it higher, the next lower.
    let back = |phase: &str, state: &str, next: &str, risk: &str| json!({"ticket": "t-1", "phase": phase, "status": state, "next": next, "risk": risk});
    push_status(&cycle, back("ship", "fail", "verify", "low"));
    cycle.ok(
        Some(SHIP),
        &["queue", "complete", &held.0, "--run", &held.1],
    );
    assert_eq!(queued_phase(&cycle.tick()), ["queued:verify"]);
    cycle.seat_run("assurance-verify@demo", |work| {
        status(work, back("verify", "fail", "build", "high"))
    });
    assert_eq!(queued_phase(&cycle.tick()), ["queued:build"]);
    build(&cycle, |work| {
        write(work, "src/more.rs", "pub fn more() {}\n")
    });
    cycle.tick();
    cycle.seat_run("assurance-verify@demo", |work| {
        status(work, back("verify", "pass", "review", "low"))
    });
    cycle.tick();
    pass(&cycle, "assurance-review@demo", "review", "ship");
    cycle.tick();
    let (_, run) = claim(&cycle, SHIP);
    push_status(&cycle, shipping());
    let (code, said) = stepped(&mut merge_step(&cycle, &run, "touch ../ran"));
    assert_eq!(code, 3, "{said}");
    assert_eq!(
        said["cases"],
        json!([{"kind": "human-risk", "about": ["high"]}])
    );
    assert!(!cycle.root.join("ran").exists());
    // Told in events by its kind only.
    let events = fs::read_to_string(cycle.home().join("events.jsonl")).unwrap();
    assert!(!events.contains("\"high\""), "{events}");
}

/// Ship stops because the merge needs a person, as its skill says, and the
/// dispatcher asks: the open question.
fn waits(cycle: &Cycle, (id, run): &(String, String), read: u32) -> Value {
    let (code, said) = stepped(&mut merge_step(cycle, run, "touch ../ran"));
    assert_eq!(code, 3, "{said}");
    let mut blocked =
        json!({"ticket": "t-1", "phase": "ship", "status": "blocked", "next": "human"});
    blocked["answers_consumed"] = json!(read);
    stops(cycle, (id, run), blocked);
    assert_eq!(queued_phase(&cycle.tick()), ["human:answer"]);
    assert!(!cycle.root.join("ran").exists());
    cycle.open_item("human@demo")
}

fn stops(cycle: &Cycle, (id, run): (&String, &String), status: Value) {
    push_status(cycle, status);
    let block = ["queue", "block", id, "--reason", "waits", "--run", run];
    cycle.ok(Some(SHIP), &block);
}

fn card(cycle: &Cycle) -> Value {
    let output = cycle.run(None, &["api", "/api/ticket?instance=demo&ticket=T-1"]);
    let got: Value = serde_json::from_slice(&output.stdout).unwrap();
    got["merge"].clone()
}

fn kinds(card: &Value) -> Vec<&str> {
    let cases = card["cases"].as_array().unwrap();
    cases
        .iter()
        .map(|case| case["kind"].as_str().unwrap())
        .collect()
}

#[track_caller]
fn unchanged(cycle: &Cycle, before: &std::collections::BTreeMap<PathBuf, Vec<u8>>) {
    let now = cycle.records();
    let paths: std::collections::BTreeSet<_> = now.keys().chain(before.keys()).collect();
    let text = |all: &std::collections::BTreeMap<PathBuf, Vec<u8>>, path: &PathBuf| {
        let text = String::from_utf8_lossy(all.get(path).map_or(&[][..], Vec::as_slice));
        // Any look of the router touches a ticket's time.
        let kept = text.lines().filter(|line| !line.contains("\"updated_at\""));
        kept.collect::<Vec<_>>().join("\n")
    };
    for path in paths {
        assert_eq!(text(&now, path), text(before, path), "{path:?}");
    }
}

/// A project whose file says that a person approves every merge.
fn asks_first(tag: &str) -> Cycle {
    let policy = json!({"commands": {"test": "true"}, "gates": {"merge": "human"}});
    Cycle::new(tag, policy)
}

fn questions(cycle: &Cycle) -> usize {
    let items = cycle.json(None, &["queue", "list"]);
    let items = items.as_array().unwrap();
    let open = |item: &&Value| {
        item["destination"] == "human@demo" && matches!(item["status"].as_str(), Some("queued"))
    };
    items.iter().filter(open).count()
}

#[test]
fn merging_a_proven_low_risk_ticket_asks_nobody() {
    let cycle = asks_first("merging-alone");
    assert_eq!(choose(&cycle, "proven").0, 0);
    let held = at_ship(&cycle, |work| {
        feature(work);
        write(work, "tests/feature.rs", "a test\n");
    });
    let (code, said) = stepped(&mut merge_step(&cycle, &held.1, &by_merge()));
    assert_eq!(code, 0, "{said}");
    let listed = |cycle: &Cycle| {
        let output = cycle.run(None, &["api", "/api/merged"]);
        let got: Value = serde_json::from_slice(&output.stdout).unwrap();
        got["merged"].clone()
    };
    assert_eq!(on_record(&cycle, "merged").unwrap()["mark"], "alone");
    closes(&cycle, &held, said["merged_sha"].as_str().unwrap());
    assert!(events_of(&cycle, "needs-you").is_empty());
    let mark = on_record(&cycle, "merged").unwrap();
    assert_eq!(mark["commit"], said["commit"], "{mark}");
    assert_eq!(mark["merged"], said["merged_sha"]);
    assert_eq!(mark["judged"]["now"]["by"], "person");
    assert_eq!(mark["proof"]["checks"], json!(["test"]));
    assert_eq!(mark["proof"]["risks"][0]["value"], "low");
    for judge in ["verify", "review"] {
        assert!(mark["proof"][judge]["harness"].as_str().is_some(), "{mark}");
    }
    let list = listed(&cycle);
    assert_eq!(list.as_array().unwrap().len(), 1, "{list}");
    assert_eq!(list[0]["ticket"], "T-1");
    assert_eq!(list[0]["title"], "Merge me");
    let told = events_of(&cycle, "merged");
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0]["message"], "T-1 merged: without a person");
    // What changes later leaves it as it was.
    assert_eq!(choose(&cycle, "ask").0, 0);
    push_main(
        &cycle,
        "docs/sdlc/config.json",
        r#"{"commands": {"test": "false"}}"#,
    );
    cycle.tick();
    assert_eq!(on_record(&cycle, "merged").unwrap(), mark);
}

#[test]
fn merging_waits_for_a_persons_approval_and_takes_no_other() {
    let cycle = asks_first("merging-approved");
    let held = at_ship(&cycle, |work| {
        feature(work);
        write(work, "docs/sdlc/t-1/MARKER.md", "MARKER\n");
    });
    let asked = waits(&cycle, &held, 0);
    let id = asked["id"].as_str().unwrap();
    let seen = card(&cycle);
    assert_eq!(seen["question"], id, "{seen}");
    assert_eq!(kinds(&seen), ["every-merge"]);
    assert_eq!(seen["changed"], false);
    assert_eq!(seen["proof"]["checks"], json!(["test"]), "{seen}");
    for judge in ["verify", "review"] {
        assert!(seen["proof"][judge]["harness"].as_str().is_some(), "{seen}");
    }
    let commit = seen["commit"].as_str().unwrap();
    // Asked once, however often the dispatcher looks.
    cycle.tick();
    assert_eq!(questions(&cycle), 1);

    let body = |question: &str, commit: &str| json!({"project": "demo", "ticket": "T-1", "question": question, "commit": commit});
    let before = cycle.records();
    let lead = "control-lead@demo";
    for (seat, body) in [
        (Some(lead), body(id, commit)),
        (Some(SHIP), body(id, commit)),
        (None, body("q-0001", commit)),
        (None, body(id, &main_head(&cycle))),
        (
            None,
            json!({"project": "demo", "ticket": "T-1", "question": id}),
        ),
    ] {
        let (code, said) = cycle.act(seat, "approve-merge", &body);
        assert_eq!(code, 1, "{seat:?} {body}: {said}");
    }
    for args in [
        vec!["answer", "T-1", "Merge it", "--factory", "--question", id],
        vec!["answer", "T-1", "Merge it", "--factory"],
    ] {
        for seat in [Some(lead), None] {
            assert!(
                !cycle.run(seat, &args).status.success(),
                "{seat:?} {args:?}"
            );
        }
    }
    unchanged(&cycle, &before);

    let (code, said) = cycle.act(None, "approve-merge", &body(id, commit));
    assert_eq!(code, 0, "{said}");
    let given = on_record(&cycle, "approvals").unwrap();
    assert_eq!(given[0]["commit"], commit);
    assert_eq!(given[0]["question"], id);
    let person = given[0]["by"].as_str().unwrap();
    assert!(!person.is_empty() && given[0]["at"].as_str().is_some());
    let answer = cycle
        .home()
        .join("instances/demo/tickets/t-1.answers/001.md");
    let answer = fs::read_to_string(answer).unwrap();
    assert!(answer.contains("Answer 1: operator at"), "{answer}");
    // Again, for a question that is over.
    let before = cycle.records();
    assert_eq!(cycle.act(None, "approve-merge", &body(id, commit)).0, 1);
    unchanged(&cycle, &before);

    let held = claim(&cycle, SHIP);
    let mut read = shipping();
    read["answers_consumed"] = json!(1);
    push_status(&cycle, read);
    // "Ask me first" was in effect all along; the approval stays good.
    assert_eq!(choose(&cycle, "ask").0, 0);
    let (code, said) = stepped(&mut merge_step(&cycle, &held.1, &by_merge()));
    assert_eq!(code, 0, "{said}");
    let mut done = shipped(said["merged_sha"].as_str().unwrap());
    done["answers_consumed"] = json!(1);
    push_status(&cycle, done);
    cycle.ok(
        Some(SHIP),
        &["queue", "complete", &held.0, "--run", &held.1],
    );
    cycle.tick();
    assert_eq!(state_of(&cycle, "T-1"), "done");
    let mark = on_record(&cycle, "merged").unwrap();
    assert_eq!(mark["mark"], "approved");
    assert_eq!(mark["judged"]["approval"], given[0]);
    let output = cycle.run(None, &["api", "/api/merged"]);
    let list: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(list["merged"], json!([]));
    // What agents wrote, and who approved, is in no event and no summary.
    let events = fs::read_to_string(cycle.home().join("events.jsonl")).unwrap();
    let items = cycle.json(None, &["queue", "list"]).to_string();
    for text in ["MARKER", "Merge me", person] {
        let told = |line: &str| {
            let event: Value = serde_json::from_str(line).unwrap();
            event["message"].as_str().unwrap_or_default().contains(text)
        };
        assert!(!events.lines().any(told), "{text}");
        assert!(text == person || !items.contains(text), "{text}: {items}");
    }
}

#[test]
fn merging_takes_an_answer_in_words_for_no_approval() {
    let cycle = asks_first("merging-words");
    let held = at_ship(&cycle, feature);
    let first = waits(&cycle, &held, 0);
    let commit = card(&cycle)["commit"].clone();
    let body = json!({"project": "demo", "ticket": "T-1", "question": first["id"], "text": "Merge it, go!"});
    assert_eq!(cycle.act(None, "answer", &body).0, 0);
    assert!(on_record(&cycle, "approvals").is_none());
    let held = claim(&cycle, SHIP);
    let mut read = shipping();
    read["answers_consumed"] = json!(1);
    push_status(&cycle, read);
    let again = waits(&cycle, &held, 1);
    assert_ne!(again["id"], first["id"]);
    let code = |oid: &Value| {
        git(
            &cycle.work(),
            &["rev-parse", &format!("{}:src", oid.as_str().unwrap())],
        )
    };
    assert_eq!(code(&card(&cycle)["commit"]), code(&commit));
}

#[test]
fn merging_step_counts_an_answer_a_crash_left_uncounted() {
    let cycle = Cycle::new("merging-uncounted", json!({"commands": {"test": "true"}}));
    let (id, run) = at_ship(&cycle, feature);
    let refused = |why: &str| {
        let (code, said) = stepped(&mut merge_step(&cycle, &run, "touch ran"));
        assert_eq!(code, 1, "{why}: {said}");
        assert!(said["error"].as_str().unwrap().contains(why), "{said}");
        assert!(!cycle.work().join("ran").exists(), "{why}");
    };
    // Answers that cannot be looked for may be there.
    let inbox = cycle.home().join("instances/demo/tickets/t-1.answers");
    fs::write(&inbox, "").unwrap();
    refused("saved answers");
    fs::remove_file(&inbox).unwrap();
    // The file is complete, the ticket was not saved.
    write(
        &inbox,
        "001.md",
        "## Answer 1: operator at 2026-12-31T00:00:00Z\n\n<!-- factory:human-answer -->\n\nWait\n",
    );
    refused("did not read");
    // The next run gets it, and may merge.
    let blocked = json!({"ticket": "t-1", "phase": "ship", "status": "blocked", "next": "human"});
    stops(&cycle, (&id, &run), blocked);
    assert_eq!(queued_phase(&cycle.tick()), ["queued:ship"]);
    let (_, run) = claim(&cycle, SHIP);
    let mut read = shipping();
    read["answers_consumed"] = json!(1);
    push_status(&cycle, read);
    let (code, said) = stepped(&mut merge_step(&cycle, &run, &by_merge()));
    assert_eq!(code, 0, "{said}");
}

#[test]
fn merging_step_sees_a_question_opened_during_the_proof() {
    use std::os::unix::fs::PermissionsExt as _;
    let cycle = Cycle::new("merging-asked", json!({"commands": {"test": "true"}}));
    let (_, run) = at_ship(&cycle, feature);
    // The step's first look at the proof opens a question, once.
    let bin = cycle.root.join("bin");
    let path = std::env::var("PATH").unwrap();
    let asked = cycle.root.join("asked.json");
    let script = format!(
        "#!/bin/sh\nPATH='{path}'\ncase \"$*\" in *merge-base*--is-ancestor*)\n  \
         if mkdir '{root}/once' 2>/dev/null; then\n    \
         '{factory}' --json queue create --destination human@demo --summary 'T-1: question' \
         --ticket t-1 >'{asked}' || exit 1\n  fi;;\nesac\nexec git \"$@\"\n",
        root = cycle.root.display(),
        factory = env!("CARGO_BIN_EXE_factory"),
        asked = asked.display(),
    );
    write(&bin, "git", &script);
    fs::set_permissions(bin.join("git"), fs::Permissions::from_mode(0o755)).unwrap();
    let mut step = merge_step(&cycle, &run, "touch ran");
    step.env("PATH", format!("{}:{path}", bin.display()));
    let (code, said) = stepped(&mut step);
    let asked: Value = serde_json::from_str(&fs::read_to_string(&asked).unwrap()).unwrap();
    assert_eq!(code, 1, "{said}");
    assert!(
        said["error"].as_str().unwrap().contains("question"),
        "{said}"
    );
    assert!(!cycle.work().join("ran").exists());
    assert!(on_record(&cycle, "step").is_none());
    let id = asked["id"].as_str().unwrap();
    cycle.ok(None, &["queue", "complete", id, "--outcome", "over"]);
    let (code, said) = stepped(&mut merge_step(&cycle, &run, &by_merge()));
    assert_eq!(code, 0, "{said}");
}

#[test]
fn merging_approval_ends_when_the_ticket_is_cancelled() {
    let cycle = asks_first("merging-cancelled");
    let held = at_ship(&cycle, feature);
    let approve = |asked: &Value| {
        let body = json!({"project": "demo", "ticket": "T-1", "question": asked["id"], "commit": asked["merge"]});
        let (code, said) = cycle.act(None, "approve-merge", &body);
        assert_eq!(code, 0, "{said}");
    };
    let read = |count: u32| {
        let mut read = shipping();
        read["answers_consumed"] = json!(count);
        push_status(&cycle, read);
    };
    let first = waits(&cycle, &held, 0);
    approve(&first);
    for state in ["wontfix", "needs-triage", "ready-for-agent"] {
        cycle.ok(None, &["ticket", "state", "T-1", state]);
    }
    cycle.tick();
    let held = claim(&cycle, SHIP);
    read(1);
    // The same code, and the person is asked anew.
    let again = waits(&cycle, &held, 1);
    assert_ne!(again["id"], first["id"]);
    assert_eq!(card(&cycle)["changed"], false, "the code did not change");
    approve(&again);
    assert_eq!(
        on_record(&cycle, "approvals")
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let held = claim(&cycle, SHIP);
    read(2);
    let (code, said) = stepped(&mut merge_step(&cycle, &held.1, &by_merge()));
    assert_eq!(code, 0, "{said}");
    assert_eq!(on_record(&cycle, "merged").unwrap()["mark"], "approved");
}

/// A push that names an older commit by mistake, and every other command that
/// does not name the checked one.
#[test]
fn merging_step_starts_only_a_command_for_the_checked_commit() {
    let cycle = Cycle::new("merging-stale", json!({"commands": {"test": "true"}}));
    let (_, run) = at_ship(&cycle, feature);
    let before = main_head(&cycle);
    let commit = pushed(&cycle);
    // It would go through: a fast-forward of the base.
    let older = git(&cycle.work(), &["rev-parse", &format!("{commit}~1")]);
    let work = cycle.work().display().to_string();
    let step = |command: &[&str]| {
        let args = ["--run", &run, "--json", "merge", "T-1", "--"];
        stepped(&mut cycle.command(Some(SHIP), &[&args[..], command].concat()))
    };
    let stale = format!("{older}:refs/heads/main");
    for source in [stale.as_str(), "t-1:refs/heads/main", "HEAD:main"] {
        let (code, said) = step(&["git", "-C", &work, "push", "-q", "origin", source]);
        assert_eq!(code, 1, "{source}: {said}");
        let error = said["error"].as_str().unwrap();
        assert!(error.contains(&commit), "{source}: {said}");
        assert_eq!(main_head(&cycle), before, "{source}");
        assert!(on_record(&cycle, "step").is_none(), "{source}");
    }
    let hidden = format!("cd '{work}' && touch ran && git push -q origin {stale}");
    assert_eq!(step(&["sh", "-c", &hidden]).0, 1);
    assert!(!cycle.work().join("ran").exists());
    assert_eq!(main_head(&cycle), before);
    let right = format!("{commit}:refs/heads/main");
    let (code, said) = step(&["git", "-C", &work, "push", "-q", "origin", &right]);
    assert_eq!(code, 0, "{said}");
    assert_eq!(main_head(&cycle), commit);
}

/// A forced push would drop what others put on the base since the proof. The
/// command is a recorder named `git`, so that a push that merely failed is
/// not taken for one that was refused.
#[test]
fn merging_step_never_starts_a_push_that_could_force() {
    use std::os::unix::fs::PermissionsExt as _;
    let cycle = Cycle::new("merging-force", json!({"commands": {"test": "true"}}));
    let (_, run) = at_ship(&cycle, feature);
    let commit = pushed(&cycle);
    let bin = cycle.root.join("recorder");
    let started = cycle.root.join("started");
    let script = format!("#!/bin/sh\necho \"$@\" >>'{}'\nexit 1\n", started.display());
    write(&bin, "git", &script);
    fs::set_permissions(bin.join("git"), fs::Permissions::from_mode(0o755)).unwrap();
    let recorder = bin.join("git").display().to_string();
    let step = |words: &str| {
        let words = words.replace("OID", &commit);
        let mut command = cycle.command(
            Some(SHIP),
            &["--run", &run, "--json", "merge", "T-1", "--", &recorder],
        );
        command.env("FACTORY_MERGE_SECONDS", "1");
        stepped(command.args(words.split(' ')))
    };
    for words in [
        "push --force origin OID:refs/heads/main",
        "push -f origin OID:refs/heads/main",
        "push -qf origin OID:refs/heads/main",
        "push origin OID:refs/heads/main --force",
        "push --force-with-lease origin OID:refs/heads/main",
        "push --force-with-lease=main origin OID:refs/heads/main",
        "push --mirror origin OID:refs/heads/main",
        "push origin +OID:refs/heads/main",
    ] {
        let (code, said) = step(words);
        assert_eq!(code, 1, "{words}: {said}");
        assert!(!started.exists(), "{words}: {said}");
        let error = said["error"].as_str().unwrap();
        assert!(error.contains("was not run"), "{words}: {said}");
    }
    // Written out in another command, no push starts, whatever its options
    // and line breaks.
    for script in [
        "GIT push --force origin \"$1:refs/heads/main\"",
        "GIT push \\\n  --force origin \"$1:refs/heads/main\"",
        "GIT push \\\n  --quiet origin \"$1:refs/heads/main\"",
        "GIT pu\\\nsh --force origin \"$1:refs/heads/main\"",
        "GIT push --quiet origin \"$1:refs/heads/main\"",
    ] {
        let script = script.replace("GIT", &format!("'{recorder}'"));
        let args = ["--run", &run, "--json", "merge", "T-1", "--", "sh", "-c"];
        let mut command = cycle.command(Some(SHIP), &args);
        command.env("FACTORY_MERGE_SECONDS", "1");
        let (code, said) = stepped(command.args([&script, "merge", &commit]));
        assert_eq!(code, 1, "{script}: {said}");
        assert!(!started.exists(), "{script}: {said}");
        let error = said["error"].as_str().unwrap();
        assert!(error.contains("was not run"), "{script}: {said}");
    }
    // The recorder does start for the push that is allowed.
    let (code, said) = step("push --quiet origin OID:refs/heads/main");
    assert_eq!(code, 1, "{said}");
    assert!(started.exists(), "{said}");
}

/// The repository tells git to hide what happens to its submodule.
#[test]
fn merging_never_reaches_a_hidden_change_of_a_protected_submodule() {
    let policy = json!({"commands": {"test": "true"}, "protected_paths": ["vendor"]});
    let cycle = Cycle::new("merging-submodule", policy);
    let work = cycle.work();
    let link = |dir: &Path, digit: &str| {
        let entry = format!("160000,{},vendor", digit.repeat(40));
        fs::create_dir_all(dir.join("vendor")).unwrap();
        git(dir, &["update-index", "--add", "--cacheinfo", &entry]);
    };
    write(
        &work,
        ".gitmodules",
        "[submodule \"vendor\"]\n\tpath = vendor\n\turl = ../vendor\n\tignore = all\n",
    );
    git(&work, &["add", ".gitmodules"]);
    link(&work, "1");
    git(&work, &["commit", "--quiet", "-m", "a submodule"]);
    git(&work, &["push", "--quiet", "origin", "HEAD:main"]);
    // Git reads the setting from the checkout it is asked in.
    git(&cycle.repo(), &["pull", "--quiet", "--ff-only"]);
    to_build(&cycle, "Update it");
    build(&cycle, |work| {
        feature(work);
        link(work, "2");
        // Its own commit: `add` does not see it either.
        git(work, &["commit", "--quiet", "-m", "vendor"]);
    });
    let report = cycle.tick();
    assert_eq!(queued_phase(&report), ["human:answer"], "{report}");
    let asked = cycle.open_item("human@demo");
    let brief = fs::read_to_string(asked["body_file"].as_str().unwrap()).unwrap();
    assert!(brief.contains("vendor"), "{brief}");
}

/// Ship asks something of its own after a merge was approved.
#[test]
fn merging_approval_leaves_a_later_question_of_ship_open() {
    std::thread::scope(|scope| {
        for order in ["before", "after", "synced", "unapproved"] {
            scope.spawn(move || {
                let cycle = asks_first(&format!("merging-own-{order}"));
                let mut held = at_ship(&cycle, feature);
                let mut blocked = json!({"ticket": "t-1", "phase": "ship", "status": "blocked", "next": "human", "questions": [{"id": "Q1", "question": "Which release?", "recommendation": "the next"}]});
                if order != "unapproved" {
                    let asked = waits(&cycle, &held, 0);
                    let body = json!({"project": "demo", "ticket": "T-1", "question": asked["id"], "commit": asked["merge"]});
                    let (code, said) = cycle.act(None, "approve-merge", &body);
                    assert_eq!(code, 0, "{said}");
                    held = claim(&cycle, SHIP);
                    let mut read = shipping();
                    read["answers_consumed"] = json!(1);
                    push_status(&cycle, read);
                    blocked["answers_consumed"] = json!(1);
                }
                if order == "synced" {
                    push_main(&cycle, "other.txt", "other\n");
                    cycle.push_ticket("take in the base", |work| {
                        git(work, &["merge", "--quiet", "--no-edit", "origin/main"]);
                    });
                }
                if matches!(order, "after" | "unapproved") {
                    let check = ["--run", held.1.as_str(), "ship-check", "T-1"];
                    cycle.ok(Some(SHIP), &check);
                }
                stops(&cycle, (&held.0, &held.1), blocked);
                for _ in 0..2 {
                    cycle.tick();
                    assert_eq!(cycle.item_status(&held.0), "blocked", "{order}");
                    assert_eq!(questions(&cycle), 1, "{order}");
                    let asked = cycle.open_item("human@demo");
                    assert_eq!(asked["merge"], Value::Null, "{order}: {asked}");
                    let brief = fs::read_to_string(asked["body_file"].as_str().unwrap()).unwrap();
                    assert!(brief.contains("Which release?"), "{order}: {brief}");
                }
                if order == "unapproved" {
                    return;
                }
                // Its answer goes to ship, and the approval is still good.
                cycle.ok(None, &["answer", "T-1", "The next"]);
                cycle.tick();
                let held = claim(&cycle, SHIP);
                let mut read = shipping();
                read["answers_consumed"] = json!(2);
                push_status(&cycle, read);
                let (code, said) = stepped(&mut merge_step(&cycle, &held.1, &by_merge()));
                assert_eq!(code, 0, "{order}: {said}");
            });
        }
    });
}

/// Only the tries asked for the approval, and it set them back.
#[test]
fn merging_asks_again_when_the_code_changed_after_an_approval() {
    let cycle = Cycle::new("merging-rework", json!({"commands": {"test": "true"}}));
    let (verify, review) = ("assurance-verify@demo", "assurance-review@demo");
    triaged(&cycle, "Merge me");
    let result = |phase: &str, state: &str, next: &str, read: u32| json!({"ticket": "t-1", "phase": phase, "status": state, "next": next, "risk": "low", "answers_consumed": read});
    cycle.seat_run("delivery-define@demo", |work| {
        let mut defined = result("define", "pass", "plan", 0);
        defined["outside"] = json!({});
        status(work, defined)
    });
    cycle.tick();
    pass(&cycle, "delivery-plan@demo", "plan", "build");
    cycle.tick();
    let built = |text: &str, read: u32| {
        cycle.seat_run("delivery-build@demo", |work| {
            write(work, "src/feature.rs", text);
            status(work, result("build", "pass", "verify", read));
        });
        assert_eq!(queued_phase(&cycle.tick()), ["queued:verify"]);
    };
    let judged = |read: u32| {
        cycle.seat_run(verify, |work| {
            status(work, result("verify", "pass", "review", read))
        });
        cycle.tick();
        cycle.seat_run(review, |work| {
            status(work, result("review", "pass", "ship", read))
        });
        assert_eq!(queued_phase(&cycle.tick()), ["queued:ship"]);
        let held = claim(&cycle, SHIP);
        push_status(&cycle, result("ship", "running", "", read));
        held
    };
    for number in 0..2 {
        built(&format!("// {number}\n"), 0);
        cycle.seat_run(verify, |work| {
            status(work, result("verify", "fail", "build", 0))
        });
        assert_eq!(queued_phase(&cycle.tick()), ["queued:build"]);
    }
    built("pub fn thing() {}\n", 0);
    let held = judged(0);
    let asked = waits(&cycle, &held, 0);
    assert_eq!(kinds(&card(&cycle)), ["tries"]);
    let approve = |asked: &Value| {
        let body = json!({"project": "demo", "ticket": "T-1", "question": asked["id"], "commit": asked["merge"]});
        let (code, said) = cycle.act(None, "approve-merge", &body);
        assert_eq!(code, 0, "{said}");
    };
    approve(&asked);
    let held = claim(&cycle, SHIP);
    push_status(&cycle, result("ship", "running", "", 1));
    // Ship sends it back, and other code comes.
    push_status(&cycle, result("ship", "fail", "build", 1));
    let complete = ["queue", "complete", &held.0, "--run", &held.1];
    cycle.ok(Some(SHIP), &complete);
    assert_eq!(queued_phase(&cycle.tick()), ["queued:build"]);
    built("pub fn different() {}\n", 1);
    let held = judged(1);
    let before = main_head(&cycle);
    let again = waits(&cycle, &held, 1);
    assert_eq!(main_head(&cycle), before);
    assert_ne!(again["id"], asked["id"]);
    let seen = card(&cycle);
    assert_eq!(kinds(&seen), ["changed"], "{seen}");
    assert_eq!(seen["changed"], true, "{seen}");
    approve(&again);
    let held = claim(&cycle, SHIP);
    push_status(&cycle, result("ship", "running", "", 2));
    let (code, said) = stepped(&mut merge_step(&cycle, &held.1, &by_merge()));
    assert_eq!(code, 0, "{said}");
    assert_eq!(on_record(&cycle, "merged").unwrap()["mark"], "approved");
}

/// A pass of a phase with a list and a record of its own.
fn passes_with(
    cycle: &Cycle,
    seat: &str,
    (phase, next): (&str, &str),
    list: &Value,
    proofs: &Value,
) {
    cycle.seat_run(seat, |work| {
        if phase == "build" {
            feature(work);
        }
        let mut result =
            json!({"ticket": "t-1", "phase": phase, "status": "pass", "next": next, "risk": "low"});
        result["outside"] = list.clone();
        result["proofs"] = proofs.clone();
        status(work, result);
    });
    let queued = cycle.tick();
    assert_eq!(queued_phase(&queued), [format!("queued:{next}")]);
}

const NOTHING: Value = Value::Null;

/// From triage to a queued verify: define names a service for AC1, and plan
/// and build say that nothing is outside and all is proven for real.
fn rests_on_a_service(tag: &str) -> Cycle {
    let policy = json!({"commands": {"test": "true"}, "gates": {"merge": "human"}, "limits": {"max_attempts": 9}});
    let cycle = Cycle::new(tag, policy);
    assert_eq!(choose(&cycle, "proven").0, 0);
    triaged(&cycle, "Merge me");
    let list = json!({"AC1": ["MARKER service"], "AC2": []});
    passes_with(
        &cycle,
        "delivery-define@demo",
        ("define", "plan"),
        &list,
        &NOTHING,
    );
    for (seat, way) in [
        ("delivery-plan@demo", ("plan", "build")),
        ("delivery-build@demo", ("build", "verify")),
    ] {
        passes_with(&cycle, seat, way, &json!({}), &all_real());
    }
    cycle
}

fn all_real() -> Value {
    json!({"AC1": {"how": "real"}, "AC2": {"how": "real"}})
}

fn replaced() -> Value {
    json!({"AC1": {"how": "stand-in", "why": "MARKER was replaced,\nit costs money"}})
}

const REPLACED: [&str; 2] = [
    "AC1: MARKER was replaced, it costs money",
    "AC2: verify did not say how it was proven",
];

/// Ship's claim, with a status that says all is proven for real.
fn ship_claims(cycle: &Cycle, read: u32) -> (String, String) {
    let held = claim(cycle, SHIP);
    push_status(cycle, ship_says(read));
    held
}

fn ship_says(read: u32) -> Value {
    let mut running = shipping();
    running["outside"] = json!({});
    running["proofs"] = all_real();
    running["answers_consumed"] = json!(read);
    running
}

/// Ship sends the ticket back to verify.
fn back_to_verify(cycle: &Cycle, (id, run): &(String, String), read: u32) {
    let mut back = ship_says(read);
    back["status"] = json!("fail");
    back["next"] = json!("verify");
    push_status(cycle, back);
    cycle.ok(Some(SHIP), &["queue", "complete", id, "--run", run]);
    assert_eq!(queued_phase(&cycle.tick()), ["queued:verify"]);
}

fn approve(cycle: &Cycle, asked: &Value) {
    let body = json!({"project": "demo", "ticket": "T-1", "question": asked["id"], "commit": asked["merge"]});
    let (code, said) = cycle.act(None, "approve-merge", &body);
    assert_eq!(code, 0, "{said}");
}

/// The lines on the ticket's page.
fn shown(cycle: &Cycle) -> Value {
    let output = cycle.run(None, &["api", "/api/ticket?instance=demo&ticket=T-1"]);
    let got: Value = serde_json::from_slice(&output.stdout).unwrap();
    got["stand_ins"].clone()
}

/// `ship-check` as text and as JSON.
fn checked(cycle: &Cycle, run: &str) -> (String, Value) {
    let args = ["--run", run, "ship-check", "T-1"];
    (cycle.ok(Some(SHIP), &args), cycle.json(Some(SHIP), &args))
}

#[test]
fn merging_stand_in_asks_a_person_first() {
    let cycle = rests_on_a_service("stand-in-asks");
    assert_eq!(shown(&cycle), json!([]), "verify has not passed yet");
    passes_with(
        &cycle,
        VERIFY,
        ("verify", "review"),
        &json!({}),
        &replaced(),
    );
    assert_eq!(shown(&cycle), json!(REPLACED));
    passes_with(&cycle, REVIEW, ("review", "ship"), &json!({}), &all_real());
    let held = ship_claims(&cycle, 0);
    let (code, said) = stepped(&mut merge_step(&cycle, &held.1, "touch ../ran"));
    assert_eq!(code, 3, "{said}");
    let case = json!([{"kind": "stand-in", "about": REPLACED}]);
    assert_eq!(said["cases"], case);
    let words = "outside dependencies not proven for real";
    let pull_request = format!(
        "for the pull request, not tried for real:\n- {}\n- {}",
        REPLACED[0], REPLACED[1]
    );
    let (text, value) = checked(&cycle, &held.1);
    let nested = format!("- {words}:\n  - {}\n  - {}\n", REPLACED[0], REPLACED[1]);
    assert!(text.contains(&nested), "{text}");
    assert!(text.trim_end().ends_with(&pull_request), "{text}");
    assert_eq!((&value["person"], &value["cases"]), (&json!(true), &case));
    assert_eq!(value["stand_ins"], json!(REPLACED));
    let asked = waits(&cycle, &held, 0);
    assert_eq!(card(&cycle)["cases"], case);
    assert_eq!(shown(&cycle), json!(REPLACED));
    // Later steps carry define's list and verify's record on, as the contract says.
    let list = json!({"AC1": ["MARKER service"], "AC2": []});
    let mut carried = ship_says(0);
    carried["status"] = json!("blocked");
    carried["next"] = json!("human");
    carried["outside"] = list.clone();
    carried["proofs"] = replaced();
    push_status(&cycle, carried);
    let route = cycle.json(None, &["route", "T-1"]);
    assert_eq!(route["status"]["phase"], "ship", "{route}");
    let page = cycle.json(None, &["api", "/api/ticket?instance=demo&ticket=T-1"]);
    assert_eq!(page["status"]["outside"], list);
    assert_eq!(page["status"]["proofs"], replaced());

    // Everywhere else the case has fixed words only.
    let brief = cycle.home().join("instances/demo/packets/t-1-human.md");
    let brief = fs::read_to_string(brief).unwrap();
    assert!(
        brief.contains(&format!("- {words}: listed on the ticket's page\n")),
        "{brief}"
    );
    let told = [
        brief,
        cycle.events(),
        cycle.json(None, &["queue", "list"]).to_string(),
        route.to_string(),
        cycle.ok(None, &["api", "/api/board"]),
        cycle.ok(None, &["api", "/api/work"]),
    ];
    for text in &told {
        assert!(!text.contains("MARKER") && !text.contains("AC1"), "{text}");
    }
    assert!(route["route"].as_str().unwrap().contains(words), "{route}");

    approve(&cycle, &asked);
    let held = ship_claims(&cycle, 1);
    let (text, value) = checked(&cycle, &held.1);
    assert!(text.contains("no person is needed"), "{text}");
    assert!(text.trim_end().ends_with(&pull_request), "{text}");
    assert_eq!(
        (&value["person"], &value["cases"]),
        (&json!(false), &json!([]))
    );
    assert_eq!(value["stand_ins"], json!(REPLACED));
    let (code, said) = stepped(&mut merge_step(&cycle, &held.1, &by_merge()));
    assert_eq!(code, 0, "{said}");
    let mark = on_record(&cycle, "merged").unwrap();
    assert_eq!(mark["mark"], "approved");
    assert_eq!(mark["judged"]["cases"], case);
    // After the merge as it was then, whatever the records say later.
    let (text, value) = checked(&cycle, &held.1);
    assert!(
        text.contains("already merged") && text.trim_end().ends_with(&pull_request),
        "{text}"
    );
    assert_eq!(value["stand_ins"], json!(REPLACED));
    let list = cycle.home().join("instances/demo/merges/t-1/outside.json");
    fs::remove_file(list).unwrap();
    assert_eq!(shown(&cycle), json!(REPLACED));
}

/// Nothing outside: what is said and shown is what it was before this case.
#[test]
fn merging_stand_in_says_nothing_when_nothing_counts() {
    let cycle = Cycle::new("stand-in-none", json!({"commands": {"test": "true"}}));
    let held = at_ship(&cycle, feature);
    let (text, value) = checked(&cycle, &held.1);
    let commit = value["oid"].as_str().unwrap();
    let wanted = format!(
        "{commit} is proven\nno person is needed: `factory merge T-1 -- <command>` merges it"
    );
    assert_eq!(text.trim_end(), wanted);
    assert_eq!(value["stand_ins"], json!([]));
    assert_eq!(shown(&cycle), json!([]));
    let (code, said) = stepped(&mut merge_step(&cycle, &held.1, &by_merge()));
    assert_eq!(code, 0, "{said}");
    closes(&cycle, &held, said["merged_sha"].as_str().unwrap());
    // As one merged before this was kept: no list, and no mark either.
    let records = cycle.home().join("instances/demo/merges/t-1");
    fs::remove_file(records.join("outside.json")).unwrap();
    assert_eq!(shown(&cycle), json!([]));
    fs::remove_file(records.join("merged.json")).unwrap();
    assert_eq!(shown(&cycle), json!([]));
}

/// A later verify pass replaces what verify and review said before.
#[test]
fn merging_stand_in_ends_once_it_is_proven_for_real() {
    let cycle = rests_on_a_service("stand-in-ends");
    passes_with(&cycle, VERIFY, ("verify", "review"), &NOTHING, &all_real());
    passes_with(&cycle, REVIEW, ("review", "ship"), &NOTHING, &replaced());
    let held = ship_claims(&cycle, 0);
    let (code, said) = stepped(&mut merge_step(&cycle, &held.1, "touch ../ran"));
    assert_eq!(code, 3, "{said}");
    assert_eq!(said["cases"][0]["about"], json!([REPLACED[0]]));
    back_to_verify(&cycle, &held, 0);
    passes_with(&cycle, VERIFY, ("verify", "review"), &NOTHING, &all_real());
    passes_with(&cycle, REVIEW, ("review", "ship"), &NOTHING, &all_real());
    assert_eq!(shown(&cycle), json!([]));
    let held = ship_claims(&cycle, 0);
    let (code, said) = stepped(&mut merge_step(&cycle, &held.1, &by_merge()));
    assert_eq!(code, 0, "{said}");
    assert_eq!(on_record(&cycle, "merged").unwrap()["mark"], "alone");
}

/// What review weakened still counts when verify's receipt could not be read
/// at first, and an earlier review does not take its place meanwhile.
#[test]
fn merging_stand_in_outlasts_a_verify_receipt_that_could_not_be_read() {
    for outage in ["unreadable", "missing"] {
        let cycle = rests_on_a_service(&format!("stand-in-{outage}"));
        passes_with(&cycle, VERIFY, ("verify", "review"), &NOTHING, &all_real());
        passes_with(&cycle, REVIEW, ("review", "ship"), &NOTHING, &all_real());
        let held = ship_claims(&cycle, 0);
        back_to_verify(&cycle, &held, 0);
        passes_with(&cycle, VERIFY, ("verify", "review"), &NOTHING, &all_real());
        cycle.seat_run(REVIEW, |work| {
            let mut result = ship_says(0);
            result["phase"] = json!("review");
            result["status"] = json!("pass");
            result["proofs"] = replaced();
            status(work, result);
        });

        let receipts = cycle.home().join("instances/demo/verdicts/t-1");
        let (receipt, aside) = (receipts.join("verify.json"), receipts.join("aside"));
        fs::rename(&receipt, &aside).unwrap();
        if outage == "unreadable" {
            // A folder cannot be read as a file, whoever runs the test.
            fs::create_dir(&receipt).unwrap();
        }
        let route = cycle.json(None, &["advance", "T-1"]);
        assert_eq!(route["phase"], "verify", "{outage}: {route}");
        assert!(!receipts.join("review.json").exists(), "{outage}");
        if outage == "unreadable" {
            fs::remove_dir(&receipt).unwrap();
        }
        fs::rename(&aside, &receipt).unwrap();

        cycle.tick();
        assert_eq!(shown(&cycle), json!([REPLACED[0]]), "{outage}");
        let held = ship_claims(&cycle, 0);
        let (_, value) = checked(&cycle, &held.1);
        assert_eq!(value["person"], true, "{outage}: {value}");
        assert_eq!(value["stand_ins"], json!([REPLACED[0]]), "{outage}");
        let before = main_head(&cycle);
        let (code, said) = stepped(&mut merge_step(&cycle, &held.1, &by_merge()));
        assert_eq!(code, 3, "{outage}: {said}");
        assert_eq!(main_head(&cycle), before, "{outage}");

        // A later verify pass still replaces it.
        back_to_verify(&cycle, &held, 0);
        passes_with(&cycle, VERIFY, ("verify", "review"), &NOTHING, &all_real());
        assert_eq!(shown(&cycle), json!([]), "{outage}");
    }
}

#[test]
fn merging_stand_in_approval_outlasts_another_verify_of_the_same_code() {
    let cycle = rests_on_a_service("stand-in-kept");
    passes_with(&cycle, VERIFY, ("verify", "review"), &NOTHING, &replaced());
    passes_with(&cycle, REVIEW, ("review", "ship"), &NOTHING, &NOTHING);
    let held = ship_claims(&cycle, 0);
    approve(&cycle, &waits(&cycle, &held, 0));
    let held = ship_claims(&cycle, 1);
    back_to_verify(&cycle, &held, 1);
    for (seat, phase, next) in [(VERIFY, "verify", "review"), (REVIEW, "review", "ship")] {
        cycle.seat_run(seat, |work| {
            let mut result = ship_says(1);
            result["phase"] = json!(phase);
            result["status"] = json!("pass");
            result["next"] = json!(next);
            result["proofs"] = replaced();
            status(work, result);
        });
        assert_eq!(queued_phase(&cycle.tick()), [format!("queued:{next}")]);
    }
    let held = ship_claims(&cycle, 1);
    let (code, said) = stepped(&mut merge_step(&cycle, &held.1, &by_merge()));
    assert_eq!(code, 0, "{said}");
    let mark = on_record(&cycle, "merged").unwrap();
    assert_eq!(mark["mark"], "approved");
    assert_eq!(mark["judged"]["cases"][0]["kind"], "stand-in");
}

#[test]
fn merging_choice_counts_for_tickets_that_wait() {
    let cycle = asks_first("merging-waiting");
    let held = at_ship(&cycle, feature);
    let asked = waits(&cycle, &held, 0);
    assert_eq!(choose(&cycle, "proven").0, 0);
    assert_eq!(queued_phase(&cycle.tick()), ["queued:ship"]);
    assert_eq!(questions(&cycle), 0);
    assert_eq!(cycle.item_status(asked["id"].as_str().unwrap()), "done");
    let item = cycle.open_item(SHIP);
    let packet = fs::read_to_string(item["body_file"].as_str().unwrap()).unwrap();
    assert!(packet.contains("Factory route: ship is due"), "{packet}");
    // Back again: the queued run is not due, and the person is asked.
    assert_eq!(choose(&cycle, "ask").0, 0);
    let id = item["id"].as_str().unwrap();
    let claim_it = ["queue", "claim", id, "--by", SHIP];
    assert!(!cycle.run(Some(SHIP), &claim_it).status.success());
    assert_eq!(queued_phase(&cycle.tick()), ["human:answer"]);
    assert_eq!(questions(&cycle), 1);
    // By the file, for a person who chose nothing.
    assert_eq!(choose(&cycle, "file").0, 0);
    push_main(
        &cycle,
        "docs/sdlc/config.json",
        r#"{"commands": {"test": "true"}, "gates": {"merge": "auto"}}"#,
    );
    cycle.tick();
    cycle.tick();
    assert_eq!(questions(&cycle), 0);
    cycle.open_item(SHIP);
}

#[test]
fn merging_choice_leaves_other_reasons_to_wait_alone() {
    let cycle = asks_first("merging-others");
    let held = at_ship(&cycle, |work| write(work, "Makefile", "x:\n"));
    let risk = cycle.home().join("instances/demo/merges/t-1/risk.json");
    let low = fs::read_to_string(&risk).unwrap();
    fs::write(&risk, low.replace("\"low\"", "\"high\"")).unwrap();
    let asked = waits(&cycle, &held, 0);
    assert_eq!(kinds(&card(&cycle)), ["every-merge", "human-risk"]);
    // Another case holds: the same question, with what holds now.
    assert_eq!(choose(&cycle, "proven").0, 0);
    cycle.tick();
    assert_eq!(cycle.open_item("human@demo")["id"], asked["id"]);
    assert_eq!(kinds(&card(&cycle)), ["human-risk"]);
    let brief = fs::read_to_string(asked["body_file"].as_str().unwrap()).unwrap();
    assert!(brief.contains("a risk kept for people: high") && !brief.contains("every merge"));
    // A question ship asks itself is not about the merge alone.
    fs::write(&risk, &low).unwrap();
    push_status(
        &cycle,
        json!({"ticket": "t-1", "phase": "ship", "status": "blocked", "next": "human", "questions": [{"id": "Q1", "question": "Which release?", "recommendation": "the next"}]}),
    );
    cycle.tick();
    assert_eq!(questions(&cycle), 1);
    assert_eq!(card(&cycle), Value::Null);
    let brief = cycle.open_item("human@demo");
    let brief = fs::read_to_string(brief["body_file"].as_str().unwrap()).unwrap();
    assert!(brief.contains("Which release?"), "{brief}");
}

#[test]
fn merging_survives_a_crash_after_the_approval_was_written() {
    let cycle = asks_first("merging-crash");
    let held = at_ship(&cycle, feature);
    let asked = waits(&cycle, &held, 0);
    let given = json!([{"by": "someone", "at": "2026-01-01T00:00:00Z", "commit": asked["merge"], "question": asked["id"]}]);
    let path = cycle
        .home()
        .join("instances/demo/merges/t-1/approvals.json");
    fs::write(path, given.to_string()).unwrap();
    assert_eq!(queued_phase(&cycle.tick()), ["queued:ship"]);
    let ticket = cycle.json(None, &["ticket", "show", "T-1"]);
    assert_eq!(ticket["ticket"]["answers_recorded"], 1, "{ticket}");
    assert_eq!(questions(&cycle), 0);
}

#[test]
fn merging_asks_about_a_ship_the_earlier_version_blocked() {
    let cycle = asks_first("merging-earlier");
    let (id, run) = at_ship(&cycle, feature);
    cycle.ok(Some(SHIP), &["--run", &run, "ship-check", "T-1"]);
    let cleared = cycle
        .home()
        .join("instances/demo/verdicts/t-1/cleared.json");
    let mut old: Value = serde_json::from_str(&fs::read_to_string(&cleared).unwrap()).unwrap();
    old.as_object_mut().unwrap().remove("person").unwrap();
    fs::write(&cleared, old.to_string()).unwrap();
    stops(
        &cycle,
        (&id, &run),
        json!({"ticket": "t-1", "phase": "ship", "status": "blocked", "next": "human", "questions": [{"id": "Q1", "question": "May I merge?", "recommendation": "yes"}]}),
    );
    assert_eq!(queued_phase(&cycle.tick()), ["human:answer"]);
    let asked = cycle.open_item("human@demo");
    assert_eq!(asked["merge"], old["oid"], "{asked}");
    assert_eq!(kinds(&card(&cycle)), ["every-merge"]);
}

/// Merged by hand while the question waited.
#[test]
fn merging_by_hand_is_marked_as_outside() {
    let cycle = asks_first("merging-outside");
    let held = at_ship(&cycle, feature);
    waits(&cycle, &held, 0);
    let work = cycle.work();
    git(&work, &["fetch", "--quiet", "origin"]);
    git(&work, &["checkout", "--quiet", "-B", "main", "origin/main"]);
    git(&work, &["merge", "--quiet", "--squash", "origin/t-1"]);
    git(&work, &["commit", "--quiet", "-m", "by hand"]);
    git(&work, &["push", "--quiet", "origin", "main"]);
    let merged = main_head(&cycle);
    // Ship finishes what is left, without a merge.
    assert_eq!(queued_phase(&cycle.tick()), ["queued:ship"]);
    assert_eq!(questions(&cycle), 0);
    let held = claim(&cycle, SHIP);
    push_status(&cycle, shipping());
    let (code, said) = stepped(&mut merge_step(&cycle, &held.1, "touch ../ran"));
    assert_eq!((code, &said["merged_sha"]), (0, &json!(merged)), "{said}");
    assert!(!cycle.root.join("ran").exists());
    closes(&cycle, &held, &merged);
    let mark = on_record(&cycle, "merged").unwrap();
    assert_eq!(mark["mark"], "outside", "{mark}");
    assert_eq!(mark["merged"], merged);
    let told = events_of(&cycle, "merged");
    assert_eq!(told.len(), 1, "{told:?}");
    let output = cycle.run(None, &["api", "/api/merged"]);
    let list: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(list["merged"][0]["mark"], "outside");
}

/// A ticket the earlier version cleared and merged has no mark.
#[test]
fn merging_leaves_tickets_of_the_earlier_version_unmarked() {
    let cycle = Cycle::new("merging-unmarked", json!({"commands": {"test": "true"}}));
    let held = at_ship(&cycle, feature);
    cycle.ok(Some(SHIP), &["--run", &held.1, "ship-check", "T-1"]);
    let cleared = cycle
        .home()
        .join("instances/demo/verdicts/t-1/cleared.json");
    let mut old: Value = serde_json::from_str(&fs::read_to_string(&cleared).unwrap()).unwrap();
    old.as_object_mut().unwrap().remove("person").unwrap();
    fs::write(&cleared, old.to_string()).unwrap();
    let merged = merge_ticket(&cycle.work(), &[]);
    closes(&cycle, &held, &merged);
    assert!(on_record(&cycle, "merged").is_none());
    assert!(events_of(&cycle, "merged").is_empty());
}

// ---- usage limits

const BUILD: &str = "delivery-build@demo";

fn from_now(minutes: i64) -> chrono::DateTime<chrono::Utc> {
    chrono::Utc::now() + chrono::Duration::minutes(minutes)
}

/// Claude Code's record of a request it was refused at a usage limit.
fn claude_refusal(kind: &str, resets: chrono::DateTime<chrono::Utc>) -> Value {
    json!({
        "type": "assistant", "isSidechain": false, "timestamp": from_now(0).to_rfc3339(),
        "message": {"role": "assistant", "content": [{"type": "text", "text": "SECRET-TEXT"}]},
        "isApiErrorMessage": true, "error": "rate_limit", "apiError": "usage_limit_reached",
        "quotaLimits": {"rateLimitType": kind, "resetsAt": resets.timestamp()},
    })
}

/// Codex's record of a turn that ended at a usage limit.
fn codex_stop() -> Value {
    json!({"timestamp": from_now(0).to_rfc3339(), "type": "event_msg", "payload": {
        "type": "task_complete",
        "error": {"message": "SECRET-TEXT", "codex_error_info": "usage_limit_exceeded"},
    }})
}

/// Codex's record of its usage: how much of the 5 hours and of the week is
/// used up, and when each resets. `None`: it names no windows.
fn codex_usage(windows: Option<[(f64, chrono::DateTime<chrono::Utc>); 2]>) -> Value {
    let window = |at: usize, minutes: i64| {
        windows.map(|windows| {
            let (used, resets) = windows[at];
            json!({"used_percent": used, "window_minutes": minutes, "resets_at": resets.timestamp()})
        })
    };
    json!({"timestamp": from_now(0).to_rfc3339(), "type": "event_msg", "payload": {
        "type": "token_count",
        "rate_limits": {"limit_name": null, "primary": window(0, 300), "secondary": window(1, 10080),
            "rate_limit_reached_type": "workspace_owner_credits_depleted"},
    }})
}

/// The file of the fake Codex session of a run.
fn codex_file(home: &Path, run: &str) -> PathBuf {
    let mut folders = vec![home.join(".codex/sessions")];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.ends_with(format!("rollout-x-id-{run}.jsonl")) {
                return path;
            }
        }
    }
    panic!("no session file of {run}");
}

impl Cycle {
    /// Add records to the session file of a run.
    fn session_adds(&self, run: &str, records: &[Value]) {
        use std::io::Write as _;
        self.started_with(run);
        let record = self.run_record(run);
        let home = self.root.join("user-home");
        let file = if record["runtime"] == "codex" {
            codex_file(&home, run)
        } else {
            let id = record["agent_session"].as_str().unwrap();
            home.join(format!(".claude/projects/x/{id}.jsonl"))
        };
        let mut file = fs::OpenOptions::new().append(true).open(file).unwrap();
        for record in records {
            writeln!(file, "{record}").unwrap();
        }
    }

    /// File work without a ticket for a seat, and return the item's id.
    fn plain_work(&self, instance: &str, seat: &str) -> String {
        let args = [
            "--instance",
            instance,
            "queue",
            "create",
            "--destination",
            seat,
        ];
        let made = self.json(None, &[&args[..], &["--summary", "work"]].concat());
        made["id"].as_str().unwrap().to_string()
    }

    /// Another project of this factory home, with the same seats.
    fn second_project(&self) {
        let dir = self.home().join("instances");
        let text = fs::read_to_string(dir.join("demo/instance.json")).unwrap();
        fs::create_dir_all(dir.join("other")).unwrap();
        let text = text
            .replace("@demo", "@other")
            .replace("factory-demo-", "factory-other-");
        let mut other: Value = serde_json::from_str(&text).unwrap();
        other["name"] = json!("other");
        for seat in other["seats"].as_array_mut().unwrap() {
            if seat.get("run_template").is_some() {
                seat["run_template"]["capacity"] = json!(2);
            }
        }
        fs::write(dir.join("other/instance.json"), other.to_string()).unwrap();
    }

    fn pauses(&self) -> Value {
        let file = self.home().join("state/pauses.json");
        serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
    }

    fn pause_of(&self, harness: &str) -> Value {
        self.pauses()["harnesses"][harness]["pause"].clone()
    }

    /// The limit has reset meanwhile.
    fn pause_is_over(&self, harness: &str) {
        let mut pauses = self.pauses();
        pauses["harnesses"][harness]["pause"]["until"] = json!(from_now(-1));
        fs::write(self.home().join("state/pauses.json"), pauses.to_string()).unwrap();
    }

    fn started(&self, report: &Value) -> usize {
        report["runs_started"].as_array().unwrap().len()
    }
}

/// A per-run build seat on Claude Code with one item, whose run has started.
fn limits_cycle(tag: &str) -> Option<(Cycle, String)> {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return None;
    }
    let cycle = Cycle::new(tag, json!({"commands": {"test": "true"}})).with_per_run_seat(BUILD);
    let id = cycle.plain_work("demo", BUILD);
    cycle.tick();
    Some((cycle, id))
}

#[test]
fn limits_of_five_hours_pause_the_harness_until_the_reset() {
    a_limit_pauses_the_harness_until_the_reset("five_hour", "five-hour");
}

#[test]
fn limits_of_a_week_pause_the_harness_until_the_reset() {
    a_limit_pauses_the_harness_until_the_reset("seven_day", "weekly");
}

fn a_limit_pauses_the_harness_until_the_reset(kind: &str, word: &str) {
    let Some((cycle, id)) = limits_cycle(&format!("lim-{word}")) else {
        return;
    };
    cycle.second_project();
    let busy = cycle.plain_work("other", "delivery-build@other");
    cycle.tick();
    let at_work = format!("=factory-other-run-{busy}-r1");
    assert!(cycle.tmux(&["has-session", "-t", &at_work]));
    cycle.edit_seat(BUILD, |seat| {
        seat["run_template"]["retry_model"] = json!("large")
    });

    let run = format!("{id}-r1");
    let reset = from_now(60);
    cycle.session_adds(&run, &[claude_refusal(kind, reset)]);
    let report = cycle.tick();
    assert_eq!(report["limited"], json!([id]), "{report}");
    assert_eq!(report["errors"], json!([]), "{report}");
    assert_eq!(cycle.started(&report), 0, "{report}");
    let record = cycle.run_record(&run);
    assert_eq!(record["outcome"], "usage-limit", "{record}");
    assert_eq!(record["session_closed"], true, "{record}");
    assert!(!cycle.has_session(&run));
    let item = cycle.open_item(BUILD);
    assert_eq!(item["status"], "queued", "{item}");
    assert!(item.get("retries").is_none(), "{item}");
    let pause = cycle.pause_of("claude-code");
    assert_eq!(pause["kind"], word, "{pause}");
    assert_eq!(pause["known"], true, "{pause}");
    let until: chrono::DateTime<chrono::Utc> = pause["until"].as_str().unwrap().parse().unwrap();
    assert_eq!(until.timestamp(), reset.timestamp());

    // Nothing starts in either project, and the session at work stays.
    cycle.plain_work("other", "delivery-build@other");
    let report = cycle.tick();
    assert_eq!(cycle.started(&report), 0, "{report}");
    assert_eq!(report["errors"], json!([]), "{report}");
    assert!(cycle.tmux(&["has-session", "-t", &at_work]));

    cycle.pause_is_over("claude-code");
    let report = cycle.tick();
    assert_eq!(cycle.started(&report), 2, "{report}");
    let next = cycle.run_record(&format!("{id}-r2"));
    // Another session, and no retry.
    assert_ne!(next["agent_session"], record["agent_session"]);
    assert!(next.get("model").is_none(), "{next}");
    let events = cycle.events();
    assert!(events.contains("harness-paused") && events.contains("run-limited"));
    assert!(!events.contains("SECRET-TEXT") && !events.contains("run-taken-back"));
    assert!(!cycle.pauses().to_string().contains("SECRET-TEXT"));
}

#[test]
fn limits_noticed_after_the_reset_lead_to_a_new_run_at_once() {
    let Some((cycle, id)) = limits_cycle("lim-late") else {
        return;
    };
    let mut stop = claude_refusal("five_hour", from_now(-1));
    stop["timestamp"] = json!(from_now(-9));
    cycle.session_adds(&format!("{id}-r1"), &[stop]);
    let report = cycle.tick();
    assert_eq!(report["limited"], json!([id]), "{report}");
    assert_eq!(cycle.started(&report), 1, "{report}");
    assert!(!cycle.has_session(&format!("{id}-r1")));
    assert!(cycle.has_session(&format!("{id}-r2")));
    assert!(!cycle.events().contains("harness-paused"));
}

#[test]
fn limits_that_are_only_quoted_or_over_pause_nothing() {
    let Some((cycle, id)) = limits_cycle("lim-quoted") else {
        return;
    };
    let run = format!("{id}-r1");
    let stop = claude_refusal("five_hour", from_now(60));
    let quoted = stop.to_string();
    let mut subagent = stop.clone();
    subagent["isSidechain"] = json!(true);
    cycle.session_adds(
        &run,
        &[
            json!({"type": "user", "message": {"content": quoted}}),
            json!({"type": "assistant", "message": {"content": [{"type": "text", "text": quoted}]}}),
            json!({"type": "user", "toolUseResult": stop, "message": {"content": quoted}}),
            claude_refusal("seven_day_opus", from_now(60)),
            stop.clone(),
            json!({"type": "assistant", "message": {"content": "on it"}}),
            subagent,
        ],
    );
    // Another session's file says nothing about this run.
    let other = cycle.root.join("user-home/.claude/projects/x/other.jsonl");
    fs::write(other, format!("{stop}\n")).unwrap();
    let report = cycle.tick();
    assert_eq!(report["limited"], json!([]), "{report}");
    assert_eq!(cycle.item_status(&id), "claimed");
    assert!(!cycle.home().join("state/pauses.json").exists());
}

#[test]
fn limits_that_cannot_be_read_are_handled_as_before() {
    let Some((cycle, id)) = limits_cycle("lim-unread") else {
        return;
    };
    let goes_silent = |run: &str| {
        cycle.started_with(run);
        let mut record = cycle.run_record(run);
        record["started_at"] = json!(from_now(-40));
        record["heartbeat_at"] = json!(from_now(-40));
        fs::write(cycle.run_file(run), record.to_string()).unwrap();
        let session = record["agent_session"].as_str().unwrap().to_string();
        cycle
            .root
            .join(format!("user-home/.claude/projects/x/{session}.jsonl"))
    };
    let missing = goes_silent(&format!("{id}-r1"));
    fs::remove_file(missing).unwrap();
    assert_eq!(cycle.tick()["taken_back"], json!([id]));
    let broken = goes_silent(&format!("{id}-r2"));
    fs::write(broken, b"{\"type\": \xff\n{\n").unwrap();
    assert_eq!(cycle.tick()["taken_back"], json!([id]));
    assert_eq!(cycle.open_item(BUILD)["retries"], 2);
}

#[test]
fn limits_go_on_after_a_record_of_pauses_that_cannot_be_read() {
    let Some((cycle, id)) = limits_cycle("lim-broken") else {
        return;
    };
    // A record of the pauses that cannot be read is reported and holds
    // nothing; the next stop writes it anew.
    fs::write(cycle.home().join("state/pauses.json"), "{\"harnesses\": 3").unwrap();
    let run = format!("{id}-r1");
    let stop = claude_refusal("five_hour", from_now(60));
    let again = cycle.plain_work("demo", BUILD);
    cycle.edit_seat(BUILD, |seat| seat["run_template"]["capacity"] = json!(2));
    let report = cycle.tick();
    assert_eq!(cycle.started(&report), 1, "{report}");
    assert!(cycle.has_session(&format!("{again}-r1")));
    let errors = report["errors"].to_string();
    assert_eq!(errors.matches("counts as no pause").count(), 1, "{errors}");
    cycle.session_adds(&run, &[stop]);
    cycle.tick();
    assert_eq!(cycle.pause_of("claude-code")["kind"], "five-hour");
    assert_eq!(cycle.tick()["errors"], json!([]));
}

/// `limits_cycle` with the build seat on Codex.
fn limits_codex_cycle(tag: &str) -> Option<(Cycle, String)> {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return None;
    }
    let cycle = Cycle::new(tag, json!({"commands": {"test": "true"}})).with_per_run_seat(BUILD);
    cycle.edit_seat(BUILD, |seat| {
        seat["run_template"]["runtime"] = json!("codex");
        seat["run_template"]["capacity"] = json!(2);
    });
    let id = cycle.plain_work("demo", BUILD);
    cycle.tick();
    Some((cycle, id))
}

#[test]
fn limits_codex_pause_until_the_later_full_window_resets() {
    let Some((cycle, id)) = limits_codex_cycle("lim-codex") else {
        return;
    };
    let run = format!("{id}-r1");
    // A full window alone is no stop.
    let (hours, week) = (from_now(60), from_now(3000));
    cycle.session_adds(&run, &[codex_usage(Some([(100.0, hours), (100.0, week)]))]);
    assert_eq!(cycle.tick()["limited"], json!([]));
    // The session was found by its prompt, and is known from now on.
    assert_eq!(cycle.run_record(&run)["agent_session"], format!("id-{run}"));

    cycle.session_adds(&run, &[codex_stop()]);
    let report = cycle.tick();
    assert_eq!(report["limited"], json!([id]), "{report}");
    assert_eq!(cycle.started(&report), 0, "{report}");
    assert_eq!(cycle.run_record(&run)["outcome"], "usage-limit");
    let pause = cycle.pause_of("codex");
    assert_eq!(pause["kind"], "weekly", "{pause}");
    let until: chrono::DateTime<chrono::Utc> = pause["until"].as_str().unwrap().parse().unwrap();
    assert_eq!(until.timestamp(), week.timestamp());
    // Claude Code is not paused.
    assert_eq!(cycle.pause_of("claude-code"), Value::Null);
    assert!(!cycle.events().contains("SECRET-TEXT"));

    cycle.pause_is_over("codex");
    assert_eq!(cycle.started(&cycle.tick()), 1);
}

#[test]
fn limits_codex_does_not_borrow_a_later_runs_window() {
    let Some((cycle, first)) = limits_codex_cycle("lim-codex-later") else {
        return;
    };
    let run = format!("{first}-r1");
    let mut record = cycle.run_record(&run);
    record["started_at"] = json!(from_now(-30));
    fs::write(cycle.run_file(&run), record.to_string()).unwrap();
    let later = cycle.plain_work("demo", BUILD);
    cycle.tick();
    let windows = Some([(100.0, from_now(600)), (4.0, from_now(3000))]);
    cycle.session_adds(&format!("{later}-r1"), &[codex_usage(windows)]);
    cycle.session_adds(&run, &[codex_usage(None), codex_stop()]);
    let report = cycle.tick();
    assert_eq!(report["limited"], json!([first]), "{report}");
    let pause = cycle.pause_of("codex");
    assert_eq!(pause["known"], false, "{pause}");
}

#[test]
fn limits_codex_time_comes_from_another_run_when_its_own_file_has_none() {
    let Some((cycle, first)) = limits_codex_cycle("lim-codex-other") else {
        return;
    };
    let id = cycle.plain_work("demo", BUILD);
    cycle.tick();
    let reset = from_now(60);
    let windows = Some([(100.0, reset), (4.0, from_now(3000))]);
    cycle.session_adds(&format!("{first}-r1"), &[codex_usage(windows)]);
    // A session that is not the factory's says nothing, however new.
    let home = cycle.root.join("user-home");
    let mine = codex_file(&home, &format!("{first}-r1"));
    let own = codex_usage(Some([(100.0, from_now(200)), (100.0, from_now(4000))]));
    fs::write(
        mine.with_file_name("rollout-x-person.jsonl"),
        format!("{own}\n"),
    )
    .unwrap();

    cycle.session_adds(&format!("{id}-r1"), &[codex_usage(None), codex_stop()]);
    let report = cycle.tick();
    assert_eq!(report["limited"], json!([id]), "{report}");
    let pause = cycle.pause_of("codex");
    assert_eq!(
        (&pause["kind"], &pause["known"]),
        (&json!("five-hour"), &json!(true)),
        "{pause}"
    );
    let until: chrono::DateTime<chrono::Utc> = pause["until"].as_str().unwrap().parse().unwrap();
    assert_eq!(until.timestamp(), reset.timestamp());
    assert!(cycle.has_session(&format!("{first}-r1")));
}

#[test]
fn limits_wrap_up_ends_the_run_only_while_its_item_is_open() {
    let Some((cycle, id)) = limits_cycle("lim-wrap") else {
        return;
    };
    let run = format!("{id}-r1");
    let note = json!({"type": "user", "isMeta": true, "usageLimitNote": "wrap_up"});
    let end = || json!({"type": "system", "subtype": "turn_duration", "timestamp": from_now(0).to_rfc3339()});
    cycle.session_adds(&run, std::slice::from_ref(&note));
    assert_eq!(cycle.tick()["limited"], json!([]));
    cycle.session_adds(&run, &[end()]);
    assert_eq!(cycle.tick()["limited"], json!([id]));
    let pause = cycle.pause_of("claude-code");
    assert_eq!(
        (&pause["kind"], &pause["known"]),
        (&json!("five-hour"), &json!(false)),
        "{pause}"
    );

    // The next one completes its item first.
    cycle.pause_is_over("claude-code");
    cycle.tick();
    let run = format!("{id}-r2");
    cycle.session_adds(&run, &[note]);
    cycle.ok(Some(BUILD), &["queue", "complete", &id, "--run", &run]);
    let before = cycle.pauses();
    cycle.session_adds(&run, &[end()]);
    assert_eq!(cycle.tick()["limited"], json!([]));
    assert_eq!(cycle.run_record(&run)["outcome"], "done");
    assert_eq!(cycle.pauses(), before);
}

/// Minutes from the stop to the end of the pause.
fn minutes_of(pause: &Value) -> i64 {
    let time = |key: &str| -> chrono::DateTime<chrono::Utc> {
        pause[key].as_str().unwrap().parse().unwrap()
    };
    (time("until") - time("since")).num_minutes()
}

#[test]
fn limits_unknown_wait_longer_each_time_until_a_run_ends_otherwise() {
    let Some((cycle, id)) = limits_cycle("lim-unknown") else {
        return;
    };
    // No time on record. Each command is a new process.
    let stop = || claude_refusal("five_hour", from_now(-1));
    cycle.session_adds(&format!("{id}-r1"), &[stop()]);
    cycle.tick();
    let pause = cycle.pause_of("claude-code");
    assert_eq!(
        (minutes_of(&pause), &pause["known"]),
        (5, &json!(false)),
        "{pause}"
    );
    let over = || {
        let mut pauses = cycle.pauses();
        let harness = &mut pauses["harnesses"]["claude-code"];
        harness["pause"]["until"] = json!(from_now(-1));
        harness["unknown"]["until"] = json!(from_now(-1));
        fs::write(cycle.home().join("state/pauses.json"), pauses.to_string()).unwrap();
    };
    over();
    cycle.tick();
    cycle.session_adds(&format!("{id}-r2"), &[stop()]);
    cycle.tick();
    assert_eq!(minutes_of(&cycle.pause_of("claude-code")), 10);

    over();
    cycle.tick();
    let run = format!("{id}-r3");
    cycle.ok(Some(BUILD), &["queue", "complete", &id, "--run", &run]);
    let next = cycle.plain_work("demo", BUILD);
    cycle.tick();
    cycle.session_adds(&format!("{next}-r1"), &[stop()]);
    cycle.tick();
    assert_eq!(minutes_of(&cycle.pause_of("claude-code")), 5);
}

/// A ticket whose build run has started, with two attempts for each phase.
fn limits_tries_cycle(tag: &str) -> Option<Cycle> {
    tries_cycle(tag, "claude-code")
}

fn tries_cycle(tag: &str, harness: &str) -> Option<Cycle> {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return None;
    }
    let config = json!({"commands": {"test": "true"}, "limits": {"max_attempts": 2}});
    let cycle = Cycle::new(tag, config).with_per_run_seat(BUILD);
    cycle.edit_seat(BUILD, |seat| {
        seat["run_template"]["runtime"] = json!(harness);
        seat["run_template"]["retry_model"] = json!("large")
    });
    to_build(&cycle, "Build on");
    cycle.tick();
    Some(cycle)
}

/// The run at work on the build. Its agent claims the phase, as attempt
/// `attempt`, and pushes some work.
fn claims_build(cycle: &Cycle, attempt: u32) -> String {
    let item = cycle.open_item(BUILD);
    assert_eq!(item["status"], "claimed", "{item}");
    cycle.push_ticket("start build", |work| {
        write(work, "src/a.rs", &format!("pub fn a{attempt}() {{}}\n"));
        let mut value = result("build", "running", "verify");
        value["attempts"] = json!({"build": attempt});
        status(work, value);
    });
    item["run"].as_str().unwrap().to_string()
}

/// The run stops at a limit that has reset by now, and the next one starts.
fn stops_and_goes_on(cycle: &Cycle, run: &str) {
    let mut stop = claude_refusal("five_hour", from_now(-1));
    stop["timestamp"] = json!(from_now(-9));
    cycle.session_adds(run, &[stop]);
    cycle.tick();
    assert_eq!(cycle.run_record(run)["outcome"], "usage-limit");
    if cycle.open_item(BUILD)["status"] == "queued" {
        cycle.tick();
    }
}

#[test]
fn limits_tries_are_not_used_up_by_limit_stops() {
    let Some(cycle) = limits_tries_cycle("lim-tries") else {
        return;
    };
    for stops in 1..=3 {
        let run = claims_build(&cycle, stops);
        assert!(cycle.run_record(&run).get("model").is_none());
        stops_and_goes_on(&cycle, &run);
        let item = cycle.open_item(BUILD);
        assert_eq!(item["status"], "claimed", "{item}");
        assert_eq!(human_items(&cycle), 0);
        let packet = fs::read_to_string(item["body_file"].as_str().unwrap()).unwrap();
        for part in [
            &format!("runs of this phase ({stops})"),
            "set `attempts.build` to 1",
        ] {
            assert!(packet.contains(part), "{packet}");
        }
        assert!(!packet.contains("Count this attempt"), "{packet}");
    }
}

#[test]
fn limits_tries_still_count_runs_that_were_taken_back() {
    let Some(cycle) = limits_tries_cycle("lim-tries-back") else {
        return;
    };
    let run = claims_build(&cycle, 1);
    stops_and_goes_on(&cycle, &run);
    let run = claims_build(&cycle, 1);
    cycle.dies(&run);
    cycle.tick();
    let run = claims_build(&cycle, 2);
    assert_eq!(cycle.run_record(&run)["model"], "large");
    cycle.dies(&run);
    cycle.tick();
    assert_eq!(open_items(&cycle), ["human@demo"]);
}

#[test]
fn limits_fallback_takes_over_until_both_harnesses_are_paused() {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let cycle = with_judges("lim-fallback")
        .with_per_run_seat(BUILD)
        .with_fallback(BUILD, "codex");
    let id = cycle.plain_work("demo", BUILD);
    cycle.tick();
    let first = format!("{id}-r1");
    cycle.session_adds(&first, &[claude_refusal("five_hour", from_now(60))]);
    let report = cycle.tick();
    assert_eq!(report["limited"], json!([id]), "{report}");
    let second = format!("{id}-r2");
    assert_eq!(cycle.started(&report), 1, "{report}");
    assert!(cycle.has_session(&second));
    let run = cycle.run_record(&second);
    let why = "claude-code is paused at a usage limit";
    assert_eq!(
        (&run["runtime"], &run["fallback"]),
        (&json!("codex"), &json!(why)),
        "{run}"
    );
    assert!(cycle
        .events()
        .contains(&format!("on codex (fallback: {why})")));

    let windows = Some([(100.0, from_now(90)), (4.0, from_now(3000))]);
    cycle.session_adds(&second, &[codex_usage(windows), codex_stop()]);
    for limited in [json!([id]), json!([])] {
        let report = cycle.tick();
        assert_eq!(report["limited"], limited, "{report}");
        assert_eq!(report["errors"], json!([]), "{report}");
        assert_eq!(cycle.started(&report), 0, "{report}");
    }
    assert_eq!(cycle.open_item(BUILD)["status"], "queued");
    assert_eq!(human_items(&cycle), 0);
}

const LEAD_SEAT: &str = "control-lead@demo";

/// A lead that is started when a question comes, and one question.
fn limits_lead_cycle(tag: &str) -> Option<Cycle> {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return None;
    }
    let cycle = Cycle::new(tag, json!({"commands": {"test": "true"}})).with_per_run_seat(BUILD);
    let program = cycle.tmux.as_ref().unwrap().join("fake-harness");
    cycle.edit_seat(LEAD_SEAT, |seat| {
        seat["launch"] = json!(format!("{} 'You are the lead'", program.display()));
        seat["status"] = json!("on-demand");
    });
    ask(&cycle);
    cycle.tick();
    assert!(cycle.lead_is_live());
    Some(cycle)
}

/// Put a question to a person; its id.
fn ask(cycle: &Cycle) -> String {
    let args = [
        "queue",
        "create",
        "--destination",
        "human",
        "--summary",
        "which one",
    ];
    let made = cycle.json(None, &args);
    made["id"].as_str().unwrap().to_string()
}

impl Cycle {
    fn lead(&self) -> Value {
        let file = self.home().join("instances/demo/instance.json");
        let state: Value = serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap();
        let seats = state["seats"].as_array().unwrap();
        seats
            .iter()
            .find(|seat| seat["address"] == LEAD_SEAT)
            .unwrap()
            .clone()
    }

    fn lead_session(&self) -> String {
        format!("={}", self.lead()["session"].as_str().unwrap())
    }

    fn lead_is_live(&self) -> bool {
        self.tmux(&["has-session", "-t", &self.lead_session()])
    }

    /// The lead of this project runs on `harness` from its next start on.
    fn lead_set_to(&self, harness: &str) {
        let settings = json!({"projects": {"demo": {"lead": {"harness": harness}}}});
        fs::write(self.home().join("agents.json"), settings.to_string()).unwrap();
    }

    /// Pause a harness for an hour, as a stop would.
    fn paused_for_an_hour(&self, harness: &str) {
        let pause = json!({"kind": "weekly", "since": from_now(-1), "until": from_now(60), "known": true, "by": "x"});
        fs::write(
            self.home().join("state/pauses.json"),
            json!({"harnesses": {harness: {"pause": pause}}}).to_string(),
        )
        .unwrap();
    }

    fn lead_stops(&self, resets: chrono::DateTime<chrono::Utc>) {
        use std::io::Write as _;
        let id = self.lead()["agent"]["id"].as_str().unwrap().to_string();
        let file = self
            .root
            .join(format!("user-home/.claude/projects/x/{id}.jsonl"));
        eventually("the lead's session file", || file.exists());
        let mut file = fs::OpenOptions::new().append(true).open(file).unwrap();
        writeln!(file, "{}", claude_refusal("five_hour", resets)).unwrap();
    }

    /// What was typed into the lead's session.
    fn typed(&self) -> String {
        let output = Command::new("tmux")
            .args(["capture-pane", "-p", "-J", "-t"])
            .arg(format!("{}:", self.lead_session()))
            .env("TMUX_TMPDIR", self.tmux.as_ref().unwrap())
            .env_remove("TMUX")
            .output()
            .unwrap();
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    fn times_told(&self) -> usize {
        self.typed().matches("no longer holds work back").count()
    }
}

#[test]
fn limits_lead_keeps_its_session_and_is_told_once() {
    let Some(cycle) = limits_lead_cycle("lim-lead") else {
        return;
    };
    let work = cycle.plain_work("demo", LEAD_SEAT);
    cycle.json(
        Some(LEAD_SEAT),
        &["queue", "claim", &work, "--by", LEAD_SEAT],
    );
    let before = cycle.typed();
    cycle.lead_stops(from_now(60));
    let report = cycle.tick();
    assert_eq!(report["limited"], json!([work]), "{report}");
    assert_eq!(report["errors"], json!([]), "{report}");
    assert_eq!(cycle.item_status(&work), "queued");
    assert_eq!(cycle.pause_of("claude-code")["by"], LEAD_SEAT);
    let paused = cycle.pauses();

    // Nothing is typed while it is paused, whoever asks.
    let question = ask(&cycle);
    let sent = cycle.run(None, &["send", LEAD_SEAT, "hello"]);
    assert!(!sent.status.success());
    let said = String::from_utf8_lossy(&sent.stderr).into_owned();
    assert!(
        said.contains("claude-code is paused (5-hour limit): until"),
        "{said}"
    );
    assert_eq!(cycle.tick()["limited"], json!([]));
    assert_eq!(cycle.typed(), before);
    assert_eq!(cycle.pauses(), paused);
    assert!(cycle.lead_is_live());

    cycle.pause_is_over("claude-code");
    cycle.tick();
    eventually("the lead is told", || cycle.times_told() == 1);
    cycle.tick();
    assert_eq!(cycle.times_told(), 1);

    // Stopped again, with nothing waiting afterwards: it is left alone.
    cycle.lead_stops(from_now(60));
    cycle.tick();
    assert_ne!(cycle.pauses(), paused);
    cycle.json(None, &["queue", "complete", &question]);
    cycle.json(None, &["queue", "complete", &work]);
    let first = cycle.open_item("human@demo")["id"]
        .as_str()
        .unwrap()
        .to_string();
    cycle.json(None, &["queue", "complete", &first]);
    cycle.pause_is_over("claude-code");
    cycle.tick();
    assert_eq!(cycle.times_told(), 1);
}

#[test]
fn limits_lead_without_a_session_is_started_after_the_pause() {
    let Some(cycle) = limits_lead_cycle("lim-lead-gone") else {
        return;
    };
    let first = cycle.lead()["agent"].clone();
    cycle.lead_stops(from_now(60));
    cycle.tick();
    assert!(cycle.tmux(&["kill-session", "-t", &cycle.lead_session()]));
    cycle.tick();
    assert!(!cycle.lead_is_live());
    // Also for the question it was started for before, and then once.
    cycle.pause_is_over("claude-code");
    cycle.tick();
    assert!(cycle.lead_is_live());
    assert_ne!(cycle.lead()["agent"]["id"], first["id"]);
    assert!(cycle.tmux(&["kill-session", "-t", &cycle.lead_session()]));
    cycle.tick();
    assert!(!cycle.lead_is_live());
}

#[test]
fn limits_lead_waits_longer_each_time_in_one_session() {
    let Some(cycle) = limits_lead_cycle("lim-lead-grows") else {
        return;
    };
    for (told, wait) in [5, 10, 20].into_iter().enumerate() {
        // No time on record.
        cycle.lead_stops(from_now(-1));
        cycle.tick();
        assert_eq!(minutes_of(&cycle.pause_of("claude-code")), wait);
        // The pause ends now, long after the session began.
        let mut pauses = cycle.pauses();
        let harness = &mut pauses["harnesses"]["claude-code"];
        harness["pause"]["until"] = json!(from_now(0));
        harness["unknown"]["until"] = json!(from_now(0));
        fs::write(cycle.home().join("state/pauses.json"), pauses.to_string()).unwrap();
        cycle.tick();
        eventually("the lead is told", || cycle.times_told() == told + 1);
    }
}

#[test]
fn limits_lead_follows_the_harness_it_starts_on_next() {
    let Some(cycle) = limits_lead_cycle("lim-lead-switch") else {
        return;
    };
    let gone = || {
        assert!(cycle.tmux(&["kill-session", "-t", &cycle.lead_session()]));
        ask(&cycle);
    };
    // Its harness on record is paused, the one it is set to now is free.
    cycle.lead_set_to("codex");
    cycle.paused_for_an_hour("claude-code");
    gone();
    let report = cycle.tick();
    assert_eq!(report["errors"], json!([]), "{report}");
    assert!(cycle.lead_is_live());
    assert_eq!(cycle.lead()["agent"]["runtime"], "codex");

    // The other way round it waits, and is started once that pause is over.
    cycle.lead_set_to("claude-code");
    gone();
    let report = cycle.tick();
    assert_eq!(report["errors"], json!([]), "{report}");
    assert!(!cycle.lead_is_live());
    cycle.pause_is_over("claude-code");
    cycle.tick();
    assert!(cycle.lead_is_live());
    assert_eq!(cycle.lead()["agent"]["runtime"], "claude-code");
}

#[test]
fn limits_lead_on_codex_learns_the_time_from_a_run_begun_after_it() {
    let Some(cycle) = limits_lead_cycle("lim-lead-codex") else {
        return;
    };
    assert!(cycle.tmux(&["kill-session", "-t", &cycle.lead_session()]));
    cycle.lead_set_to("codex");
    ask(&cycle);
    cycle.tick();
    assert_eq!(cycle.lead()["agent"]["runtime"], "codex");
    let home = cycle.root.join("user-home");
    let sessions = home.join(".codex/sessions");
    eventually("the lead's session file", || {
        sessions.exists() && fs::read_dir(&sessions).unwrap().count() > 0
    });
    // Runs keep whole seconds: this one began in a later one.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    cycle.edit_seat(BUILD, |seat| {
        seat["run_template"]["runtime"] = json!("codex")
    });
    let id = cycle.plain_work("demo", BUILD);
    cycle.tick();
    let reset = from_now(60);
    let windows = Some([(100.0, reset), (4.0, from_now(3000))]);
    cycle.session_adds(&format!("{id}-r1"), &[codex_usage(windows)]);

    let mut text = fs::read_to_string(codex_file(&home, "")).unwrap();
    text.push_str(&format!("{}\n{}\n", codex_usage(None), codex_stop()));
    fs::write(codex_file(&home, ""), text).unwrap();
    cycle.tick();
    let pause = cycle.pause_of("codex");
    assert_eq!(
        (&pause["by"], &pause["known"]),
        (&json!(LEAD_SEAT), &json!(true)),
        "{pause}"
    );
    let until: chrono::DateTime<chrono::Utc> = pause["until"].as_str().unwrap().parse().unwrap();
    assert_eq!(until.timestamp(), reset.timestamp());
}

#[test]
fn limits_never_hide_what_the_stopped_run_pushed() {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let cycle = Cycle::new("lim-scope", json!({"commands": {"test": "true"}}));
    let cycle = cycle.with_per_run_seat(VERIFY);
    to_build(&cycle, "Scope");
    build(&cycle, |work| {
        write(work, "src/feature.rs", "pub fn feature() {}\n")
    });
    cycle.tick();
    let at_work = || {
        let item = cycle.open_item(VERIFY);
        assert_eq!(item["status"], "claimed", "{item}");
        item["run"].as_str().unwrap().to_string()
    };
    // Verify edits product code, and stops at a limit that has reset by now.
    let run = at_work();
    cycle.push_ticket("verify", |work| {
        write(work, "src/feature.rs", "pub fn patched() {}\n")
    });
    let mut records = [
        codex_usage(Some([(100.0, from_now(-1)), (4.0, from_now(3000))])),
        codex_stop(),
    ];
    for record in &mut records {
        record["timestamp"] = json!(from_now(-9));
    }
    cycle.session_adds(&run, &records);
    cycle.tick();
    assert_eq!(cycle.run_record(&run)["outcome"], "usage-limit");
    if cycle.open_item(VERIFY)["status"] == "queued" {
        cycle.tick();
    }
    // The next one is clean on its own, but the edit is still verify's.
    let run = at_work();
    cycle.push_ticket("verify again", |work| {
        write(work, "docs/sdlc/t-1/verify.md", "verified\n");
        status(work, result("verify", "pass", "review"));
    });
    let item = cycle.open_item(VERIFY)["id"].as_str().unwrap().to_string();
    cycle.ok(Some(VERIFY), &["queue", "complete", &item, "--run", &run]);
    cycle.tick();
    assert_eq!(open_items(&cycle), ["human@demo"]);
    assert!(
        routed(&cycle).contains("changed src/feature.rs"),
        "{}",
        routed(&cycle)
    );
}

#[test]
fn limits_page_shows_the_pause_and_a_person_can_end_it() {
    let Some(cycle) = limits_tries_cycle("lim-page") else {
        return;
    };
    let run = claims_build(&cycle, 1);
    let reset = from_now(60);
    let stop = claude_refusal("seven_day", reset);
    let hub = Hub::start(&cycle);
    cycle.session_adds(&run, std::slice::from_ref(&stop));
    let read = |target: &str| -> Value {
        let (status, body) = hub.get(target);
        assert_eq!(status, 200, "{target}");
        serde_json::from_slice(&body).unwrap()
    };
    let started_again = |cycle: &Cycle| {
        eventually("the build starts again", || {
            let items = cycle.json(None, &["queue", "list", "--status", "claimed"]);
            items
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["destination"] == BUILD)
        })
    };
    eventually("the pause is on the board", || {
        read("/api/board")["pauses"][0]["harness"] == "claude-code"
    });
    let waits = || read("/api/ticket?instance=demo&ticket=t-1")["work"]["waits_for"].clone();
    eventually("the ticket says what it waits for", || {
        waits().as_array().is_some_and(|waits| waits.len() == 1)
    });
    let pauses = read("/api/board")["pauses"].clone();
    assert_eq!(waits(), pauses);
    let pause = &pauses[0];
    assert_eq!(
        (&pause["kind"], &pause["known"]),
        (&json!("weekly"), &json!(true))
    );
    let until: chrono::DateTime<chrono::Utc> = pause["until"].as_str().unwrap().parse().unwrap();
    assert_eq!(until.timestamp(), reset.timestamp());
    assert!(pause["since"].is_string(), "{pause}");
    let ticket = read("/api/ticket?instance=demo&ticket=t-1");
    assert_eq!(ticket["work"]["attempts"], 0, "{ticket}");
    let runs = ticket["runs"].as_array().unwrap();
    assert!(
        runs.iter().any(|one| one["outcome"] == "usage-limit"),
        "{ticket}"
    );
    assert!(!ticket.to_string().contains("SECRET-TEXT"));

    // Only a person with the page's key ends it, and only one that holds.
    let resume = |harness: &str| json!({"harness": harness, "to": "resume"});
    let (code, refused) = cycle.act(Some(BUILD), "harness", &resume("claude-code"));
    assert_ne!(code, 0, "{refused}");
    let stranger = Hub {
        child: Command::new("true").spawn().unwrap(),
        port: hub.port,
        key: String::new(),
    };
    assert_eq!(stranger.post("harness", resume("claude-code")).0, 403);
    assert_eq!(hub.post("harness", resume("codex")).0, 400);
    assert_eq!(read("/api/board")["pauses"], pauses);
    hub.done("harness", resume("claude-code"));
    assert_eq!(read("/api/board")["pauses"], json!([]));
    started_again(&cycle);
    assert!(cycle.events().contains("harness-resumed"));

    // A stop from before that moment does not pause again; a new one does.
    let run = claims_build(&cycle, 2);
    cycle.session_adds(&run, &[stop]);
    eventually("the old stop is dealt with", || {
        cycle.run_record(&run)["outcome"] == "usage-limit"
    });
    started_again(&cycle);
    assert_eq!(read("/api/board")["pauses"], json!([]));
    let run = claims_build(&cycle, 3);
    cycle.session_adds(&run, &[claude_refusal("seven_day", reset)]);
    eventually("the new stop pauses", || {
        read("/api/board")["pauses"][0]["harness"] == "claude-code"
    });
    eventually("without using up a try", || {
        read("/api/ticket?instance=demo&ticket=t-1")["work"]["attempts"] == 0
    });
}

// ---- errors that are no usage limit

/// One test for each harness, so that they run side by side.
macro_rules! on_both {
    ($($test:ident: $claude:ident, $codex:ident;)*) => {$(
        #[test]
        fn $claude() {
            $test("claude-code");
        }

        #[test]
        fn $codex() {
            $test("codex");
        }
    )*};
}

on_both! {
    errors_end_the_run_with_their_kind_and_code: errors_end_the_run_with_their_kind_and_code_claude, errors_end_the_run_with_their_kind_and_code_codex;
    errors_wait_twenty_seconds_for_the_program_to_go_on: errors_wait_twenty_seconds_for_the_program_to_go_on_claude, errors_wait_twenty_seconds_for_the_program_to_go_on_codex;
    errors_leave_a_run_that_goes_on_or_is_done_alone: errors_leave_a_run_that_goes_on_or_is_done_alone_claude, errors_leave_a_run_that_goes_on_or_is_done_alone_codex;
    errors_survive_a_stop_between_the_queue_and_the_record: errors_survive_a_stop_between_the_queue_and_the_record_claude, errors_survive_a_stop_between_the_queue_and_the_record_codex;
    errors_tries_are_kept_when_the_work_caused_nothing: errors_tries_are_kept_when_the_work_caused_nothing_claude, errors_tries_are_kept_when_the_work_caused_nothing_codex;
    errors_tries_are_used_up_by_another_error: errors_tries_are_used_up_by_another_error_claude, errors_tries_are_used_up_by_another_error_codex;
    errors_overloaded_waits_on_the_same_harness: errors_overloaded_waits_on_the_same_harness_claude, errors_overloaded_waits_on_the_same_harness_codex;
    errors_asks_when_both_harnesses_are_out: errors_asks_when_both_harnesses_are_out_claude, errors_asks_when_both_harnesses_are_out_codex;
    errors_asks_for_a_ticket_and_an_answer_starts_it_again: errors_asks_for_a_ticket_and_an_answer_starts_it_again_claude, errors_asks_for_a_ticket_and_an_answer_starts_it_again_codex;
    errors_asks_after_a_judge_was_refused_twice: errors_asks_after_a_judge_was_refused_twice_claude, errors_asks_after_a_judge_was_refused_twice_codex;
    errors_asks_when_another_error_used_up_the_tries: errors_asks_when_another_error_used_up_the_tries_claude, errors_asks_when_another_error_used_up_the_tries_codex;
    errors_asks_after_the_twelfth_also_when_the_seat_is_full: errors_asks_after_the_twelfth_also_when_the_seat_is_full_claude, errors_asks_after_the_twelfth_also_when_the_seat_is_full_codex;
    errors_asks_when_a_lost_run_used_up_the_tries: errors_asks_when_a_lost_run_used_up_the_tries_claude, errors_asks_when_a_lost_run_used_up_the_tries_codex;
    errors_asks_about_an_issue_elsewhere: errors_asks_about_an_issue_elsewhere_claude, errors_asks_about_an_issue_elsewhere_codex;
    errors_asks_about_a_phase_of_an_issue_elsewhere: errors_asks_about_a_phase_of_an_issue_elsewhere_claude, errors_asks_about_a_phase_of_an_issue_elsewhere_codex;
    errors_packet_and_page_count_the_same_tries: errors_packet_and_page_count_the_same_tries_claude, errors_packet_and_page_count_the_same_tries_codex;
    errors_wait_also_when_the_item_is_addressed_again: errors_wait_also_when_the_item_is_addressed_again_claude, errors_wait_also_when_the_item_is_addressed_again_codex;
    errors_page_says_what_work_waits_after: errors_page_says_what_work_waits_after_claude, errors_page_says_what_work_waits_after_codex;
}

fn seconds_ago(seconds: i64) -> String {
    (from_now(0) - chrono::Duration::seconds(seconds)).to_rfc3339()
}

/// What each program records when its turn ends with an error of this kind,
/// and the code that is on record then.
fn error_record(harness: &str, kind: &str, age: i64) -> (Value, &'static str) {
    let (code, fields) = match (harness, kind) {
        ("codex", _) => {
            let code = match kind {
                "refused" => "cyber_policy",
                "signed-out" => "unauthorized",
                "model" => "model_not_found",
                "overloaded" => "server_overloaded",
                "access" => "unexpected_status",
                _ => "other",
            };
            let info = match kind {
                "access" => json!({code: {"http_status_code": 403}}),
                _ => json!(code),
            };
            let record = json!({"timestamp": seconds_ago(age), "type": "event_msg", "payload": {
                "type": "task_complete",
                "error": {"message": "SECRET-TEXT", "codex_error_info": info},
            }});
            return (record, code);
        }
        (_, "refused") => ("refusal", json!({})),
        (_, "signed-out") => (
            "no_credential",
            json!({"error": "authentication_failed", "apiError": "no_credential"}),
        ),
        (_, "model") => (
            "model_not_found",
            json!({"error": "model_not_found", "apiErrorStatus": 404}),
        ),
        (_, "overloaded") => (
            "server_error",
            json!({"error": "server_error", "apiErrorStatus": 529}),
        ),
        (_, "access") => (
            "billing_error",
            json!({"error": "billing_error", "apiErrorStatus": 400}),
        ),
        _ => (
            "invalid_request",
            json!({"error": "invalid_request", "apiErrorStatus": 400}),
        ),
    };
    let stop = if kind == "refused" {
        "refusal"
    } else {
        "stop_sequence"
    };
    let mut record = json!({
        "type": "assistant", "timestamp": seconds_ago(age), "isSidechain": false,
        "message": {"role": "assistant", "stop_reason": stop,
            "content": [{"type": "text", "text": "SECRET-TEXT"}]},
        "isApiErrorMessage": true,
    });
    for (key, value) in fields.as_object().unwrap() {
        record[key] = value.clone();
    }
    (record, code)
}

/// A per-run build seat on `harness` with one item, whose run has started.
fn errors_cycle(tag: &str, harness: &str) -> Option<(Cycle, String)> {
    let tag = format!("err-{tag}-{}", &harness[..2]);
    match harness {
        "codex" => limits_codex_cycle(&tag),
        _ => limits_cycle(&tag),
    }
}

impl Cycle {
    /// The run's session ends with an error of this kind, and a tick sees it.
    fn errs(&self, run: &str, kind: &str) -> Value {
        let harness = self.run_record(run)["runtime"].clone();
        let (record, code) = error_record(harness.as_str().unwrap(), kind, 25);
        self.session_adds(run, &[record]);
        let report = self.tick();
        assert_eq!(report["failed"].as_array().unwrap().len(), 1, "{report}");
        let record = self.run_record(run);
        assert_eq!(record["outcome"], "session-error", "{record}");
        assert_eq!(record["error"]["kind"], kind, "{record}");
        assert_eq!(record["error"]["code"], code, "{record}");
        report
    }

    /// Nothing of a program's message is in any file of the factory.
    fn keeps_no_message(&self) {
        for (path, bytes) in self.records() {
            let text = String::from_utf8_lossy(&bytes);
            assert!(!text.contains("SECRET-TEXT"), "{}", path.display());
        }
    }
}

fn errors_end_the_run_with_their_kind_and_code(harness: &str) {
    let Some((cycle, id)) = errors_cycle("end", harness) else {
        return;
    };
    let run = format!("{id}-r1");
    let report = cycle.errs(&run, "access");
    assert_eq!(report["failed"], json!([id]), "{report}");
    assert_eq!(report["errors"], json!([]), "{report}");
    assert_eq!(report["taken_back"], json!([]), "{report}");
    let record = cycle.run_record(&run);
    let status = if harness == "codex" { 403 } else { 400 };
    assert_eq!(record["error"]["status"], status, "{record}");
    assert_eq!(record["session_closed"], true, "{record}");
    assert!(!cycle.has_session(&run));
    let item = cycle.json(None, &["queue", "show", &id]);
    assert!(item.get("retries").is_none(), "{item}");
    let note = format!("run {run} ended with an error");
    assert!(item["history"].to_string().contains(&note), "{item}");
    let events = cycle.events();
    assert!(events.contains("run-failed"), "{events}");
    assert!(!events.contains("run-taken-back") && !events.contains("harness-paused"));
    cycle.keeps_no_message();
}

fn errors_wait_twenty_seconds_for_the_program_to_go_on(harness: &str) {
    let Some((cycle, id)) = errors_cycle("new", harness) else {
        return;
    };
    let run = format!("{id}-r1");
    let (new, _) = error_record(harness, "overloaded", 5);
    cycle.session_adds(&run, &[new]);
    // Long silent, and its session is gone: it still waits for a moment.
    let mut record = cycle.run_record(&run);
    for key in ["started_at", "heartbeat_at"] {
        record[key] = json!(from_now(-40));
    }
    fs::write(cycle.run_file(&run), record.to_string()).unwrap();
    for _ in 0..2 {
        let report = cycle.tick();
        for list in ["failed", "taken_back", "errors"] {
            assert_eq!(report[list], json!([]), "{report}");
        }
        assert_eq!(cycle.item_status(&id), "claimed");
        cycle.tmux(&["kill-session", "-t", &format!("=factory-demo-run-{run}")]);
    }
    cycle.errs(&run, "overloaded");
}

fn errors_leave_a_run_that_goes_on_or_is_done_alone(harness: &str) {
    let Some((cycle, id)) = errors_cycle("on", harness) else {
        return;
    };
    let run = format!("{id}-r1");
    let (error, _) = error_record(harness, "refused", 60);
    let on = if harness == "codex" {
        json!({"type": "event_msg", "timestamp": seconds_ago(30), "payload": {"type": "task_started"}})
    } else {
        json!({"type": "user", "timestamp": seconds_ago(30), "message": {"content": error.to_string()}})
    };
    cycle.session_adds(&run, &[error.clone(), on]);
    let report = cycle.tick();
    assert_eq!(report["failed"], json!([]), "{report}");
    assert_eq!(cycle.item_status(&id), "claimed");
    cycle.ok(Some(BUILD), &["queue", "complete", &id, "--run", &run]);
    cycle.session_adds(&run, &[error]);
    let report = cycle.tick();
    assert_eq!(report["failed"], json!([]), "{report}");
    let record = cycle.run_record(&run);
    assert_eq!(record["outcome"], "done", "{record}");
    assert!(record.get("error").is_none(), "{record}");
}

fn errors_survive_a_stop_between_the_queue_and_the_record(harness: &str) {
    let Some((cycle, id)) = errors_cycle("crash", harness) else {
        return;
    };
    let run = format!("{id}-r1");
    cycle.errs(&run, "refused");
    let mut record = cycle.run_record(&run);
    for key in ["ended_at", "outcome"] {
        record.as_object_mut().unwrap().remove(key);
    }
    fs::write(cycle.run_file(&run), record.to_string()).unwrap();
    let report = cycle.tick();
    // It waits as it would have, and is counted once.
    assert_eq!(cycle.started(&report), 0, "{report}");
    assert_eq!(cycle.item_status(&id), "queued");
    let record = cycle.run_record(&run);
    assert_eq!(record["outcome"], "session-error", "{record}");
    assert_eq!(record["error"]["kind"], "refused", "{record}");
}

/// The run ends with an error of this kind, and the next one starts as if its
/// wait were over.
fn errs_and_goes_on(cycle: &Cycle, run: &str, kind: &str) {
    cycle.errs(run, kind);
    if cycle.open_item(BUILD)["status"] == "queued" {
        cycle.skip_backoff(run);
        cycle.tick();
    }
}

fn errors_tries_cycle(tag: &str, harness: &str) -> Option<Cycle> {
    tries_cycle(&format!("err-{tag}-{}", &harness[..2]), harness)
}

fn errors_tries_are_kept_when_the_work_caused_nothing(harness: &str) {
    let Some(cycle) = errors_tries_cycle("tries", harness) else {
        return;
    };
    for stops in 1..=3 {
        let run = claims_build(&cycle, stops);
        assert!(cycle.run_record(&run).get("model").is_none());
        errs_and_goes_on(&cycle, &run, "overloaded");
        let item = cycle.open_item(BUILD);
        assert_eq!(item["status"], "claimed", "{item}");
        assert_eq!(human_items(&cycle), 0);
        let packet = fs::read_to_string(item["body_file"].as_str().unwrap()).unwrap();
        for part in [
            &format!("earlier runs of this phase ({stops}) are no attempts"),
            "set `attempts.build` to 1",
        ] {
            assert!(packet.contains(part), "{packet}");
        }
        assert!(!packet.contains("Count this attempt"), "{packet}");
        for word in ["overload", "error", "refus", "safety"] {
            assert!(!packet.to_lowercase().contains(word), "{word}: {packet}");
        }
    }
}

fn errors_tries_are_used_up_by_another_error(harness: &str) {
    let Some(cycle) = errors_tries_cycle("other", harness) else {
        return;
    };
    let run = claims_build(&cycle, 1);
    errs_and_goes_on(&cycle, &run, "other");
    let run = claims_build(&cycle, 2);
    assert_eq!(cycle.run_record(&run)["model"], "large");
    cycle.errs(&run, "other");
    cycle.tick();
    assert_eq!(open_items(&cycle), ["human@demo"]);
    let card = asked_once(&cycle);
    let brief =
        fs::read_to_string(cycle.home().join("instances/demo/packets/t-1-human.md")).unwrap();
    assert!(
        brief.contains("attempt cap (2/2)") && brief.contains(&card),
        "{brief} / {card}"
    );
}

/// `errors_cycle` whose build seat has the other harness as its fallback.
fn errors_pair(tag: &str, harness: &str) -> Option<(Cycle, String, &'static str)> {
    let other = if harness == "codex" {
        "claude-code"
    } else {
        "codex"
    };
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return None;
    }
    let tag = format!("err-{tag}-{}", &harness[..2]);
    let cycle = Cycle::new(&tag, json!({"commands": {"test": "true"}})).with_per_run_seat(BUILD);
    cycle.edit_seat(BUILD, |seat| {
        seat["run_template"]["runtime"] = json!(harness)
    });
    let cycle = cycle.with_fallback(BUILD, other);
    let id = cycle.plain_work("demo", BUILD);
    cycle.tick();
    Some((cycle, id, other))
}

/// The one question that is open, the same after two more rounds.
fn asked_once(cycle: &Cycle) -> String {
    let reason = || {
        let cards = cards(cycle);
        assert_eq!(cards.len(), 1, "{cards:?}");
        cards[0]["reason"].as_str().unwrap().to_string()
    };
    let asked = reason();
    for _ in 0..2 {
        let report = cycle.tick();
        assert_eq!(cycle.started(&report), 0, "{report}");
        assert_eq!(report["errors"], json!([]), "{report}");
    }
    assert_eq!(reason(), asked);
    let items = cycle.json(None, &["queue", "list"]);
    let open = |item: &&Value| !matches!(item["status"].as_str(), Some("done" | "failed"));
    let open: Vec<&Value> = items.as_array().unwrap().iter().filter(open).collect();
    assert_eq!(open.len(), 1, "{open:?}");
    assert_eq!(open[0]["destination"], "human@demo", "{open:?}");
    cycle.keeps_no_message();
    asked
}

fn errors_after_triage_handoff(harness: &str) {
    if !tmux_present() {
        return;
    }
    let triage = "intake-triage@demo";
    let define = "delivery-define@demo";
    let cycle = Cycle::new(
        &format!("handoff-{harness}"),
        json!({"commands":{"test":"true"}}),
    )
    .with_per_run_seat(triage)
    .with_per_run_seat(define);
    cycle.edit_seat(triage, |s| s["run_template"]["runtime"] = json!(harness));
    cycle.ok(
        None,
        &["add", "work", "--repo", cycle.repo().to_str().unwrap()],
    );
    cycle.tick();
    // Before the handoff the very same error must still allow a retry.
    let first = cycle.open_item(triage);
    let previous = first["run"].as_str().unwrap();
    cycle.errs(previous, "overloaded");
    cycle.skip_backoff(previous);
    cycle.tick();
    let item = cycle.open_item(triage);
    assert_eq!(item["id"], first["id"]);
    assert_eq!(item["status"], "claimed");
    assert_ne!(item["run"], first["run"]);
    let run = item["run"].as_str().unwrap();
    cycle.push_ticket("triage", |w| write(w, "docs/sdlc/t-1/ticket.md", "ready"));
    cycle.ok(
        Some(triage),
        &["--run", run, "ticket", "state", "T-1", "ready-for-agent"],
    );
    cycle.errs(run, "overloaded");
    cycle.tick();
    cycle.skip_backoff(run);
    cycle.tick();
    assert_eq!(open_items(&cycle), [define]);
    assert_eq!(cycle.item_status(item["id"].as_str().unwrap()), "done");
    assert_eq!(cycle.open_item(define)["status"], "claimed");
}

#[test]
fn errors_intake_handoff_claude() {
    errors_after_triage_handoff("claude-code");
}
#[test]
fn errors_intake_handoff_codex() {
    errors_after_triage_handoff("codex");
}

fn errors_overloaded_waits_on_the_same_harness(harness: &str) {
    let Some((cycle, id, _)) = errors_pair("wait", harness) else {
        return;
    };
    let run = format!("{id}-r1");
    let report = cycle.errs(&run, "overloaded");
    for report in [report, cycle.tick()] {
        assert_eq!(cycle.started(&report), 0, "{report}");
        assert_eq!(report["errors"], json!([]), "{report}");
        assert_eq!(cycle.item_status(&id), "queued");
    }
    cycle.skip_backoff(&run);
    assert_eq!(cycle.started(&cycle.tick()), 1);
    let record = cycle.run_record(&format!("{id}-r2"));
    assert_eq!(record["runtime"], harness, "{record}");
    assert!(record.get("fallback").is_none(), "{record}");
}

fn errors_asks_when_both_harnesses_are_out(harness: &str) {
    let Some((cycle, id, other)) = errors_pair("asks-out", harness) else {
        return;
    };
    let run = format!("{id}-r1");
    let report = cycle.errs(&run, "signed-out");
    assert_eq!(cycle.started(&report), 1, "{report}");
    let record = cycle.run_record(&format!("{id}-r2"));
    assert_eq!(record["runtime"], other, "{record}");
    let why = format!("run {run} on {harness} ended with an error");
    assert_eq!(record["fallback"], why, "{record}");

    let report = cycle.errs(&format!("{id}-r2"), "model");
    assert_eq!(cycle.started(&report), 0, "{report}");
    let said = asked_once(&cycle);
    for part in [
        "stopped the work once because it is signed out (",
        "stopped it once because its model is not available (model_not_found).",
        "Sign in to ",
        "Check the model of ",
    ] {
        assert!(said.contains(part), "{said}");
    }
    assert!(
        said.contains("hand the item back") && !said.contains("then answer"),
        "{said}"
    );
    // A person who hands the work back has dealt with it.
    cycle.ok(None, &["queue", "handoff", &id, "--to", BUILD]);
    assert_eq!(cycle.started(&cycle.tick()), 1);
    let record = cycle.run_record(&format!("{id}-r3"));
    assert_eq!(record["runtime"], harness, "{record}");

    // Its first run counts for the wait, and the older ones do not, also when
    // all started in the second of the handback.
    let item = cycle.json(None, &["queue", "show", &id]);
    let history = item["history"].as_array().unwrap();
    let handed = history
        .iter()
        .rfind(|event| event["from"] == "queued" && event["to"] == "queued")
        .unwrap();
    for number in 1..=3 {
        let run = format!("{id}-r{number}");
        let mut record = cycle.run_record(&run);
        record["started_at"] = handed["at"].clone();
        fs::write(cycle.run_file(&run), record.to_string()).unwrap();
    }
    let report = cycle.errs(&format!("{id}-r3"), "overloaded");
    assert_eq!(cycle.started(&report), 0, "{report}");
    assert_eq!(cycle.item_status(&id), "queued");
    assert_eq!(cards(&cycle).len(), 0);
}

fn errors_asks_for_a_ticket_and_an_answer_starts_it_again(harness: &str) {
    let Some(cycle) = errors_tries_cycle("asks-ticket", harness) else {
        return;
    };
    let run = claims_build(&cycle, 1);
    let report = cycle.errs(&run, "signed-out");
    assert_eq!(cycle.started(&report), 0, "{report}");
    // The router looks at what the run pushed first.
    cycle.tick();
    let said = asked_once(&cycle);
    assert!(
        said.contains(" stopped the build of T-1 once because it is signed out ("),
        "{said}"
    );
    assert!(said.ends_with(" on this computer, then answer."), "{said}");
    cycle.ok(None, &["answer", "T-1", "signed in"]);
    for _ in 0..2 {
        cycle.tick();
    }
    let item = cycle.open_item(BUILD);
    assert_eq!(item["status"], "claimed", "{item}");
    let record = cycle.run_record(item["run"].as_str().unwrap());
    assert_eq!(record["runtime"], harness, "{record}");
}

fn errors_asks_after_a_judge_was_refused_twice(harness: &str) {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let (other, judge, builder) = if harness == "codex" {
        ("claude-code", "Codex", "Claude Code")
    } else {
        ("codex", "Claude Code", "Codex")
    };
    let tag = format!("err-asks-judge-{}", &harness[..2]);
    let cycle = Cycle::new(&tag, json!({"commands": {"test": "true"}})).with_per_run_seat(VERIFY);
    cycle.edit_seat(VERIFY, |seat| {
        seat["run_template"]["runtime"] = json!(harness)
    });
    let cycle = cycle.with_fallback(VERIFY, other);
    cycle.edit_seat(BUILD, |seat| seat["runtime"] = json!(other));
    to_build(&cycle, "Refused");
    build(&cycle, |work| write(work, "src/a.rs", "pub fn a() {}\n"));
    cycle.tick();
    for round in 1..=2 {
        if cycle.open_item(VERIFY)["status"] == "queued" {
            cycle.tick();
        }
        let item = cycle.open_item(VERIFY);
        let run = item["run"].as_str().unwrap();
        let record = cycle.run_record(run);
        assert_eq!(record["runtime"], harness, "{record}");
        let packet = fs::read_to_string(item["body_file"].as_str().unwrap()).unwrap();
        for word in ["refus", "safety", "error"] {
            assert!(!packet.to_lowercase().contains(word), "{word}: {packet}");
        }
        let report = cycle.errs(run, "refused");
        assert_eq!(cycle.started(&report), 0, "{report}");
        if round == 1 {
            assert_eq!(human_items(&cycle), 0);
            cycle.skip_backoff(run);
        }
    }
    let said = asked_once(&cycle);
    let refused = format!(
        "{judge} refused the verify step of T-1 twice because of its provider's safety check ("
    );
    assert!(said.starts_with(&refused), "{said}");
    let barred = format!(" {builder} built the code, so it may not judge it. This page says how to request access: https://");
    assert!(said.contains(&barred), "{said}");
}

fn errors_asks_when_another_error_used_up_the_tries(harness: &str) {
    let Some((cycle, id)) = errors_cycle("asks-tries", harness) else {
        return;
    };
    for round in 1..=3 {
        let run = format!("{id}-r{round}");
        let report = cycle.errs(&run, "other");
        assert_eq!(cycle.started(&report), 0, "{report}");
        if round < 3 {
            assert_eq!(cycle.open_item(BUILD)["retries"], round);
            cycle.skip_backoff(&run);
            cycle.tick();
        }
    }
    let said = asked_once(&cycle);
    assert!(
        said.contains(" stopped the work 3 times with another error ("),
        "{said}"
    );
    assert!(said.ends_with("The tries are used up."), "{said}");

    // Handed back, the work has all its tries again, on the ordinary model.
    cycle.edit_seat(BUILD, |seat| {
        seat["run_template"]["retry_model"] = json!("stronger")
    });
    cycle.ok(None, &["queue", "handoff", &id, "--to", BUILD]);
    assert!(cycle.open_item(BUILD).get("retries").is_none());
    for round in 1..=3 {
        assert_eq!(cycle.started(&cycle.tick()), 1);
        let run = format!("{id}-r{}", round + 3);
        let retried = cycle.run_record(&run)["model"] == "stronger";
        assert_eq!(retried, round > 1, "{run}");
        cycle.errs(&run, "other");
        if round < 3 {
            assert_eq!(cycle.open_item(BUILD)["retries"], round);
            cycle.skip_backoff(&run);
        }
    }
    assert_eq!(asked_once(&cycle), said);
}

fn errors_asks_after_the_twelfth_also_when_the_seat_is_full(harness: &str) {
    let Some((cycle, id)) = errors_cycle("asks-many", harness) else {
        return;
    };
    let first = format!("{id}-r1");
    cycle.errs(&first, "overloaded");
    // Ten more like it, from before.
    for number in 1..=10 {
        let mut record = cycle.run_record(&first);
        record["id"] = json!(format!("old-r{number}"));
        for key in ["started_at", "ended_at"] {
            record[key] = json!(format!("2026-01-01T00:00:{number:02}Z"));
        }
        fs::write(
            cycle.run_file(&format!("old-r{number}")),
            record.to_string(),
        )
        .unwrap();
    }
    cycle.skip_backoff(&first);
    // Other work takes a place, and then there is no other.
    let busy = cycle.plain_work("demo", BUILD);
    cycle.edit_seat(BUILD, |seat| seat["run_template"]["capacity"] = json!(2));
    assert_eq!(cycle.started(&cycle.tick()), 2);
    cycle.edit_seat(BUILD, |seat| seat["run_template"]["capacity"] = json!(1));
    cycle.errs(&format!("{id}-r2"), "overloaded");
    assert_eq!(cycle.item_status(&busy), "claimed");
    let cards = cards(&cycle);
    assert_eq!(cards.len(), 1, "{cards:?}");
    let said = cards[0]["reason"].as_str().unwrap();
    assert!(
        said.contains(" stopped the work 12 times because its service"),
        "{said}"
    );
}

/// A run that was lost after an error counts too, and the reason says both.
fn errors_asks_when_a_lost_run_used_up_the_tries(harness: &str) {
    let Some(cycle) = errors_tries_cycle("asks-lost", harness) else {
        return;
    };
    let run = claims_build(&cycle, 1);
    errs_and_goes_on(&cycle, &run, "other");
    let run = claims_build(&cycle, 2);
    cycle.dies(&run);
    let said = asked_once(&cycle);
    for part in [
        " stopped the build of T-1 once with another error (",
        "1 run was taken back because its agent stopped responding. The tries are used up.",
    ] {
        assert!(said.contains(part), "{said}");
    }
}

/// Work for an issue that is no ticket of the factory: its item goes to the
/// person, and comes back anew. With and without a phase.
fn errors_asks_about_an_issue_elsewhere(harness: &str) {
    asks_about_an_issue_elsewhere("asks-ext", harness, "GH-42", None);
}

fn errors_asks_about_a_phase_of_an_issue_elsewhere(harness: &str) {
    asks_about_an_issue_elsewhere("asks-extp", harness, "42", Some("build"));
}

fn asks_about_an_issue_elsewhere(tag: &str, harness: &str, reference: &str, phase: Option<&str>) {
    let Some((cycle, first)) = errors_cycle(tag, harness) else {
        return;
    };
    let run = format!("{first}-r1");
    cycle.ok(Some(BUILD), &["queue", "complete", &first, "--run", &run]);
    let mut create = vec!["queue", "create", "--destination", BUILD];
    create.extend(["--summary", "work", "--ticket", reference]);
    create.extend(phase.iter().flat_map(|phase| ["--phase", phase]));
    let item = cycle.json(None, &create);
    let id = item["id"].as_str().unwrap();
    assert_eq!(cycle.started(&cycle.tick()), 1);
    let report = cycle.errs(&format!("{id}-r1"), "model");
    assert_eq!(report["errors"], json!([]), "{report}");
    let said = asked_once(&cycle);
    assert!(said.contains(" because its model is not available ("));
    let card = &cards(&cycle)[0];
    assert_eq!(card["id"], id, "{card}");
    assert_eq!(card["external"], true, "{card}");
    assert!(
        said.contains("hand the item back") && !said.contains("then answer"),
        "{said}"
    );

    // Handed back, it starts anew, with all its tries.
    cycle.ok(None, &["queue", "handoff", id, "--to", BUILD]);
    for number in 2..=4 {
        assert_eq!(cycle.started(&cycle.tick()), 1, "{number}");
        let run = format!("{id}-r{number}");
        let report = cycle.errs(&run, "other");
        assert_eq!(report["errors"], json!([]), "{report}");
        assert_eq!(cards(&cycle).len(), usize::from(number == 4));
        cycle.skip_backoff(&run);
    }
    let said = asked_once(&cycle);
    assert!(said.contains(" 3 times with another error ("), "{said}");
    assert!(!said.contains("model"), "{said}");
}

fn errors_packet_and_page_count_the_same_tries(harness: &str) {
    let Some(cycle) = errors_tries_cycle("counts", harness) else {
        return;
    };
    let tries = || {
        let ticket = cycle.ok(None, &["api", "/api/ticket?instance=demo&ticket=t-1"]);
        let ticket: Value = serde_json::from_str(&ticket).unwrap();
        ticket["work"]["attempts"].clone()
    };
    let run = claims_build(&cycle, 1);
    errs_and_goes_on(&cycle, &run, "overloaded");
    let current = || cycle.open_item(BUILD)["run"].as_str().unwrap().to_string();
    // This one pushes nothing, so the next one has the same packet.
    let before = cycle.open_item(BUILD);
    errs_and_goes_on(&cycle, &current(), "other");
    let item = cycle.open_item(BUILD);
    assert_eq!(item["id"], before["id"]);
    let packet = fs::read_to_string(item["body_file"].as_str().unwrap()).unwrap();
    let said = "earlier runs of this phase (1) are no attempts: when you claim, set `attempts.build` to 2,";
    assert_eq!(packet.matches(said).count(), 1, "{packet}");
    assert_eq!(packet.matches("attempts.build").count(), 1, "{packet}");
    for word in ["overload", "error", "refus", "safety"] {
        assert!(!packet.to_lowercase().contains(word), "{word}: {packet}");
    }
    assert_eq!(tries(), 2);
    cycle.errs(&current(), "other");
    cycle.tick();
    asked_once(&cycle);
    // An answer starts the count anew, on the page too.
    cycle.ok(None, &["answer", "T-1", "continue"]);
    cycle.tick();
    assert!(cycle.run_record(&current()).get("model").is_none());
    assert_eq!(tries(), 1);
}

/// A person who addresses waiting work to its seat again was not asked, so the
/// wait goes on.
fn errors_wait_also_when_the_item_is_addressed_again(harness: &str) {
    let Some((cycle, id)) = errors_cycle("again", harness) else {
        return;
    };
    let run = format!("{id}-r1");
    cycle.errs(&run, "overloaded");
    cycle.ok(None, &["queue", "handoff", &id, "--to", BUILD]);
    assert_eq!(cycle.started(&cycle.tick()), 0);
    cycle.skip_backoff(&run);
    assert_eq!(cycle.started(&cycle.tick()), 1);
}

fn errors_page_says_what_work_waits_after(harness: &str) {
    let Some(cycle) = errors_tries_cycle("page", harness) else {
        return;
    };
    let run = claims_build(&cycle, 1);
    cycle.errs(&run, "overloaded");
    let read = |target: &str| -> Value {
        serde_json::from_str(&cycle.ok(None, &["api", target])).expect("JSON")
    };
    let ticket = read("/api/ticket?instance=demo&ticket=t-1");
    let wait = &ticket["work"]["waits_after"];
    assert_eq!(wait["harness"], harness, "{ticket}");
    assert_eq!(wait["kind"], "overloaded", "{ticket}");
    assert!(wait["code"].is_string(), "{ticket}");
    let time = |value: &Value| -> chrono::DateTime<chrono::Utc> {
        value.as_str().unwrap().parse().unwrap()
    };
    let ended = cycle.run_record(&run)["ended_at"].clone();
    assert_eq!((time(&wait["until"]) - time(&ended)).num_seconds(), 60);
    assert_eq!(ticket["work"]["waits_for"], json!([]));
    assert_eq!(ticket["work"]["attempts"], 0, "{ticket}");
    let runs = ticket["runs"].as_array().unwrap();
    assert!(runs.iter().any(|run| run["error"]["kind"] == "overloaded"));
    let work = read("/api/work");
    assert!(work.to_string().contains("\"waits_after\":{"), "{work}");
    for text in [&ticket, &work] {
        assert!(!text.to_string().contains("SECRET-TEXT"));
    }
}

/// What the run that erred had pushed is checked with the next one's work.
#[test]
fn errors_never_hide_what_the_run_pushed() {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let cycle = Cycle::new("err-scope", json!({"commands": {"test": "true"}}));
    let cycle = cycle.with_per_run_seat(VERIFY);
    to_build(&cycle, "Scope");
    build(&cycle, |work| {
        write(work, "src/feature.rs", "pub fn feature() {}\n")
    });
    cycle.tick();
    let run = cycle.open_item(VERIFY)["run"].as_str().unwrap().to_string();
    cycle.push_ticket("verify", |work| {
        write(work, "src/feature.rs", "pub fn patched() {}\n")
    });
    cycle.errs(&run, "overloaded");
    if cycle.open_item(VERIFY)["status"] == "queued" {
        cycle.skip_backoff(&run);
        cycle.tick();
    }
    let item = cycle.open_item(VERIFY);
    let run = item["run"].as_str().unwrap();
    cycle.push_ticket("verify again", |work| {
        write(work, "docs/sdlc/t-1/verify.md", "verified\n");
        status(work, result("verify", "pass", "review"));
    });
    let id = item["id"].as_str().unwrap();
    cycle.ok(Some(VERIFY), &["queue", "complete", id, "--run", run]);
    cycle.tick();
    assert_eq!(open_items(&cycle), ["human@demo"]);
    assert!(routed(&cycle).contains("changed src/feature.rs"));
}

/// Every open question as the page gets it.
fn cards(cycle: &Cycle) -> Vec<Value> {
    let answer: Value =
        serde_json::from_str(&cycle.ok(None, &["api", "/api/questions"])).expect("JSON");
    answer["questions"].as_array().unwrap().clone()
}

/// The one open question, which `/api/ticket` shows the same way.
fn the_card(cycle: &Cycle) -> Value {
    let all = cards(cycle);
    assert_eq!(all.len(), 1, "{all:?}");
    let ticket: Value =
        serde_json::from_str(&cycle.ok(None, &["api", "/api/ticket?instance=demo&ticket=T-1"]))
            .unwrap();
    assert_eq!(ticket["questions"], json!(all));
    all[0].clone()
}

fn asked(cycle: &Cycle) -> Value {
    assert_eq!(queued_phase(&cycle.tick()), ["human:answer"]);
    the_card(cycle)
}

fn says(card: &Value, reason: &str, finding: Option<&str>) {
    assert_eq!(card["reason"], reason, "{card}");
    match finding {
        Some(part) => assert!(
            card["finding"]
                .as_str()
                .is_some_and(|text| text.contains(part)),
            "{card}"
        ),
        None => assert_eq!(card["finding"], Value::Null, "{card}"),
    }
}

#[test]
fn card_says_which_step_left_its_lane() {
    let cycle = Cycle::new("card-lane", json!({"commands": {"test": "true"}}));
    triaged(&cycle, "Lane");
    cycle.seat_run("delivery-define@demo", |work| {
        write(work, "src/sneaky.rs", "fn main() {}\n");
        status(work, result("define", "pass", "plan"));
    });
    says(
        &asked(&cycle),
        "The define step changed files that it may not change.",
        Some("src/sneaky.rs"),
    );

    let cycle = Cycle::new("card-early", json!({"commands": {"test": "true"}}));
    let repo = cycle.repo().display().to_string();
    cycle.ok(None, &["add", "Early", "--repo", &repo]);
    cycle.seat_run("intake-triage@demo", |work| write(work, "src/a.rs", "\n"));
    cycle.ok(None, &["ticket", "state", "T-1", "ready-for-agent"]);
    says(
        &asked(&cycle),
        "The branch changes files that the triage step may not change; your answer accepts the branch as it is.",
        Some("src/a.rs"),
    );
}

#[test]
fn card_says_when_history_was_replaced() {
    let cycle = Cycle::new("card-history", json!({"commands": {"test": "true"}}));
    to_build(&cycle, "Replaced");
    let work = cycle.work();
    // Its own commits are gone, the base is still shared.
    let (_, id, run) = cycle.claim("delivery-build@demo");
    git(&work, &["checkout", "--quiet", "-B", "t-1", "origin/main"]);
    write(&work, "src/a.rs", "\n");
    status(&work, result("build", "pass", "verify"));
    git(&work, &["add", "-A"]);
    git(&work, &["commit", "--quiet", "-m", "anew"]);
    git(&work, &["push", "--quiet", "--force", "origin", "t-1"]);
    cycle.ok(
        Some("delivery-build@demo"),
        &["queue", "complete", &id, "--run", &run],
    );
    git(&cycle.repo(), &["fetch", "--quiet", "origin"]);
    git(
        &cycle.repo(),
        &["reflog", "expire", "--expire=now", "--all"],
    );
    git(&cycle.repo(), &["gc", "--quiet", "--prune=now"]);
    says(
        &asked(&cycle),
        "The history of the ticket's branch was replaced.",
        Some("is gone"),
    );

    git(&work, &["checkout", "--quiet", "--orphan", "fresh"]);
    git(&work, &["commit", "--quiet", "-m", "fresh start"]);
    git(
        &work,
        &["push", "--quiet", "--force", "origin", "fresh:t-1"],
    );
    says(
        &asked(&cycle),
        "The history of the ticket's branch was replaced.",
        Some("shares no history"),
    );
}

#[test]
fn card_says_when_a_judge_does_not_count() {
    let cycle = Cycle::new("card-judge", json!({"commands": {"test": "true"}}));
    to_build(&cycle, "Judge");
    build(&cycle, |work| write(work, "src/a.rs", "\n"));
    assert_eq!(queued_phase(&cycle.tick()), ["queued:verify"]);
    let judge = "assurance-verify@demo";
    let (_, id, run) = cycle.claim(judge);
    cycle.set_runtime(&run, "claude-code");
    cycle.push_ticket(judge, |work| {
        status(work, result("verify", "pass", "review"))
    });
    cycle.ok(Some(judge), &["queue", "complete", &id, "--run", &run]);
    says(
        &asked(&cycle),
        "The verify step passed, but its result does not count.",
        Some("same model family"),
    );
}

#[test]
fn card_says_when_the_checks_cannot_run() {
    let cycle = Cycle::new("card-gate", json!({}));
    to_build(&cycle, "Gate");
    build(&cycle, |work| write(work, "src/a.rs", "\n"));
    says(
        &asked(&cycle),
        "The factory's own checks cannot run.",
        Some("no usable policy"),
    );
}

#[test]
fn card_says_when_the_end_is_not_proven() {
    let cycle = Cycle::new("card-closure", json!({"commands": {"test": "true"}}));
    triaged(&cycle, "Split");
    pass(&cycle, "delivery-define@demo", "define", "done");
    says(
        &asked(&cycle),
        "The factory cannot prove that the ticket is finished.",
        Some("closure unproven"),
    );
}

#[test]
fn card_counts_the_findings_that_stop_ship() {
    let cycle = Cycle::new("card-open", json!({"commands": {"test": "true"}}));
    to_build(&cycle, "Open");
    build(&cycle, |work| write(work, "src/a.rs", "\n"));
    cycle.tick();
    pass(&cycle, "assurance-verify@demo", "verify", "review");
    cycle.tick();
    cycle.seat_run("assurance-review@demo", |work| {
        let mut value = result("review", "pass", "ship");
        value["findings"] = json!([
            {"id": "r1", "severity": "minor", "title": "small", "open": true},
            {"id": "r2", "severity": "major", "title": "large", "open": true},
            {"id": "r3", "severity": "blocker", "title": "gone", "open": false},
            {"id": "r4", "severity": "Blocker", "title": "worst", "open": true},
        ]);
        status(work, value);
    });
    let card = asked(&cycle);
    says(
        &card,
        "The ship step is due, but 2 blocker or major findings are still open.",
        None,
    );
    let listed: Vec<&str> = card["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["title"].as_str().unwrap())
        .collect();
    assert_eq!(listed, ["worst", "large", "small"]);
}

#[test]
fn card_says_when_a_result_cannot_be_followed() {
    let cycle = Cycle::new("card-unfollowed", json!({"commands": {"test": "true"}}));
    to_build(&cycle, "Unfollowed");
    // One of a step that never ran.
    cycle.seat_run("delivery-build@demo", |work| {
        write(work, "src/a.rs", "\n");
        status(work, result("review", "pass", "ship"));
    });
    says(
        &asked(&cycle),
        "The review step pushed a result that the factory cannot follow.",
        Some("no run of it on record"),
    );
}

#[test]
fn card_says_what_in_a_result_cannot_be_followed() {
    let cycle = Cycle::new("card-values", json!({"commands": {"test": "true"}}));
    triaged(&cycle, "Values");
    cycle.push_ticket("start", |work| status(work, shipping()));
    let mut other = result("build", "pass", "verify");
    other["ticket"] = json!("t-7");
    let mut answers = result("build", "pass", "verify");
    answers["answers_consumed"] = json!(9);
    for (value, finding) in [
        (result("build", "pass", "the moon"), "'the moon'"),
        (result("build", "finished", "verify"), "'finished'"),
        (other, "'t-7'"),
        (answers, "acknowledges 9 answers"),
    ] {
        push_status(&cycle, value);
        says(
            &asked(&cycle),
            "The build step pushed a result that the factory cannot follow.",
            Some(finding),
        );
    }
}

#[test]
fn card_names_no_step_that_an_agent_made_up() {
    let cycle = Cycle::new("card-made-up", json!({"commands": {"test": "true"}}));
    triaged(&cycle, "Made up");
    cycle.push_ticket("start", |work| status(work, shipping()));
    // A name an agent made up is no step, and is nowhere in the reason.
    push_status(&cycle, result("moonshot", "running", ""));
    says(
        &asked(&cycle),
        "A step pushed a result that the factory cannot follow.",
        Some("moonshot"),
    );
    cycle.push_ticket("broken", |work| {
        write(work, "docs/sdlc/t-1/status.json", "{ not json")
    });
    let card = asked(&cycle);
    says(
        &card,
        "A step pushed a result that the factory cannot follow.",
        Some("not valid JSON"),
    );
    assert_eq!(card["status_summary"], Value::Null, "{card}");
}

/// Verify sent the ticket back, and build has had its tries.
fn tries_used_up() -> Value {
    json!({"ticket": "t-1", "phase": "verify", "status": "fail", "next": "build",
           "summary": "Two things are left.", "attempts": {"build": 3},
           "findings": [
               {"id": "v2", "severity": "minor", "title": "A typo", "open": true},
               {"id": "v1", "severity": "major", "title": "Rows are lost", "open": true},
               {"id": "v0", "severity": "major", "title": "Fixed before", "open": false}]})
}

/// To the T-18 case: a question of the factory, with no word from a step.
fn to_used_up_tries(cycle: &Cycle) -> Value {
    to_build(cycle, "Tries");
    build(cycle, |work| write(work, "src/a.rs", "\n"));
    assert_eq!(queued_phase(&cycle.tick()), ["queued:verify"]);
    cycle.seat_run("assurance-verify@demo", |work| {
        status(work, tries_used_up())
    });
    asked(cycle)
}

#[test]
fn card_of_used_up_tries_has_the_reason_and_the_findings() {
    let cycle = Cycle::new("card-tries", json!({"commands": {"test": "true"}}));
    let card = to_used_up_tries(&cycle);
    let reason = "The build step has used up its tries: it had 3.";
    says(&card, reason, None);
    assert_eq!(card["status_summary"], "Two things are left.");
    assert_eq!(
        card["findings"],
        json!([{"id": "v1", "severity": "major", "title": "Rows are lost"},
               {"id": "v2", "severity": "minor", "title": "A typo"}])
    );
    assert_eq!(card["questions"], json!([]));
    assert_eq!(card["ticket"], "T-1");
    assert_eq!(card["instance"], "demo");
}

#[test]
fn card_counts_the_tries_the_factory_saw() {
    let cycle = Cycle::new(
        "card-count",
        json!({"commands": {"test": "true"}, "limits": {"max_attempts": 1}}),
    );
    to_build(&cycle, "Count");
    build(&cycle, |work| write(work, "src/a.rs", "\n"));
    cycle.tick();
    cycle.seat_run("assurance-verify@demo", |work| {
        status(work, result("verify", "fail", "build"))
    });
    says(
        &asked(&cycle),
        "The build step has used up its tries: it had 1.",
        None,
    );
}

#[test]
fn card_has_a_steps_questions_only_when_that_status_asked() {
    let cycle = Cycle::new("card-step", json!({"commands": {"test": "true"}}));
    triaged(&cycle, "Step");
    let asks = |question: &str| {
        json!({"ticket": "t-1", "phase": "define", "status": "blocked", "next": "human",
               "summary": "s",
               "questions": [{"id": "q1", "question": question, "recommendation": "small", "why_human": "product"}]})
    };
    cycle.seat_run("delivery-define@demo", |work| status(work, asks("scope?")));
    let first = asked(&cycle);
    says(
        &first,
        "The define step is blocked and waits for your answer.",
        None,
    );
    assert_eq!(first["step"], "define");
    assert_eq!(first["questions"][0]["question"], "scope?");
    assert_eq!(first["questions"][0]["recommendation"], "small");
    // Another status is on the branch, and the router has not seen it.
    push_status(&cycle, asks("budget?"));
    git(&cycle.repo(), &["fetch", "--quiet", "origin"]);
    let old = the_card(&cycle);
    assert_eq!(old["id"], first["id"]);
    assert_eq!(old["questions"], json!([]), "{old}");
    assert_eq!(asked(&cycle)["questions"][0]["question"], "budget?");
    // Blocked without a question, then what comes next left to a person.
    let mut silent = asks("");
    silent["questions"] = json!([]);
    push_status(&cycle, silent);
    says(
        &asked(&cycle),
        "The define step is blocked, but it wrote no question.",
        None,
    );
    push_status(&cycle, result("define", "pass", "human"));
    says(
        &asked(&cycle),
        "The define step leaves it to you what comes next.",
        None,
    );
    // Old questions in a status are not what the factory asks.
    let mut left = asks("scope?");
    left["status"] = json!("fail");
    left["phase"] = json!("plan");
    left["next"] = json!("define");
    left["attempts"] = json!({"define": 3});
    push_status(&cycle, left);
    let card = asked(&cycle);
    says(
        &card,
        "The define step has used up its tries: it had 3.",
        None,
    );
    assert_eq!(card["questions"], json!([]), "{card}");
}

/// A ticket from before bases were pinned is shown from what was fetched, in
/// the directory its base names, and no remote is asked.
#[test]
fn card_of_a_ticket_without_a_pinned_base_asks_no_remote() {
    use std::os::unix::fs::PermissionsExt as _;
    let cycle = Cycle::new("card-unpinned", json!({"commands": {"test": "true"}}));
    triaged(&cycle, "Unpinned");
    let asks = json!({"ticket": "t-1", "phase": "define", "status": "blocked", "next": "human",
        "summary": "s",
        "questions": [{"id": "q1", "question": "scope?", "recommendation": "small", "why_human": "product"}]});
    cycle.seat_run("delivery-define@demo", |work| status(work, asks.clone()));
    let card = asked(&cycle);
    assert_eq!(card["questions"][0]["question"], "scope?");
    // The base names another directory: a default would miss the status.
    let moved = json!({"artifact_dir": "records", "commands": {"test": "true"}});
    push_main(&cycle, "docs/sdlc/config.json", &moved.to_string());
    cycle.push_ticket("moved", |work| {
        write(work, "records/t-1/status.json", &asks.to_string());
        write(work, "records/t-1/spec.md", "the spec");
        fs::remove_file(work.join("docs/sdlc/t-1/status.json")).unwrap();
    });
    git(&cycle.repo(), &["fetch", "--quiet", "origin"]);
    let record = cycle.home().join("instances/demo/tickets/t-1.json");
    let mut ticket: Value = serde_json::from_str(&fs::read_to_string(&record).unwrap()).unwrap();
    assert_eq!(ticket["base_branch"], "main");
    ticket.as_object_mut().unwrap().remove("base_branch");
    fs::write(&record, ticket.to_string()).unwrap();

    // A git that notes each command that would reach a remote, and fails it.
    let find = Command::new("sh")
        .args(["-c", "command -v git"])
        .output()
        .unwrap();
    let real = String::from_utf8(find.stdout).unwrap();
    let calls = cycle.root.join("remote-calls");
    let bin = cycle.root.join("bin");
    let script = format!(
        "#!/bin/sh\nfor arg do\n  case \"$arg\" in fetch|ls-remote|pull) echo \"$arg\" >> '{}'; exit 99;; esac\ndone\nexec '{}' \"$@\"\n",
        calls.display(),
        real.trim()
    );
    write(&bin, "git", &script);
    fs::set_permissions(bin.join("git"), fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let read = |target: &str| {
        let output = cycle
            .command(None, &["api", target])
            .env("PATH", &path)
            .output()
            .unwrap();
        assert!(output.status.success(), "{target}");
        assert!(
            !calls.exists(),
            "{target} asked a remote: {}",
            fs::read_to_string(&calls).unwrap()
        );
        output.stdout
    };
    // The second time the clone has no record of the remote's default branch.
    for recorded in [true, false] {
        if !recorded {
            git(&cycle.repo(), &["remote", "set-head", "origin", "--delete"]);
        }
        let all: Value = serde_json::from_slice(&read("/api/questions")).unwrap();
        assert_eq!(all["questions"], json!([card]));
        let one: Value =
            serde_json::from_slice(&read("/api/ticket?instance=demo&ticket=T-1")).unwrap();
        assert_eq!(one["questions"], json!([card]));
        assert_eq!(one["files"], json!(["spec.md", "status.json"]));
        let spec = read("/api/artifact?instance=demo&ticket=T-1&name=spec.md");
        assert_eq!(spec, b"the spec");
    }
    // The guard does see a command that asks a remote.
    let guarded = Command::new(bin.join("git"))
        .args(["ls-remote", "origin"])
        .status()
        .unwrap();
    assert_eq!(guarded.code(), Some(99));
    assert!(calls.exists());
}

#[test]
fn card_without_a_record_has_the_general_reason() {
    let cycle = Cycle::new("card-general", json!({"commands": {"test": "true"}}));
    let card = to_used_up_tries(&cycle);
    let id = card["id"].as_str().unwrap();
    let file = cycle
        .home()
        .join(format!("instances/demo/questions/{id}.json"));
    let general = "The factory needs your decision on this ticket.";
    let record = fs::read_to_string(&file).unwrap();
    fs::write(&file, record.replace("tries-used-up", "a-later-kind")).unwrap();
    says(&the_card(&cycle), general, None);
    fs::write(&file, "torn").unwrap();
    says(&the_card(&cycle), general, None);
    fs::remove_file(&file).unwrap();
    let card = the_card(&cycle);
    says(&card, general, None);
    assert_eq!(card["findings"][0]["title"], "Rows are lost");
    // It is answered as ever.
    cycle.ok(None, &["answer", "T-1", "--question", id, "once more"]);
    assert_eq!(cards(&cycle), Vec::<Value>::new());
    cycle.open_item("delivery-build@demo");
}

#[test]
fn card_of_a_ticket_set_to_wait_says_so() {
    let cycle = Cycle::new("card-waits", json!({"commands": {"test": "true"}}));
    let repo = cycle.repo().display().to_string();
    cycle.ok(None, &["add", "Waits", "--repo", &repo]);
    let (_, id, run) = cycle.claim("intake-triage@demo");
    cycle.ok(None, &["ticket", "state", "T-1", "ready-for-human"]);
    cycle.ok(
        Some("intake-triage@demo"),
        &["queue", "complete", &id, "--run", &run],
    );
    says(
        &asked(&cycle),
        "The ticket is set to wait for a person.",
        None,
    );
}

/// Change every open item in the factory's records, as time would.
fn age_items(cycle: &Cycle, wanted: &str, at: &str) {
    let file = cycle.home().join("instances/demo/queue.json");
    let mut queue: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    for item in queue["items"].as_array_mut().unwrap() {
        if item["status"] == wanted {
            item["updated_at"] = json!(at);
        }
    }
    fs::write(&file, queue.to_string()).unwrap();
}

fn minutes_ago(minutes: i64) -> String {
    (chrono::Utc::now() - chrono::Duration::minutes(minutes))
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

#[test]
fn card_says_how_long_nothing_came() {
    let cycle = Cycle::new("card-stalled", json!({"commands": {"test": "true"}}));
    triaged(&cycle, "Stalled");
    // Its seat closes the item and pushes nothing.
    let seat = "delivery-define@demo";
    let (_, id, run) = cycle.claim(seat);
    cycle.ok(Some(seat), &["queue", "complete", &id, "--run", &run]);
    age_items(&cycle, "done", &minutes_ago(47));
    cycle.tick();
    says(
        &the_card(&cycle),
        "Nothing is queued for this ticket, and nothing new has come for 47 minutes.",
        None,
    );
}

#[test]
fn card_says_what_blocked_work_waits_for() {
    let cycle = Cycle::new("card-blocked", json!({"commands": {"test": "true"}}));
    let repo = cycle.repo().display().to_string();
    let block = |seat: &str, id: &str, on: &str| {
        let claimed = cycle.json(Some(seat), &["queue", "claim", id]);
        let run = claimed["run"].as_str().unwrap();
        cycle.ok(
            Some(seat),
            &["queue", "block", id, "--on", on, "--run", run],
        );
    };
    for title in ["First", "Second", "Third"] {
        cycle.ok(None, &["add", title, "--repo", &repo]);
    }
    block("intake-triage@demo", "q-0001", "legal approval");
    block("intake-triage@demo", "q-0002", "T-3");
    block("intake-triage@demo", "q-0003", "T-2");
    // Work of no ticket goes to the person itself.
    let build = "delivery-build@demo";
    let create = ["queue", "create", "--destination", build, "--summary", "x"];
    cycle.ok(None, &create);
    block(build, "q-0004", "the weather");
    age_items(&cycle, "blocked", "2026-01-01T00:00:00Z");
    cycle.tick();
    let mut found: Vec<(Value, Value)> = cards(&cycle)
        .into_iter()
        .map(|card| (card["ticket"].clone(), card["reason"].clone()))
        .collect();
    found.sort_by_key(|(ticket, _)| ticket.to_string());
    let follow = "The work is blocked and waits for something the factory cannot follow.";
    let circle = "The work is blocked by tickets that wait for each other.";
    assert_eq!(
        json!(found),
        json!([
            ["T-1", follow],
            ["T-2", circle],
            ["T-3", circle],
            [null, follow]
        ])
    );
}

#[test]
fn card_says_how_often_work_was_taken_back() {
    let cycle = Cycle::new(
        "card-silent",
        json!({"commands": {"test": "true"}, "limits": {"max_attempts": 1}}),
    );
    let repo = cycle.repo().display().to_string();
    cycle.ok(None, &["add", "Silent", "--repo", &repo]);
    let (_, _, run) = cycle.claim("intake-triage@demo");
    let file = cycle.home().join(format!("instances/demo/runs/{run}.json"));
    let mut record: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    record["started_at"] = json!("2026-01-01T00:00:00Z");
    record["heartbeat_at"] = json!("2026-01-01T00:00:00Z");
    fs::write(&file, record.to_string()).unwrap();
    cycle.tick();
    says(
        &the_card(&cycle),
        "The agents on the triage step stopped responding, and the work was taken back once.",
        None,
    );
}

#[test]
fn card_says_when_an_agent_does_not_start() {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let cycle = Cycle::new("card-start", json!({"commands": {"test": "true"}}))
        .with_per_run_seat("intake-triage@demo");
    let repo = cycle.repo().display().to_string();
    cycle.ok(None, &["add", "Start", "--repo", &repo]);
    // A runtime this host cannot start, which failed five times before.
    let file = cycle.home().join("instances/demo/instance.json");
    let text = fs::read_to_string(&file).unwrap();
    let text = text.replace(
        "\"runtime\": \"claude-code\",\n        \"yolo\"",
        "\"runtime\": \"no-such-runtime\",\n        \"yolo\"",
    );
    assert!(text.contains("no-such-runtime"));
    fs::write(&file, text).unwrap();
    for n in 1..=5 {
        let old = "2026-01-01T00:00:00Z";
        write(
            &cycle.home(),
            &format!("instances/demo/runs/q-0001-r10{n}.json"),
            &json!({"id": format!("q-0001-r10{n}"), "item": "q-0001", "ticket": "t-1",
                    "phase": "triage", "seat": "intake-triage@demo", "per_run": true,
                    "started_at": old, "heartbeat_at": old, "ended_at": old,
                    "outcome": "launch-failed"})
            .to_string(),
        );
    }
    cycle.tick();
    says(
        &the_card(&cycle),
        "The triage step cannot start: its agent failed to start 6 times in a row.",
        None,
    );
}

#[test]
fn card_of_a_filed_question_shows_what_was_filed() {
    let cycle = Cycle::new("card-filed", json!({"commands": {"test": "true"}}));
    let file = cycle.root.join("body.md");
    let long = format!("{}end", "\u{1f600}".repeat(8000));
    fs::write(&file, "one\n<img src=x>\n").unwrap();
    let file_name = file.display().to_string();
    let ask = |seat: Option<&str>, more: &[&str]| {
        let mut args = vec![
            "queue",
            "create",
            "--destination",
            "human",
            "--summary",
            "May I?",
        ];
        args.extend_from_slice(more);
        cycle.json(seat, &args)["id"].as_str().unwrap().to_string()
    };
    let show = |id: &str| {
        cards(&cycle)
            .into_iter()
            .find(|card| card["id"] == id)
            .unwrap()
    };

    let id = ask(
        Some("delivery-build@demo"),
        &["--body", "Because.", "--body-file", &file_name],
    );
    let card = show(&id);
    says(
        &card,
        "The delivery-build seat filed this question for you.",
        None,
    );
    assert_eq!(card["ticket"], Value::Null);
    assert_eq!(
        card["body"],
        json!({"text": "May I?\n\nBecause.", "cut": false})
    );
    assert_eq!(
        card["file"],
        json!({"text": "one\n<img src=x>\n", "cut": false})
    );
    // Read once: neither another text nor another file is shown later.
    fs::write(&file, "a secret").unwrap();
    assert_eq!(show(&id), card);
    fs::remove_file(&file).unwrap();
    assert_eq!(show(&id), card);

    fs::write(&file, &long).unwrap();
    let id = ask(None, &["--body", &long, "--body-file", &file_name]);
    let card = show(&id);
    says(&card, "The factory needs your decision on this work.", None);
    for part in ["body", "file"] {
        assert_eq!(card[part]["cut"], true, "{part}");
        let shown = card[part]["text"].as_str().unwrap();
        assert_eq!(shown.chars().count(), 8000, "{part}");
        assert!(!shown.contains('\u{fffd}'), "{part}");
    }
    // A folder is no text, and nothing waits for one.
    let folder = cycle.root.display().to_string();
    let id = ask(None, &["--body-file", &folder]);
    assert_eq!(show(&id)["file"], Value::Null);
}

#[test]
fn card_of_a_handoff_names_the_seat_and_its_note() {
    let cycle = Cycle::new("card-handoff", json!({"commands": {"test": "true"}}));
    triaged(&cycle, "Handoff");
    let seat = "delivery-define@demo";
    let (_, id, run) = cycle.claim(seat);
    cycle.push_ticket("asks", |work| {
        let mut value = result("define", "blocked", "human");
        value["questions"] = json!([{"id": "q1", "question": "old?", "recommendation": "x"}]);
        status(work, value);
    });
    git(&cycle.repo(), &["fetch", "--quiet", "origin"]);
    cycle.ok(
        Some(seat),
        &[
            "queue",
            "handoff",
            &id,
            "--to",
            "human",
            "--note",
            "Please look.",
            "--run",
            &run,
        ],
    );
    let card = the_card(&cycle);
    says(
        &card,
        "The delivery-define seat handed this work over to you.",
        None,
    );
    assert_eq!(card["body"], json!({"text": "Please look.", "cut": false}));
    // The status on the branch did not cause this question.
    assert_eq!(card["questions"], json!([]));
    assert_eq!(card["status_summary"], Value::Null);
    // The branch asks a question of its own by now: no advice on this one.
    advice_is_over(&cycle, &id);
    let card = the_card(&cycle);
    assert_ne!(card["id"], id.as_str());
    assert_eq!(card["note"], Value::Null);
    assert_eq!(card["questions"][0]["question"], "old?");
}

/// Define's work, handed over to a person while it was running.
fn to_handoff(tag: &str) -> (Cycle, String) {
    let cycle = Cycle::new(tag, json!({"commands": {"test": "true"}}));
    triaged(&cycle, "Handoff");
    let seat = "delivery-define@demo";
    let (_, id, run) = cycle.claim(seat);
    let mut started = result("define", "running", "define");
    started["run"] = json!({"id": run});
    cycle.push_ticket("starts", |work| status(work, started));
    let note = "Continue with this scope?";
    let to = ["--to", "human", "--note", note, "--run", &run];
    let mut args = vec!["queue", "handoff", &id];
    args.extend_from_slice(&to);
    cycle.ok(Some(seat), &args);
    assert_eq!(the_card(&cycle)["body"]["text"], note);
    (cycle, id)
}

#[test]
fn card_drops_advice_on_a_handoff_once_the_branch_asks() {
    let (cycle, id) = to_handoff("card-stale-handoff");
    advise(&cycle, &id, "keep this scope");
    // Nothing has changed: offline, the lead may write again.
    let repo = cycle.repo();
    let origin = git(&repo, &["remote", "get-url", "origin"]);
    let nowhere = cycle.root.join("no-remote").display().to_string();
    git(&repo, &["remote", "set-url", "origin", &nowhere]);
    advise(&cycle, &id, "still keep this scope");
    git(&repo, &["remote", "set-url", "origin", &origin]);
    push_status(&cycle, asking("format?"));
    fetch(&cycle);
    advice_is_over(&cycle, &id);
    let card = the_card(&cycle);
    assert_ne!(card["id"], id.as_str());
    assert_eq!(card["note"], Value::Null);
    assert_eq!(card["questions"][0]["question"], "format?");
}

#[test]
fn card_drops_advice_on_a_handoff_once_the_factory_asks() {
    let (cycle, id) = to_handoff("card-stale-handoff-lane");
    advise(&cycle, &id, "keep this scope");
    // The status asks nobody: only the factory's own check does.
    push_status(
        &cycle,
        json!({"ticket": "t-1", "phase": "define", "status": "pass", "next": "nowhere"}),
    );
    fetch(&cycle);
    advice_is_over(&cycle, &id);
    assert_ne!(the_card(&cycle)["id"], id.as_str());
}

#[test]
fn card_drops_advice_on_triage_work_once_the_branch_asks() {
    let cycle = Cycle::new("card-stale-triage", json!({"commands": {"test": "true"}}));
    let repo = cycle.repo().display().to_string();
    cycle.ok(None, &["add", "Triage", "--repo", &repo]);
    let seat = "intake-triage@demo";
    let ask = |question: &str, answers: u32| {
        let mut value = asking(question);
        value["phase"] = json!("triage");
        value["answers_consumed"] = json!(answers);
        value
    };
    cycle.seat_run(seat, |work| status(work, ask("whose?", 0)));
    asked(&cycle);
    cycle.ok(None, &["answer", "T-1", "mine"]);
    // Now the router made the triage item.
    let (_, id, run) = cycle.claim(seat);
    assert_eq!(
        cycle.json(None, &["queue", "show", &id])["source"],
        "sdlc-router"
    );
    let to = ["queue", "handoff", &id, "--to", "human", "--run", &run];
    cycle.ok(Some(seat), &to);
    advise(&cycle, &id, "keep it");
    push_status(&cycle, ask("which one?", 1));
    fetch(&cycle);
    assert_eq!(the_card(&cycle)["note"], Value::Null);
    // The router keeps this item, so the lead is refused online as well.
    let leave = ["queue", "leave", &id, "--note", "n", "--recommend", "late"];
    assert!(!cycle.run(LEAD, &leave).status.success());
    let card = the_card(&cycle);
    assert_eq!(card["id"], id.as_str());
    assert_eq!(card["note"], Value::Null);
}

#[test]
fn card_keeps_advice_on_a_handoff_that_the_router_keeps() {
    let (cycle, id) = to_handoff("card-kept-handoff");
    advise(&cycle, &id, "keep this scope");
    let running =
        json!({"ticket": "t-1", "phase": "define", "status": "running", "next": "define"});
    push_status(&cycle, running);
    cycle.tick();
    let card = the_card(&cycle);
    assert_eq!(card["id"], id.as_str());
    assert_eq!(card["note"]["recommendation"], "keep this scope");
}

const LEAD: Option<&str> = Some("control-lead@demo");

/// `queue leave` that must be refused, and that it wrote no note.
fn not_left(cycle: &Cycle, seat: Option<&str>, id: &str, more: &[&str]) -> String {
    let mut args = vec!["queue", "leave", id];
    args.extend_from_slice(more);
    let output = cycle.run(seat, &args);
    assert!(!output.status.success(), "{args:?} was accepted");
    let dir = cycle.home().join("instances/demo/questions");
    for entry in fs::read_dir(dir).unwrap() {
        let text = fs::read_to_string(entry.unwrap().path()).unwrap();
        assert!(!text.contains("\"note\""), "{args:?}: {text}");
    }
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// A ticket whose define step asks, and the id of the question.
fn to_question(tag: &str) -> (Cycle, String) {
    let cycle = Cycle::new(tag, json!({"commands": {"test": "true"}}));
    triaged(&cycle, "Question");
    cycle.seat_run("delivery-define@demo", |work| {
        status(work, asking("scope?"))
    });
    let id = asked(&cycle)["id"].as_str().unwrap().to_string();
    (cycle, id)
}

fn asking(question: &str) -> Value {
    json!({"ticket": "t-1", "phase": "define", "status": "blocked", "next": "human", "summary": "s",
           "questions": [{"id": "q1", "question": question, "recommendation": "small", "why_human": "product"}]})
}

#[test]
fn card_shows_the_note_of_the_lead() {
    let cycle = Cycle::new("card-note", json!({"commands": {"test": "true"}}));
    let card = to_used_up_tries(&cycle);
    let id = card["id"].as_str().unwrap();
    assert_eq!(card["note"], Value::Null);
    // The brief and nothing else tells the lead how.
    let item = cycle.open_item("human@demo");
    let brief = fs::read_to_string(item["body_file"].as_str().unwrap()).unwrap();
    assert!(
        brief.contains(&format!("factory queue leave {id} ")),
        "{brief}"
    );

    cycle.ok(LEAD, &["queue", "leave", id, "--note", "One is left."]);
    let note = the_card(&cycle)["note"].clone();
    assert_eq!(note["text"], "One is left.");
    assert_eq!(note["recommendation"], Value::Null);
    // Again, from files: both parts are replaced, with one kind of line end.
    let file = cycle.root.join("note.md");
    fs::write(&file, "Open:\r\n- `v1`\r- <b>\n").unwrap();
    let file = file.display().to_string();
    let said = cycle.ok(
        LEAD,
        &[
            "queue",
            "leave",
            id,
            "--note-file",
            &file,
            "--recommend",
            "One more try.\nThen stop.",
        ],
    );
    assert_eq!(said, format!("left {id} to a person\n"));
    let after = the_card(&cycle);
    assert_eq!(after["id"], id);
    assert_eq!(after["reason"], card["reason"]);
    assert_eq!(after["findings"], card["findings"]);
    assert_eq!(after["note"]["text"], "Open:\n- `v1`\n- <b>\n");
    assert_eq!(after["note"]["recommendation"], "One more try.\nThen stop.");
    assert_eq!(after["note"]["seat"], "control-lead@demo");
    assert_eq!(cycle.open_item("human@demo")["id"], id);
    cycle.ok(LEAD, &["queue", "leave", id, "--note", "Enough."]);
    assert_eq!(the_card(&cycle)["note"]["recommendation"], Value::Null);
    // One event line each, with the references only.
    let events = fs::read_to_string(cycle.home().join("events.jsonl")).unwrap();
    let left: Vec<Value> = events
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|event| event["event"] == "question-left")
        .collect();
    assert_eq!(left.len(), 3);
    assert_eq!(left[0]["queue_item"], id);
    assert_eq!(
        left[1]["message"],
        format!("{id} left to a person by control-lead@demo")
    );
    // The person's answer still ends it.
    cycle.ok(None, &["answer", "T-1", "--question", id, "go"]);
    cycle.open_item("delivery-build@demo");
    let output = cycle.run(LEAD, &["queue", "leave", id, "--note", "late"]);
    let error = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(error.contains("open for T-1: none"), "{error}");
}

/// The question whether to merge is a card like any other, with its cases.
#[test]
fn card_of_a_merge_has_a_reason_the_cases_and_the_note() {
    let cycle = asks_first("card-merge");
    let held = at_ship(&cycle, feature);
    let item = waits(&cycle, &held, 0);
    let id = item["id"].as_str().unwrap();
    let shown = the_card(&cycle);
    says(
        &shown,
        "The ticket is ready to merge, and the merge needs you.",
        None,
    );
    assert_eq!(shown["merge"], card(&cycle));
    assert_eq!(shown["merge"]["question"], id);
    assert_eq!(kinds(&shown["merge"]), ["every-merge"]);
    assert_eq!(shown["looking"], false);
    let brief = fs::read_to_string(item["body_file"].as_str().unwrap()).unwrap();
    assert!(brief.starts_with("# Ready to merge: T-1"), "{brief}");
    // The lead's word is on the card, and stays while the question does.
    advise(&cycle, id, "Look at the change first.");
    cycle.tick();
    assert_eq!(cycle.open_item("human@demo")["id"], id);
    let note = the_card(&cycle)["note"].clone();
    assert_eq!(note["text"], "Look at the change first.");
    // Nobody who looks waits for a remote, also without a pinned base.
    let record = cycle.home().join("instances/demo/tickets/t-1.json");
    let mut ticket: Value = serde_json::from_str(&fs::read_to_string(&record).unwrap()).unwrap();
    ticket.as_object_mut().unwrap().remove("base_branch");
    fs::write(&record, ticket.to_string()).unwrap();
    let gone = cycle.root.join("gone").display().to_string();
    git(&cycle.repo(), &["remote", "set-url", "origin", &gone]);
    assert_eq!(kinds(&the_card(&cycle)["merge"]), ["every-merge"]);
}

#[test]
fn card_note_is_refused_from_others_and_without_words() {
    let (cycle, id) = to_question("card-refused");
    let note = ["--note", "x"];
    for seat in [
        Some("delivery-build@demo"),
        Some("intake-triage@demo"),
        None,
    ] {
        let error = not_left(&cycle, seat, &id, &note);
        assert!(error.contains("only the lead seat"), "{error}");
    }
    let long = "\u{e9}".repeat(8001);
    for (more, says) in [
        (vec![], "--note"),
        (vec!["--note", " \n "], "note must not be empty"),
        (
            vec!["--note", "x", "--recommend", " "],
            "recommended answer must not be empty",
        ),
        (vec!["--note", long.as_str()], "8001 characters"),
        (
            vec!["--note", "x", "--recommend", long.as_str()],
            "8001 characters",
        ),
        (
            vec!["--note", "x", "--note-file", "y"],
            "cannot be used with",
        ),
    ] {
        let error = not_left(&cycle, LEAD, &id, &more);
        assert!(error.contains(says), "{error}");
    }
    let error = not_left(&cycle, LEAD, "q-0099", &note);
    assert!(error.contains("not found"), "{error}");
    // Work, and a question that is over: what is open is named.
    let work = cycle.json(
        None,
        &[
            "queue",
            "create",
            "--destination",
            "delivery-build@demo",
            "--summary",
            "x",
        ],
    );
    let error = not_left(&cycle, LEAD, work["id"].as_str().unwrap(), &note);
    assert!(error.contains("not an open question"), "{error}");
    // The branch asks something else, and nobody has looked yet.
    push_status(&cycle, asking("budget?"));
    let error = not_left(&cycle, LEAD, &id, &note);
    let now = the_card(&cycle);
    assert_ne!(now["id"], id.as_str());
    let open = format!("open for T-1: {}", now["id"].as_str().unwrap());
    assert!(error.contains(&open), "{error}");
    assert_eq!(now["questions"][0]["question"], "budget?");
    // The longest that is allowed.
    let id = now["id"].as_str().unwrap();
    cycle.ok(LEAD, &["queue", "leave", id, "--note", &long[2..]]);
}

#[test]
fn card_note_does_not_pass_to_the_same_question_asked_again() {
    let (cycle, first) = to_question("card-again");
    cycle.ok(
        LEAD,
        &[
            "queue",
            "leave",
            &first,
            "--note",
            "old",
            "--recommend",
            "old",
        ],
    );
    let basis = cycle.open_item("human@demo")["basis"].clone();
    cycle.ok(None, &["answer", "T-1", "--question", &first, "go on"]);
    // The step runs again and asks the very same.
    cycle.seat_run("delivery-define@demo", |work| {
        let mut same = asking("scope?");
        same["answers_consumed"] = json!(1);
        status(work, same);
    });
    let second = asked(&cycle);
    assert_eq!(cycle.open_item("human@demo")["basis"], basis);
    assert_ne!(second["id"], first.as_str());
    assert_eq!(second["note"], Value::Null, "{second}");
    assert_eq!(second["questions"][0]["question"], "scope?");
}

/// The lead leaves advice on `id`, and it is on the card.
fn advise(cycle: &Cycle, id: &str, text: &str) {
    let leave = ["queue", "leave", id, "--note", text, "--recommend", text];
    cycle.ok(LEAD, &leave);
    assert_eq!(the_card(cycle)["note"]["recommendation"], text);
}

/// The branch asks something else than `id`, which the router has not seen:
/// neither its card nor the lead may still give advice, with or without the
/// remote.
fn advice_is_over(cycle: &Cycle, id: &str) {
    let card = the_card(cycle);
    assert_eq!(card["id"], id);
    assert_eq!(card["note"], Value::Null, "{card}");
    let repo = cycle.repo();
    let origin = git(&repo, &["remote", "get-url", "origin"]);
    let nowhere = cycle.root.join("no-remote").display().to_string();
    git(&repo, &["remote", "set-url", "origin", &nowhere]);
    // A question from before there were records has none, and gets none.
    let kept = |name: &str| fs::read_to_string(cycle.home().join(name)).ok();
    let record = format!("instances/demo/questions/{id}.json");
    let before = (kept("events.jsonl"), kept(&record));
    let leave = ["queue", "leave", id, "--note", "n", "--recommend", "late"];
    let output = cycle.run(LEAD, &leave);
    assert!(!output.status.success(), "advice on a changed question");
    let error = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(error.contains("something else"), "{error}");
    assert_eq!((kept("events.jsonl"), kept(&record)), before);
    assert_eq!(the_card(cycle)["note"], Value::Null);
    // Back again, the router replaces the question, and the lead is told.
    git(&repo, &["remote", "set-url", "origin", &origin]);
    let output = cycle.run(LEAD, &leave);
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(error.contains("open for T-1: "), "{error}");
}

#[test]
fn card_drops_advice_once_the_branch_asks_something_else() {
    let (cycle, id) = to_question("card-stale");
    advise(&cycle, &id, "about scope");
    push_status(&cycle, asking("budget?"));
    git(&cycle.repo(), &["fetch", "--quiet", "origin"]);
    advice_is_over(&cycle, &id);
    let now = the_card(&cycle);
    assert_ne!(now["id"], id.as_str());
    assert_eq!(now["note"], Value::Null);
    let id = now["id"].as_str().unwrap().to_string();
    advise(&cycle, &id, "about budget");
    // A result that cannot be read asks something else too.
    let work = cycle.work();
    write(&work, "docs/sdlc/t-1/status.json", "{");
    git(&work, &["commit", "--quiet", "-am", "broken"]);
    git(&work, &["push", "--quiet", "origin", "t-1"]);
    git(&cycle.repo(), &["fetch", "--quiet", "origin"]);
    advice_is_over(&cycle, &id);
}

#[test]
fn card_drops_advice_on_a_question_of_the_factory_too() {
    let cycle = Cycle::new("card-stale-tries", json!({"commands": {"test": "true"}}));
    let card = to_used_up_tries(&cycle);
    let id = card["id"].as_str().unwrap();
    advise(&cycle, id, "one more try");
    push_status(&cycle, asking("budget?"));
    git(&cycle.repo(), &["fetch", "--quiet", "origin"]);
    advice_is_over(&cycle, id);
}

/// A status without questions or a summary, so only the step tells it apart.
fn bare(phase: &str, status: &str, next: &str) -> Value {
    json!({"ticket": "t-1", "phase": phase, "status": status, "next": next, "questions": []})
}

#[test]
fn card_drops_advice_once_another_step_asks() {
    let cycle = Cycle::new("card-stale-step", json!({"commands": {"test": "true"}}));
    triaged(&cycle, "Step");
    cycle.seat_run("delivery-define@demo", |work| {
        status(work, bare("define", "blocked", "human"))
    });
    let mut id = asked(&cycle)["id"].as_str().unwrap().to_string();
    // Another step, then the same step for another reason.
    for next in [
        bare("build", "blocked", "human"),
        bare("build", "fail", "human"),
        bare("build", "fail", "nowhere"),
        bare("verify", "fail", "nowhere"),
    ] {
        advise(&cycle, &id, "retry");
        push_status(&cycle, next);
        git(&cycle.repo(), &["fetch", "--quiet", "origin"]);
        advice_is_over(&cycle, &id);
        let now = the_card(&cycle);
        assert_ne!(now["id"], id.as_str());
        assert_eq!(now["note"], Value::Null);
        id = now["id"].as_str().unwrap().to_string();
    }
}

fn fetch(cycle: &Cycle) {
    git(&cycle.repo(), &["fetch", "--quiet", "origin"]);
}

/// Define says that it split the ticket into `child`, which is no ticket.
fn split_into(child: &str) -> Value {
    let mut split = result("define", "pass", "done");
    split["summary"] = json!("Split.");
    split["split_into"] = json!([child]);
    split
}

#[test]
fn card_drops_advice_once_the_split_names_another_ticket() {
    let cycle = Cycle::new("card-stale-split", json!({"commands": {"test": "true"}}));
    triaged(&cycle, "Split");
    cycle.seat_run("delivery-define@demo", |work| {
        status(work, split_into("T-2"))
    });
    let card = asked(&cycle);
    assert!(card["finding"].as_str().unwrap().contains("T-2"), "{card}");
    let id = card["id"].as_str().unwrap();
    advise(&cycle, id, "Use T-2");
    push_status(&cycle, split_into("T-3"));
    fetch(&cycle);
    advice_is_over(&cycle, id);
    let card = the_card(&cycle);
    assert_ne!(card["id"], id);
    assert_eq!(card["note"], Value::Null);
    assert!(card["finding"].as_str().unwrap().contains("T-3"), "{card}");
}

#[test]
fn card_drops_advice_once_other_files_are_outside_the_lane() {
    let cycle = Cycle::new("card-stale-lane", json!({"commands": {"test": "true"}}));
    triaged(&cycle, "Lane");
    cycle.seat_run("delivery-define@demo", |work| {
        write(work, "a.txt", "a\n");
        status(work, result("define", "pass", "plan"));
    });
    let card = asked(&cycle);
    assert!(
        card["finding"].as_str().unwrap().contains("a.txt"),
        "{card}"
    );
    let id = card["id"].as_str().unwrap();
    advise(&cycle, id, "keep a.txt");
    // The status stays as it is.
    let work = cycle.work();
    git(&work, &["fetch", "--quiet", "origin"]);
    git(&work, &["checkout", "--quiet", "-B", "t-1", "origin/t-1"]);
    git(&work, &["mv", "a.txt", "b.txt"]);
    git(&work, &["commit", "--quiet", "-m", "another file"]);
    git(&work, &["push", "--quiet", "origin", "t-1"]);
    fetch(&cycle);
    advice_is_over(&cycle, id);
    let card = the_card(&cycle);
    assert_ne!(card["id"], id);
    assert!(
        card["finding"].as_str().unwrap().contains("b.txt"),
        "{card}"
    );
}

#[test]
fn card_takes_no_advice_on_a_question_without_a_record_that_cannot_be_matched() {
    let cycle = Cycle::new("card-stale-old", json!({"commands": {"test": "true"}}));
    let card = to_used_up_tries(&cycle);
    let id = card["id"].as_str().unwrap();
    let record = cycle
        .home()
        .join(format!("instances/demo/questions/{id}.json"));
    fs::remove_file(&record).unwrap();
    let mut other = result("plan", "fail", "define");
    other["attempts"] = json!({"define": 3});
    push_status(&cycle, other);
    fetch(&cycle);
    advice_is_over(&cycle, id);
    assert!(!record.exists());
    let card = the_card(&cycle);
    assert_ne!(card["id"], id);
    says(
        &card,
        "The define step has used up its tries: it had 3.",
        None,
    );
    // Once the router has looked, one without a record takes advice as well.
    let id = card["id"].as_str().unwrap();
    let record = cycle
        .home()
        .join(format!("instances/demo/questions/{id}.json"));
    fs::remove_file(&record).unwrap();
    advise(&cycle, id, "stop");
}

#[test]
fn card_advice_waits_for_the_router_when_the_base_moved() {
    let cycle = Cycle::new("card-base", json!({"commands": {"test": "true"}}));
    let card = to_used_up_tries(&cycle);
    let id = card["id"].as_str().unwrap();
    advise(&cycle, id, "one more try");
    let work = cycle.work();
    git(&work, &["fetch", "--quiet", "origin"]);
    git(&work, &["checkout", "--quiet", "-B", "main", "origin/main"]);
    write(&work, "other.txt", "x\n");
    git(&work, &["add", "-A"]);
    git(&work, &["commit", "--quiet", "-m", "other work"]);
    git(&work, &["push", "--quiet", "origin", "main"]);
    fetch(&cycle);
    assert_eq!(the_card(&cycle)["note"], Value::Null);
    cycle.tick();
    let card = the_card(&cycle);
    assert_eq!(card["id"], id);
    assert_eq!(card["note"]["recommendation"], "one more try");
}

#[test]
fn card_drops_advice_once_the_history_was_replaced() {
    let (cycle, id) = to_question("card-stale-history");
    advise(&cycle, &id, "about scope");
    // The same status, on a branch that shares nothing with the base.
    let work = cycle.work();
    git(&work, &["checkout", "--quiet", "--orphan", "anew"]);
    status(&work, asking("scope?"));
    git(&work, &["add", "-A"]);
    git(&work, &["commit", "--quiet", "-m", "anew"]);
    git(&work, &["push", "--quiet", "--force", "origin", "HEAD:t-1"]);
    fetch(&cycle);
    let card = the_card(&cycle);
    assert_eq!(card["id"], id.as_str());
    assert_eq!(card["questions"], json!([]));
    assert_eq!(card["step"], Value::Null);
    advice_is_over(&cycle, &id);
    says(
        &the_card(&cycle),
        "The history of the ticket's branch was replaced.",
        Some("no history"),
    );
}

#[test]
fn card_drops_a_steps_words_once_the_status_names_another_ticket() {
    let (cycle, id) = to_question("card-stale-ticket");
    advise(&cycle, &id, "about scope");
    let mut other = asking("scope?");
    other["ticket"] = json!("t-9");
    push_status(&cycle, other);
    fetch(&cycle);
    let card = the_card(&cycle);
    assert_eq!(card["id"], id.as_str());
    assert_eq!(card["questions"], json!([]));
    assert_eq!(card["step"], Value::Null);
    advice_is_over(&cycle, &id);
}

#[test]
fn card_keeps_advice_when_the_branch_was_deleted_after_its_merge() {
    let cycle = Cycle::new("card-deleted", json!({"commands": {"test": "true"}}));
    to_ship(&cycle, "Deleted", |work| {
        write(work, "src/a.rs", "pub fn a() {}\n")
    });
    let seed = git(&cycle.work(), &["rev-parse", "origin/main"]);
    ship(&cycle, shipping(), |_| {}, |_| seed.clone(), shipped);
    let card = asked(&cycle);
    let id = card["id"].as_str().unwrap();
    advise(&cycle, id, "merge it again");
    git(
        &cycle.work(),
        &["push", "--quiet", "origin", "--delete", "t-1"],
    );
    cycle.tick();
    let card = the_card(&cycle);
    assert_eq!(card["id"], id);
    assert_eq!(card["note"]["recommendation"], "merge it again");
    advise(&cycle, id, "still merge it again");
}

#[test]
fn card_has_advice_again_when_the_router_keeps_the_question() {
    let (cycle, first) = to_question("card-kept");
    let mut lost = bare("build", "fail", "nowhere");
    push_status(&cycle, lost.clone());
    let card = asked(&cycle);
    let id = card["id"].as_str().unwrap();
    assert_ne!(id, first);
    advise(&cycle, id, "send it back");
    // A count can be in the router's reason, and is not in this one: only the
    // router can tell, so the advice waits for it.
    lost["attempts"] = json!({"build": 1});
    push_status(&cycle, lost);
    git(&cycle.repo(), &["fetch", "--quiet", "origin"]);
    assert_eq!(the_card(&cycle)["note"], Value::Null);
    cycle.tick();
    let card = the_card(&cycle);
    assert_eq!(card["id"], id);
    assert_eq!(card["note"]["recommendation"], "send it back");
    advise(&cycle, id, "still send it back");
}

#[test]
fn card_keeps_advice_while_the_same_is_asked() {
    let (cycle, id) = to_question("card-same");
    advise(&cycle, &id, "about scope");
    // The router keeps this question: only a finding is new.
    let mut same = asking("scope?");
    same["findings"] = json!([{"id": "d1", "severity": "minor", "title": "x", "open": true}]);
    push_status(&cycle, same);
    git(&cycle.repo(), &["fetch", "--quiet", "origin"]);
    let card = the_card(&cycle);
    assert_eq!(card["findings"][0]["id"], "d1");
    assert_eq!(card["note"]["recommendation"], "about scope");
    assert_eq!(asked(&cycle)["id"], id.as_str());
    // Nothing known here has changed, so the lead may write offline.
    let nowhere = cycle.root.join("no-remote").display().to_string();
    git(&cycle.repo(), &["remote", "set-url", "origin", &nowhere]);
    advise(&cycle, &id, "still about scope");
}

#[test]
fn card_of_no_ticket_takes_a_note_too() {
    let cycle = Cycle::new("card-loose", json!({"commands": {"test": "true"}}));
    let item = cycle.json(
        Some("delivery-build@demo"),
        &[
            "queue",
            "create",
            "--destination",
            "human",
            "--summary",
            "May I?",
        ],
    );
    let id = item["id"].as_str().unwrap();
    cycle.ok(
        LEAD,
        &[
            "queue",
            "leave",
            id,
            "--note",
            "It may.",
            "--recommend",
            "Yes.",
        ],
    );
    let card = cards(&cycle).remove(0);
    assert_eq!(card["note"]["recommendation"], "Yes.");
    assert_eq!(card["body"]["text"], "May I?");
}

#[test]
fn card_says_while_the_lead_is_looking() {
    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    // Only for its private tmux server; the seat has nothing to do.
    let cycle = Cycle::new("card-looking", json!({"commands": {"test": "true"}}))
        .with_per_run_seat("delivery-ship@demo");
    let ask = || {
        cycle.json(
            Some("delivery-build@demo"),
            &[
                "queue",
                "create",
                "--destination",
                "human",
                "--summary",
                "May I?",
            ],
        )["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let session = "factory-demo-control-lead";
    let start = || assert!(cycle.tmux(&["new-session", "-d", "-s", session, "cat"]));
    let looking = |id: &str| {
        cards(&cycle)
            .into_iter()
            .find(|card| card["id"] == id)
            .unwrap()["looking"]
            .clone()
    };
    let at = |id: &str, field: &str, value: Value| {
        let file = cycle
            .home()
            .join(format!("instances/demo/questions/{id}.json"));
        let mut record: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        record[field] = value;
        fs::write(&file, record.to_string()).unwrap();
    };
    // No session: nobody looks. One that starts while it is open does.
    let id = ask();
    assert_eq!(looking(&id), false);
    start();
    assert_eq!(looking(&id), true);
    // A session from before the question counts only once it was told.
    let later = (chrono::Utc::now() + chrono::Duration::minutes(1)).to_rfc3339();
    at(&id, "asked_at", json!(later));
    assert_eq!(looking(&id), false);
    let told = ask();
    at(&told, "asked_at", json!(later));
    assert_eq!(looking(&told), true);
    // It was told of the question and how to leave it, not what it says.
    let typed = Command::new("tmux")
        .args(["capture-pane", "-p", "-J", "-t", session])
        .env("TMUX_TMPDIR", cycle.tmux.as_ref().unwrap())
        .env_remove("TMUX")
        .output()
        .unwrap();
    let typed = String::from_utf8_lossy(&typed.stdout).into_owned();
    assert!(
        typed.contains(&format!("factory queue leave {told}")),
        "{typed}"
    );
    assert!(!typed.contains("May I"), "{typed}");
    at(&told, "told_at", json!(minutes_ago(11)));
    assert_eq!(looking(&told), false);
    at(&told, "told_at", json!(minutes_ago(9)));
    assert_eq!(looking(&told), true);
    cycle.ok(LEAD, &["queue", "leave", &told, "--note", "x"]);
    assert_eq!(looking(&told), false);
    let gone = ask();
    assert_eq!(looking(&gone), true);
    assert!(cycle.tmux(&["kill-session", "-t", session]));
    assert_eq!(looking(&gone), false);
}

#[test]
fn card_text_of_agents_is_on_the_card_alone() {
    // Lower case: the router compares a status that way.
    const MARK: &str = "zebrafish";
    let cycle = Cycle::new("card-leak", json!({"commands": {"test": "true"}}));
    triaged(&cycle, "Leak");
    // The ticket came from an issue, on a stand-in for GitHub.
    let instance = cycle.home().join("instances/demo");
    let gh = cycle.root.join("gh");
    let remote = git(&cycle.repo(), &["remote", "get-url", "origin"]);
    let answer = json!({"data": {"viewer": {"login": "octo"}, "repository": {
        "issues": {"totalCount": 0, "nodes": []}, "p0": {"nodes": []}}}});
    write(&gh, "graph.json", &answer.to_string());
    write(
        &gh,
        "gh",
        &format!(
            "#!/bin/sh\ndir='{}'\nprintf '%s ' \"$@\" >> \"$dir/log\"\ncase \"$*\" in\n  *graphql*) cat \"$dir/graph.json\" ;;\n  *per_page*) echo '[]' ;;\n  *) echo '{{\"id\":77}}' ;;\nesac\n",
            gh.display()
        ),
    );
    write(
        &gh,
        "ssh",
        &format!("#!/bin/sh\nexec git upload-pack '{remote}'\n"),
    );
    #[cfg(unix)]
    for file in ["gh", "ssh"] {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(gh.join(file), fs::Permissions::from_mode(0o755)).unwrap();
    }
    let url = [
        "config",
        "remote.origin.url",
        "git@github.com:octo/site.git",
    ];
    git(&cycle.repo(), &url);
    let on = json!({"on": true, "repository": "octo/site"});
    write(&instance, "issues.json", &on.to_string());
    let file = instance.join("tickets/t-1.json");
    let mut ticket: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    ticket["issue"] = json!({"number": 7, "url": "https://github.com/octo/site/issues/7",
                             "labelled_at": "2026-01-01T00:00:00Z"});
    fs::write(&file, ticket.to_string()).unwrap();

    // A step's question, a finding, and the lead's note and advice.
    cycle.seat_run("delivery-define@demo", |work| {
        let mut value = asking(&format!("{MARK}?"));
        value["summary"] = json!(MARK);
        value["findings"] = json!([{"id": "d1", "severity": "major", "title": MARK, "open": true}]);
        status(work, value);
    });
    let first = asked(&cycle);
    assert_eq!(first["findings"][0]["title"], MARK);
    let id = first["id"].as_str().unwrap();
    cycle.ok(
        LEAD,
        &["queue", "leave", id, "--note", MARK, "--recommend", MARK],
    );
    assert_eq!(the_card(&cycle)["note"]["text"], MARK);
    // Then a `next` that cannot be followed, with work queued for the step.
    cycle.ok(None, &["answer", "T-1", "--question", id, "go on"]);
    let queued = cycle.open_item("delivery-define@demo");
    push_status(&cycle, result("define", "pass", MARK));
    let second = asked(&cycle);
    assert!(
        second["finding"].as_str().unwrap().contains(MARK),
        "{second}"
    );
    let withdrawn = cycle.json(None, &["queue", "show", queued["id"].as_str().unwrap()]);
    assert_eq!(
        withdrawn["outcome"],
        "withdrawn: the route moved to a person"
    );

    // The hub itself, for its log.
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let config = json!({"daemon": {"port": port, "poll_seconds": 1}});
    write(&cycle.home(), "config.json", &config.to_string());
    let tick = cycle.home().join("state/tick.json");
    let _ = fs::remove_file(&tick);
    let log = fs::File::create(cycle.root.join("hub.log")).unwrap();
    let mut hub = cycle
        .command(None, &["serve"])
        .env("SHELL", quiet_shell(&cycle.root))
        .stdout(log.try_clone().unwrap())
        .stderr(log)
        .spawn()
        .unwrap();
    let started = std::time::Instant::now();
    while !tick.exists() && started.elapsed() < std::time::Duration::from_secs(60) {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let _ = hub.kill();
    let _ = hub.wait();
    assert!(tick.exists(), "the hub did not look");

    let mut seen = vec![
        (
            "events",
            fs::read_to_string(cycle.home().join("events.jsonl")).unwrap(),
        ),
        (
            "the hub's log",
            fs::read_to_string(cycle.root.join("hub.log")).unwrap(),
        ),
        ("the last tick", fs::read_to_string(&tick).unwrap()),
        ("GitHub", fs::read_to_string(gh.join("log")).unwrap()),
        ("the board", cycle.ok(None, &["api", "/api/board"])),
        ("/api/queue", cycle.ok(None, &["api", "/api/queue"])),
        ("/api/work", cycle.ok(None, &["api", "/api/work"])),
        ("queue list", cycle.ok(None, &["queue", "list"])),
    ];
    let items = cycle.json(None, &["queue", "list"]);
    seen.push(("queue list --json", items.to_string()));
    for item in items.as_array().unwrap() {
        let show = ["queue", "show", item["id"].as_str().unwrap()];
        seen.push(("queue show", cycle.ok(None, &show)));
        seen.push(("queue show --json", cycle.json(None, &show).to_string()));
    }
    assert!(seen[1].1.contains("hub:"), "{}", seen[1].1);
    assert!(
        seen[3].1.contains("waiting for a maintainer"),
        "{}",
        seen[3].1
    );
    let leaks: Vec<&str> = seen
        .iter()
        .filter(|(_, text)| text.contains(MARK))
        .map(|(place, _)| *place)
        .collect();
    assert!(leaks.is_empty(), "an agent's text is in {leaks:?}");
}
