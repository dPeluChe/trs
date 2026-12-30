//! Splits shell text into the simple commands it runs, for checks that read the
//! original command. Heredoc bodies and comments are not commands; `$(...)`,
//! backticks and subshells are. Best effort: it never edits text.

/// Deeper nesting than this is not read, so hostile input cannot overflow the stack.
const MAX_DEPTH: usize = 40;

/// Every simple command in `src` as its words, with the quotes removed.
pub(crate) fn commands(src: &str) -> Vec<Vec<String>> {
    lex(src, true)
}

/// The same without the files that `>` and `>>` write to.
pub(crate) fn commands_without_outputs(src: &str) -> Vec<Vec<String>> {
    lex(src, false)
}

fn lex(src: &str, outputs: bool) -> Vec<Vec<String>> {
    let mut lexer = Lexer {
        src: src.chars().collect(),
        at: 0,
        outputs,
        out: Vec::new(),
    };
    lexer.list(None, 0);
    lexer.out
}

struct Lexer {
    src: Vec<char>,
    at: usize,
    /// Keep the target of `>` as a word.
    outputs: bool,
    out: Vec<Vec<String>>,
}

/// The command being read. `word` is `None` between words, so `""` is a word.
#[derive(Default)]
struct Current {
    words: Vec<String>,
    word: Option<String>,
    /// The next word is the target of a `>` the caller does not want.
    skip_word: bool,
}

impl Current {
    fn push(&mut self, c: char) {
        self.word.get_or_insert_default().push(c);
    }

    fn end_word(&mut self) {
        let word = self.word.take();
        if word.is_some() && std::mem::take(&mut self.skip_word) {
            return;
        }
        self.words.extend(word);
    }

    /// `2>f`: the digit names a descriptor, it is not an argument.
    fn end_word_before_redirect(&mut self) {
        let is_fd = |w: &String| !w.is_empty() && w.bytes().all(|b| b.is_ascii_digit());
        self.word.take_if(|w| is_fd(w));
        self.end_word();
    }
}

impl Lexer {
    fn peek(&self, ahead: usize) -> Option<char> {
        self.src.get(self.at + ahead).copied()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.peek(0)?;
        self.at += 1;
        Some(c)
    }

    fn end_command(&mut self, cur: &mut Current) {
        cur.end_word();
        cur.skip_word = false;
        if !cur.words.is_empty() {
            self.out.push(std::mem::take(&mut cur.words));
        }
    }

    /// Reads commands up to `close` (consumed) or the end of the text.
    fn list(&mut self, close: Option<char>, depth: usize) {
        if depth > MAX_DEPTH {
            self.at = self.src.len();
            return;
        }
        let mut cur = Current::default();
        let mut heredocs: Vec<(String, bool)> = Vec::new();
        while let Some(c) = self.next() {
            match c {
                _ if Some(c) == close => break,
                '\\' => match self.next() {
                    Some('\n') | None => {}
                    Some(escaped) => cur.push(escaped),
                },
                '\'' => self.quoted(&mut cur, false),
                '$' if self.peek(0) == Some('\'') => {
                    self.at += 1;
                    self.quoted(&mut cur, true);
                }
                '"' => self.double_quoted(&mut cur, depth),
                '$' if self.peek(0) == Some('(') => self.substitution(&mut cur, ')', depth),
                '`' => self.substitution(&mut cur, '`', depth),
                '#' if cur.word.is_none() => {
                    while self.peek(0).is_some_and(|c| c != '\n') {
                        self.at += 1;
                    }
                }
                '<' if self.peek(0) == Some('<') && self.peek(1) != Some('<') => {
                    self.at += 1;
                    cur.end_word_before_redirect();
                    heredocs.push(self.heredoc_delimiter());
                }
                '<' | '>' => {
                    cur.end_word_before_redirect();
                    cur.skip_word = c == '>' && !self.outputs;
                    while matches!(self.peek(0), Some('<' | '>' | '|')) {
                        self.at += 1;
                    }
                    // `>&1`, `>&-`: a descriptor, not a file name.
                    if self.peek(0) == Some('&') {
                        self.at += 1;
                        cur.skip_word = false;
                        while self.peek(0).is_some_and(|c| c.is_ascii_digit() || c == '-') {
                            self.at += 1;
                        }
                    }
                }
                '&' if self.peek(0) == Some('>') => cur.end_word(),
                '\n' => {
                    self.end_command(&mut cur);
                    for (delimiter, tabs) in heredocs.drain(..) {
                        self.skip_heredoc(&delimiter, tabs);
                    }
                }
                ';' | '&' | '|' | ')' => self.end_command(&mut cur),
                '(' => {
                    self.end_command(&mut cur);
                    self.list(Some(')'), depth + 1);
                }
                c if c.is_whitespace() => cur.end_word(),
                c => cur.push(c),
            }
        }
        self.end_command(&mut cur);
    }

    /// Up to the closing `'`; `escapes` for `$'it\'s'`.
    fn quoted(&mut self, cur: &mut Current, escapes: bool) {
        cur.word.get_or_insert_default();
        while let Some(c) = self.next() {
            match c {
                '\'' => return,
                '\\' if escapes => self.next().into_iter().for_each(|c| cur.push(c)),
                c => cur.push(c),
            }
        }
    }

    fn double_quoted(&mut self, cur: &mut Current, depth: usize) {
        cur.word.get_or_insert_default();
        while let Some(c) = self.next() {
            match c {
                '"' => return,
                '\\' => self.next().into_iter().for_each(|c| cur.push(c)),
                '$' if self.peek(0) == Some('(') => self.substitution(cur, ')', depth),
                '`' => self.substitution(cur, '`', depth),
                c => cur.push(c),
            }
        }
    }

    /// Its commands are read on their own; the word keeps a `$` in its place.
    fn substitution(&mut self, cur: &mut Current, close: char, depth: usize) {
        self.at += usize::from(close == ')');
        cur.push('$');
        self.list(Some(close), depth + 1);
    }

    /// The word after `<<` or `<<-`, and whether body tabs are stripped.
    fn heredoc_delimiter(&mut self) -> (String, bool) {
        let tabs = self.peek(0) == Some('-');
        self.at += usize::from(tabs);
        while matches!(self.peek(0), Some(' ' | '\t')) {
            self.at += 1;
        }
        let mut word = String::new();
        while let Some(c) = self.peek(0) {
            if c.is_whitespace() || matches!(c, ';' | '&' | '|' | '<' | '>' | '(' | ')') {
                break;
            }
            self.at += 1;
            if !matches!(c, '\'' | '"' | '\\') {
                word.push(c);
            }
        }
        (word, tabs)
    }

    fn skip_heredoc(&mut self, delimiter: &str, tabs: bool) {
        while self.at < self.src.len() {
            let end = self.src[self.at..]
                .iter()
                .position(|&c| c == '\n')
                .map_or(self.src.len(), |n| self.at + n);
            let line: String = self.src[self.at..end].iter().collect();
            self.at = (end + 1).min(self.src.len());
            let line = if tabs {
                line.trim_start_matches('\t')
            } else {
                &line
            };
            if line == delimiter {
                return;
            }
        }
    }
}

#[cfg(test)]
#[path = "shell_lex_tests.rs"]
mod tests;
