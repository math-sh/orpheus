//! Claude chat transcript state matching `app/src/store/chat.ts`.

use std::collections::HashMap;

use orpheus_core::chat::Entry as ChatEntry;

use super::board::insert_paths;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolResult {
    pub id: String,
    pub ok: bool,
    pub output: String,
    pub note: Option<String>,
    pub added: u32,
    pub removed: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatItem {
    User {
        id: String,
        text: String,
    },
    Agent {
        id: String,
        text: String,
    },
    Tool {
        id: String,
        name: String,
        summary: String,
        file: Option<String>,
        result: Option<ToolResult>,
    },
    Subagent {
        id: String,
        description: String,
        result: Option<ToolResult>,
    },
}

impl ChatItem {
    pub fn id(&self) -> &str {
        match self {
            ChatItem::User { id, .. }
            | ChatItem::Agent { id, .. }
            | ChatItem::Tool { id, .. }
            | ChatItem::Subagent { id, .. } => id,
        }
    }
}

pub fn append_entries(items: &mut Vec<ChatItem>, entries: Vec<ChatEntry>) {
    if entries.is_empty() {
        return;
    }
    let mut at: HashMap<String, usize> = items
        .iter()
        .enumerate()
        .map(|(i, item)| (item.id().to_string(), i))
        .collect();

    for entry in entries {
        match entry {
            ChatEntry::Result {
                id,
                ok,
                output,
                note,
                added,
                removed,
            } => {
                if let Some(&idx) = at.get(&id) {
                    let res = ToolResult {
                        id,
                        ok,
                        output,
                        note,
                        added,
                        removed,
                    };
                    match &mut items[idx] {
                        ChatItem::Tool { result, .. } | ChatItem::Subagent { result, .. } => {
                            *result = Some(res);
                        }
                        _ => {}
                    }
                }
            }
            ChatEntry::User { id, text } => {
                if !at.contains_key(&id) {
                    at.insert(id.clone(), items.len());
                    items.push(ChatItem::User { id, text });
                }
            }
            ChatEntry::Agent { id, text } => {
                if !at.contains_key(&id) {
                    at.insert(id.clone(), items.len());
                    items.push(ChatItem::Agent { id, text });
                }
            }
            ChatEntry::Tool {
                id,
                name,
                summary,
                file,
            } => {
                if !at.contains_key(&id) {
                    at.insert(id.clone(), items.len());
                    items.push(ChatItem::Tool {
                        id,
                        name,
                        summary,
                        file,
                        result: None,
                    });
                }
            }
            ChatEntry::Subagent { id, description } => {
                if !at.contains_key(&id) {
                    at.insert(id.clone(), items.len());
                    items.push(ChatItem::Subagent {
                        id,
                        description,
                        result: None,
                    });
                }
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct PendingMessage {
    pub text: String,
    pub after: usize,
}

#[derive(Debug, Clone, Default)]
pub struct ChatBox {
    pub draft: String,
    pub files: Vec<String>,
    pub pending: Vec<PendingMessage>,
}

pub fn user_count(items: &[ChatItem]) -> usize {
    items
        .iter()
        .filter(|i| matches!(i, ChatItem::User { .. }))
        .count()
}

pub fn composed(draft: &str, files: &[String]) -> String {
    let text = draft.trim();
    if files.is_empty() {
        text.to_string()
    } else {
        insert_paths(text, text.len(), files).trim().to_string()
    }
}

fn comparable(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(idx) = rest.find("[Image #") {
        out.push_str(&rest[..idx]);
        let after = &rest[idx + 8..];
        if let Some(end) = after.find(']') {
            out.push(' ');
            rest = &after[end + 1..];
        } else {
            out.push_str("[Image #");
            rest = after;
        }
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn settle(pending: &[PendingMessage], items: &[ChatItem]) -> Vec<PendingMessage> {
    if pending.is_empty() {
        return Vec::new();
    }
    let said: Vec<&str> = items
        .iter()
        .filter_map(|i| match i {
            ChatItem::User { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    let mut rest: Vec<String> = said.iter().map(|s| comparable(s)).collect();
    pending
        .iter()
        .filter(|p| {
            let text = comparable(&p.text);
            for i in p.after..said.len() {
                if text.is_empty() {
                    if said[i].contains("[Image #") {
                        return false;
                    }
                } else if rest[i].contains(&text) {
                    rest[i] = rest[i].replacen(&text, "", 1);
                    return false;
                }
            }
            true
        })
        .cloned()
        .collect()
}

pub fn verb(name: &str) -> String {
    match name {
        "Bash" => "Ran".into(),
        "Read" => "Read".into(),
        "Edit" | "MultiEdit" | "NotebookEdit" => "Edited".into(),
        "Write" => "Wrote".into(),
        "Grep" | "Glob" | "WebSearch" => "Searched".into(),
        "WebFetch" => "Fetched".into(),
        "AskUserQuestion" => "Asked".into(),
        "ExitPlanMode" => "Planned".into(),
        other => other
            .strip_prefix("mcp__")
            .unwrap_or(other)
            .replace("__", " · "),
    }
}

pub fn relative_path<'a>(path: &'a str, cwd: &str) -> &'a str {
    path.strip_prefix(cwd)
        .and_then(|s| s.strip_prefix('/'))
        .unwrap_or(path)
}

pub fn duration_mmss(seconds: u64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AgentMode {
    Chat,
    #[default]
    Terminal,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settles_pending_messages_from_transcript() {
        let pending = vec![PendingMessage {
            text: "fix bug".into(),
            after: 0,
        }];
        let items = vec![ChatItem::User {
            id: "u1".into(),
            text: "please fix bug".into(),
        }];
        assert!(settle(&pending, &items).is_empty());
    }
}
