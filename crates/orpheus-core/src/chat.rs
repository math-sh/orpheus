//! The conversation of a Claude transcript, for the chat view.
//!
//! The format is not a public contract: whatever is not recognised is skipped.

use std::fs::File;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::status::first_line;

/// Tool output kept, from whichever end matters.
const OUTPUT_LINES: usize = 40;
const OUTPUT_CHARS: usize = 4000;
const SUMMARY_CHARS: usize = 160;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Entry {
    User {
        id: String,
        text: String,
    },
    Agent {
        id: String,
        text: String,
    },
    /// A call, running until its [`Entry::Result`] is read.
    Tool {
        id: String,
        name: String,
        summary: String,
        /// The file it edits.
        file: Option<String>,
    },
    /// How a call ended. It can be read well after the call.
    Result {
        /// Of the call.
        id: String,
        ok: bool,
        output: String,
        /// Short outcome, such as `exit 0` or `7 matches`.
        note: Option<String>,
        /// Lines an edit added and removed.
        added: u32,
        removed: u32,
    },
    Subagent {
        /// Of the call that started it.
        id: String,
        description: String,
    },
}

/// Where a reading stopped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cursor {
    pub file: String,
    pub offset: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Chat {
    /// Absent while there is no transcript.
    pub cursor: Option<Cursor>,
    /// What was read before belongs to another file: start over.
    pub reset: bool,
    pub entries: Vec<Entry>,
    pub subagents: Vec<Subagent>,
}

/// What Claude files about a subagent, apart from the conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subagent {
    /// Of the call that started it, as in [`Entry::Subagent`].
    pub id: String,
    /// What to ask for its conversation with.
    pub agent: String,
    pub finished: bool,
    pub tools: u32,
    pub seconds: u64,
}

/// What a transcript gained after `offset`, and where to go on from. Only whole
/// lines are taken.
pub fn read(transcript: &Path, offset: u64) -> Result<(Vec<Entry>, u64)> {
    // A subagent's own file marks every line as a side conversation.
    let side = transcript
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|n| n == "subagents");
    let mut file = File::open(transcript).context("opening the transcript")?;
    file.seek(SeekFrom::Start(offset))?;
    let mut reader = BufReader::new(file);
    let (mut entries, mut offset, mut line) = (Vec::new(), offset, Vec::new());
    loop {
        line.clear();
        let read = reader.read_until(b'\n', &mut line)?;
        if read == 0 || line.last() != Some(&b'\n') {
            return Ok((entries, offset));
        }
        offset += read as u64;
        if let Ok(value) = serde_json::from_slice::<Value>(&line) {
            parse(&value, side, &mut entries);
        }
    }
}

/// Adds what one line says.
fn parse(line: &Value, side: bool, out: &mut Vec<Entry>) {
    let flag = |name: &str| line[name].as_bool() == Some(true);
    if flag("isMeta")
        || flag("isCompactSummary")
        || flag("isVisibleInTranscriptOnly")
        || (!side && flag("isSidechain"))
    {
        return;
    }
    let uuid = line["uuid"].as_str().unwrap_or_default();
    match line["type"].as_str() {
        Some("user") => user(line, uuid, out),
        Some("assistant") => assistant(&line["message"]["content"], uuid, out),
        // Slash commands that Claude Code ran by itself.
        Some("system") if line["subtype"] == "local_command" => {
            let content = line["content"].as_str().unwrap_or_default();
            if let Some(text) = command(content) {
                out.push(Entry::User {
                    id: uuid.into(),
                    text,
                });
            }
        }
        // A message typed during a turn is only recorded as this.
        Some("attachment") => {
            let a = &line["attachment"];
            if a["type"] == "queued_command" && a["commandMode"] == "prompt" && by_hand(a) {
                typed(&text_of(&a["prompt"]), uuid, out);
            }
        }
        _ => {}
    }
}

fn by_hand(line: &Value) -> bool {
    line["origin"]["kind"].as_str().is_none_or(|k| k == "human")
}

fn user(line: &Value, uuid: &str, out: &mut Vec<Entry>) {
    let content = &line["message"]["content"];
    let results: Vec<&Value> = content
        .as_array()
        .into_iter()
        .flatten()
        .filter(|b| b["type"] == "tool_result")
        .collect();
    if results.is_empty() {
        if by_hand(line) {
            typed(&text_of(content), uuid, out);
        }
        return;
    }
    for block in results {
        out.extend(result(block, &line["toolUseResult"]));
    }
}

