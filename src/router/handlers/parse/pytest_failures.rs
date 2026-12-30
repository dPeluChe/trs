//! Gives each failed pytest its name and message. The results list may not name
//! it (`tests/test_a.py .FE`), so the ERRORS and FAILURES blocks and the short
//! summary are read whole and matched at the end.

use super::super::types::{TestResult, TestStatus};

#[derive(Clone, Copy)]
pub(super) enum Section {
    Results,
    /// ERRORS or FAILURES: `____ name ____` and what follows it.
    Blocks(TestStatus),
    /// `FAILED tests/a.py::test_x - AssertionError`, one per line.
    Names,
}

struct Failure {
    status: TestStatus,
    name: String,
    message: String,
}

#[derive(Default)]
pub(super) struct Failures {
    blocks: Vec<Failure>,
    names: Vec<Failure>,
}

impl Failures {
    pub(super) fn block_line(&mut self, status: TestStatus, line: &str) {
        let t = line.trim();
        if t.starts_with("____") && t.ends_with("____") {
            self.blocks.push(Failure {
                status,
                name: block_test_name(t.trim_matches('_').trim()),
                message: String::new(),
            });
        } else if let Some(block) = self.blocks.last_mut() {
            block.message.push_str(line);
            block.message.push('\n');
        }
    }

    pub(super) fn name_line(&mut self, line: &str) {
        let (status, rest) = if let Some(rest) = line.strip_prefix("FAILED ") {
            (TestStatus::Failed, rest)
        } else if let Some(rest) = line.strip_prefix("ERROR ") {
            (TestStatus::Error, rest)
        } else {
            return;
        };
        // A parameter may hold " - " itself: `test_a[x - y] - AssertionError`.
        let id_end = rest.find("] - ").map_or(0, |i| i + 1);
        let (name, message) = match rest[id_end..].find(" - ") {
            Some(i) => (&rest[..id_end + i], &rest[id_end + i + 3..]),
            None => (rest, ""),
        };
        self.names.push(Failure {
            status,
            name: name.trim().to_string(),
            message: message.to_string(),
        });
    }

    pub(super) fn merge_into(mut self, tests: &mut Vec<TestResult>) {
        for mut block in std::mem::take(&mut self.blocks) {
            let full = self
                .names
                .iter()
                .position(|n| n.status == block.status && names_match(&n.name, &block.name));
            if let Some(i) = full {
                block.name = self.names.remove(i).name;
            }
            attach(tests, block);
        }
        // `--tb=no` prints no blocks, only these.
        for name in self.names {
            attach(tests, name);
        }
    }
}

/// `ERROR at setup of TestLogin.test_x[1.5]` as its node id writes it.
fn block_test_name(title: &str) -> String {
    let name = [
        "ERROR at setup of ",
        "ERROR at teardown of ",
        "ERROR collecting ",
    ]
    .iter()
    .find_map(|p| title.strip_prefix(p));
    if title.starts_with("ERROR collecting ") {
        return name.unwrap_or(title).to_string();
    }
    let name = name.unwrap_or(title);
    let (path, params) = name.split_at(name.find('[').unwrap_or(name.len()));
    format!("{}{params}", path.replace('.', "::"))
}

fn names_match(full: &str, name: &str) -> bool {
    full == name
        || full
            .strip_suffix(name)
            .is_some_and(|head| head.ends_with("::"))
}

/// On its own result when there is one, else as a new one: a failure that
/// matches nothing is still a failure.
fn attach(tests: &mut Vec<TestResult>, failure: Failure) {
    let failed = |t: &TestResult| matches!(t.status, TestStatus::Failed | TestStatus::Error);
    let open = |t: &TestResult| failed(t) && t.error_message.is_none();
    let of_file = |t: &TestResult| match &t.file {
        Some(file) => failure.name.starts_with(file.as_str()),
        None => true,
    };
    let unnamed = |t: &TestResult| failed(t) && t.name.is_empty() && of_file(t);
    let found = tests
        .iter()
        .position(|t| open(t) && names_match(&t.name, &failure.name))
        .or_else(|| {
            tests
                .iter()
                .position(|t| unnamed(t) && t.status == failure.status)
        })
        .or_else(|| tests.iter().position(unnamed));
    let message = Some(failure.message.trim().to_string()).filter(|m| !m.is_empty());
    match found {
        Some(i) => {
            if tests[i].name.is_empty() {
                tests[i].name = failure.name;
            }
            tests[i].error_message = message;
        }
        None => tests.push(TestResult {
            file: failure.name.split_once("::").map(|(f, _)| f.to_string()),
            name: failure.name,
            status: failure.status,
            duration: None,
            line: None,
            error_message: message,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_parameter_with_a_dash_stays_in_the_name() {
        let mut f = Failures::default();
        f.name_line("FAILED t.py::test_a[x - y] - AssertionError: a - b");
        f.name_line("FAILED t.py::test_b - KeyError: 'k'");
        assert_eq!(f.names[0].name, "t.py::test_a[x - y]");
        assert_eq!(f.names[0].message, "AssertionError: a - b");
        assert_eq!(f.names[1].name, "t.py::test_b");
        assert_eq!(f.names[1].message, "KeyError: 'k'");
    }
}
