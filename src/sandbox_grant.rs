//! Agents whose sandbox keeps commands from writing outside the workspace:
//! trs grants its own dir at install, takes it back at uninstall, and doctor
//! explains a blocked history. One module per agent; this file dispatches.

use crate::ai_tool::AiTool;
use crate::doctor::Check;

pub(crate) fn trs_dir() -> Option<String> {
    crate::tracker::trs_dir().map(|p| p.to_string_lossy().into_owned())
}

/// `/Users/me/.trs/` and `/Users/me/.trs` name the same dir.
pub(crate) fn same_dir(a: &str, b: &str) -> bool {
    let trim = |s: &str| s.len() - s.trim_end_matches(['/', '\\']).len();
    a[..a.len() - trim(a)] == b[..b.len() - trim(b)]
}

/// The trs that runs lives in the trs dir, as old installs did (`~/.trs/bin`). The
/// hook runs it outside the sandbox, so an agent that can write there could
/// leave the sandbox by replacing it.
fn trs_is_inside() -> bool {
    let real = |p: std::path::PathBuf| p.canonicalize().ok();
    let exe = std::env::current_exe().ok().and_then(real);
    let dir = crate::tracker::trs_dir().and_then(real);
    exe.zip(dir).is_some_and(|(exe, dir)| exe.starts_with(dir))
}

const MOVE_IT: &str =
    "install it in ~/.local/bin (TRS_INSTALL_DIR), delete this one and run trs init again";

/// `trs init <tool> --global` step; a failure never fails the hook install.
pub(crate) fn after_install(tool: &AiTool, dry_run: bool) {
    if matches!(tool, AiTool::Cursor | AiTool::Codex) && trs_is_inside() {
        crate::init::detail_row(&format!(
            "note: the sandbox cannot write the trs dir, because trs itself is there: {MOVE_IT}"
        ));
        return;
    }
    let res = match tool {
        AiTool::Cursor => crate::cursor_sandbox::after_install(dry_run),
        AiTool::Codex => crate::codex_sandbox::after_install(dry_run),
        _ => None,
    };
    match res {
        Some(Ok(msg)) => crate::init::detail_row(&msg),
        Some(Err(e)) => eprintln!("  warning: sandbox: {}", e),
        None => {}
    }
}

pub(crate) fn on_uninstall(tool: &AiTool, dry_run: bool) -> Option<Result<String, String>> {
    match tool {
        AiTool::Cursor => crate::cursor_sandbox::on_uninstall(dry_run),
        AiTool::Codex => crate::codex_sandbox::on_uninstall(dry_run),
        _ => None,
    }
}

pub(crate) fn checks() -> Vec<Check> {
    let checks: Vec<Check> = [
        crate::cursor_sandbox::check(),
        crate::codex_sandbox::check(),
    ]
    .into_iter()
    .flatten()
    .collect();
    // Their hint is `trs init`, which grants nothing from there.
    if !checks.is_empty() && trs_is_inside() {
        return vec![Check::warn(
            "sandbox",
            "trs is inside its data folder: a sandbox that can write there can replace it",
        )
        .with_hint(MOVE_IT)];
    }
    checks
}

/// When doctor runs inside an agent's sandbox: who it is and how to fix it.
pub(crate) fn blocking_agent() -> Option<(&'static str, String)> {
    if std::env::var_os("CURSOR_SANDBOX").is_some() {
        Some((
            "The Grok Build app",
            crate::cursor_sandbox::HINT.to_string(),
        ))
    } else if std::env::var_os("CODEX_SANDBOX").is_some() {
        Some(("Codex", crate::codex_sandbox::hint()))
    } else {
        None
    }
}
