//! Claude transcript ChatView matching `app/src/views/ChatView.tsx`.

use std::collections::HashSet;
use std::time::Duration;

use gpui::{
    AnyElement, AsyncApp, Context, Entity, ExternalPaths, FontWeight, SharedString, Window, div,
    img, prelude::*, px,
};
use orpheus_core::agent::{Agent, AgentState};
use orpheus_core::chat::{Cursor, Subagent};

use crate::rpc;
use crate::state::AppModel;
use crate::state::board::{base_name, can_resume, limit_note, now_ms};
use crate::state::chat::{
    ChatItem, PendingMessage, append_entries, composed, duration_mmss, relative_path, settle,
    user_count, verb,
};
use crate::theme;
use crate::ui::primitives::{BtnKind, btn, dot};
use crate::ui::text_input::TextField;

type WindowAction = Box<dyn Fn(&mut Window, &mut gpui::App)>;

pub struct ChatView {
    pub agent_id: String,
    model: Entity<AppModel>,
    items: Vec<ChatItem>,
    subagents: Vec<Subagent>,
    cursor: Option<Cursor>,
    loaded: bool,
    error: Option<String>,
    open_subagent: Option<(Subagent, String)>,
    sub_items: Vec<ChatItem>,
    expanded_tools: HashSet<String>,
    sending: bool,
    pub composer: Entity<TextField>,
    on_terminal: WindowAction,
}

impl ChatView {
    pub fn new(
        agent_id: String,
        model: Entity<AppModel>,
        on_terminal: impl Fn(&mut Window, &mut gpui::App) + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        let m_draft = model.clone();
        let aid_draft = agent_id.clone();
        let initial_draft = model
            .read(cx)
            .chats
            .get(&agent_id)
            .map(|b| b.draft.clone())
            .unwrap_or_default();

        let self_weak = cx.entity().downgrade();
        let composer = cx.new(|cx| {
            let sw = self_weak.clone();
            TextField::new("Send a message… (Enter to send, Shift+Enter for newline)", cx)
                .multiline(true)
                .submit_on_enter(true)
                .borderless(true)
                .min_height(36.0)
                .max_height(160.0)
                .with_text(initial_draft)
                .on_change(move |text, _, cx| {
                    m_draft.update(cx, |m, cx| {
                        m.edit_chat(&aid_draft, |b| b.draft = text.to_string(), cx);
                    });
                })
                .on_submit(move |_, _, cx| {
                    let _ = sw.update(cx, |this, cx| this.send(cx));
                })
        });

        let mut view = Self {
            agent_id,
            model,
            items: Vec::new(),
            subagents: Vec::new(),
            cursor: None,
            loaded: false,
            error: None,
            open_subagent: None,
            sub_items: Vec::new(),
            expanded_tools: HashSet::new(),
            sending: false,
            composer,
            on_terminal: Box::new(on_terminal),
        };
        view.poll_once(cx);
        view.start_polling(cx);
        view
    }