/// What the user wrote, leaving out what Claude Code writes in their name.
fn typed(text: &str, uuid: &str, out: &mut Vec<Entry>) {
    const NOT_THE_USERS: [&str; 6] = [
        "<local-command",
        "<task-notification",
        "<system-reminder",
        "<bash-stdout",
        "<bash-stderr",
        "[Request interrupted",
    ];
    let text = text.trim();
    if text.is_empty() || NOT_THE_USERS.iter().any(|p| text.starts_with(p)) {
        return;
    }
    let text = command(text)
        .or_else(|| tag(text, "bash-input").map(|c| format!("! {}", c.trim())))
        .unwrap_or_else(|| text.to_string());
    out.push(Entry::User {
        id: uuid.into(),
        text,
    });
}

fn tag<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let (_, rest) = text.split_once(&format!("<{name}>"))?;
    rest.split_once(&format!("</{name}>"))
        .map(|(inner, _)| inner)
}

/// `/name args`, from the tags a slash command is recorded with.
fn command(text: &str) -> Option<String> {
    if !text.starts_with("<command-") {
        return None;
    }
    let name = tag(text, "command-name")?.trim();
    let args = tag(text, "command-args").unwrap_or_default().trim();
    Some(format!("{name} {args}").trim_end().to_string())
}

/// The text of a content that is a string or a list of blocks.
fn text_of(content: &Value) -> String {
    match content.as_str() {
        Some(text) => text.to_string(),
        None => content
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|b| b["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

fn assistant(content: &Value, uuid: &str, out: &mut Vec<Entry>) {
    for (i, block) in content.as_array().into_iter().flatten().enumerate() {
        match block["type"].as_str() {
            Some("text") => {
                let text = block["text"].as_str().unwrap_or_default().trim();
                if !text.is_empty() {
                    out.push(Entry::Agent {
                        id: format!("{uuid}:{i}"),
                        text: text.to_string(),
                    });
                }
            }
            Some("tool_use") => {
                let (Some(id), Some(name)) = (block["id"].as_str(), block["name"].as_str()) else {
                    continue;
                };
                let input = &block["input"];
                out.push(match name {
                    "Agent" | "Task" => Entry::Subagent {
                        id: id.into(),
                        description: summary(name, input),
                    },
                    _ => Entry::Tool {
                        id: id.into(),
                        name: name.into(),
                        summary: summary(name, input),
                        file: matches!(name, "Edit" | "MultiEdit" | "Write" | "NotebookEdit")
                            .then(|| {
                                input["file_path"]
                                    .as_str()
                                    .or(input["notebook_path"].as_str())
                            })
                            .flatten()
                            .map(String::from),
                    },
                });
            }
            _ => {}
        }
    }
}

/// The argument that says the most about a call, on one line.
fn summary(name: &str, input: &Value) -> String {
    let fields: &[&str] = match name {
        "Bash" => &["command"],
        "Grep" | "Glob" => &["pattern"],
        "AskUserQuestion" => &[],
        _ => &[
            "file_path",
            "notebook_path",
            "description",
            "url",
            "query",
            "skill",
            "path",
            "prompt",
        ],
    };
    let found = fields.iter().find_map(|f| input[*f].as_str());
    let found = found
        .or_else(|| input["questions"][0]["question"].as_str())
        .or_else(|| input.as_object()?.values().find_map(Value::as_str))
        .unwrap_or_default();
    first_line(found, SUMMARY_CHARS)
}

fn result(block: &Value, detail: &Value) -> Option<Entry> {
    let id = block["tool_use_id"].as_str()?;
    // A subagent in the background answers at once and goes on working.
    if detail["status"] == "async_launched" {
        return None;
    }
    let ok = block["is_error"].as_bool() != Some(true) && detail["interrupted"] != true;
    let text = plain(&text_of(&block["content"]));
    // Only a command's output carries these streams.
    let command = detail["stdout"].is_string();
    let exit = text
        .strip_prefix("Exit code ")
        .and_then(|t| t.split_whitespace().next());
    let count = |field: &str, unit: &str| {
        let n = detail[field].as_u64().filter(|&n| n > 0)?;
        Some(format!("{n} {unit}"))
    };
    let note = match exit {
        Some(code) => Some(format!("exit {code}")),
        None if command && ok && !detail["backgroundTaskId"].is_string() => Some("exit 0".into()),
        None => count("numMatches", "matches").or_else(|| count("numFiles", "files")),
    };
    let (mut added, mut removed) = (0, 0);
    for hunk in detail["structuredPatch"].as_array().into_iter().flatten() {
        for line in hunk["lines"].as_array().into_iter().flatten() {
            match line.as_str().and_then(|l| l.chars().next()) {
                Some('+') => added += 1,
                Some('-') => removed += 1,
                _ => {}
            }
        }
    }
    if detail["type"] == "create" {
        added = detail["content"]
            .as_str()
            .map_or(0, |c| c.lines().count() as u32);
    }
    Some(Entry::Result {
        id: id.into(),
        ok,
        // The end of a command says how it went; anything else reads from the top.
        output: cut(&text, command || exit.is_some()),
        note,
        added,
        removed,
    })
}

/// Without the terminal's colour codes.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\x1b' {
            out.push(c);
        } else if chars.next_if_eq(&'[').is_some() {
            // Up to the letter that ends the sequence.
            chars.find(char::is_ascii_alphabetic);
        }
    }
    out.trim_end().to_string()
}

