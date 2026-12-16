//! Race comparison view matching `app/src/views/Race.tsx`.

use std::collections::BTreeMap;

use gpui::{AnyElement, AsyncApp, Context, Entity, FontWeight, Window, div, prelude::*, px};
use orpheus_core::agent::Agent;

use crate::rpc;
use crate::state::AppModel;
use crate::state::board::{
    DiffLineKind, base_name, column_of, compact_number, elapsed, estimate, now_ms, parse_patch,
    runners_of, state_name, total_tokens,
};
use crate::state::panel::PanelTab;
use crate::state::View;
use crate::theme;
use crate::ui::dialog::dialog_scrim;
use crate::ui::primitives::{BtnKind, btn, dot};

pub struct RaceView {
    pub race_id: String,
    model: Entity<AppModel>,
    selected_id: Option<String>,
    picking: Option<Agent>,
    busy: bool,
    loaded_for: Option<String>,
    patch: String,
    file_count: usize,
}

impl RaceView {
    pub fn new(race_id: String, model: Entity<AppModel>, _cx: &mut Context<Self>) -> Self {
        Self {
            race_id,
            model,
            selected_id: None,
            picking: None,
            busy: false,
            loaded_for: None,
            patch: String::new(),
            file_count: 0,
        }
    }

    fn ensure_diff(&mut self, runner_id: &str, cx: &mut Context<Self>) {
        if self.loaded_for.as_deref() == Some(runner_id) {
            return;
        }
        self.loaded_for = Some(runner_id.to_string());
        let client = self.model.read(cx).client.clone();
        let id = runner_id.to_string();
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let stats = rpc::diff_stats(&client, &id)?;
                    let patch = rpc::diff_patch(&client, &id)?;
                    Ok::<_, anyhow::Error>((stats.len(), patch))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Ok((count, patch)) = res {
                    this.file_count = count;
                    this.patch = patch;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn confirm_pick(&mut self, winner: Agent, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        cx.notify();
        let client = self.model.read(cx).client.clone();
        let id = winner.id.clone();
        let label = runner_name(&winner);
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { rpc::pick_race(&client, &id) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                this.picking = None;
                match res {
                    Ok(()) => {
                        this.model.update(cx, |m, cx| {
                            m.toast(
                                format!("Kept {label}. The other runners were discarded."),
                                None,
                                false,
                                cx,
                            );
                            m.open(
                                View::Agent {
                                    id: winner.id.clone(),
                                    initial_tab: Some(PanelTab::Diff),
                                },
                                cx,
                            );
                        });
                    }
                    Err(e) => {
                        this.model.update(cx, |m, cx| {
                            m.fail("Could not discard the other runners", e, cx);
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

fn runner_name(a: &Agent) -> String {
    let base = a
        .bot
        .clone()
        .unwrap_or_else(|| crate::state::board::kind_slug(a.kind).to_string());
    match &a.model {
        Some(m) if !m.is_empty() => format!("{base} ({m})"),
        _ => base,
    }
}

impl Render for RaceView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let st = self.model.read(cx);
        let all: Vec<&Agent> = st.agents.values().collect();
        let runners: Vec<Agent> = runners_of(&all, &self.race_id)
            .into_iter()
            .cloned()
            .collect();
        let shown = self
            .selected_id
            .as_deref()
            .and_then(|id| runners.iter().find(|a| a.id == id))
            .or_else(|| runners.first())
            .cloned();

        if let Some(s) = &shown {
            self.ensure_diff(&s.id, cx);
        }

        let now = now_ms();
        let mono = theme::font_mono(cx);
        let m_back = self.model.clone();
        let parsed = parse_patch(&self.patch);

        div()
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .my(px(8.0))
            .mr(px(8.0))
            .bg(theme::s1())
            .border_1()
            .border_color(theme::line())
            .rounded(px(14.0))
            .overflow_hidden()
            .relative()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(60.0))
                    .px(px(20.0))
                    .border_b_1()
                    .border_color(theme::line())
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(12.0))
                    .flex_none()
                    .child(
                        btn("race-back", BtnKind::Default, true)
                            .child("←")
                            .on_click(move |_, _, cx| {
                                m_back.update(cx, |m, cx| m.open(View::Board, cx));
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(
                                shown
                                    .as_ref()
                                    .map(|s| s.title.clone())
                                    .filter(|t| !t.is_empty())
                                    .unwrap_or_else(|| "Race".into()),
                            ),
                    ),
            )
            .when(shown.is_none(), |d| {
                d.child(
                    div()
                        .p(px(20.0))
                        .font_family(mono.clone())
                        .text_color(theme::faint())
                        .child("this race is over"),
                )
            })
            .when_some(shown.clone(), |d, current| {
                d.child(
                    div()
                        .p(px(12.0))
                        .border_b_1()
                        .border_color(theme::line())
                        .flex()
                        .flex_row()
                        .gap(px(10.0))
                        .flex_none()
                        .children(runners.iter().enumerate().map(|(ri, a)| {
                            let active = a.id == current.id;
                            let col = column_of(a.state);
                            let aid_view = a.id.clone();
                            let aid_open = a.id.clone();
                            let a_pick = a.clone();
                            let m_open = self.model.clone();
                            let tok = total_tokens(&a.total.tokens);

                            div()
                                .flex_1()
                                .min_w(px(220.0))
                                .p(px(12.0))
                                .rounded(px(10.0))
                                .bg(theme::s2())
                                .border_1()
                                .border_color(if active {
                                    theme::text()
                                } else {
                                    theme::line()
                                })
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(dot(col))
                                        .child(
                                            div()
                                                .flex_1()
                                                .font_family(mono.clone())
                                                .text_size(px(13.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .child(runner_name(a)),
                                        )
                                        .child(
                                            div()
                                                .font_family(mono.clone())
                                                .text_size(px(11.0))
                                                .text_color(theme::faint())
                                                .child(format!(
                                                    "{} · {}",
                                                    state_name(col),
                                                    elapsed(a.state_since, now)
                                                )),
                                        ),
                                )
                                .child(
                                    div()
                                        .font_family(mono.clone())
                                        .text_size(px(12.0))
                                        .text_color(theme::faint())
                                        .flex()
                                        .flex_row()
                                        .gap(px(6.0))
                                        .child(div().text_color(theme::done()).child(format!("+{}", a.added)))
                                        .child(div().text_color(theme::del()).child(format!("−{}", a.removed)))
                                        .when(tok > 0, |d| {
                                            d.child(format!(
                                                "· {} tokens · {}",
                                                compact_number(tok),
                                                estimate(&a.total)
                                            ))
                                        }),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(theme::muted())
                                        .h(px(36.0))
                                        .overflow_hidden()
                                        .child(a.last_message.clone()),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .gap(px(6.0))
                                        .child(
                                            btn(("rv-diff", ri), BtnKind::Default, true)
                                                .child("View diff")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.selected_id = Some(aid_view.clone());
                                                    this.loaded_for = None;
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            btn(("rv-open", ri), BtnKind::Ghost, true)
                                                .child("Open")
                                                .on_click(move |_, _, cx| {
                                                    m_open.update(cx, |m, cx| {
                                                        m.open(
                                                            View::Agent {
                                                                id: aid_open.clone(),
                                                                initial_tab: None,
                                                            },
                                                            cx,
                                                        );
                                                    });
                                                }),
                                        )
                                        .child(div().flex_1())
                                        .when(runners.len() >= 2, |d| {
                                            d.child(
                                                btn(("rv-pick", ri), BtnKind::White, true)
                                                    .child("Pick this one")
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.picking = Some(a_pick.clone());
                                                        cx.notify();
                                                    })),
                                            )
                                        }),
                                )
                        })),
                )
                .child(render_readonly_diff(&parsed, self.file_count, &current, &mono))
            })
            .when_some(self.picking.clone(), |d, winner| {
                let close_weak = cx.entity().downgrade();
                let others = runners.len().saturating_sub(1);
                let body: AnyElement = div()
                    .p(px(22.0))
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(
                        div()
                            .text_size(px(18.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("Keep {}?", runner_name(&winner))),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(theme::muted())
                            .child(format!(
                                "The other {} stopped and archived, and their worktrees removed with any uncommitted changes. This can't be undone. Their branches stay.",
                                if others == 1 { "runner is" } else { "runners are" }
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_end()
                            .gap(px(8.0))
                            .child(
                                btn("rv-cancel", BtnKind::Ghost, false)
                                    .child("Cancel")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.picking = None;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                btn("rv-confirm", BtnKind::DangerSolid, false)
                                    .child(if self.busy {
                                        "Picking…"
                                    } else {
                                        "Keep and discard the others"
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.confirm_pick(winner.clone(), cx);
                                    })),
                            ),
                    )
                    .into_any_element();

                d.child(dialog_scrim(
                    "race-pick-scrim",
                    480.0,
                    move |_, cx| {
                        let _ = close_weak.update(cx, |this, cx| {
                            this.picking = None;
                            cx.notify();
                        });
                    },
                    body,
                ))
            })
            .into_any_element()
    }
}

fn render_readonly_diff(
    parsed: &BTreeMap<String, Vec<crate::state::board::DiffLine>>,
    file_count: usize,
    agent: &Agent,
    mono: &gpui::SharedString,
) -> AnyElement {
    if parsed.is_empty() {
        return div()
            .flex_1()
            .p(px(20.0))
            .font_family(mono.clone())
            .text_color(theme::faint())
            .child(format!(
                "No diff lines ({file_count} files, {} · {}).",
                base_name(&agent.project),
                agent.branch.as_deref().unwrap_or("no git")
            ))
            .into_any_element();
    }
    div()
        .id("race-diff-scroll")
        .flex_1()
        .min_h(px(0.0))
        .overflow_y_scroll()
        .bg(theme::sunken())
        .p(px(12.0))
        .flex()
        .flex_col()
        .gap(px(12.0))
        .children(parsed.iter().map(|(path, lines)| {
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .px(px(8.0))
                        .py(px(6.0))
                        .font_family(mono.clone())
                        .text_size(px(12.0))
                        .text_color(theme::muted())
                        .child(path.clone()),
                )
                .children(lines.iter().map(|line| {
                    let bg = match line.kind {
                        DiffLineKind::Add => theme::done_soft(),
                        DiffLineKind::Del => theme::del_soft(),
                        DiffLineKind::Hunk => theme::s2(),
                        DiffLineKind::Context => gpui::transparent_black(),
                    };
                    div()
                        .px(px(8.0))
                        .bg(bg)
                        .font_family(mono.clone())
                        .text_size(px(12.0))
                        .line_height(px(19.0))
                        .flex()
                        .flex_row()
                        .gap(px(8.0))
                        .child(div().w(px(32.0)).text_color(theme::faint()).child(line.old.clone()))
                        .child(div().w(px(32.0)).text_color(theme::faint()).child(line.new.clone()))
                        .child(div().flex_1().text_color(theme::code()).child(line.text.clone()))
                }))
        }))
        .into_any_element()
}