    fn start_polling(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(1200))
                    .await;
                let keep = this.update(cx, |this, cx| {
                    let exited = this
                        .model
                        .read(cx)
                        .agents
                        .get(&this.agent_id)
                        .is_some_and(|a| a.state == AgentState::Exited);
                    if !exited || !this.loaded {
                        this.poll_once(cx);
                    }
                });
                if keep.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn poll_once(&mut self, cx: &mut Context<Self>) {
        let client = self.model.read(cx).client.clone();
        let id = self.agent_id.clone();
        let after = self.cursor.clone();
        let sub = self.open_subagent.as_ref().map(|(s, _)| s.agent.clone());

        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { rpc::chat(&client, &id, after.as_ref(), sub.as_deref()) })
                .await;
            let _ = this.update(cx, |this, cx| match res {
                Ok(chat) => {
                    this.error = None;
                    this.loaded = true;
                    if chat.reset {
                        if this.open_subagent.is_some() {
                            this.sub_items.clear();
                        } else {
                            this.items.clear();
                            let aid = this.agent_id.clone();
                            this.model.update(cx, |m, cx| {
                                m.edit_chat(&aid, |b| b.pending.clear(), cx);
                            });
                        }
                    }
                    if this.open_subagent.is_some() {
                        append_entries(&mut this.sub_items, chat.entries);
                    } else {
                        append_entries(&mut this.items, chat.entries);
                        this.subagents = chat.subagents;
                        let aid = this.agent_id.clone();
                        let items_snapshot = this.items.clone();
                        this.model.update(cx, |m, cx| {
                            m.edit_chat(
                                &aid,
                                |b| {
                                    b.pending = settle(&b.pending, &items_snapshot);
                                },
                                cx,
                            );
                        });
                    }
                    this.cursor = chat.cursor;
                    cx.notify();
                }
                Err(e) => {
                    this.error = Some(format!("{e:#}"));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn send(&mut self, cx: &mut Context<Self>) {
        let st = self.model.read(cx);
        let Some(agent) = st.agents.get(&self.agent_id) else {
            return;
        };
        let box_state = st.chats.get(&self.agent_id).cloned().unwrap_or_default();
        let msg = composed(&box_state.draft, &box_state.files);
        let exited = agent.state == AgentState::Exited;
        let blocked = !exited
            && agent.question.is_none()
            && (agent.state == AgentState::NeedsYou || agent.setup.is_some());
        if msg.is_empty()
            || self.sending
            || !self.loaded
            || blocked
            || agent.state == AgentState::Starting
            || (exited && !can_resume(agent))
        {
            return;
        }
        let answering = agent.question.is_some();
        let after = user_count(&self.items);
        let client = st.client.clone();
        let id = self.agent_id.clone();
        let sent_draft = box_state.draft.clone();
        let sent_files = box_state.files.clone();
        let msg_send = msg.clone();

        self.sending = true;
        cx.notify();

        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { rpc::instruct(&client, &id, &msg_send) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.sending = false;
                match res {
                    Ok(()) => {
                        let aid = this.agent_id.clone();
                        this.composer.update(cx, |tf, cx| {
                            if tf.text() == sent_draft {
                                tf.set_text("", cx);
                            }
                        });
                        this.model.update(cx, |m, cx| {
                            m.edit_chat(
                                &aid,
                                |b| {
                                    if b.draft == sent_draft {
                                        b.draft.clear();
                                    }
                                    b.files.retain(|f| !sent_files.contains(f));
                                    if !answering {
                                        b.pending.push(PendingMessage {
                                            text: msg,
                                            after,
                                        });
                                    }
                                },
                                cx,
                            );
                        });
                    }
                    Err(e) => {
                        this.model.update(cx, |m, cx| {
                            m.fail("The message was not sent", e, cx);
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn attach_files(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Attach files".into()),
        });
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let Some(files) = rx.await.ok().and_then(Result::ok).flatten() else {
                return;
            };
            let list: Vec<String> = files
                .into_iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect();
            let _ = this.update(cx, |this, cx| {
                let aid = this.agent_id.clone();
                this.model.update(cx, |m, cx| {
                    m.edit_chat(
                        &aid,
                        |b| {
                            for p in list {
                                if !b.files.contains(&p) {
                                    b.files.push(p);
                                }
                            }
                        },
                        cx,
                    );
                });
            });
        })
        .detach();
    }
}

impl Render for ChatView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let st = self.model.read(cx);
        let Some(agent) = st.agents.get(&self.agent_id).cloned() else {
            return div().into_any_element();
        };
        let box_state = st.chats.get(&self.agent_id).cloned().unwrap_or_default();
        let now = now_ms();
        let limit = limit_note(&agent, &st.usage, now);
        let who = agent.bot.clone().unwrap_or_else(|| "Claude".into());
        let exited = agent.state == AgentState::Exited;
        let working = agent.state == AgentState::Working;
        let mono = theme::font_mono(cx);

        let displayed_items = if self.open_subagent.is_some() {
            &self.sub_items
        } else {
            &self.items
        };
        let tail_start = displayed_items.len().saturating_sub(200);
        let shown_items = &displayed_items[tail_start..];

        let running_tool = working
            .then(|| {
                self.items.iter().rev().find_map(|i| match i {
                    ChatItem::Tool {
                        name,
                        summary,
                        result: None,
                        ..
                    } => Some(format!("{} {}", verb(name), summary)),
                    _ => None,
                })
            })
            .flatten();

        div()
            .flex_1()
            .min_h(px(0.0))
            .bg(theme::sunken())
            .flex()
            .flex_col()
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                if this.open_subagent.is_some() {
                    return;
                }
                let list: Vec<String> = paths
                    .paths()
                    .iter()
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect();
                let aid = this.agent_id.clone();
                this.model.update(cx, |m, cx| {
                    m.edit_chat(
                        &aid,
                        |b| {
                            for p in list {
                                if !b.files.contains(&p) {
                                    b.files.push(p);
                                }
                            }
                        },
                        cx,
                    );
                });
            }))
            // Subagent back bar
            .when_some(self.open_subagent.clone(), |d, (sub, desc)| {
                d.child(
                    div()
                        .h(px(40.0))
                        .px(px(16.0))
                        .border_b_1()
                        .border_color(theme::line())
                        .bg(theme::s1())
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            btn("chat-sub-back", BtnKind::Default, true)
                                .child("← Back")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_subagent = None;
                                    this.sub_items.clear();
                                    this.cursor = None;
                                    this.poll_once(cx);
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .font_weight(FontWeight::MEDIUM)
                                .child(desc),
                        )
                        .child(
                            div()
                                .font_family(mono.clone())
                                .text_size(px(12.0))
                                .text_color(theme::faint())
                                .child(format!(
                                    "{} tools · {}",
                                    sub.tools,
                                    duration_mmss(sub.seconds)
                                )),
                        ),
                )
            })
            // Transcript scroll area
            .child(
                div()
                    .id("chat-scroll")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .when_some(self.error.clone(), |d, err| {
                        d.child(
                            div()
                                .p(px(14.0))
                                .rounded(px(10.0))
                                .bg(theme::s2())
                                .border_1()
                                .border_color(theme::line())
                                .flex()
                                .flex_col()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_color(theme::del())
                                        .child("Could not read the conversation."),
                                )
                                .child(
                                    div()
                                        .font_family(mono.clone())
                                        .text_size(px(12.0))
                                        .text_color(theme::faint())
                                        .child(err),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .gap(px(8.0))
                                        .child(
                                            btn("chat-retry", BtnKind::Default, true)
                                                .child("Retry")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.poll_once(cx);
                                                })),
                                        )
                                        .child(
                                            btn("chat-open-term", BtnKind::Default, true)
                                                .child("Open Terminal")
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    (this.on_terminal)(window, cx);
                                                })),
                                        ),
                                ),
                        )
                    })
                    .when(
                        self.loaded
                            && self.error.is_none()
                            && shown_items.is_empty()
                            && box_state.pending.is_empty(),
                        |d| {
                            d.child(
                                div()
                                    .py(px(40.0))
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .gap(px(10.0))
                                    .child(img("sprites/filo.svg").w(px(46.0)).h(px(42.0)))
                                    .child(
                                        div()
                                            .text_color(theme::faint())
                                            .child("Waiting for the conversation to start…"),
                                    ),
                            )
                        },
                    )
                    .children(shown_items.iter().enumerate().map(|(idx, item)| {
                        self.render_item(item, idx, &agent, cx)
                    }))
                    .children(box_state.pending.iter().enumerate().map(|(pi, p)| {
                        div()
                            .id(("pending", pi))
                            .self_end()
                            .max_w(px(640.0))
                            .px(px(14.0))
                            .py(px(10.0))
                            .rounded(px(12.0))
                            .bg(theme::s2())
                            .border_1()
                            .border_color(theme::line())
                            .text_color(theme::muted())
                            .child(p.text.clone())
                    }))
                    .when(working, |d| {
                        d.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(8.0))
                                .text_size(px(12.0))
                                .text_color(theme::faint())
                                .child(dot(crate::state::board::ColumnId::Working))
                                .child(
                                    running_tool
                                        .unwrap_or_else(|| format!("{who} is working…")),
                                ),
                        )
                    })
                    .when_some(limit, |d, note| {
                        d.child(
                            div()
                                .text_size(px(12.0))
                                .text_color(theme::turn())
                                .child(note),
                        )
                    }),
            )
            // Composer footer (hidden while inspecting a subagent)
            .when(self.open_subagent.is_none(), |d| {
                d.child(
                    div()
                        .p(px(12.0))
                        .border_t_1()
                        .border_color(theme::line())
                        .bg(theme::s1())
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .when(!box_state.files.is_empty(), |d| {
                            d.child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap(px(6.0))
                                    .children(box_state.files.iter().enumerate().map(|(fi, f)| {
                                        let f_rm = f.clone();
                                        let aid = self.agent_id.clone();
                                        let m_rm = self.model.clone();
                                        btn(("chat-file", fi), BtnKind::Default, true)
                                            .child(base_name(f).to_string())
                                            .child("×")
                                            .on_click(move |_, _, cx| {
                                                m_rm.update(cx, |m, cx| {
                                                    m.edit_chat(
                                                        &aid,
                                                        |b| b.files.retain(|x| x != &f_rm),
                                                        cx,
                                                    );
                                                });
                                            })
                                    })),
                            )
                        })
                        .child(
                            div()
                                .px(px(12.0))
                                .py(px(8.0))
                                .rounded(px(10.0))
                                .bg(theme::s2())
                                .border_1()
                                .border_color(theme::line())
                                .flex()
                                .flex_row()
                                .items_end()
                                .gap(px(8.0))
                                .child(
                                    btn("chat-attach", BtnKind::Ghost, true)
                                        .child("+")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.attach_files(cx);
                                        })),
                                )
                                .child(div().flex_1().min_w(px(0.0)).child(self.composer.clone()))
                                .when(working, |d| {
                                    let m_pause = self.model.clone();
                                    let aid_p = self.agent_id.clone();
                                    d.child(
                                        btn("chat-pause", BtnKind::Default, true)
                                            .child("Pause")
                                            .on_click(move |_, _, cx| {
                                                let client = m_pause.read(cx).client.clone();
                                                let aid = aid_p.clone();
                                                cx.background_executor()
                                                    .spawn(async move {
                                                        let _ = rpc::pause(&client, &aid);
                                                    })
                                                    .detach();
                                            }),
                                    )
                                })
                                .when(exited && can_resume(&agent), |d| {
                                    let m_res = self.model.clone();
                                    let aid_r = self.agent_id.clone();
                                    d.child(
                                        btn("chat-resume", BtnKind::White, true)
                                            .child("Resume")
                                            .on_click(move |_, _, cx| {
                                                m_res.update(cx, |m, cx| {
                                                    m.resume_agent(aid_r.clone(), cx);
                                                });
                                            }),
                                    )
                                })
                                .when(!exited, |d| {
                                    d.child(
                                        btn("chat-send", BtnKind::White, true)
                                            .child(if self.sending { "Sending…" } else { "Send" })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.send(cx);
                                            })),
                                    )
                                }),
                        ),
                )
            })
            .into_any_element()
    }
}

