//! Code a diff deletes in one place and adds back in another prints once,
//! on its `+` side; the `-` side becomes a marker naming where it went.

use std::collections::{HashMap, HashSet};

/// Shorter runs match by chance (`}`, `Ok(())`, a blank line).
const MIN_LINES: usize = 4;
const MIN_CHARS: usize = 80;
/// Bounds the search on a line repeated all over the diff.
const MAX_CANDIDATES: usize = 64;

type Pos = (usize, usize, usize);

struct Move {
    from: Pos,
    len: usize,
    to_file: usize,
}

fn body(line: &str) -> &str {
    line[1..].trim()
}

/// `rendered[file][hunk]` holds the header, then the hunk's `+`/`-` lines.
pub(super) fn collapse_moved(paths: &[&str], rendered: &mut [Vec<Vec<String>>]) {
    let moves = find_moves(rendered);
    let mut by_hunk: HashMap<(usize, usize), Vec<&Move>> = HashMap::new();
    for m in &moves {
        by_hunk.entry((m.from.0, m.from.1)).or_default().push(m);
    }
    for ((f, h), mut list) in by_hunk {
        list.sort_by_key(|m| std::cmp::Reverse(m.from.2));
        for m in list {
            let dest = match m.to_file == f {
                true => "within this file".to_string(),
                false => format!("to {}", paths[m.to_file]),
            };
            let marker = format!("[trs: {} deleted lines moved {dest}]", m.len);
            rendered[f][h].splice(m.from.2..m.from.2 + m.len, [marker]);
        }
    }
}

fn find_moves(rendered: &[Vec<Vec<String>>]) -> Vec<Move> {
    let mut added: HashMap<&str, Vec<Pos>> = HashMap::new();
    for (f, hunks) in rendered.iter().enumerate() {
        for (h, lines) in hunks.iter().enumerate() {
            for (l, line) in lines.iter().enumerate().skip(1) {
                if line.starts_with('+') && !body(line).is_empty() {
                    added.entry(body(line)).or_default().push((f, h, l));
                }
            }
        }
    }
    let line_at = |(f, h, l): Pos| rendered[f][h].get(l).map(String::as_str);
    let mut taken: HashSet<Pos> = HashSet::new();
    let mut moves = Vec::new();
    for (f, hunks) in rendered.iter().enumerate() {
        for (h, lines) in hunks.iter().enumerate() {
            let mut l = 1;
            while l < lines.len() {
                let best = match lines[l].strip_prefix('-') {
                    Some(b) if !b.trim().is_empty() => added
                        .get(b.trim())
                        .into_iter()
                        .flatten()
                        .take(MAX_CANDIDATES)
                        .map(|&to| (run(&line_at, (f, h, l), to, &taken), to))
                        .max_by_key(|&(len, _)| len),
                    _ => None,
                };
                let Some((len, to)) = best.filter(|&(len, _)| worth_a_marker(&lines[l..l + len]))
                else {
                    l += 1;
                    continue;
                };
                taken.extend((0..len).map(|k| (to.0, to.1, to.2 + k)));
                moves.push(Move {
                    from: (f, h, l),
                    len,
                    to_file: to.0,
                });
                l += len;
            }
        }
    }
    moves
}

/// How many lines from `from` (deleted) match those from `to` (added).
fn run<'a>(
    line_at: &impl Fn(Pos) -> Option<&'a str>,
    from: Pos,
    to: Pos,
    taken: &HashSet<Pos>,
) -> usize {
    let mut k = 0;
    loop {
        let (a, b) = ((from.0, from.1, from.2 + k), (to.0, to.1, to.2 + k));
        match (line_at(a), line_at(b)) {
            (Some(d), Some(p))
                if d.starts_with('-')
                    && p.starts_with('+')
                    && !taken.contains(&b)
                    && body(d) == body(p) =>
            {
                k += 1
            }
            _ => return k,
        }
    }
}

fn worth_a_marker(lines: &[String]) -> bool {
    lines.len() >= MIN_LINES && lines.iter().map(|l| body(l).len()).sum::<usize>() >= MIN_CHARS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hunk(lines: &[&str]) -> Vec<String> {
        std::iter::once("@@ -1 +1 @@")
            .chain(lines.iter().copied())
            .map(String::from)
            .collect()
    }

    const BLOCK: [&str; 4] = [
        "fn parser_input(&mut self, name: &str) -> Cow<'a, str> {",
        "    let (stdout, stderr) = (self.run.stdout, self.run.stderr);",
        "    stdout.into()",
        "}",
    ];

    fn signed(sign: char, indent: &str) -> Vec<String> {
        BLOCK.iter().map(|l| format!("{sign}{indent}{l}")).collect()
    }

    #[test]
    fn a_block_moved_across_files_prints_once() {
        let mut del = signed('-', "    ");
        del.insert(0, "-// kept".into());
        let mut rendered = vec![
            vec![hunk(&del.iter().map(String::as_str).collect::<Vec<_>>())],
            vec![hunk(
                &signed('+', "")
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>(),
            )],
        ];
        collapse_moved(&["src/old.rs", "src/new.rs"], &mut rendered);
        assert_eq!(
            rendered[0][0][1..],
            ["-// kept", "[trs: 4 deleted lines moved to src/new.rs]"]
        );
        assert_eq!(rendered[1][0][1..], signed('+', "")[..]);
    }

    #[test]
    fn short_or_unmatched_runs_stay() {
        let del: Vec<String> = signed('-', "")[..3].to_vec();
        let add: Vec<String> = signed('+', "")[..3].to_vec();
        let mut lines = del.clone();
        lines.extend(add);
        let mut rendered = vec![vec![hunk(
            &lines.iter().map(String::as_str).collect::<Vec<_>>(),
        )]];
        let before = rendered.clone();
        collapse_moved(&["a.rs"], &mut rendered);
        assert_eq!(rendered, before);
    }

    #[test]
    fn a_reindented_block_in_one_file_says_so() {
        let mut lines = signed('-', "");
        lines.extend(signed('+', "    "));
        let mut rendered = vec![vec![hunk(
            &lines.iter().map(String::as_str).collect::<Vec<_>>(),
        )]];
        collapse_moved(&["a.rs"], &mut rendered);
        assert_eq!(
            rendered[0][0][1],
            "[trs: 4 deleted lines moved within this file]"
        );
        assert_eq!(rendered[0][0].len(), 1 + 1 + 4);
    }
}
