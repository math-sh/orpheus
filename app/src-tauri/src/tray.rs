//! Ícone na barra: a corda da lira acende e o menu lista quem espera.

use std::collections::BTreeMap;
use std::sync::Mutex;

use orpheus_core::{AgentState, HubEvent};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::{AppHandle, Emitter, Manager};

const REST: &[u8] = include_bytes!("../icons/tray/rest.png");
const LIT: &[u8] = include_bytes!("../icons/tray/lit.png");

pub struct Tray {
    icon: TrayIcon,
    waiting: Mutex<BTreeMap<String, String>>,
}

fn menu(app: &AppHandle, waiting: &BTreeMap<String, String>) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::new(app)?;
    for (id, label) in waiting {
        menu.append(&MenuItem::with_id(
            app,
            format!("agent:{id}"),
            label,
            true,
            None::<&str>,
        )?)?;
    }
    if !waiting.is_empty() {
        menu.append(&PredefinedMenuItem::separator(app)?)?;
    }
    menu.append(&MenuItem::with_id(
        app,
        "show",
        "Abrir o Orpheus",
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(app, "quit", "Sair", true, None::<&str>)?)?;
    Ok(menu)
}

fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn build(app: &AppHandle) -> tauri::Result<TrayIcon> {
    TrayIconBuilder::new()
        .icon(Image::from_bytes(REST)?)
        .tooltip("Orpheus")
        .menu(&menu(app, &BTreeMap::new())?)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "quit" => app.exit(0),
            "show" => show(app),
            other => {
                if let Some(id) = other.strip_prefix("agent:") {
                    show(app);
                    let _ = app.emit("tray://open", id);
                }
            }
        })
        .build(app)
}

/// Sem suporte a bandeja no sistema o app continua normalmente. A biblioteca é
/// carregada em tempo de execução e entra em pânico quando falta.
pub fn create(app: &AppHandle) -> Option<Tray> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| build(app))) {
        Ok(Ok(icon)) => Some(Tray {
            icon,
            waiting: Mutex::default(),
        }),
        Ok(Err(e)) => {
            eprintln!("orpheus: sem ícone na bandeja: {e}");
            None
        }
        Err(_) => {
            eprintln!("orpheus: sem ícone na bandeja (biblioteca ausente)");
            None
        }
    }
}

impl Tray {
    pub fn update(&self, app: &AppHandle, event: &HubEvent) {
        let waiting = {
            let mut waiting = self.waiting.lock().unwrap();
            let before = waiting.clone();
            match event {
                HubEvent::Agent { agent } if agent.state == AgentState::NeedsYou => {
                    let who = agent.bot.as_deref().unwrap_or("agente");
                    waiting.insert(agent.id.clone(), format!("{who}: {}", agent.title));
                }
                HubEvent::Agent { agent } => {
                    waiting.remove(&agent.id);
                }
                HubEvent::Removed { id } => {
                    waiting.remove(id);
                }
                HubEvent::Message { .. } => {}
            }
            if *waiting == before {
                return;
            }
            waiting.clone()
        };
        let count = waiting.len();
        if let Ok(image) = Image::from_bytes(if count > 0 { LIT } else { REST }) {
            let _ = self.icon.set_icon(Some(image));
        }
        let _ = self.icon.set_title((count > 0).then(|| count.to_string()));
        let _ = self.icon.set_tooltip(Some(match count {
            0 => "Orpheus".to_string(),
            n => format!("Orpheus: sua vez ({n})"),
        }));
        if let Ok(menu) = menu(app, &waiting) {
            let _ = self.icon.set_menu(Some(menu));
        }
    }
}