impl ChatView {
    fn render_item(
        &self,
        item: &ChatItem,
        idx: usize,
        agent: &Agent,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mono = theme::font_mono(cx);
        match item {
            ChatItem::User { text, .. } => div()
                .self_end()
                .max_w(px(640.0))
                .px(px(14.0))
                .py(px(10.0))
                .rounded(px(12.0))
                .bg(theme::s2())
                .border_1()
                .border_color(theme::line())
                .text_color(theme::text())
                .child(text.clone())
                .into_any_element(),

            ChatItem::Agent { text, .. } => render_prose(text, &mono),

            ChatItem::Tool {
                id,
                name,
                summary,
                file,
                result,
            } => {
                let open = self.expanded_tools.contains(id);
                let tid = id.clone();
                let title = if let Some(f) = file {
                    format!("{} {}", verb(name), relative_path(f, &agent.cwd))
                } else {
                    format!("{} {}", verb(name), summary)
                };
                let ok_color = match result {
                    Some(r) if !r.ok => theme::del(),
                    Some(_) => theme::done(),
                    None => theme::faint(),
                };
                let note = result.as_ref().and_then(|r| r.note.clone());
                let diff_badge = result
                    .as_ref()
                    .filter(|r| r.added > 0 || r.removed > 0)
                    .map(|r| (r.added, r.removed));
                let has_output = result.as_ref().is_some_and(|r| !r.output.is_empty());

                div()
                    .rounded(px(8.0))
                    .bg(theme::s1())
                    .border_1()
                    .border_color(theme::line())
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .id(("ctool", idx))
                            .px(px(10.0))
                            .py(px(7.0))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.0))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.expanded_tools.remove(&tid) {
                                    this.expanded_tools.insert(tid.clone());
                                }
                                cx.notify();
                            }))
                            .child(div().size(px(6.0)).rounded_full().bg(ok_color).flex_none())
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .font_family(mono.clone())
                                    .text_size(px(12.0))
                                    .text_color(theme::code())
                                    .child(title),
                            )
                            .when_some(diff_badge, |d, (add, rem)| {
                                d.child(
                                    div()
                                        .font_family(mono.clone())
                                        .text_size(px(11.0))
                                        .flex()
                                        .flex_row()
                                        .gap(px(4.0))
                                        .child(div().text_color(theme::done()).child(format!("+{add}")))
                                        .child(div().text_color(theme::del()).child(format!("−{rem}"))),
                                )
                            })
                            .when_some(note, |d, n| {
                                d.child(
                                    div()
                                        .font_family(mono.clone())
                                        .text_size(px(11.0))
                                        .text_color(theme::faint())
                                        .child(n),
                                )
                            })
                            .when(has_output, |d| {
                                d.child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(theme::faint())
                                        .child(if open { "▾" } else { "▸" }),
                                )
                            }),
                    )
                    .when(open && has_output, |d| {
                        let out = result.as_ref().map(|r| r.output.clone()).unwrap_or_default();
                        d.child(
                            div()
                                .p(px(10.0))
                                .border_t_1()
                                .border_color(theme::line())
                                .bg(theme::sunken())
                                .font_family(mono.clone())
                                .text_size(px(12.0))
                                .text_color(theme::muted())
                                .max_h(px(260.0))
                                .overflow_hidden()
                                .child(out),
                        )
                    })
                    .into_any_element()
            }

            ChatItem::Subagent {
                id, description, ..
            } => {
                let sub = self.subagents.iter().find(|s| s.id == *id).cloned();
                let desc = description.clone();
                let meta = sub.as_ref().map_or_else(
                    || "subagent".into(),
                    |s| {
                        format!(
                            "{} · {} tools · {}",
                            if s.finished { "done" } else { "running" },
                            s.tools,
                            duration_mmss(s.seconds)
                        )
                    },
                );
                div()
                    .id(("csub", idx))
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(8.0))
                    .bg(theme::s1())
                    .border_1()
                    .border_color(theme::line())
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.0))
                    .cursor_pointer()
                    .hover(|s| s.border_color(theme::line2()))
                    .when_some(sub, |d, s| {
                        let desc2 = desc.clone();
                        d.on_click(cx.listener(move |this, _, _, cx| {
                            this.open_subagent = Some((s.clone(), desc2.clone()));
                            this.sub_items.clear();
                            this.cursor = None;
                            this.poll_once(cx);
                            cx.notify();
                        }))
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(13.0))
                            .text_color(theme::text())
                            .child(description.clone()),
                    )
                    .child(
                        div()
                            .font_family(mono)
                            .text_size(px(12.0))
                            .text_color(theme::faint())
                            .child(meta),
                    )
                    .into_any_element()
            }
        }
    }
}

