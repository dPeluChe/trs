use super::*;

const HOME: &str = "/home/me";

fn at(rel: &str, env: &[(&str, &str)]) -> PathBuf {
    let env: Vec<(String, OsString)> = env
        .iter()
        .map(|(k, v)| (k.to_string(), OsString::from(v)))
        .collect();
    resolve(Path::new(HOME), rel, |k| {
        env.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone())
    })
}

#[test]
fn defaults_to_home_without_vars() {
    assert_eq!(
        at(".claude/settings.json", &[]),
        Path::new("/home/me/.claude/settings.json")
    );
    assert_eq!(
        at(".cursor/hooks.json", &[]),
        Path::new("/home/me/.cursor/hooks.json")
    );
}

#[test]
fn a_dir_var_replaces_the_agent_dir() {
    let env = [("CLAUDE_CONFIG_DIR", "/cfg/claude")];
    assert_eq!(
        at(".claude/settings.json", &env),
        Path::new("/cfg/claude/settings.json")
    );
    assert_eq!(at(".claude", &env), Path::new("/cfg/claude"));
    assert_eq!(at(".claude.json", &env), Path::new("/home/me/.claude.json"));
    let env = [("PI_CODING_AGENT_DIR", "/pi")];
    assert_eq!(
        at(".pi/agent/extensions/trs.ts", &env),
        Path::new("/pi/extensions/trs.ts")
    );
}

#[test]
fn a_home_var_keeps_the_dot_dir() {
    let env = [("GEMINI_CLI_HOME", "/alt")];
    assert_eq!(
        at(".gemini/settings.json", &env),
        Path::new("/alt/.gemini/settings.json")
    );
    let env = [("FACTORY_HOME_OVERRIDE", "/alt")];
    assert_eq!(
        at(".factory/settings.json", &env),
        Path::new("/alt/.factory/settings.json")
    );
}

#[test]
fn pinned_paths_ignore_the_parent_var() {
    let env = [("GEMINI_CLI_HOME", "/alt"), ("COPILOT_HOME", "/cp")];
    assert_eq!(
        at(".gemini/antigravity-cli/hooks.json", &env),
        Path::new("/home/me/.gemini/antigravity-cli/hooks.json")
    );
    assert_eq!(
        at(".copilot/hooks/trs.json", &env),
        Path::new("/home/me/.copilot/hooks/trs.json")
    );
    assert_eq!(
        at(".copilot/instructions", &env),
        Path::new("/cp/instructions")
    );
}

#[test]
fn the_agent_var_wins_over_xdg() {
    let xdg = [("XDG_CONFIG_HOME", "/x")];
    assert_eq!(
        at(".config/kilo/plugins/trs.ts", &xdg),
        Path::new("/x/kilo/plugins/trs.ts")
    );
    let both = [("XDG_CONFIG_HOME", "/x"), ("OPENCODE_CONFIG_DIR", "/oc")];
    assert_eq!(
        at(".config/opencode/AGENTS.md", &both),
        Path::new("/oc/AGENTS.md")
    );
}

#[test]
fn unusable_values_fall_back_to_home() {
    for v in ["", "relative/dir", "/", "/home/me", "/home"] {
        assert_eq!(
            at(".kiro/steering/trs.md", &[("KIRO_HOME", v)]),
            Path::new("/home/me/.kiro/steering/trs.md"),
            "{v:?}"
        );
    }
}