fn cut(text: &str, tail: bool) -> String {
    let mut lines: Vec<&str> = text.lines().collect();
    let long = lines.len() > OUTPUT_LINES;
    if long {
        if tail {
            lines.drain(..lines.len() - OUTPUT_LINES);
        } else {
            lines.truncate(OUTPUT_LINES);
        }
    }
    let mut kept: Vec<char> = lines.join("\n").chars().collect();
    let wide = kept.len() > OUTPUT_CHARS;
    if wide {
        if tail {
            kept.drain(..kept.len() - OUTPUT_CHARS);
        } else {
            kept.truncate(OUTPUT_CHARS);
        }
    }
    let kept: String = kept.into_iter().collect();
    match (long || wide, tail) {
        (false, _) => kept,
        (true, true) => format!("…\n{kept}"),
        (true, false) => format!("{kept}\n…"),
    }
}

/// Where Claude files the subagents of a conversation.
fn subagents_dir(transcript: &Path) -> PathBuf {
    transcript.with_extension("").join("subagents")
}

/// The transcript of one subagent. The name comes from a client, so it can't
/// be a path.
pub fn subagent_transcript(transcript: &Path, agent: &str) -> Result<PathBuf> {
    if agent.is_empty() || !agent.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        bail!("unknown subagent: {agent}");
    }
    Ok(subagents_dir(transcript).join(format!("agent-{agent}.jsonl")))
}

/// The subagents of a conversation, without their activity.
pub fn subagents(transcript: &Path) -> Vec<Subagent> {
    let Ok(files) = std::fs::read_dir(subagents_dir(transcript)) else {
        return Vec::new();
    };
    files
        .flatten()
        .filter_map(|file| {
            let name = file.file_name();
            let agent = name.to_str()?.strip_prefix("agent-")?;
            let agent = agent.strip_suffix(".meta.json")?;
            let meta: Value = serde_json::from_slice(&std::fs::read(file.path()).ok()?).ok()?;
            Some(Subagent {
                id: meta["toolUseId"].as_str()?.to_string(),
                agent: agent.to_string(),
                finished: meta["finished"] == true,
                tools: 0,
                seconds: 0,
            })
        })
        .collect()
}

