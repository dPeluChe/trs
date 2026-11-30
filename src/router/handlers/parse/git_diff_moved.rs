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

/// Exact text after the sign: a reindent changes scope, it is not a move.
/// Lines `elide_dense` shortened never match: equal ends prove nothing.
fn body(line: &str, sign: char) -> Option<&str> {
    line.strip_prefix(sign).filter(|b| !b.contains(" chars]…"))
}

/// `rendered[file][hunk]` holds the header, then the hunk's `+`/`-` lines,
/// already cut to the budget, so every marker names lines that are shown.
pub(super) fn collapse_moved(paths: &[&str], rendered: &mut [Vec<Vec<String>>]) {
    for m in find_moves(rendered).iter().rev() {
        let (f, h, l) = m.from;
        let dest = if m.to_file == f {
            "within this file".to_string()
        } else {
            format!("to {}", paths[m.to_file])
        };
        let marker = format!("[trs: {} deleted lines moved {dest}]", m.len);
        rendered[f][h].splice(l..l + m.len, [marker]);
    }
}

fn lines_with_pos(rendered: &[Vec<Vec<String>>]) -> impl Iterator<Item = (Pos, &str)> {
    rendered.iter().enumerate().flat_map(|(f, hunks)| {
        hunks.iter().enumerate().flat_map(move |(h, lines)| {
            lines
                .iter()
                .enumerate()
                .skip(1)
                .map(move |(l, s)| ((f, h, l), s.as_str()))
        })
    })
}

fn find_moves(rendered: &[Vec<Vec<String>>]) -> Vec<Move> {
    let deleted: HashSet<&str> = lines_with_pos(rendered)
        .filter_map(|(_, s)| body(s, '-'))
        .filter(|b| !b.trim().is_empty())
        .collect();
    if deleted.is_empty() {
        return Vec::new();
    }
    let mut added: HashMap<&str, Vec<Pos>> = HashMap::new();
    for (pos, s) in lines_with_pos(rendered) {
        if let Some(b) = body(s, '+').filter(|b| deleted.contains(b)) {
            added.entry(b).or_default().push(pos);
        }
    }
    let mut taken: HashSet<Pos> = HashSet::new();
    let mut moves = Vec::new();
    for (f, hunks) in rendered.iter().enumerate() {
        for (h, lines) in hunks.iter().enumerate() {
            let mut l = 1;
            while l < lines.len() {
                let best = body(&lines[l], '-')
                    .and_then(|b| added.get(b))
                    .into_iter()
                    .flatten()
                    .filter(|to| !taken.contains(*to))
                    .take(MAX_CANDIDATES)
                    .map(|&(tf, th, tl)| {
                        let free = |k| !taken.contains(&(tf, th, tl + k));
                        (
                            run(&lines[l..], &rendered[tf][th][tl..], free),
                            (tf, th, tl),
                        )
                    })
                    .max_by_key(|&(len, _)| len)
                    .filter(|&(len, _)| worth_a_marker(&lines[l..l + len]));
                let Some((len, to)) = best else {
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

/// How many leading deleted lines of `del` match the added lines of `add`.
fn run(del: &[String], add: &[String], free: impl Fn(usize) -> bool) -> usize {
    del.iter()
        .zip(add)
        .enumerate()
        .take_while(|&(k, (d, p))| free(k) && body(d, '-').is_some_and(|b| body(p, '+') == Some(b)))
        .count()
}

fn worth_a_marker(lines: &[String]) -> bool {
    lines.len() >= MIN_LINES
        && lines.iter().map(|l| l[1..].trim().len()).sum::<usize>() >= MIN_CHARS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hunk(lines: Vec<String>) -> Vec<String> {
        std::iter::once("@@ -1 +1 @@".to_string())
            .chain(lines)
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
        let del = [vec!["-// kept".to_string()], signed('-', "")].concat();
        let mut rendered = vec![vec![hunk(del)], vec![hunk(signed('+', ""))]];
        collapse_moved(&["src/old.rs", "src/new.rs"], &mut rendered);
        assert_eq!(
            rendered[0][0][1..],
            ["-// kept", "[trs: 4 deleted lines moved to src/new.rs]"]
        );
        assert_eq!(rendered[1][0][1..], signed('+', "")[..]);
    }

    #[test]
    fn a_block_moved_inside_one_file_says_so() {
        let mut rendered = vec![vec![hunk(signed('-', "")), hunk(signed('+', ""))]];
        collapse_moved(&["a.rs"], &mut rendered);
        assert_eq!(
            rendered[0][0][1..],
            ["[trs: 4 deleted lines moved within this file]"]
        );
    }

    #[test]
    fn short_reindented_or_elided_runs_stay() {
        let short = [signed('-', "")[..3].to_vec(), signed('+', "")[..3].to_vec()].concat();
        let reindented = [signed('-', ""), signed('+', "    ")].concat();
        let dense = |s: char| -> Vec<String> {
            (0..4)
                .map(|i| format!("{s}{}…[minified, 9000 chars]…{i}", "x".repeat(40)))
                .collect()
        };
        let elided = [dense('-'), dense('+')].concat();
        for lines in [short, reindented, elided] {
            let mut rendered = vec![vec![hunk(lines)]];
            let before = rendered.clone();
            collapse_moved(&["a.rs"], &mut rendered);
            assert_eq!(rendered, before);
        }
    }
}
