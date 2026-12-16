pub mod board;
pub mod chat;
pub mod models;
pub mod panel;
pub mod shortcuts;
pub mod task;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;

use gpui::{AsyncApp, Context, SystemNotification, WeakEntity};
use orpheus_core::agent::{Agent, AgentState};
use orpheus_core::bots::Bot;
use orpheus_core::client::Client;
use orpheus_core::hub::HubEvent;
use orpheus_core::messages::Message;
use orpheus_core::models::{Catalog, Source};
use orpheus_core::settings::Settings;
use orpheus_core::usage::Usage;

use crate::daemon_client;
use crate::rpc;
use board::{DiffComment, longest_waiting, reduce_event};
use chat::ChatBox;
use models::Family;
use panel::{PanelTab, UiPrefs};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View {
    Board,
    Agent { id: String, initial_tab: Option<PanelTab> },
    Bots { bot: Option<String> },
    Office,
    Archive,
    Spend,
    Automations,
    Race { id: String },
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modal {
    NewTask,
    Palette,
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub id: u64,
    pub text: String,
    pub detail: Option<String>,
    pub error: bool,
}

pub struct AppModel {
    pub client: Client,
    pub data_dir: PathBuf,
    pub loaded: bool,
    pub agents: HashMap<String, Agent>,
    pub messages: Vec<Message>,
    pub usage: Vec<Usage>,
    pub projects: Vec<String>,
    pub bots: Vec<Bot>,
    pub settings: Settings,
    pub catalogs: HashMap<Family, Catalog>,
    pub asking_models: HashSet<Family>,
    pub reviews: HashMap<String, Vec<DiffComment>>,
    pub chats: HashMap<String, ChatBox>,
    pub view: View,
    pub modal: Option<Modal>,
    pub filter: Option<String>,
    pub toasts: Vec<Toast>,
    pub prefs: UiPrefs,
    pub collapsed_projects: HashSet<String>,
    next_toast: u64,
    last_states: HashMap<String, AgentState>,
}

impl AppModel {
    pub fn new(client: Client, data_dir: PathBuf, outdated: bool, cx: &mut Context<Self>) -> Self {
        let prefs = UiPrefs::load(&data_dir);
        let mut model = Self {
            client,
            data_dir,
            loaded: false,
            agents: HashMap::new(),
            messages: Vec::new(),
            usage: Vec::new(),
            projects: Vec::new(),
            bots: Vec::new(),
            settings: Settings::default(),
            catalogs: HashMap::new(),
            asking_models: HashSet::new(),
            reviews: HashMap::new(),
            chats: HashMap::new(),
            view: View::Board,
            modal: None,
            filter: None,
            toasts: Vec::new(),
            prefs,
            collapsed_projects: HashSet::new(),
            next_toast: 1,
            last_states: HashMap::new(),
        };
        if outdated {
            model.toast(
                "Orpheus was updated, but agents are still running on the previous version.",
                Some("Quit the old daemon when running agents finish, then reopen Orpheus.".into()),
                true,
                cx,
            );
        }
        if orpheus_core::platform::shell_missing() {
            model.toast(
                "Git for Windows was not found.",
                Some("Project commands and shell agents need Git Bash from https://gitforwindows.org/.".into()),
                true,
                cx,
            );
        }
        model.refresh(cx);
        model.start_event_loop(cx);
        model.start_clock_loop(cx);
        model
    }

    fn start_clock_loop(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                cx.background_executor().timer(Duration::from_secs(5)).await;
                let ok = this.update(cx, |_, cx| cx.notify());
                if ok.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn start_event_loop(&self, cx: &mut Context<Self>) {
        let client = self.client.clone();
        let data_dir = self.data_dir.clone();
        let (tx, rx) = std::sync::mpsc::channel::<Option<HubEvent>>();

        std::thread::spawn(move || {
            let mut active_client = client;
            loop {
                if let Ok(events) = active_client.events() {
                    for event in events {
                        if tx.send(Some(event)).is_err() {
                            return;
                        }
                    }
                }
                loop {
                    std::thread::sleep(Duration::from_secs(1));
                    if let Ok((next_client, _)) = daemon_client::connect(&data_dir) {
                        active_client = next_client;
                        if tx.send(None).is_err() {
                            return;
                        }
                        break;
                    }
                }
            }
        });

        let rx = std::sync::Arc::new(std::sync::Mutex::new(rx));
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                let rx_clone = rx.clone();
                let batch = cx
                    .background_executor()
                    .spawn(async move {
                        let guard = rx_clone.lock().unwrap();
                        let Ok(first) = guard.recv() else {
                            return None;
                        };
                        let mut items = vec![first];
                        while let Ok(more) = guard.try_recv() {
                            items.push(more);
                            if items.len() >= 64 {
                                break;
                            }
                        }
                        Some(items)
                    })
                    .await;

                let Some(items) = batch else {
                    break;
                };
                let ok = this.update(cx, |this, cx| {
                    for item in items {
                        match item {
                            Some(event) => this.apply_event(event, cx),
                            None => this.refresh(cx),
                        }
                    }
                });
                if ok.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn refresh(&self, cx: &mut Context<Self>) {
        let client = self.client.clone();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let agents = rpc::list_agents(&client)?;
                    let messages = rpc::list_messages(&client)?;
                    let projects = rpc::list_projects(&client)?;
                    let bots = rpc::list_bots(&client)?;
                    let settings = rpc::get_settings(&client)?;
                    let usage = rpc::usage(&client).unwrap_or_default();
                    Ok::<_, anyhow::Error>((agents, messages, projects, bots, settings, usage))
                })
                .await;

            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok((agents, messages, projects, bots, settings, usage)) => {
                        this.last_states.clear();
                        for a in &agents {
                            this.last_states.insert(a.id.clone(), a.state);
                        }
                        this.agents = agents.into_iter().map(|a| (a.id.clone(), a)).collect();
                        this.messages = messages;
                        this.projects = projects;
                        this.bots = bots;
                        this.settings = settings;
                        this.usage = usage;
                        this.loaded = true;
                        cx.notify();
                    }
                    Err(e) => {
                        this.fail("Orpheus did not load", e, cx);
                    }
                }
            });
        })
        .detach();
    }

    pub fn apply_event(&mut self, event: HubEvent, cx: &mut Context<Self>) {
        match &event {
            HubEvent::Settings { settings } => {
                self.settings = (**settings).clone();
            }
            HubEvent::Agent { agent } => {
                let prev = self.last_states.insert(agent.id.clone(), agent.state);
                if prev != Some(agent.state) {
                    let what = match agent.state {
                        AgentState::NeedsYou if self.settings.notifications.needs_you => Some("needs you"),
                        AgentState::Done if self.settings.notifications.done => Some("is done"),
                        _ => None,
                    };
                    if let Some(what) = what {
                        let who = agent.bot.as_deref().unwrap_or("Agent");
                        cx.show_system_notification(SystemNotification {
                            tag: format!("orpheus-{}", agent.id).into(),
                            title: format!("{who} {what}").into(),
                            body: agent.title.clone().into(),
                            actions: Vec::new(),
                        });
                    }
                }
                reduce_event(&mut self.agents, &mut self.messages, &mut self.usage, event);
            }
            _ => {
                reduce_event(&mut self.agents, &mut self.messages, &mut self.usage, event);
            }
        }
        cx.notify();
    }

    pub fn open(&mut self, view: View, cx: &mut Context<Self>) {
        if let View::Agent { id: current_id, .. } = &self.view {
            let same = matches!(&view, View::Agent { id, .. } if id == current_id);
            if !same {
                let client = self.client.clone();
                let id = current_id.clone();
                cx.background_executor()
                    .spawn(async move {
                        let _ = rpc::mark_seen(&client, &id);
                    })
                    .detach();
            }
        }
        self.view = view;
        self.modal = None;
        cx.notify();
    }

    pub fn jump_oldest(&mut self, cx: &mut Context<Self>) {
        let all: Vec<&Agent> = self.agents.values().collect();
        if let Some(next) = longest_waiting(&all) {
            let id = next.id.clone();
            self.open(View::Agent { id, initial_tab: None }, cx);
        } else {
            self.toast("Nobody is waiting for you right now.", None, false, cx);
        }
    }

    pub fn resume_agent(&mut self, id: String, cx: &mut Context<Self>) {
        let client = self.client.clone();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { rpc::resume_agent(&client, &id) })
                .await;
            let _ = this.update(cx, |this, cx| match res {
                Ok(agent) => this.apply_event(HubEvent::Agent { agent: Box::new(agent) }, cx),
                Err(e) => this.fail("Could not resume the agent", e, cx),
            });
        })
        .detach();
    }

    pub fn load_models(&mut self, family: Family, refresh: bool, cx: &mut Context<Self>) {
        if self.asking_models.contains(&family)
            || (!refresh && self.catalogs.get(&family).is_some_and(|c| c.source == Source::Cli))
        {
            return;
        }
        self.asking_models.insert(family);
        if refresh {
            self.catalogs.remove(&family);
            cx.notify();
        }
        let client = self.client.clone();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let cat = cx
                .background_executor()
                .spawn(async move {
                    rpc::list_models(&client, family.as_kind(), refresh).unwrap_or_else(|e| Catalog {
                        models: Vec::new(),
                        default_efforts: Vec::new(),
                        source: Source::Missing,
                        problem: Some(format!("{e:#}")),
                    })
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.asking_models.remove(&family);
                this.catalogs.insert(family, cat);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn comment(&mut self, agent_id: &str, comment: DiffComment, cx: &mut Context<Self>) {
        let list = self.reviews.entry(agent_id.to_string()).or_default();
        list.retain(|c| !c.same_line(&comment.path, comment.line, comment.removed));
        if !comment.text.trim().is_empty() {
            list.push(comment);
        }
        cx.notify();
    }

    pub fn edit_chat(&mut self, agent_id: &str, edit: impl FnOnce(&mut ChatBox), cx: &mut Context<Self>) {
        let box_state = self.chats.entry(agent_id.to_string()).or_default();
        edit(box_state);
        cx.notify();
    }

    pub fn reload_bots(&self, cx: &mut Context<Self>) {
        let client = self.client.clone();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { rpc::list_bots(&client) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Ok(bots) = res {
                    this.bots = bots;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn reload_projects(&self, cx: &mut Context<Self>) {
        let client = self.client.clone();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { rpc::list_projects(&client) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Ok(projects) = res {
                    this.projects = projects;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn toast(
        &mut self,
        text: impl Into<String>,
        detail: Option<String>,
        error: bool,
        cx: &mut Context<Self>,
    ) {
        let id = self.next_toast;
        self.next_toast += 1;
        self.toasts.retain(|t| t.error);
        self.toasts.push(Toast {
            id,
            text: text.into(),
            detail,
            error,
        });
        cx.notify();
        if !error {
            cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                cx.background_executor().timer(Duration::from_secs(6)).await;
                let _ = this.update(cx, |this, cx| this.dismiss(id, cx));
            })
            .detach();
        }
    }

    pub fn dismiss(&mut self, id: u64, cx: &mut Context<Self>) {
        self.toasts.retain(|t| t.id != id);
        cx.notify();
    }

    pub fn fail(&mut self, title: impl Into<String>, err: impl std::fmt::Display, cx: &mut Context<Self>) {
        self.toast(title, Some(format!("{err:#}")), true, cx);
    }
}