/// The tools a subagent has called and how long it has been at them.
pub fn activity(transcript: &Path) -> (u32, u64) {
    let Ok(file) = File::open(transcript) else {
        return (0, 0);
    };
    let (mut tools, mut first, mut last) = (0, None, 0);
    for line in BufReader::new(file).lines().map_while(Result::ok) {
        let Ok(line) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if let Some(at) = line["timestamp"]
            .as_str()
            .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
        {
            first.get_or_insert(at.timestamp());
            last = at.timestamp();
        }
        let content = &line["message"]["content"];
        tools += content
            .as_array()
            .into_iter()
            .flatten()
            .filter(|b| b["type"] == "tool_use")
            .count() as u32;
    }
    (tools, first.map_or(0, |f| (last - f).max(0) as u64))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn parsed(line: Value) -> Vec<Entry> {
        let mut out = Vec::new();
        parse(&line, false, &mut out);
        out
    }

    fn user_line(content: Value) -> Value {
        json!({"type": "user", "uuid": "u", "message": {"role": "user", "content": content}})
    }

    fn said(text: &str) -> Vec<Entry> {
        vec![Entry::User {
            id: "u".into(),
            text: text.into(),
        }]
    }

    #[test]
    fn keeps_what_the_user_wrote() {
        assert_eq!(parsed(user_line(json!("Fix it"))), said("Fix it"));
        let blocks = json!([{"type": "text", "text": "[Image #1] this"}, {"type": "image"}]);
        assert_eq!(parsed(user_line(blocks)), said("[Image #1] this"));
        let slash = "<command-message>go</command-message>\n<command-name>/go</command-name>\n<command-args>now</command-args>";
        assert_eq!(parsed(user_line(json!(slash))), said("/go now"));
        assert_eq!(
            parsed(user_line(json!("<bash-input> ls</bash-input>"))),
            said("! ls")
        );
        let queued = json!({"type": "attachment", "uuid": "u", "attachment": {
            "type": "queued_command", "commandMode": "prompt", "prompt": "And test it",
            "origin": {"kind": "human"}}});
        assert_eq!(parsed(queued), said("And test it"));
    }

    #[test]
    fn leaves_out_what_is_not_the_conversation() {
        let with = |flag: &str| {
            let mut line = user_line(json!("noise"));
            line[flag] = json!(true);
            line
        };
        for line in [
            with("isMeta"),
            with("isSidechain"),
            with("isCompactSummary"),
            user_line(json!("<task-notification>done</task-notification>")),
            user_line(json!([{"type": "text", "text": "[Request interrupted by user]"}])),
            json!({"type": "user", "origin": {"kind": "task-notification"}, "message": {"content": "x"}}),
            json!({"type": "attachment", "attachment": {"type": "queued_command", "commandMode": "prompt",
                "prompt": "report", "origin": {"kind": "peer"}}}),
            json!({"type": "assistant", "message": {"content": [{"type": "thinking", "thinking": "hm"}]}}),
            json!({"type": "system", "subtype": "compact_boundary", "content": "Conversation compacted"}),
            json!({"type": "queue-operation", "content": "x"}),
            json!({"type": "something-new"}),
            json!(42),
        ] {
            assert_eq!(parsed(line.clone()), [], "{line}");
        }
    }

    #[test]
    fn reads_answers_tools_and_subagents() {
        let line = json!({"type": "assistant", "uuid": "a", "message": {"content": [
            {"type": "text", "text": "Reading."},
            {"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "npm test\nnpm run build"}},
            {"type": "tool_use", "id": "t2", "name": "Edit", "input": {"file_path": "/w/a.rs"}},
            {"type": "tool_use", "id": "t3", "name": "Agent", "input": {"description": "Look around", "prompt": "…"}},
        ]}});
        assert_eq!(
            parsed(line),
            [
                Entry::Agent {
                    id: "a:0".into(),
                    text: "Reading.".into()
                },
                Entry::Tool {
                    id: "t1".into(),
                    name: "Bash".into(),
                    summary: "npm test".into(),
                    file: None
                },
                Entry::Tool {
                    id: "t2".into(),
                    name: "Edit".into(),
                    summary: "/w/a.rs".into(),
                    file: Some("/w/a.rs".into())
                },
                Entry::Subagent {
                    id: "t3".into(),
                    description: "Look around".into()
                },
            ]
        );
    }

    fn outcome(
        content: &str,
        error: bool,
        detail: Value,
    ) -> (bool, String, Option<String>, u32, u32) {
        let mut line = user_line(json!([{"type": "tool_result", "tool_use_id": "t",
            "content": content, "is_error": error}]));
        line["toolUseResult"] = detail;
        match parsed(line).pop() {
            Some(Entry::Result {
                ok,
                output,
                note,
                added,
                removed,
                ..
            }) => (ok, output, note, added, removed),
            other => panic!("not a result: {other:?}"),
        }
    }

    #[test]
    fn says_how_a_call_ended() {
        let (ok, output, note, ..) = outcome(
            "\x1b[32m31 passed\x1b[0m\n",
            false,
            json!({"stdout": "31 passed", "interrupted": false}),
        );
        assert_eq!(
            (ok, output.as_str(), note.as_deref()),
            (true, "31 passed", Some("exit 0"))
        );
        let (ok, _, note, ..) = outcome("Exit code 2\nboom", true, json!("Error: Exit code 2"));
        assert_eq!((ok, note.as_deref()), (false, Some("exit 2")));
        let patch = json!({"structuredPatch": [{"lines": [" a", "-b", "+c", "+d"]}]});
        let (.., added, removed) = outcome("updated", false, patch);
        assert_eq!((added, removed), (2, 1));
        let (.., added, _) = outcome(
            "created",
            false,
            json!({"type": "create", "content": "a\nb\n", "structuredPatch": []}),
        );
        assert_eq!(added, 2);
        let (_, _, note, ..) = outcome("…", false, json!({"numMatches": 7}));
        assert_eq!(note.as_deref(), Some("7 matches"));
    }

    #[test]
    fn a_background_subagent_has_no_result_yet() {
        let mut line =
            user_line(json!([{"type": "tool_result", "tool_use_id": "t", "content": "ok"}]));
        line["toolUseResult"] = json!({"status": "async_launched"});
        assert_eq!(parsed(line), []);
    }

    #[test]
    fn keeps_the_end_of_a_long_command_and_the_start_of_the_rest() {
        let text: String = (0..100).map(|i| format!("{i}\n")).collect();
        let (_, tail, ..) = outcome(&text, false, json!({"stdout": ""}));
        assert!(
            tail.starts_with("…\n60\n") && tail.ends_with("\n99"),
            "{tail}"
        );
        let (_, head, ..) = outcome(&text, false, json!(null));
        assert!(
            head.starts_with("0\n") && head.ends_with("\n39\n…"),
            "{head}"
        );
    }

    #[test]
    fn takes_whole_lines_from_where_it_stopped() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.jsonl");
        let one = format!("{}\n", user_line(json!("one")));
        let two = format!("{}\n", user_line(json!("two")));
        std::fs::write(&path, format!("{one}not json\n{}", &two[..20])).unwrap();
        let (entries, offset) = read(&path, 0).unwrap();
        assert_eq!(entries, said("one"));
        std::fs::write(&path, format!("{one}not json\n{two}")).unwrap();
        let (entries, end) = read(&path, offset).unwrap();
        assert_eq!(entries, said("two"));
        assert_eq!(read(&path, end).unwrap().0, []);
    }

    #[test]
    fn a_subagent_file_is_read_although_it_is_a_side_conversation() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("subagents").join("agent-a.jsonl");
        std::fs::create_dir(path.parent().unwrap()).unwrap();
        let line = |at: &str, content: Value| {
            format!(
                "{}\n",
                json!({"type": "assistant", "uuid": "u", "isSidechain": true,
                    "timestamp": at, "message": {"content": content}})
            )
        };
        let tool =
            json!([{"type": "tool_use", "id": "t", "name": "Read", "input": {"file_path": "a"}}]);
        let text = json!([{"type": "text", "text": "Done."}]);
        std::fs::write(
            &path,
            line("2026-12-14T10:00:00.000Z", tool) + &line("2026-12-14T10:00:41.000Z", text),
        )
        .unwrap();
        assert_eq!(read(&path, 0).unwrap().0.len(), 2);
        assert_eq!(activity(&path), (1, 41));
    }

    #[test]
    fn finds_the_subagents_of_a_conversation() {
        let dir = tempfile::tempdir().unwrap();
        let main = dir.path().join("s.jsonl");
        let subs = dir.path().join("s/subagents");
        std::fs::create_dir_all(&subs).unwrap();
        std::fs::write(
            subs.join("agent-ab12.meta.json"),
            r#"{"toolUseId":"t3","finished":true}"#,
        )
        .unwrap();
        let found = subagents(&main);
        assert_eq!(
            (found[0].id.as_str(), found[0].agent.as_str()),
            ("t3", "ab12")
        );
        assert!(found[0].finished);
        assert_eq!(
            subagent_transcript(&main, "ab12").unwrap(),
            subs.join("agent-ab12.jsonl")
        );
        assert!(subagent_transcript(&main, "../../x").is_err());
    }
}
