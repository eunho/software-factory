//! A factory seat session exports `FACTORY_*` variables and a
//! `GIT_CONFIG_GLOBAL` of its own, and a person may have moved the folders of
//! the harnesses. Each test binary drops them before `main`,
//! while it still has one thread, so no test and no child process sees them. A
//! test that sets one of them afterwards still gets its value.

use std::process::Command;

fn inherited(name: &str) -> bool {
    name.starts_with("FACTORY_")
        || ["GIT_CONFIG_GLOBAL", "CLAUDE_CONFIG_DIR", "CODEX_HOME"].contains(&name)
}

#[used]
#[cfg_attr(target_vendor = "apple", link_section = "__DATA,__mod_init_func")]
#[cfg_attr(not(target_vendor = "apple"), link_section = ".init_array")]
static CLEAR: extern "C" fn() = {
    extern "C" fn clear() {
        let names: Vec<_> = std::env::vars_os().map(|(name, _)| name).collect();
        for name in names {
            if name.to_str().is_some_and(inherited) {
                std::env::remove_var(name);
            }
        }
    }
    clear
};

#[test]
fn inherited_variables_reach_no_test_or_child() {
    const MARKER: &str = "CLEAN_ENV_PROBE";
    const MADE_UP: &str = "FACTORY_MADE_UP";
    if std::env::var_os(MARKER).is_some() {
        assert!(std::env::vars_os().all(|(name, _)| !name.to_str().is_some_and(inherited)));
        let child = Command::new("env").output().unwrap();
        assert!(child.status.success());
        let child = String::from_utf8_lossy(&child.stdout).into_owned();
        assert!(child.lines().any(|line| line.starts_with(MARKER)));
        assert!(!child.lines().any(|line| line
            .split_once('=')
            .is_some_and(|(name, _)| inherited(name))));
        return;
    }
    // A fresh copy of this binary, started the way a seat session would.
    let rerun = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "clean_env::inherited_variables_reach_no_test_or_child",
        ])
        .env(MARKER, "1")
        .env(MADE_UP, "1")
        .env("GIT_CONFIG_GLOBAL", "/nonexistent")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&rerun.stdout);
    assert!(rerun.status.success(), "{said}");
    assert!(said.contains("1 passed"), "{said}");
}
