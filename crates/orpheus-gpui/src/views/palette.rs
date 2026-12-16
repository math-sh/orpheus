//! Command palette modal (`Ctrl+K`) matching `app/src/views/Palette.tsx`.

use gpui::{AnyElement, Context, Entity, KeyDownEvent, Window, div, prelude::*, px};
use orpheus_core::agent::Agent;

use crate::state::board::{ColumnId, base_name, column_of, search_agents};
use crate::state::shortcuts::{Action, combo_for};
use crate::state::{AppModel, Modal, View};
use crate::theme;
use crate::ui::dialog::dialog_scrim;
use crate::ui::primitives::{dot, kbd};
use crate::ui::text_input::TextField;

enum PaletteKind {
    Agent(String, ColumnId),
    NewTask,
    JumpOldest,
    Board,
    Bots,
}

struct PaletteItem {
    group: &'static str,
    label: String,
    hint: String,
    kind: PaletteKind,
}

pub struct PaletteModal {
    model: Entity<AppModel>,
    input: Entity<TextField>,
    index: usize,
}

impl PaletteModal {
    pub fn new(model: Entity<AppModel>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let m_esc = model.clone();
        let input = cx.new(|cx| {
            TextField::new("Search agent, project or action…", cx)
                .borderless(true)
                .text_size(16.0)
                .submit_on_enter(false)
                .on_escape(move |_, cx| {
                    m_esc.update(cx, |m, cx| {
                        m.modal = None;
                        cx.notify();
                    });
                })
        });
        TextField::focus_entity(&input, window, cx);
        let input_sub = input.clone();
        cx.observe(&input_sub, |this, _, cx| {
            this.index = 0;
            cx.notify();
        })
        .detach();

        Self {
            model,
            input,
            index: 0,
        }
    }

    fn items(&self, cx: &gpui::App) -> Vec<PaletteItem> {
        let query = self.input.read(cx).text().to_string();
        let q = query.trim().to_lowercase();
        let st = self.model.read(cx);
        let agents: Vec<&Agent> = st.agents.values().collect();
        let mut out = Vec::new();

        for a in search_agents(&agents, &query).into_iter().take(8) {
            let who = a
                .bot
                .as_deref()
                .unwrap_or_else(|| crate::state::board::kind_slug(a.kind));
            out.push(PaletteItem {
                group: "Agents",
                label: if a.title.is_empty() {
                    "untitled".into()
                } else {
                    a.title.clone()
                },
                hint: format!("{who} · {}", base_name(&a.project)),
                kind: PaletteKind::Agent(a.id.clone(), column_of(a.state)),
            });
        }

        let actions = [
            (
                "New task",
                combo_for(Action::NewTask, &st.settings.shortcuts),
                PaletteKind::NewTask,
            ),
            (
                "Answer the oldest",
                combo_for(Action::Jump, &st.settings.shortcuts),
                PaletteKind::JumpOldest,
            ),
            ("Go to the board", String::new(), PaletteKind::Board),
            ("Open bots", String::new(), PaletteKind::Bots),
        ];
        for (label, hint, kind) in actions {
            if label.to_lowercase().contains(&q) {
                out.push(PaletteItem {
                    group: "Actions",
                    label: label.into(),
                    hint,
                    kind,
                });
            }
        }
        out
    }

    fn run_item(&mut self, item: &PaletteItem, cx: &mut Context<Self>) {
        match &item.kind {
            PaletteKind::Agent(id, _) => {
                let id = id.clone();
                self.model.update(cx, |m, cx| {
                    m.open(
                        View::Agent {
                            id,
                            initial_tab: None,
                        },
                        cx,
                    );
                });
            }
            PaletteKind::NewTask => {
                self.model.update(cx, |m, cx| {
                    m.modal = Some(Modal::NewTask);
                    cx.notify();
                });
            }
            PaletteKind::JumpOldest => {
                self.model.update(cx, |m, cx| {
                    m.modal = None;
                    m.jump_oldest(cx);
                });
            }
            PaletteKind::Board => {
                self.model.update(cx, |m, cx| m.open(View::Board, cx));
            }
            PaletteKind::Bots => {
                self.model
                    .update(cx, |m, cx| m.open(View::Bots { bot: None }, cx));
            }
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let items = self.items(cx);
        match event.keystroke.key.as_str() {
            "down" if !items.is_empty() => {
                self.index = (self.index + 1).min(items.len() - 1);
                cx.notify();
                cx.stop_propagation();
            }
            "up" if !items.is_empty() => {
                self.index = self.index.saturating_sub(1);
                cx.notify();
                cx.stop_propagation();
            }
            "enter" => {
                if let Some(item) = items.get(self.index.min(items.len().saturating_sub(1))) {
                    let kind_copy = match &item.kind {
                        PaletteKind::Agent(id, c) => PaletteKind::Agent(id.clone(), *c),
                        PaletteKind::NewTask => PaletteKind::NewTask,
                        PaletteKind::JumpOldest => PaletteKind::JumpOldest,
                        PaletteKind::Board => PaletteKind::Board,
                        PaletteKind::Bots => PaletteKind::Bots,
                    };
                    let tmp = PaletteItem {
                        group: item.group,
                        label: item.label.clone(),
                        hint: item.hint.clone(),
                        kind: kind_copy,
                    };
                    self.run_item(&tmp, cx);
                }
                cx.stop_propagation();
            }
            "escape" => {
                self.model.update(cx, |m, cx| {
                    m.modal = None;
                    cx.notify();
                });
                cx.stop_propagation();
            }
            _ => {}
        }
    }
}

impl Render for PaletteModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items = self.items(cx);
        let selected = if items.is_empty() {
            0
        } else {
            self.index.min(items.len() - 1)
        };
        let query = self.input.read(cx).text().to_string();
        let mono = theme::font_mono(cx);
        let m_close = self.model.clone();

