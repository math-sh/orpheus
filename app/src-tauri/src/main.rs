#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod tray;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use orpheus_core::launch::Programs;
use orpheus_core::{AgentState, Config, Hub, HubEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent};
use tauri_plugin_notification::NotificationExt;

fn main() {
    // The same executable is the CLI the agents call: `orpheus-app cli …`.
    let mut args: Vec<_> = std::env::args_os().collect();
    if args.get(1).is_some_and(|a| a == "cli") {
        args.remove(1);
        std::process::exit(orpheus_cli::run(args));
    }

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .invoke_handler(tauri::generate_handler![
            commands::list_projects,
            commands::add_project,
            commands::list_agents,
            commands::create_agent,
            commands::kill_agent,
            commands::archive_agent,
            commands::unarchive_agent,
            commands::uncommitted,
            commands::answer,
            commands::instruct,
            commands::pause,
            commands::merge_plan,
            commands::merge,
            commands::save_bot,
            commands::save_bot_doc,
            commands::remove_bot,
            commands::mark_seen,
            commands::pty_attach,
            commands::pty_detach,
            commands::pty_input,
            commands::pty_resize,
            commands::diff_stats,
            commands::diff_patch,
            commands::list_bots,
            commands::list_messages,
        ])
        .setup(|app| {
            let hub = Hub::start(config()?)?;
            let tray = tray::create(app.handle());
            forward_events(app.handle().clone(), &hub, tray);
            app.manage(hub);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to start Orpheus");

    app.run(|app, event| {
        if let RunEvent::Exit = event
            && let Some(hub) = app.try_state::<std::sync::Arc<Hub>>()
        {
            hub.shutdown();
        }
    });
}

/// `ORPHEUS_HOME` keeps everything inside a single folder, for tests.
fn config() -> anyhow::Result<Config> {
    let home = PathBuf::from(std::env::var("HOME")?);
    let (data_dir, root) = match std::env::var_os("ORPHEUS_HOME") {
        Some(dir) => (PathBuf::from(&dir).join("data"), PathBuf::from(dir)),
        None => (home.join(".local/share/orpheus"), home.join(".orpheus")),
    };
    let exe = std::env::current_exe()?.to_string_lossy().into_owned();
    Ok(Config {
        data_dir,
        bots_dir: root.join("bots"),
        worktrees_dir: root.join("worktrees"),
        cli_command: vec![exe, "cli".into()],
        programs: Programs::default(),
    })
}

fn forward_events(app: AppHandle, hub: &Hub, tray: Option<tray::Tray>) {
    let states = Mutex::new(HashMap::<String, AgentState>::new());
    hub.subscribe(move |event| {
        if let HubEvent::Agent { agent } = &event {
            let before = states.lock().unwrap().insert(agent.id.clone(), agent.state);
            if agent.state == AgentState::NeedsYou && before != Some(AgentState::NeedsYou) {
                let who = agent.bot.as_deref().unwrap_or("Agent");
                let _ = app
                    .notification()
                    .builder()
                    .title(format!("{who} needs you"))
                    .body(&agent.title)
                    .show();
            }
        }
        if let Some(tray) = &tray {
            tray.update(&app, &event);
        }
        let _ = app.emit("hub://event", &event);
    });
}
