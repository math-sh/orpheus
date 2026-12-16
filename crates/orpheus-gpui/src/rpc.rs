//! Typed client wrapper over `orpheus_core::client::Client`.

use std::collections::BTreeMap;

use anyhow::Result;
use orpheus_core::agent::{Agent, AgentKind};
use orpheus_core::automations::{Automation, Run};
use orpheus_core::bots::{Bot, BotSpec};
use orpheus_core::chat::{Chat, Cursor};
use orpheus_core::client::Client;
use orpheus_core::git_diff::FileStat;
use orpheus_core::github::{Issue, PrStatus};
use orpheus_core::hub::Scheduled;
use orpheus_core::hub::{
    Archived, Branches, CreateAgent, ProjectSetup, RaceRequest, SpendReport,
};
use orpheus_core::merge::{MergePlan, Method, PrDraft};
use orpheus_core::messages::Message;
use orpheus_core::models::Catalog;
use orpheus_core::prices::Price;
use orpheus_core::project_config::Commands;
use orpheus_core::question::Answer;
use orpheus_core::settings::Settings;
use orpheus_core::usage::Usage;
use serde::Deserialize;
use serde_json::{Value, json};

/// Owned deserializable mirror of `orpheus_core::ai_info::AgentInfo`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct AgentInfo {
    #[serde(default)]
    pub memory: Vec<InfoDoc>,
    #[serde(default)]
    pub context: Option<ContextUse>,
    #[serde(default)]
    pub rules: Vec<InfoDoc>,
    #[serde(default)]
    pub skills: Vec<SkillInfo>,
    #[serde(default)]
    pub mcp: Vec<McpServerInfo>,
    #[serde(default)]
    pub hooks: Vec<HookEntryInfo>,
    #[serde(default)]
    pub problems: Vec<InfoProblem>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct InfoDoc {
    pub scope: String,
    pub path: String,
    #[allow(dead_code)]
    pub content: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct InfoProblem {
    pub path: String,
    pub error: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ContextUse {
    pub used_tokens: u64,
    pub window_tokens: u64,
    #[allow(dead_code)]
    pub model: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SkillInfo {
    #[allow(dead_code)]
    pub scope: String,
    pub name: String,
    pub description: String,
    #[allow(dead_code)]
    pub path: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct McpServerInfo {
    pub scope: String,
    pub name: String,
    pub transport: String,
    pub target: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct HookEntryInfo {
    pub scope: String,
    pub event: String,
    pub command: String,
    pub orpheus: bool,
}

fn call_typed<T: for<'de> Deserialize<'de>>(client: &Client, method: &str, params: Value) -> Result<T> {
    let value = client.call(method, params)?;
    Ok(serde_json::from_value(value)?)
}

pub fn list_projects(client: &Client) -> Result<Vec<String>> {
    call_typed(client, "list_projects", Value::Null)
}

pub fn add_project(client: &Client, path: &str) -> Result<String> {
    call_typed(client, "add_project", json!({ "path": path }))
}

pub fn project_setup(client: &Client, project: &str) -> Result<ProjectSetup> {
    call_typed(client, "project_setup", json!({ "project": project }))
}

pub fn trust_project(client: &Client, project: &str, commands: &Commands) -> Result<()> {
    client.call("trust_project", json!({ "project": project, "commands": commands }))?;
    Ok(())
}

pub fn list_branches(client: &Client, project: &str) -> Result<Branches> {
    call_typed(client, "list_branches", json!({ "project": project }))
}

pub fn list_models(client: &Client, agent: AgentKind, refresh: bool) -> Result<Catalog> {
    call_typed(client, "list_models", json!({ "agent": agent, "refresh": refresh }))
}

pub fn list_agents(client: &Client) -> Result<Vec<Agent>> {
    call_typed(client, "list_agents", Value::Null)
}

pub fn create_agent(client: &Client, request: &CreateAgent) -> Result<Agent> {
    call_typed(client, "create_agent", json!({ "request": request }))
}

pub fn create_race(client: &Client, request: &RaceRequest) -> Result<Vec<Agent>> {
    call_typed(client, "create_race", json!({ "request": request }))
}

pub fn pick_race(client: &Client, id: &str) -> Result<()> {
    client.call("pick_race", json!({ "id": id }))?;
    Ok(())
}

pub fn archive_agent(client: &Client, id: &str, remove_worktree: bool, force: bool) -> Result<()> {
    client.call(
        "archive_agent",
        json!({ "id": id, "remove_worktree": remove_worktree, "force": force }),
    )?;
    Ok(())
}

pub fn unarchive_agent(client: &Client, id: &str) -> Result<Agent> {
    call_typed(client, "unarchive_agent", json!({ "id": id }))
}

pub fn get_settings(client: &Client) -> Result<Settings> {
    call_typed(client, "get_settings", Value::Null)
}

pub fn save_settings(client: &Client, settings: &Settings) -> Result<Settings> {
    call_typed(client, "save_settings", json!({ "settings": settings }))
}

pub fn resume_agent(client: &Client, id: &str) -> Result<Agent> {
    call_typed(client, "resume_agent", json!({ "id": id }))
}

pub fn list_archived(client: &Client) -> Result<Vec<Archived>> {
    call_typed(client, "list_archived", Value::Null)
}

pub fn uncommitted(client: &Client, id: &str) -> Result<u64> {
    call_typed(client, "uncommitted", json!({ "id": id }))
}

pub fn answer(client: &Client, id: &str, answer: &Answer) -> Result<()> {
    client.call("answer", json!({ "id": id, "answer": answer }))?;
    Ok(())
}

pub fn instruct(client: &Client, id: &str, message: &str) -> Result<()> {
    client.call("instruct", json!({ "id": id, "message": message }))?;
    Ok(())
}

pub fn pause(client: &Client, id: &str) -> Result<()> {
    client.call("pause", json!({ "id": id }))?;
    Ok(())
}

pub fn list_automations(client: &Client) -> Result<Vec<Scheduled>> {
    call_typed(client, "list_automations", Value::Null)
}

pub fn automation_runs(client: &Client, id: &str) -> Result<Vec<Run>> {
    call_typed(client, "automation_runs", json!({ "id": id }))
}

pub fn save_automation(client: &Client, automation: &Automation) -> Result<Scheduled> {
    call_typed(client, "save_automation", json!({ "automation": automation }))
}

pub fn delete_automation(client: &Client, id: &str) -> Result<()> {
    client.call("delete_automation", json!({ "id": id }))?;
    Ok(())
}

pub fn run_automation(client: &Client, id: &str) -> Result<Run> {
    call_typed(client, "run_automation", json!({ "id": id }))
}

pub fn list_issues(client: &Client, project: &str, search: &str) -> Result<Vec<Issue>> {
    call_typed(client, "list_issues", json!({ "project": project, "search": search }))
}

pub fn set_auto_fix(client: &Client, id: &str, on: bool) -> Result<Agent> {
    call_typed(client, "set_auto_fix", json!({ "id": id, "on": on }))
}

pub fn pr_status(client: &Client, id: &str) -> Result<Option<PrStatus>> {
    call_typed(client, "pr_status", json!({ "id": id }))
}

pub fn send_pr_feedback(client: &Client, id: &str, keys: &[String]) -> Result<()> {
    client.call("send_pr_feedback", json!({ "id": id, "keys": keys }))?;
    Ok(())
}

pub fn merge_plan(client: &Client, id: &str) -> Result<MergePlan> {
    call_typed(client, "merge_plan", json!({ "id": id }))
}

pub fn pr_draft(client: &Client, id: &str) -> Result<PrDraft> {
    call_typed(client, "pr_draft", json!({ "id": id }))
}

pub fn create_pr(client: &Client, id: &str, title: &str, body: &str, draft: bool) -> Result<String> {
    call_typed(
        client,
        "create_pr",
        json!({ "id": id, "title": title, "body": body, "draft": draft }),
    )
}

pub fn merge(client: &Client, id: &str, pr: Option<u64>, head: &str, method: Method) -> Result<()> {
    client.call(
        "merge",
        json!({ "id": id, "pr": pr, "head": head, "method": method }),
    )?;
    Ok(())
}

pub fn save_bot(client: &Client, spec: &BotSpec, create: bool) -> Result<Bot> {
    call_typed(client, "save_bot", json!({ "spec": spec, "create": create }))
}

pub fn save_bot_doc(client: &Client, name: &str, file: &str, content: &str) -> Result<Bot> {
    call_typed(
        client,
        "save_bot_doc",
        json!({ "name": name, "file": file, "content": content }),
    )
}

pub fn remove_bot(client: &Client, name: &str) -> Result<()> {
    client.call("remove_bot", json!({ "name": name }))?;
    Ok(())
}

pub fn mark_seen(client: &Client, id: &str) -> Result<()> {
    client.call("mark_seen", json!({ "id": id }))?;
    Ok(())
}

pub fn pty_input(client: &Client, id: &str, data: &str) -> Result<()> {
    client.call("pty_input", json!({ "id": id, "data": data }))?;
    Ok(())
}

pub fn pty_resize(client: &Client, id: &str, cols: u16, rows: u16) -> Result<()> {
    client.call("pty_resize", json!({ "id": id, "cols": cols, "rows": rows }))?;
    Ok(())
}

pub fn diff_stats(client: &Client, id: &str) -> Result<Vec<FileStat>> {
    call_typed(client, "diff_stats", json!({ "id": id }))
}

pub fn diff_patch(client: &Client, id: &str) -> Result<String> {
    call_typed(client, "diff_patch", json!({ "id": id }))
}

pub fn chat(client: &Client, id: &str, after: Option<&Cursor>, subagent: Option<&str>) -> Result<Chat> {
    call_typed(
        client,
        "chat",
        json!({ "id": id, "after": after, "subagent": subagent }),
    )
}

pub fn ai_info(client: &Client, id: &str) -> Result<AgentInfo> {
    call_typed(client, "ai_info", json!({ "id": id }))
}

pub fn spend_report(client: &Client, since: Option<&str>, saving: Option<bool>) -> Result<SpendReport> {
    call_typed(
        client,
        "spend_report",
        json!({ "since": since, "saving": saving }),
    )
}

pub fn usage(client: &Client) -> Result<Vec<Usage>> {
    call_typed(client, "usage", Value::Null)
}

pub fn price_table(client: &Client) -> Result<BTreeMap<String, Price>> {
    call_typed(client, "price_table", Value::Null)
}

pub fn list_bots(client: &Client) -> Result<Vec<Bot>> {
    call_typed(client, "list_bots", Value::Null)
}

pub fn list_messages(client: &Client) -> Result<Vec<Message>> {
    call_typed(client, "list_messages", Value::Null)
}