/// Lightweight structured Markdown block renderer for assistant prose.
pub fn render_prose(text: &str, mono: &SharedString) -> AnyElement {
    let mut blocks: Vec<AnyElement> = Vec::new();
    let mut in_code = false;
    let mut code_buf = String::new();
    let mut para_buf = String::new();

    let flush_para = |buf: &mut String, blocks: &mut Vec<AnyElement>| {
        let trimmed = buf.trim();
        if !trimmed.is_empty() {
            blocks.push(
                div()
                    .text_size(px(14.0))
                    .line_height(px(21.0))
                    .text_color(theme::text())
                    .child(trimmed.to_string())
                    .into_any_element(),
            );
        }
        buf.clear();
    };

    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            if in_code {
                blocks.push(
                    div()
                        .p(px(12.0))
                        .rounded(px(8.0))
                        .bg(theme::s1())
                        .border_1()
                        .border_color(theme::line())
                        .font_family(mono.clone())
                        .text_size(px(12.0))
                        .line_height(px(18.0))
                        .text_color(theme::code())
                        .child(code_buf.trim_end().to_string())
                        .into_any_element(),
                );
                code_buf.clear();
                in_code = false;
            } else {
                flush_para(&mut para_buf, &mut blocks);
                in_code = true;
            }
            continue;
        }
        if in_code {
            code_buf.push_str(line);
            code_buf.push('\n');
        } else if line.trim().is_empty() {
            flush_para(&mut para_buf, &mut blocks);
        } else if let Some(heading) = line.strip_prefix("### ") {
            flush_para(&mut para_buf, &mut blocks);
            blocks.push(
                div()
                    .text_size(px(15.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::text())
                    .child(heading.to_string())
                    .into_any_element(),
            );
        } else if let Some(heading) = line.strip_prefix("## ").or_else(|| line.strip_prefix("# ")) {
            flush_para(&mut para_buf, &mut blocks);
            blocks.push(
                div()
                    .text_size(px(16.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::text())
                    .child(heading.to_string())
                    .into_any_element(),
            );
        } else {
            if !para_buf.is_empty() {
                para_buf.push('\n');
            }
            para_buf.push_str(line);
        }
    }
    if in_code && !code_buf.is_empty() {
        blocks.push(
            div()
                .p(px(12.0))
                .rounded(px(8.0))
                .bg(theme::s1())
                .border_1()
                .border_color(theme::line())
                .font_family(mono.clone())
                .text_size(px(12.0))
                .text_color(theme::code())
                .child(code_buf.trim_end().to_string())
                .into_any_element(),
        );
    }
    flush_para(&mut para_buf, &mut blocks);

    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .children(blocks)
        .into_any_element()
}
