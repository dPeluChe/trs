//! Tells a person at a terminal that a newer trs is out. At most one request a
//! day to GitHub's latest release, cached in the trs dir. Never runs when the
//! output is captured (an agent, a pipe, a test) or in CI.

use std::io::{IsTerminal, Read};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const LATEST_URL: &str = "https://api.github.com/repos/dPeluChe/trs/releases/latest";
const DAY: u64 = 24 * 60 * 60;
const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// `trs doctor` and `trs --version`: one stderr line when a newer release exists.
pub(crate) fn print_notice() {
    if !enabled() {
        return;
    }
    if let Some(latest) = latest_cached_or_fetched().filter(|l| newer(l, CURRENT)) {
        eprintln!(
            "\ntrs {} is available (you have {}): trs upgrade",
            latest, CURRENT
        );
    }
}

/// Fresh lookup for `trs upgrade --check`, which the person asked for.
pub(crate) fn latest_release() -> Option<String> {
    let latest = fetch()?;
    store(&latest);
    Some(latest)
}

fn enabled() -> bool {
    std::io::stderr().is_terminal()
        && std::env::var_os("TRS_NO_UPDATE_CHECK").is_none()
        && std::env::var_os("CI").is_none()
}

fn cache_path() -> Option<PathBuf> {
    crate::tracker::trs_dir().map(|d| d.join("update-check.json"))
}

pub(crate) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn latest_cached_or_fetched() -> Option<String> {
    let cached = cache_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok());
    let checked = cached.as_ref().and_then(|v| v["checked"].as_u64());
    let known = cached
        .as_ref()
        .and_then(|v| v["latest"].as_str().map(str::to_string));
    if checked.is_some_and(|c| fresh(c, now())) {
        return known;
    }
    // A failed lookup still stamps the time, so an offline machine asks once a day.
    let latest = fetch().or(known);
    store(latest.as_deref().unwrap_or(""));
    latest.filter(|l| !l.is_empty())
}

fn store(latest: &str) {
    let Some(path) = cache_path() else { return };
    let body = serde_json::json!({ "checked": now(), "latest": latest }).to_string();
    if let Some(dir) = path.parent() {
        let _ = crate::fs_atomic::private_dir(dir);
    }
    let _ = crate::fs_atomic::write_atomic(&path, &body);
}

fn fetch() -> Option<String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(2)))
        .build()
        .into();
    let mut body = String::new();
    agent
        .get(LATEST_URL)
        .header("User-Agent", concat!("trs/", env!("CARGO_PKG_VERSION")))
        .header("Accept", "application/vnd.github+json")
        .call()
        .ok()?
        .into_body()
        .into_reader()
        .take(1 << 20)
        .read_to_string(&mut body)
        .ok()?;
    let v: serde_json::Value = serde_json::from_str(&body).ok()?;
    let tag = v["tag_name"].as_str()?.trim_start_matches('v');
    parse(tag).map(|_| tag.to_string())
}

/// A clock that moved backwards counts as stale, not fresh forever.
fn fresh(checked: u64, now: u64) -> bool {
    checked <= now && now - checked < DAY
}

fn parse(v: &str) -> Option<(u64, u64, u64)> {
    let core = v.split(['-', '+']).next()?;
    let mut it = core.split('.').map(|n| n.parse::<u64>().ok());
    Some((it.next()??, it.next()??, it.next()??))
}

pub(crate) fn newer(latest: &str, current: &str) -> bool {
    matches!((parse(latest), parse(current)), (Some(l), Some(c)) if l > c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_numerically_not_as_text() {
        assert!(newer("0.11.0", "0.10.6"));
        assert!(newer("0.10.10", "0.10.9"));
        assert!(!newer("0.11.0", "0.11.0"));
        assert!(!newer("0.10.6", "0.11.0"));
        assert!(!newer("garbage", "0.11.0"));
        assert!(newer("1.0.0-rc.1", "0.11.0"));
    }

    #[test]
    fn a_check_is_fresh_for_a_day() {
        assert!(fresh(1000, 1000 + DAY - 1));
        assert!(!fresh(1000, 1000 + DAY));
        assert!(!fresh(2000, 1000));
    }
}
