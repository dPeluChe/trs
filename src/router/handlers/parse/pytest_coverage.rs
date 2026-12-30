//! The coverage table `pytest --cov` prints after the results.

/// The table without the files at 100%, and the reason when a minimum was not
/// reached. Empty when the run measured no coverage.
pub(super) fn report(input: &str) -> String {
    let mut out = String::new();
    let mut full = 0usize;
    let mut in_table = false;
    for line in input.lines() {
        let t = line.trim();
        if t.starts_with("Name ") && t.contains("Stmts") {
            in_table = true;
        }
        if in_table {
            let is_total = t.starts_with("TOTAL");
            let cells: Vec<&str> = t.split_whitespace().collect();
            if t.is_empty() || t.starts_with("---") {
                continue;
            }
            if !is_total && cells.contains(&"100%") {
                full += 1;
                continue;
            }
            if is_total && full > 0 {
                out.push_str(&format!("(+{full} files at 100%)\n"));
            }
            out.push_str(&cells.join(" "));
            out.push('\n');
            in_table = !is_total;
        } else if t.contains("Required test coverage of") || t.starts_with("ERROR: Coverage") {
            out.push_str(t);
            out.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::report;

    #[test]
    fn the_table_and_the_missed_minimum_stay() {
        let input = "\
.. [100%]
---------- coverage: platform darwin, python 3.12.1-final-0 ----------
Name          Stmts   Miss  Cover   Missing
-------------------------------------------
app/a.py         10      4    60%   3-6
app/b.py          5      0   100%
-------------------------------------------
TOTAL            15      4    73%
FAIL Required test coverage of 80% not reached. Total coverage: 73.33%
2 passed in 0.03s
";
        assert_eq!(
            report(input),
            "Name Stmts Miss Cover Missing\napp/a.py 10 4 60% 3-6\n(+1 files at 100%)\n\
             TOTAL 15 4 73%\n\
             FAIL Required test coverage of 80% not reached. Total coverage: 73.33%\n"
        );
        assert_eq!(report("2 passed in 0.03s\n"), "");
    }
}
