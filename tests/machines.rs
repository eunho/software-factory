//! `factory machine`, through the built binary. `ssh` is always a stand-in;
//! no test touches the network.

#[path = "support/clean_env.rs"]
mod clean_env;

use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    fn new(tag: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|value| value.as_nanos())
            .unwrap_or(0);
        // Short: the sockets live under the home, and their paths are limited.
        let root = PathBuf::from("/tmp").join(format!("fm-{tag}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    fn home(&self) -> PathBuf {
        self.root.join("home")
    }

    fn list_file(&self) -> PathBuf {
        self.home().join("machines.json")
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_factory"));
        command
            .args(args)
            .current_dir(&self.root)
            .env("HOME", self.root.join("user"))
            .env("FACTORY_HOME", self.home())
            .env("FACTORY_SSH_BIN", self.root.join("ssh"))
            .env_remove("FACTORY_SEAT")
            .env_remove("FACTORY_RUN");
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }

    fn ok(&self, args: &[&str]) -> String {
        let output = self.run(args);
        assert!(output.status.success(), "{args:?}: {}", text(&output));
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    /// Exit 1, one line, and the list unchanged.
    fn refused(&self, args: &[&str]) -> String {
        let before = fs::read(self.list_file()).ok();
        let output = self.run(args);
        let said = text(&output);
        assert_eq!(output.status.code(), Some(1), "{args:?}: {said}");
        assert_eq!(said.trim_end().lines().count(), 1, "{args:?}: {said}");
        assert_eq!(fs::read(self.list_file()).ok(), before, "{args:?}");
        said
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

#[test]
fn machine_list_add_and_remove() {
    let sandbox = Sandbox::new("list");
    assert!(sandbox.ok(&["machine", "list"]).contains("no machines"));
    sandbox.ok(&["machine", "add", "zed", "me@zed.example"]);
    sandbox.ok(&["machine", "add", "abe", "abe-alias"]);
    let listed = sandbox.ok(&["machine", "list"]);
    assert!(listed.find("abe-alias").unwrap() < listed.find("me@zed.example").unwrap());
    let json: Value = serde_json::from_str(&sandbox.ok(&["machine", "list", "--json"])).unwrap();
    assert_eq!(json["machines"][0]["name"], "abe");
    assert_eq!(json["machines"][1]["destination"], "me@zed.example");
    sandbox.ok(&["machine", "remove", "abe"]);
    assert!(!sandbox.ok(&["machine", "list"]).contains("abe"));
}

#[test]
fn machine_refusals_change_nothing() {
    let sandbox = Sandbox::new("refuse");
    sandbox.ok(&["machine", "add", "one", "one.example"]);
    for name in ["Bad", "a b", "-x", "a/b", ""] {
        sandbox.refused(&["machine", "add", name, "h"]);
    }
    sandbox.refused(&["machine", "add", "one", "other.example"]);
    sandbox.refused(&["machine", "remove", "two"]);
    for destination in [
        "",
        "-oProxyCommand=x",
        "-x",
        "a b",
        "a\tb",
        "a\nb",
        "a\u{7}b",
    ] {
        sandbox.refused(&["machine", "add", "two", destination]);
    }
    for destination in [
        "me:hunter2@host",
        "ssh://me:hunter2@host:22",
        "ssh://me%3Ahunter2@host",
        "me:hun@ter2@host",
    ] {
        let said = sandbox.refused(&["machine", "add", "two", destination]);
        assert!(
            !said.contains("hunter2") && !said.contains("ter2"),
            "{said}"
        );
        // Swapped arguments do not print it either.
        let said = sandbox.refused(&["machine", "add", destination, "two"]);
        assert!(
            !said.contains("hunter2") && !said.contains("ter2"),
            "{said}"
        );
    }
    sandbox.ok(&["machine", "add", "uri", "ssh://me@host:2222"]);
}

#[test]
fn machine_names_starting_with_a_dash_are_refused_like_any_unknown_name() {
    let sandbox = Sandbox::new("dash");
    sandbox.ok(&["machine", "add", "one", "one.example"]);
    for verb in ["check", "remove"] {
        for name in ["-bad", "--bad", "-x", "-"] {
            sandbox.refused(&["machine", verb, name]);
            let output = sandbox.run(&["machine", verb, name, "--json"]);
            assert_eq!(output.status.code(), Some(1), "{}", text(&output));
            let said: Value = serde_json::from_slice(&output.stdout).unwrap();
            assert!(said["error"].is_string(), "{said}");
        }
        assert!(sandbox.ok(&["machine", verb, "--help"]).contains("Usage"));
    }
    sandbox.ok(&["machine", "remove", "--json", "one"]);
    assert!(sandbox
        .ok(&["machine", "check", "--json"])
        .contains("\"ok\""));
}

#[test]
fn machine_agents_read_but_do_not_change() {
    let sandbox = Sandbox::new("agent");
    sandbox.ok(&["machine", "add", "one", "one.example"]);
    let before = fs::read(sandbox.list_file()).unwrap();
    for variable in ["FACTORY_SEAT", "FACTORY_RUN"] {
        for args in [["add", "two", "h"].as_slice(), &["remove", "one"]] {
            let mut command = sandbox.command(&["machine"]);
            let output = command.args(args).env(variable, "x").output().unwrap();
            assert_eq!(output.status.code(), Some(1), "{}", text(&output));
        }
        let output = sandbox
            .command(&["machine", "list"])
            .env(variable, "x")
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", text(&output));
    }
    sandbox.refused(&["--run", "r1", "machine", "add", "two", "h"]);
    sandbox.refused(&["--run", "r1", "machine", "remove", "one"]);
    assert_eq!(fs::read(sandbox.list_file()).unwrap(), before);
}

#[test]
fn machine_file_survives_two_writers_and_is_never_overwritten_when_broken() {
    let sandbox = Sandbox::new("file");
    let writers: Vec<_> = (0..8)
        .map(|n| {
            let name = format!("m{n}");
            sandbox
                .command(&["machine", "add", &name, "h"])
                .spawn()
                .unwrap()
        })
        .collect();
    for mut writer in writers {
        assert!(writer.wait().unwrap().success());
    }
    let json: Value = serde_json::from_str(&sandbox.ok(&["machine", "list", "--json"])).unwrap();
    assert_eq!(json["machines"].as_array().unwrap().len(), 8);

    for broken in [
        "not json",
        "{\"machines\": \"me:hunter2@host\"}",
        "{\"x\":1}",
    ] {
        fs::write(sandbox.list_file(), broken).unwrap();
        for args in [
            ["machine", "list"].as_slice(),
            &["machine", "add", "a", "h"],
            &["machine", "remove", "m1"],
        ] {
            let said = sandbox.refused(args);
            assert!(said.contains("machines.json"), "{said}");
            assert!(!said.contains("hunter2"), "{said}");
        }
    }
}

#[test]
fn machine_entries_edited_by_hand_are_held_to_the_rules() {
    let sandbox = Sandbox::new("hand");
    fs::create_dir_all(sandbox.home()).unwrap();
    fs::write(
        sandbox.list_file(),
        r#"{"machines":{"bad":{"destination":"me:hunter2@host"}}}"#,
    )
    .unwrap();
    for args in [
        ["machine", "list"].as_slice(),
        &["machine", "list", "--json"],
    ] {
        let listed = sandbox.ok(args);
        assert!(
            listed.contains("bad") && listed.contains("refused"),
            "{listed}"
        );
        assert!(!listed.contains("hunter2"), "{listed}");
    }
}

#[cfg(unix)]
#[test]
fn machine_check_reports_and_exits_by_what_is_missing() {
    use std::os::unix::fs::PermissionsExt as _;
    let sandbox = Sandbox::new("check");
    assert!(sandbox.ok(&["machine", "check"]).contains("no machines"));
    let ssh = sandbox.root.join("ssh");
    fs::write(
        &ssh,
        r#"#!/bin/sh
case " $* " in *" -O exit "*) exit 0 ;; esac
for word; do destination=$last; last=$word; done
cat >/dev/null
printf '@factory@ %s\n' 'os Linux'
tools='factory tmux git claude codex gh'
[ "$destination" = bare ] && tools=git
for t in $tools; do echo "@factory@ tool $t /bin/$t"; done
echo '@factory@ end'
"#,
    )
    .unwrap();
    fs::set_permissions(&ssh, fs::Permissions::from_mode(0o755)).unwrap();
    sandbox.ok(&["machine", "add", "full", "full"]);
    sandbox.ok(&["machine", "add", "bare", "bare"]);

    let output = sandbox.run(&["machine", "check"]);
    let said = text(&output);
    assert_eq!(output.status.code(), Some(1), "{said}");
    assert!(said.contains("fix: ") && said.contains("missing"), "{said}");
    let output = sandbox.run(&["machine", "check", "--json"]);
    let json: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["ok"], false);
    assert_eq!(json["machines"][0]["name"], "bare");
    assert_eq!(json["machines"][1]["ok"], true);

    let one = sandbox.ok(&["machine", "check", "full"]);
    assert!(one.contains("ready") && !one.contains("bare"), "{one}");
    let output = sandbox
        .command(&["machine", "check", "full"])
        .env("FACTORY_SEAT", "x")
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", text(&output));
    sandbox.refused(&["machine", "check", "nowhere"]);
    assert!(sandbox.ok(&["--help"]).contains("machine"));
}

#[cfg(unix)]
#[test]
fn machine_unsafe_stored_names_are_refused_and_left_for_the_file() {
    use std::os::unix::fs::PermissionsExt as _;
    let sandbox = Sandbox::new("stored");
    let ssh = sandbox.root.join("ssh");
    let calls = sandbox.root.join("calls");
    let body = format!("#!/bin/sh\necho \"$*\" >>'{}'\n", calls.display());
    fs::write(&ssh, body).unwrap();
    fs::set_permissions(&ssh, fs::Permissions::from_mode(0o755)).unwrap();
    fs::create_dir_all(sandbox.home()).unwrap();
    for name in ["-bad", "Bad", "a\nb"] {
        let file = json!({"machines": {name: {"destination": "example"}}});
        fs::write(sandbox.list_file(), file.to_string()).unwrap();
        for verb in ["check", "remove"] {
            sandbox.refused(&["machine", verb, name]);
            let before = fs::read(sandbox.list_file()).unwrap();
            let output = sandbox.run(&["machine", verb, name, "--json"]);
            assert_eq!(output.status.code(), Some(1), "{}", text(&output));
            let said: Value = serde_json::from_slice(&output.stdout).unwrap();
            assert!(said["error"].is_string(), "{said}");
            assert_eq!(fs::read(sandbox.list_file()).unwrap(), before);
        }
        // The check of every machine sends the person to the file, since
        // `remove` does not take such a name.
        let output = sandbox.run(&["machine", "check"]);
        let said = text(&output);
        assert_eq!(output.status.code(), Some(1), "{said}");
        assert!(said.contains("machines.json"), "{said}");
        assert!(!said.contains("factory machine remove"), "{said}");
    }
    assert!(!calls.exists(), "{:?}", fs::read_to_string(&calls));
}

/// The id a stored result carries: what `util::hash_str` makes of the pair.
fn result_id(name: &str, destination: &str) -> String {
    use std::hash::{Hash as _, Hasher as _};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    format!("{name}\n{destination}").hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

#[test]
fn machine_api_answers_from_stored_results_alone() {
    let sandbox = Sandbox::new("api");
    let ssh = sandbox.root.join("ssh");
    let calls = sandbox.root.join("calls");
    let body = format!("#!/bin/sh\necho \"$*\" >>'{}'\n", calls.display());
    write_program(&ssh, &body);
    let view =
        || -> Value { serde_json::from_str(&sandbox.ok(&["api", "/api/machines"])).unwrap() };

    let empty = view();
    assert_eq!(empty["machines"].as_array().unwrap().len(), 1, "{empty}");
    assert_eq!(empty["machines"][0]["here"], true);
    assert_eq!(empty["machines"][0]["state"], "unchecked");

    sandbox.ok(&["machine", "add", "zed", "zed.example"]);
    sandbox.ok(&["machine", "add", "abe", "me@abe.example"]);
    let results = json!({"machines": {
        "abe": {"id": result_id("abe", "me@abe.example"), "checked_at": "2026-01-02T00:00:00Z",
                "reachable": false, "reached_at": "2026-01-01T00:00:00Z",
                "problem": "unreachable: gone", "old": true,
                "tools": [{"name": "git", "installed": true, "version": "git 9"}]},
        "zed": {"id": result_id("zed", "other.example"), "checked_at": "2026-01-02T00:00:00Z",
                "reachable": true},
    }});
    let file = sandbox.home().join("machine-checks.json");
    fs::write(&file, results.to_string()).unwrap();
    let seen = view();
    let abe = &seen["machines"][1];
    assert_eq!(abe["name"], "abe");
    assert_eq!(abe["destination"], "me@abe.example");
    assert_eq!(abe["state"], "offline");
    assert_eq!(abe["reached_at"], "2026-01-01T00:00:00Z");
    assert_eq!(abe["checked_at"], "2026-01-02T00:00:00Z");
    assert_eq!(abe["problem"], "unreachable: gone");
    assert_eq!(abe["tools"][0]["version"], "git 9");
    assert_eq!(abe["old"], true);
    // Stored for another destination: none of it shows.
    assert_eq!(seen["machines"][2]["state"], "unchecked");
    assert!(seen["machines"][2].get("checked_at").is_none(), "{seen}");
    assert!(!sandbox.ok(&["api", "/api/board"]).contains("abe.example"));

    fs::write(&file, "not json").unwrap();
    assert_eq!(view()["machines"][1]["state"], "unchecked");

    fs::write(
        sandbox.list_file(),
        r#"{"machines":{"bad":{"destination":"me:hunter2@host"}}}"#,
    )
    .unwrap();
    let refused = view();
    assert!(refused["machines"][1]["refused"].is_string(), "{refused}");
    assert!(refused["machines"][1]["fix"].is_string(), "{refused}");
    assert!(!refused.to_string().contains("hunter2"), "{refused}");

    fs::write(sandbox.list_file(), "{\"x\": \"me:hunter2@host\"}").unwrap();
    let broken = view();
    assert_eq!(broken["machines"].as_array().unwrap().len(), 1, "{broken}");
    assert!(broken["error"].as_str().unwrap().contains("machines.json"));
    assert!(!broken.to_string().contains("hunter2"), "{broken}");
    assert!(!calls.exists(), "{:?}", fs::read_to_string(&calls));
}

fn write_program(path: &std::path::Path, body: &str) {
    fs::write(path, body).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

/// A served hub. `ssh` answers by the files in the sandbox, and `SHELL` stands
/// in for this computer's login shell, so no tool of the host is run. What
/// opens a browser is a stand-in too, so no test opens a window. What the hub
/// says is in `log`.
#[cfg(unix)]
struct Hub {
    child: std::process::Child,
    address: std::net::SocketAddr,
}

#[cfg(unix)]
impl Hub {
    fn start(sandbox: &Sandbox) -> Self {
        let address = free_port("127.0.0.1".parse().unwrap()).unwrap();
        Self::serve(sandbox, &["--port", &address.port().to_string()], || {
            Some(address)
        })
    }

    /// `factory serve` with `more`, once it listens at the address `find` gives.
    fn serve(
        sandbox: &Sandbox,
        more: &[&str],
        mut find: impl FnMut() -> Option<std::net::SocketAddr>,
    ) -> Self {
        write_program(
            &sandbox.root.join("shell"),
            "#!/bin/sh\n[ \"$2\" = 'exec sh -s' ] || exec /bin/sh \"$@\"\ncat >/dev/null\n\
             printf '@factory@ %s\\n' 'os Linux' 'tool git /bin/git' 'version git git 9' end\n",
        );
        write_program(
            &sandbox.root.join("ssh"),
            &format!(
                r#"#!/bin/sh
root='{}'
echo "$*" >>"$root/calls"
case " $* " in *" -O exit "*|*" -G "*) exit 0 ;; esac
for word; do destination=$last; last=$word; done
cat >/dev/null
[ -f "$root/down-$destination" ] && {{ echo 'ssh: connect: refused' >&2; exit 255; }}
if [ -f "$root/hold-$destination" ]; then
  i=0
  while [ ! -f "$root/release" ] && [ $i -lt 400 ]; do sleep 0.05; i=$((i+1)); done
fi
printf '@factory@ %s\n' 'os Linux' 'tool git /bin/git' 'version git git 2' end
"#,
                sandbox.root.display()
            ),
        );
        fs::create_dir_all(sandbox.home()).unwrap();
        let config = json!({"daemon": {"poll_seconds": 1}});
        fs::write(sandbox.home().join("config.json"), config.to_string()).unwrap();
        let bin = sandbox.root.join("bin");
        fs::create_dir_all(&bin).unwrap();
        for opener in ["open", "xdg-open"] {
            let opened = sandbox.root.join("opened");
            let body = format!(
                "#!/bin/sh\necho \"$@\" >>'{}'\ncat \"$1\"\ncat \"$1\" >&2\n",
                opened.display()
            );
            write_program(&bin.join(opener), &body);
        }
        let path = std::env::var_os("PATH").unwrap_or_default();
        let path = std::env::join_paths(std::iter::once(bin).chain(std::env::split_paths(&path)));
        let log = fs::File::create(sandbox.root.join("log")).unwrap();
        let child = sandbox
            .command(&[&["serve"], more].concat())
            .env("SHELL", sandbox.root.join("shell"))
            .env("PATH", path.unwrap())
            .stdout(log.try_clone().unwrap())
            .stderr(log)
            .spawn()
            .unwrap();
        // Ends the child also when it never listens.
        let mut hub = Self {
            child,
            address: ([127, 0, 0, 1], 0).into(),
        };
        eventually("the hub listens", || {
            find().is_some_and(|address| {
                hub.address = address;
                std::net::TcpStream::connect(address).is_ok()
            })
        });
        hub
    }

    /// The status and the JSON body.
    fn send(&self, head: &str, body: &str) -> (u16, Value) {
        self.request(&format!(
            "{head}Content-Length: {}\r\n\r\n{body}",
            body.len()
        ))
    }

    /// In one piece: the hub may refuse a request before it has read the rest.
    fn request(&self, request: &str) -> (u16, Value) {
        use std::io::{Read as _, Write as _};
        let started = std::time::Instant::now();
        let mut stream = std::net::TcpStream::connect(self.address).unwrap();
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        let mut said = String::new();
        if let Err(error) = stream.read_to_string(&mut said) {
            let (asked, waited) = (request.lines().next(), started.elapsed());
            let body = request.split_once("\r\n\r\n").map(|(_, body)| body);
            panic!("{error} after {waited:?}: {asked:?} {body:?}, read {said:?}");
        }
        let (head, body) = said.split_once("\r\n\r\n").unwrap();
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();
        (status, serde_json::from_str(body).unwrap())
    }

    /// The entry named, or this computer for the empty name.
    fn machine(&self, name: &str) -> Option<Value> {
        let head = format!("GET /api/machines HTTP/1.1\r\nHost: {}\r\n", self.address);
        let (status, view) = self.send(&head, "");
        assert_eq!(status, 200, "{view}");
        view["machines"]
            .as_array()
            .unwrap()
            .iter()
            .find(|machine| {
                if name.is_empty() {
                    machine["here"] == true
                } else {
                    machine["here"] == false && machine["name"] == name
                }
            })
            .cloned()
    }

    /// `POST /api/do/machine`, as the page sends it.
    fn act(&self, sandbox: &Sandbox, body: Value) -> (u16, Value) {
        let key = fs::read_to_string(sandbox.home().join("state/page.key")).unwrap_or_default();
        self.post(&format!("X-Factory-Key: {}\r\n", key.trim()), body)
    }

    fn post(&self, extra: &str, body: Value) -> (u16, Value) {
        let head = format!(
            "POST /api/do/machine HTTP/1.1\r\nHost: {}\r\n\
             Content-Type: application/json\r\n{extra}",
            self.address
        );
        self.send(&head, &body.to_string())
    }

    fn state(&self, name: &str) -> String {
        let machine = self.machine(name).unwrap();
        machine["state"].as_str().unwrap().to_string()
    }
}

#[cfg(unix)]
impl Drop for Hub {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(unix)]
fn eventually(what: &str, mut done: impl FnMut() -> bool) {
    let started = std::time::Instant::now();
    while !done() {
        assert!(started.elapsed().as_secs() < 60, "timed out: {what}");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// An address of `ip` that nothing listens at.
fn free_port(ip: std::net::IpAddr) -> std::io::Result<std::net::SocketAddr> {
    std::net::TcpListener::bind((ip, 0))?.local_addr()
}

#[cfg(unix)]
fn stored(sandbox: &Sandbox) -> Value {
    fs::read_to_string(sandbox.home().join("machine-checks.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

#[cfg(unix)]
#[test]
fn machine_hub_checks_by_itself_and_keeps_findings_of_an_offline_machine() {
    let sandbox = Sandbox::new("round");
    sandbox.ok(&["machine", "add", "far", "far"]);
    let hub = Hub::start(&sandbox);
    // No page asked for anything.
    eventually("the first round", || {
        stored(&sandbox)["here"].is_object() && stored(&sandbox)["machines"]["far"].is_object()
    });
    let here = hub.machine("").unwrap();
    assert_eq!(here["state"], "online");
    let git = here["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["name"] == "git")
        .unwrap();
    assert_eq!(git["version"], "git 9");
    for tool in here["tools"].as_array().unwrap() {
        let fix = tool["fix"].as_str().unwrap_or_default();
        assert!(!fix.starts_with("ssh "), "{fix}");
    }
    let online = hub.machine("far").unwrap();
    assert_eq!(online["state"], "online");
    assert_eq!(online["old"], false);
    drop(hub);
    let calls = fs::read_to_string(sandbox.root.join("calls")).unwrap();
    assert!(calls.lines().all(|call| call.contains("far")), "{calls}");

    // Added while no hub runs: shown, and not checked yet.
    sandbox.ok(&["machine", "add", "new", "new"]);
    fs::write(sandbox.root.join("down-far"), "").unwrap();
    fs::write(sandbox.root.join("hold-new"), "").unwrap();
    let hub = Hub::start(&sandbox);
    assert_eq!(hub.state("new"), "unchecked");
    eventually("the machine shows offline", || {
        hub.state("far") == "offline"
    });
    let offline = hub.machine("far").unwrap();
    assert_eq!(offline["reached_at"], online["reached_at"]);
    assert_eq!(offline["tools"], online["tools"]);
    assert_eq!(offline["old"], true);
    assert!(offline["problem"].as_str().unwrap().contains("refused"));
    // The other check still runs, and the page does not wait for it.
    assert_eq!(hub.state("new"), "unchecked");
    fs::write(sandbox.root.join("release"), "").unwrap();
    eventually("the held machine answers", || hub.state("new") == "online");
}

#[cfg(unix)]
#[test]
fn machine_removed_during_its_check_stays_removed() {
    let sandbox = Sandbox::new("gone");
    sandbox.ok(&["machine", "add", "far", "far"]);
    fs::write(sandbox.root.join("hold-far"), "").unwrap();
    let hub = Hub::start(&sandbox);
    let calls = || fs::read_to_string(sandbox.root.join("calls")).unwrap_or_default();
    eventually("the check is running", || calls().contains("far sh -s"));
    let asked = std::time::Instant::now();
    assert_eq!(hub.state("far"), "unchecked");
    assert!(asked.elapsed().as_secs() < 3);
    sandbox.ok(&["machine", "remove", "far"]);
    assert!(hub.machine("far").is_none());
    let closed = calls().matches("-O exit").count();
    fs::write(sandbox.root.join("release"), "").unwrap();
    // The connection the check left open is ended again.
    eventually("the result is dropped", || {
        calls().matches("-O exit").count() > closed
    });
    assert!(hub.machine("far").is_none());
    assert!(stored(&sandbox)["machines"]["far"].is_null());
}

#[cfg(unix)]
#[test]
fn machine_serve_once_checks_nothing() {
    let sandbox = Sandbox::new("once");
    write_program(
        &sandbox.root.join("ssh"),
        &format!(
            "#!/bin/sh\ntouch '{}'\n",
            sandbox.root.join("calls").display()
        ),
    );
    sandbox.ok(&["machine", "add", "far", "far"]);
    sandbox.ok(&["serve", "--once"]);
    assert!(!sandbox.root.join("calls").exists());
    assert!(!sandbox.home().join("machine-checks.json").exists());
}

#[cfg(unix)]
#[test]
fn machine_actions_add_check_and_remove_under_the_page_key() {
    let sandbox = Sandbox::new("act");
    let hub = Hub::start(&sandbox);
    // The hub makes the key when it first judges a request. `factory open`
    // would start a second hub that outlives the test.
    let keyless = hub.post("", json!({"name": "", "to": "check"}));
    assert_eq!(keyless.0, 403, "{}", keyless.1);
    eventually("the first round", || hub.state("") == "online");
    let ok = |body: Value| {
        let (status, said) = hub.act(&sandbox, body);
        assert_eq!(status, 200, "{said}");
    };

    ok(json!({"to": "add", "name": "far", "destination": "far"}));
    // At once, not at the next minute.
    let asked = std::time::Instant::now();
    eventually("a round after add", || hub.state("far") == "online");
    assert!(asked.elapsed().as_secs() < 30);
    fs::write(sandbox.root.join("down-far"), "").unwrap();
    ok(json!({"to": "check", "name": "far"}));
    eventually("a round after check", || hub.state("far") == "offline");
    fs::remove_file(sandbox.root.join("down-far")).unwrap();
    ok(json!({"to": "check", "name": ""}));
    eventually("this computer's check", || hub.state("far") == "online");

    let list = || fs::read(sandbox.list_file()).unwrap();
    let before = list();
    for body in [
        json!({"to": "add", "name": "two", "destination": "me:hunter2@host"}),
        json!({"to": "add", "name": "me:hunter2@host", "destination": "two"}),
        json!({"to": "add", "name": "far", "destination": "other"}),
        json!({"to": "add", "name": "", "destination": "h"}),
        json!({"to": "remove", "name": "nowhere"}),
        json!({"to": "remove", "name": ""}),
        json!({"to": "check", "name": "nowhere"}),
        json!({"to": "check", "name": "../x"}),
        json!({"to": "reboot", "name": "far"}),
        json!({"name": "far"}),
    ] {
        let (status, said) = hub.act(&sandbox, body.clone());
        assert_eq!(status, 400, "{body}: {said}");
        assert!(!said.to_string().contains("hunter2"), "{said}");
    }
    let remove = json!({"to": "remove", "name": "far"});
    let key = fs::read_to_string(sandbox.home().join("state/page.key")).unwrap();
    let elsewhere = format!(
        "X-Factory-Key: {}\r\nOrigin: http://evil.example\r\n",
        key.trim()
    );
    for extra in ["", "X-Factory-Key: wrong\r\n", elsewhere.as_str()] {
        assert_eq!(hub.post(extra, remove.clone()).0, 403);
    }
    let api = |seat: bool| {
        use std::io::Write as _;
        use std::process::Stdio;
        let mut command = sandbox.command(&["api", "--do", "machine"]);
        if seat {
            command.env("FACTORY_SEAT", "x");
        }
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // A refused caller may be gone before the body is written.
        let _ = child
            .stdin
            .take()
            .unwrap()
            .write_all(remove.to_string().as_bytes());
        child.wait_with_output().unwrap()
    };
    let output = api(true);
    assert!(!output.status.success(), "{}", text(&output));
    assert!(text(&output).contains("person"), "{}", text(&output));
    assert_eq!(list(), before);

    ok(remove);
    assert!(hub.machine("far").is_none());
    assert!(stored(&sandbox)["machines"]["far"].is_null());
    assert!(fs::read_to_string(sandbox.root.join("calls"))
        .unwrap()
        .contains("-O exit -- far"));
}

/// Kills what a timed-out check could leave behind, when the test fails too.
#[cfg(unix)]
struct Leftovers {
    pids: PathBuf,
    bystander: std::process::Child,
}

#[cfg(unix)]
impl Leftovers {
    fn recorded(&self) -> Vec<String> {
        let said = fs::read_to_string(&self.pids).unwrap_or_default();
        said.split_whitespace().map(str::to_string).collect()
    }
}

#[cfg(unix)]
impl Drop for Leftovers {
    fn drop(&mut self) {
        for pid in self.recorded() {
            let _ = Command::new("kill")
                .args(["-s", "KILL", &pid])
                .stderr(std::process::Stdio::null())
                .status();
        }
        let _ = self.bystander.kill();
        let _ = self.bystander.wait();
    }
}

/// Still there and not only waiting to be reaped.
#[cfg(unix)]
fn running(pid: &str) -> bool {
    let output = Command::new("ps")
        .args(["-o", "stat=", "-p", pid])
        .output()
        .unwrap();
    let stat = String::from_utf8_lossy(&output.stdout);
    !stat.trim().is_empty() && !stat.trim().starts_with('Z')
}

#[cfg(unix)]
#[test]
fn machine_timed_out_check_of_this_computer_leaves_nothing_running() {
    let sandbox = Sandbox::new("stuck");
    sandbox.ok(&["machine", "add", "far", "far"]);
    let hub = Hub::start(&sandbox);
    eventually("the first round", || {
        hub.state("") == "online" && hub.state("far") == "online"
    });
    let before = hub.machine("").unwrap();

    let shell = sandbox.root.join("shell");
    let quick = fs::read_to_string(&shell).unwrap();
    let pids = sandbox.root.join("pids");
    // The stand-in, a child that ignores what can be ignored, and its child.
    write_program(
        &shell,
        &format!(
            "#!/bin/sh\n[ \"$2\" = 'exec sh -s' ] || exec /bin/sh \"$@\"\npids='{}'\n\
             echo $$ >>\"$pids\"\n\
             sh -c 'trap \"\" TERM HUP INT; echo $$ >>\"$0\"; sleep 120 & echo $! >>\"$0\"; wait' \"$pids\" &\n\
             wait\n",
            pids.display()
        ),
    );
    let left = Leftovers {
        pids,
        bystander: Command::new("sleep").arg("120").spawn().unwrap(),
    };
    // The hub makes the page key when it first judges a request.
    assert_eq!(hub.post("", json!({"to": "check", "name": ""})).0, 403);
    let (status, said) = hub.act(&sandbox, json!({"to": "check", "name": "far"}));
    assert_eq!(status, 200, "{said}");
    eventually("the check times out", || {
        hub.machine("").unwrap()["problem"] == "the check did not finish within 25 s"
    });

    let recorded = left.recorded();
    assert_eq!(recorded.len(), 3, "{recorded:?}");
    let stopped = std::time::Instant::now();
    while recorded.iter().any(|pid| running(pid)) {
        let alive: Vec<_> = recorded.iter().filter(|pid| running(pid)).collect();
        assert!(
            stopped.elapsed() < std::time::Duration::from_secs(1),
            "left running: {alive:?} of {recorded:?}"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(running(&left.bystander.id().to_string()));
    let after = hub.machine("").unwrap();
    assert_eq!(after["tools"], before["tools"]);
    assert_eq!(after["old"], true);

    write_program(&shell, &quick);
    let (status, said) = hub.act(&sandbox, json!({"to": "check", "name": ""}));
    assert_eq!(status, 200, "{said}");
    eventually("a later round", || hub.machine("").unwrap()["old"] == false);
    assert_eq!(hub.state(""), "online");
}

#[cfg(unix)]
#[test]
fn unlock_over_a_connection() {
    use std::os::unix::fs::PermissionsExt as _;
    let sandbox = Sandbox::new("unlock");
    let hub = Hub::start(&sandbox);
    let own = hub.address.to_string();
    let head = |method: &str, host: &str, origin: &str, more: &str| {
        format!(
            "{method} /api/do/unlock HTTP/1.1\r\nHost: {host}\r\nOrigin: {origin}\r\n\
             Content-Type: application/json\r\n{more}"
        )
    };
    let origin = format!("http://{own}");
    let body = r##"{"place": "#/needs"}"##;
    let opened = sandbox.root.join("opened");
    let door = sandbox.home().join("state/open.html");
    let evil = format!("evil.example:{}", hub.address.port());
    let second = format!("Host: {own}\r\n");
    for (head, body, status) in [
        (head("POST", &evil, &origin, ""), body, 403),
        (
            head("POST", &evil, &format!("http://{evil}"), ""),
            body,
            403,
        ),
        (head("POST", &own, "http://evil.example", ""), body, 403),
        (head("POST", &own, "null", ""), body, 403),
        (head("POST", &own, &origin, &second), body, 400),
        (
            head("POST", &own, &origin, "Content-Type: text/plain\r\n"),
            body,
            400,
        ),
        (head("GET", &own, &origin, ""), "", 404),
        (head("PUT", &own, &origin, ""), body, 405),
        (head("OPTIONS", &own, &origin, ""), "", 405),
    ] {
        let (got, said) = hub.send(&head, body);
        assert_eq!(got, status, "{head}{said}");
        assert!(!opened.exists() && !door.exists(), "{head}");
    }
    // Refused by the length it gives, before any of it is read.
    let large = head("POST", &own, &origin, "Content-Length: 262145\r\n");
    assert_eq!(hub.request(&format!("{large}\r\n")).0, 413);
    assert!(!opened.exists() && !door.exists());

    let (status, first) = hub.send(&head("POST", &own, &origin, ""), body);
    assert_eq!((status, &first), (200, &json!({"opened": "now"})));
    let (status, second) = hub.send(&head("POST", &own, &origin, ""), body);
    assert_eq!((status, &second), (200, &json!({"opened": "before"})));
    let arguments = fs::read_to_string(&opened).unwrap();
    assert_eq!(arguments, format!("{}\n", door.display()));
    let mode = fs::metadata(&door).unwrap().permissions().mode();
    assert_eq!(mode & 0o077, 0);

    // The key is in its own file and the private one, and nowhere else: not
    // in the log, the events, or what the opener was given.
    let key = fs::read_to_string(sandbox.home().join("state/page.key")).unwrap();
    assert!(fs::read_to_string(&door)
        .unwrap()
        .contains(&format!("\"{origin}/#key={key}&place=/needs\"")));
    let mut folders = vec![sandbox.root.clone()];
    let mut holders = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_dir() {
                folders.push(entry.path());
            } else if fs::read(entry.path())
                .is_ok_and(|bytes| String::from_utf8_lossy(&bytes).contains(&key))
            {
                holders.push(entry.file_name().into_string().unwrap());
            }
        }
    }
    holders.sort_unstable();
    assert_eq!(holders, ["open.html", "page.key"]);
}

/// Ask `hub` to unlock, as a page at `host` does, and give the address that
/// the browser is sent to, up to the key.
#[cfg(unix)]
fn sent_to(sandbox: &Sandbox, hub: &Hub, host: &str) -> String {
    let head = format!(
        "POST /api/do/unlock HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{host}\r\n\
         Content-Type: application/json\r\n"
    );
    let said = hub.send(&head, "{}");
    assert_eq!(said, (200, json!({"opened": "now"})));
    let page = fs::read_to_string(sandbox.home().join("state/open.html")).unwrap();
    let (_, address) = page.split_once("location.replace(\"").unwrap();
    address.split_once("#key=").unwrap().0.to_string()
}

/// `localhost` can be two addresses, and the hub listens at one. Another
/// account can listen at the other, and a browser may try that one first.
#[cfg(unix)]
#[test]
fn unlock_leads_to_the_listening_address_of_localhost() {
    use std::net::{SocketAddr, TcpListener, ToSocketAddrs as _};
    let mut all: Vec<SocketAddr> = ("localhost", 0).to_socket_addrs().unwrap().collect();
    all.sort_unstable();
    all.dedup();
    all.retain(|address| free_port(address.ip()).is_ok());
    assert!(!all.is_empty());
    for (n, own) in all.iter().enumerate() {
        let sandbox = Sandbox::new(&format!("localhost-{n}"));
        // Someone else listens at the other one, on a port free at both.
        let (address, others) = loop {
            let address = free_port(own.ip()).unwrap();
            let others: std::io::Result<Vec<TcpListener>> = all
                .iter()
                .filter(|other| *other != own)
                .map(|other| TcpListener::bind((other.ip(), address.port())))
                .collect();
            if let Ok(others) = others {
                break (address, others);
            }
        };
        let port = address.port().to_string();
        let more = ["--host", "localhost", "--port", &port];
        let hub = Hub::serve(&sandbox, &more, || Some(address));
        let host = format!("localhost:{port}");
        let to = sent_to(&sandbox, &hub, &host);
        assert_eq!(to, format!("http://{address}/"));
        drop(others);
    }
}

#[cfg(unix)]
#[test]
fn unlock_leads_to_the_port_the_system_chose() {
    let sandbox = Sandbox::new("port-zero");
    let log = sandbox.root.join("log");
    let hub = Hub::serve(&sandbox, &["--host", "127.0.0.1", "--port", "0"], || {
        let said = fs::read_to_string(&log).ok()?;
        let (_, rest) = said.split_once("hub: http://")?;
        let address: std::net::SocketAddr = rest.split_once("/\n")?.0.parse().ok()?;
        assert_ne!(address.port(), 0, "{said}");
        Some(address)
    });
    let to = sent_to(&sandbox, &hub, &hub.address.to_string());
    assert_eq!(to, format!("http://{}/", hub.address));
}
