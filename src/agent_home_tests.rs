use super::*;

/// `/x` has no drive on Windows, so it is not absolute there.
fn p(s: &str) -> PathBuf {
    if cfg!(windows) && s.starts_with('/') {
        PathBuf::from(format!("C:{s}"))
    } else {
        PathBuf::from(s)
    }
}

fn at(rel: &str, env: &[(&str, &str)]) -> PathBuf {
    let env: Vec<(String, OsString)> = env
        .iter()
        .map(|(k, v)| (k.to_string(), p(v).into_os_string()))
        .collect();
    resolve(&p("/home/me"), rel, |k| {
        env.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone())
    })
}

#[test]
fn defaults_to_home_without_vars() {
    assert_eq!(
        at(".claude/settings.json", &[]),
        p("/home/me/.claude/settings.json")
    );
    assert_eq!(
        at(".cursor/hooks.json", &[]),
        p("/home/me/.cursor/hooks.json")
    );
}

#[test]
fn a_dir_var_replaces_the_agent_dir() {
    let env = [("CLAUDE_CONFIG_DIR", "/cfg/claude")];
    assert_eq!(
        at(".claude/settings.json", &env),
        p("/cfg/claude/settings.json")
    );
    assert_eq!(at(".claude", &env), p("/cfg/claude"));
    assert_eq!(at(".claude.json", &env), p("/home/me/.claude.json"));
    let env = [("PI_CODING_AGENT_DIR", "/pi")];
    assert_eq!(
        at(".pi/agent/extensions/trs.ts", &env),
        p("/pi/extensions/trs.ts")
    );
}

#[test]
fn a_home_var_keeps_the_dot_dir() {
    let env = [("GEMINI_CLI_HOME", "/alt")];
    assert_eq!(
        at(".gemini/settings.json", &env),
        p("/alt/.gemini/settings.json")
    );
    let env = [("FACTORY_HOME_OVERRIDE", "/alt")];
    assert_eq!(
        at(".factory/settings.json", &env),
        p("/alt/.factory/settings.json")
    );
}

#[test]
fn pinned_paths_ignore_the_parent_var() {
    let env = [("GEMINI_CLI_HOME", "/alt"), ("COPILOT_HOME", "/cp")];
    assert_eq!(
        at(".gemini/antigravity-cli/hooks.json", &env),
        p("/home/me/.gemini/antigravity-cli/hooks.json")
    );
    assert_eq!(
        at(".copilot/hooks/trs.json", &env),
        p("/home/me/.copilot/hooks/trs.json")
    );
    assert_eq!(at(".copilot/instructions", &env), p("/cp/instructions"));
}

#[test]
fn the_agent_var_wins_over_xdg() {
    let xdg = [("XDG_CONFIG_HOME", "/x")];
    assert_eq!(
        at(".config/kilo/plugins/trs.ts", &xdg),
        p("/x/kilo/plugins/trs.ts")
    );
    let both = [("XDG_CONFIG_HOME", "/x"), ("OPENCODE_CONFIG_DIR", "/oc")];
    assert_eq!(at(".config/opencode/AGENTS.md", &both), p("/oc/AGENTS.md"));
}

#[test]
fn unusable_values_fall_back_to_home() {
    for v in ["", "relative/dir", "/", "/home/me", "/home"] {
        assert_eq!(
            at(".kiro/steering/trs.md", &[("KIRO_HOME", v)]),
            p("/home/me/.kiro/steering/trs.md"),
            "{v:?}"
        );
    }
}