        let body: AnyElement = div()
            .flex()
            .flex_col()
            .on_key_down(cx.listener(Self::on_key_down))
            .child(
                div()
                    .h(px(56.0))
                    .px(px(16.0))
                    .border_b_1()
                    .border_color(theme::line())
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(12.0))
                    .child(div().text_color(theme::faint()).child("⌕"))
                    .child(div().flex_1().min_w(px(0.0)).child(self.input.clone()))
                    .child(kbd("Esc", false)),
            )
            .child(
                div()
                    .id("palette-list")
                    .p(px(8.0))
                    .max_h(px(420.0))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .when(items.is_empty(), |d| {
                        d.child(
                            div()
                                .px(px(14.0))
                                .py(px(16.0))
                                .text_color(theme::muted())
                                .child(format!("Nothing found for \"{query}\".")),
                        )
                    })
                    .children(items.iter().enumerate().map(|(i, item)| {
                        let show_group = i == 0 || items[i - 1].group != item.group;
                        let is_on = i == selected;
                        let kind = match &item.kind {
                            PaletteKind::Agent(id, c) => PaletteKind::Agent(id.clone(), *c),
                            PaletteKind::NewTask => PaletteKind::NewTask,
                            PaletteKind::JumpOldest => PaletteKind::JumpOldest,
                            PaletteKind::Board => PaletteKind::Board,
                            PaletteKind::Bots => PaletteKind::Bots,
                        };
                        let label = item.label.clone();
                        let hint = item.hint.clone();
                        let group = item.group;

                        div()
                            .flex()
                            .flex_col()
                            .when(show_group, |d| {
                                d.child(
                                    div()
                                        .px(px(14.0))
                                        .pt(px(8.0))
                                        .pb(px(4.0))
                                        .text_size(px(12.0))
                                        .text_color(theme::faint())
                                        .child(group),
                                )
                            })
                            .child(
                                div()
                                    .id(("pitem", i))
                                    .h(px(44.0))
                                    .px(px(14.0))
                                    .rounded(px(8.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(12.0))
                                    .cursor_pointer()
                                    .when(is_on, |d| d.bg(theme::s3()))
                                    .hover(|s| s.bg(theme::s3()))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let tmp = PaletteItem {
                                            group,
                                            label: label.clone(),
                                            hint: hint.clone(),
                                            kind: match &kind {
                                                PaletteKind::Agent(id, c) => {
                                                    PaletteKind::Agent(id.clone(), *c)
                                                }
                                                PaletteKind::NewTask => PaletteKind::NewTask,
                                                PaletteKind::JumpOldest => PaletteKind::JumpOldest,
                                                PaletteKind::Board => PaletteKind::Board,
                                                PaletteKind::Bots => PaletteKind::Bots,
                                            },
                                        };
                                        this.run_item(&tmp, cx);
                                    }))
                                    .child(match &item.kind {
                                        PaletteKind::Agent(_, col) => dot(*col),
                                        _ => div().size(px(8.0)).flex_none(),
                                    })
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_color(theme::text())
                                            .child(item.label.clone()),
                                    )
                                    .when(!item.hint.is_empty(), |d| {
                                        d.child(
                                            div()
                                                .font_family(mono.clone())
                                                .text_size(px(12.0))
                                                .text_color(theme::faint())
                                                .child(item.hint.clone()),
                                        )
                                    }),
                            )
                    })),
            )
            .into_any_element();

        dialog_scrim(
            "palette-scrim",
            600.0,
            move |_, cx| {
                m_close.update(cx, |m, cx| {
                    m.modal = None;
                    cx.notify();
                });
            },
            body,
        )
    }
}
