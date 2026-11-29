use super::*;

/// Reproduces the real shape that made the headline misleading: two enormous
/// uncompressed commands three weeks back, healthy work ever since. The
/// lifetime mean stays low forever; the recent window has to show the truth.
#[test]
fn recent_efficiency_ignores_an_old_outlier() {
    const DAY: u64 = 86_400;
    let now = 100 * DAY;
    let e = |days_ago: u64, inb: usize, outb: usize| HistoryEntry {
        ts: now - days_ago * DAY,
        cmd: "x".into(),
        in_bytes: inb,
        out_bytes: outb,
        saved_pct: 0,
        ms: 0,
        cwd: String::new(),
        agent: None,
        bypass: None,
        ok: None,
        ptr: None,
    };
    let entries = vec![
        e(21, 380_000_000, 370_000_000), // the aws-shaped week: ~3% saved
        e(3, 1_000_000, 150_000),        // recent work: 85% saved
        e(1, 1_000_000, 150_000),
    ];

    use super::super::stats_efficiency::efficiency_since;
    let d7 = efficiency_since(&entries, now, 7).unwrap();
    let d30 = efficiency_since(&entries, now, 30).unwrap();
    assert!(d7 > 80.0, "last 7d should reflect recent work, got {d7}");
    assert!(d30 < 10.0, "30d still contains the outlier, got {d30}");

    // Empty window reports nothing rather than a fake 0%.
    assert!(efficiency_since(&entries, now, 0).is_none());
}

#[test]
fn failed_and_oversized_runs_stay_out_of_the_totals() {
    let e = |in_bytes: usize, ok: Option<bool>| HistoryEntry {
        ts: 0,
        cmd: "x".into(),
        in_bytes,
        out_bytes: 0,
        saved_pct: 100,
        ms: 0,
        cwd: String::new(),
        agent: None,
        bypass: None,
        ok,
        ptr: None,
    };
    assert!(e(500, None).counts_toward_totals());
    assert!(e(500, Some(true)).counts_toward_totals());
    assert!(!e(500, Some(false)).counts_toward_totals());
    assert!(!e(30_001, None).counts_toward_totals());
}
