//! Bridge between the interface and the `Hub`. The commands are `async` so git and
//! disk don't freeze the window.

use std::sync::Arc;

use orpheus_core::bots::{Bot, BotSpec};
use orpheus_core::git_diff::FileStat;
use orpheus_core::merge::{MergePlan, Method};
use orpheus_core::messages::Message;
use orpheus_core::question::Answer;
use orpheus_core::{Agent, CreateAgent, Hub};
use tauri::State;
use tauri::ipc::{Channel, InvokeResponseBody};

type Reply<T> = Result<T, String>;
type Shared<'a> = State<'a, Arc<Hub>>;

fn text(e: anyhow::Error) -> String {
    format!("{e:#}")
}

#[tauri::command(async)]
pub fn list_projects(hub: Shared) -> Reply<Vec<String>> {
    hub.projects().map_err(text)
}

#[tauri::command(async)]
pub fn add_project(hub: Shared, path: String) -> Reply<String> {
    hub.add_project(&path).map_err(text)
}

#[tauri::command(async)]
pub fn list_agents(hub: Shared) -> Vec<Agent> {
    hub.agents()
}

#[tauri::command(async)]
pub fn create_agent(hub: Shared, request: CreateAgent) -> Reply<Agent> {
    hub.create_agent(request).map_err(text)
}

#[tauri::command(async)]
pub fn kill_agent(hub: Shared, id: String) {
    hub.kill_agent(&id)
}

#[tauri::command(async)]
pub fn archive_agent(hub: Shared, id: String, remove_worktree: bool, force: bool) -> Reply<()> {
    hub.archive_agent(&id, remove_worktree, force).map_err(text)
}

#[tauri::command(async)]
pub fn unarchive_agent(hub: Shared, id: String) -> Reply<()> {
    hub.unarchive_agent(&id).map_err(text)
}

#[tauri::command(async)]
pub fn uncommitted(hub: Shared, id: String) -> Reply<Vec<String>> {
    hub.uncommitted(&id).map_err(text)
}

#[tauri::command(async)]
pub fn answer(hub: Shared, id: String, answer: Answer) -> Reply<()> {
    hub.answer(&id, answer).map_err(text)
}

#[tauri::command(async)]
pub fn instruct(hub: Shared, id: String, message: String) -> Reply<()> {
    hub.instruct(&id, &message).map_err(text)
}

#[tauri::command(async)]
pub fn pause(hub: Shared, id: String) -> Reply<()> {
    hub.pause(&id).map_err(text)
}

#[tauri::command(async)]
pub fn merge_plan(hub: Shared, id: String) -> Reply<MergePlan> {
    hub.merge_plan(&id).map_err(text)
}

#[tauri::command(async)]
pub fn merge(hub: Shared, id: String, pr: Option<u64>, head: String, method: Method) -> Reply<()> {
    hub.merge(&id, pr, &head, method).map_err(text)
}

#[tauri::command(async)]
pub fn save_bot(hub: Shared, spec: BotSpec, create: bool) -> Reply<()> {
    hub.save_bot(&spec, create).map_err(text)
}

#[tauri::command(async)]
pub fn save_bot_doc(hub: Shared, name: String, file: String, content: String) -> Reply<()> {
    hub.save_bot_doc(&name, &file, &content).map_err(text)
}

#[tauri::command(async)]
pub fn remove_bot(hub: Shared, name: String) -> Reply<()> {
    hub.remove_bot(&name).map_err(text)
}

#[tauri::command(async)]
pub fn mark_seen(hub: Shared, id: String) {
    hub.mark_seen(&id)
}

#[tauri::command(async)]
pub fn pty_attach(hub: Shared, id: String, output: Channel<InvokeResponseBody>) -> Reply<()> {
    hub.attach(
        &id,
        Box::new(move |data| {
            let _ = output.send(InvokeResponseBody::Raw(data.to_vec()));
        }),
    )
    .map_err(text)
}

#[tauri::command(async)]
pub fn pty_detach(hub: Shared, id: String) {
    hub.detach(&id)
}

// Synchronous on purpose: keystrokes must arrive in the order they were sent.
#[tauri::command]
pub fn pty_input(hub: Shared, id: String, data: String) -> Reply<()> {
    hub.input(&id, &data).map_err(text)
}

#[tauri::command(async)]
pub fn pty_resize(hub: Shared, id: String, cols: u16, rows: u16) -> Reply<()> {
    hub.resize(&id, cols, rows).map_err(text)
}

#[tauri::command(async)]
pub fn diff_stats(hub: Shared, id: String) -> Reply<Vec<FileStat>> {
    hub.diff_stats(&id).map_err(text)
}

#[tauri::command(async)]
pub fn diff_patch(hub: Shared, id: String) -> Reply<String> {
    hub.diff_patch(&id).map_err(text)
}

#[tauri::command(async)]
pub fn list_bots(hub: Shared) -> Vec<Bot> {
    hub.bots()
}

#[tauri::command(async)]
pub fn list_messages(hub: Shared) -> Reply<Vec<Message>> {
    hub.messages().map_err(text)
}
