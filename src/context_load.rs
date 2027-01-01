//! The MCP servers and skills a Claude Code session carries: read from its
//! transcript, where Claude Code records each list it sends to the model.

use std::collections::{BTreeMap, HashMap};
use std::io::{Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::audit_docs::estimate_text_tokens;

#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Server {
    pub name: String,
    pub tools: usize,
    pub tokens: usize,
}

#[derive(Debug, Default)]
pub(crate) struct SessionLoad {
    /// Biggest first.
    pub servers: Vec<Server>,
    /// Name and estimated tokens, in the order Claude Code lists them.
    pub skills: Vec<(String, usize)>,
}

/// `claude.ai Docs` in one list is `claude_ai_Docs` in a tool name.
pub(crate) fn server_key(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// The server part of `mcp__<server>__<tool>`.
pub(crate) fn server_of(tool: &str) -> Option<&str> {
    Some(tool.strip_prefix("mcp__")?.split_once("__")?.0)
}

/// Folder name Claude Code gives a project under `projects/`.
pub(crate) fn project_folder(cwd: &Path) -> String {
    cwd.to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

/// Newest main session of this project, or `None` if Claude Code never ran here.
pub(crate) fn newest_session(claude_dir: &Path, cwd: &Path) -> Option<PathBuf> {
    std::fs::read_dir(claude_dir.join("projects").join(project_folder(cwd)))
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "jsonl"))
        .max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok())
}

/// The lists in force at the end of the transcript. A compaction sends them
/// all again; between two, each entry adds or removes names.
#[derive(Default)]
struct Lists {
    tools: HashMap<String, usize>,
    instructions: HashMap<String, usize>,
    skills: Vec<(String, usize)>,
}

const COMPACTION: &[u8] = br#""subtype":"compact_boundary""#;

pub(crate) fn read(transcript: &Path) -> Option<SessionLoad> {
    let mut file = std::fs::File::open(transcript).ok()?;
    // A compaction sends every list again, so what came before it only counts
    // when the session ends right there.
    let from = crate::transcript::rfind(&mut file, COMPACTION, 8 << 20).unwrap_or(0);
    lists_from(&mut file, from).or_else(|| lists_from(&mut file, 0))
}

fn lists_from(file: &mut std::fs::File, offset: u64) -> Option<SessionLoad> {
    file.seek(SeekFrom::Start(offset)).ok()?;
    let wanted = regex::bytes::Regex::new(concat!(
        r#""type":"(?:skill_listing|mcp_instructions_delta|deferred_tools_delta|prompt_snapshot)""#,
        r#"|"subtype":"compact_boundary""#
    ))
    .expect("valid pattern");
    let (mut now, mut before) = (Lists::default(), Lists::default());
    crate::transcript::matching_lines(file, &wanted, |line| {
        let Ok(entry) = serde_json::from_slice::<Value>(line) else {
            return;
        };
        if entry["subtype"] != "compact_boundary" {
            now.apply(&entry["attachment"]);
        } else if !now.is_empty() {
            before = std::mem::take(&mut now);
        }
    });
    let last = if now.is_empty() { before } else { now };
    (!last.is_empty()).then(|| last.summary())
}

impl Lists {
    fn is_empty(&self) -> bool {
        self.tools.is_empty() && self.instructions.is_empty() && self.skills.is_empty()
    }

    fn apply(&mut self, list: &Value) {
        let added = strings(&list["addedNames"]);
        match list["type"].as_str() {
            Some("skill_listing") => {
                if list["isInitial"].as_bool().unwrap_or(true) {
                    self.skills.clear();
                }
                self.skills.extend(skills(list));
            }
            Some("mcp_instructions_delta") => {
                for (name, text) in added.zip(strings(&list["addedBlocks"])) {
                    self.instructions
                        .insert(name.to_string(), estimate_text_tokens(text));
                }
                for name in strings(&list["removedNames"]) {
                    self.instructions.remove(name);
                }
            }
            // One line per tool: its schema is loaded only when the agent asks for it.
            Some("deferred_tools_delta") => {
                for (tool, text) in added.zip(strings(&list["addedLines"])) {
                    self.tools
                        .insert(tool.to_string(), estimate_text_tokens(text));
                }
                for tool in strings(&list["removedNames"]) {
                    self.tools.remove(tool);
                }
            }
            // Full schemas: what every request carries when tool search is off.
            Some("prompt_snapshot") => {
                for tool in list["tools"].as_array().into_iter().flatten() {
                    if let Some(name) = tool["name"].as_str() {
                        self.tools
                            .insert(name.to_string(), estimate_text_tokens(&tool.to_string()));
                    }
                }
            }
            _ => {}
        }
    }

    fn summary(self) -> SessionLoad {
        let mut servers: BTreeMap<String, Server> = BTreeMap::new();
        for (name, tokens) in self.instructions {
            let s = servers.entry(server_key(&name)).or_default();
            s.name = name;
            s.tokens += tokens;
        }
        for (tool, tokens) in &self.tools {
            let Some(server) = server_of(tool) else {
                continue;
            };
            let s = servers.entry(server.to_string()).or_default();
            if s.name.is_empty() {
                s.name = server.to_string();
            }
            s.tools += 1;
            s.tokens += tokens;
        }
        let mut servers: Vec<Server> = servers.into_values().collect();
        servers.sort_by(|a, b| b.tokens.cmp(&a.tokens).then(a.name.cmp(&b.name)));
        SessionLoad {
            servers,
            skills: self.skills,
        }
    }
}

fn strings(list: &Value) -> impl Iterator<Item = &str> {
    list.as_array()
        .into_iter()
        .flatten()
        .map(|v| v.as_str().unwrap_or(""))
}

/// Splits the listing on its `- name: description` lines; a description can span several.
fn skills(list: &Value) -> Vec<(String, usize)> {
    let names: Vec<&str> = strings(&list["names"]).collect();
    let mut out: Vec<(String, String)> = Vec::new();
    for line in list["content"].as_str().unwrap_or("").lines() {
        let entry = line.strip_prefix("- ").unwrap_or("");
        let name = names.iter().find(|n| {
            entry
                .strip_prefix(**n)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(':'))
        });
        match (name, out.last_mut()) {
            (Some(n), _) => out.push((n.to_string(), line.to_string())),
            (None, Some((_, text))) => {
                text.push('\n');
                text.push_str(line);
            }
            (None, None) => {}
        }
    }
    out.into_iter()
        .map(|(name, text)| (name, estimate_text_tokens(&text)))
        .collect()
}

#[cfg(test)]
#[path = "context_load_tests.rs"]
mod tests;
