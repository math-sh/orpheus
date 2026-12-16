//! 4-column Kanban Board, AgentCard, RaceCard, and QuestionActions.

use gpui::{AnyElement, AsyncApp, Entity, FontWeight, div, img, prelude::*, px};
use orpheus_core::agent::{Agent, AgentState};
use orpheus_core::question::{Answer, QuestionKind};

use crate::rpc;
use crate::state::board::{
    COLUMNS, ColumnId, base_name, can_resume, cards_by_column, column_of, elapsed, estimate,
    group_by_column, kind_slug, limit_note, now_ms, state_name, total_tokens,
};
use crate::state::panel::PanelTab;
use crate::state::shortcuts::{Action, combo_for};
use crate::state::{AppModel, Modal, View};
use crate::theme;
use crate::ui::primitives::{BtnKind, avatar, btn, dot, kbd, pmark};

pub fn send_answer(
    model: Entity<AppModel>,
    agent_id: String,
    who: String,
    answer: Answer,
    cx: &mut gpui::App,
) {
    let client = model.read(cx).client.clone();
    let weak = model.downgrade();
    let release = answer.release;
    cx.spawn(async move |cx: &mut AsyncApp| {
        let res = cx
            .background_executor()
            .spawn(async move { rpc::answer(&client, &agent_id, &answer) })
            .await;
        let _ = weak.update(cx, |this, cx| match res {
            Ok(()) => {
                if !release {
                    this.toast(format!("Answer sent to {who}."), None, false, cx);
                }
            }
            Err(e) => this.fail("The answer was not sent", e, cx),
        });
    })
    .detach();
}

pub fn render_board(model: Entity<AppModel>, cx: &mut gpui::App) -> AnyElement {
    let st = model.read(cx);
    let all: Vec<&Agent> = st.agents.values().collect();
    let shown: Vec<&Agent> = all
        .iter()
        .copied()
        .filter(|a| st.filter.as_deref().is_none_or(|f| a.project == f))
        .collect();
    let columns = cards_by_column(&shown);
    let waiting = group_by_column(&shown)
        .get(&ColumnId::Turn)
        .map_or(0, Vec::len);
    let summary = if all.is_empty() {
        "no agents yet".to_string()
    } else {
        format!(
            "{} {} · {} waiting for you",
            shown.len(),
            if shown.len() == 1 { "agent" } else { "agents" },
            waiting
        )
    };
    let filter = st.filter.clone();
    let jump_kbd = combo_for(Action::Jump, &st.settings.shortcuts);
    let new_kbd = combo_for(Action::NewTask, &st.settings.shortcuts);
    let now = now_ms();
    let mono = theme::font_mono(cx);

    let m_clear = model.clone();
    let m_jump = model.clone();
    let m_first = model.clone();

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
        .flex()
        .flex_col()
        // Header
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
                    div()
                        .text_size(px(18.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::text())
                        .child("Board"),
                )
                .child(
                    div()
                        .font_family(mono.clone())
                        .text_size(px(12.0))
                        .text_color(theme::faint())
                        .child(summary),
                )
                .when_some(filter, |d, f| {
                    let name = base_name(&f).to_string();
                    d.child(
                        btn("board-clear-filter", BtnKind::Default, true)
                            .child(pmark(&f))
                            .child(name)
                            .child("×")
                            .on_click(move |_, _, cx| {
                                m_clear.update(cx, |m, cx| {
                                    m.filter = None;
                                    cx.notify();
                                });
                            }),
                    )
                })
                .child(div().flex_1())
                .when(waiting > 0, |d| {
                    d.child(
                        btn("board-jump-oldest", BtnKind::Turn, false)
                            .child("Answer the oldest")
                            .child(kbd(jump_kbd, true))
                            .on_click(move |_, _, cx| {
                                m_jump.update(cx, |m, cx| m.jump_oldest(cx));
                            }),
                    )
                }),
        )
        // 4 columns
        .child(
            div()
                .flex_1()
                .min_h(px(0.0))
                .p(px(16.0))
                .flex()
                .flex_row()
                .gap(px(14.0))
                .children(COLUMNS.iter().enumerate().map(|(ci, meta)| {
                    let groups = columns.get(&meta.id).map(Vec::as_slice).unwrap_or(&[]);
                    let count = groups.len();
                    let title_color = match meta.id {
                        ColumnId::Turn => theme::turn(),
                        ColumnId::Idle => theme::muted(),
                        _ => theme::text(),
                    };

                    div()
                        .flex_1()
                        .min_w(px(220.0))
                        .h_full()
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(
                            div()
                                .h(px(28.0))
                                .px(px(2.0))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(8.0))
                                .flex_none()
                                .child(dot(meta.id))
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(title_color)
                                        .child(meta.title),
                                )
                                .child(
                                    div()
                                        .font_family(mono.clone())
                                        .text_size(px(12.0))
                                        .text_color(theme::faint())
                                        .child(count.to_string()),
                                ),
                        )
                        .child(
                            div()
                                .id(("col-scroll", ci))
                                .flex_1()
                                .min_h(px(0.0))
                                .overflow_y_scroll()
                                .flex()
                                .flex_col()
                                .gap(px(10.0))
                                .children(groups.iter().enumerate().map(|(gi, group)| {
                                    let first = group[0];
                                    if group.len() > 1 && first.race.is_some() {
                                        render_race_card(model.clone(), group, meta.id, now, ci * 1000 + gi, cx)
                                    } else {
                                        render_agent_card(
                                            model.clone(),
                                            first,
                                            &group[1..],
                                            now,
                                            ci * 1000 + gi,
                                            cx,
                                        )
                                    }
                                }))
                                .when(groups.is_empty(), |d| {
                                    if all.is_empty() && meta.id == ColumnId::Working {
                                        let m_first = m_first.clone();
                                        d.child(
                                            div()
                                                .p(px(20.0))
                                                .rounded(px(12.0))
                                                .border_1()
                                                .border_dashed()
                                                .border_color(theme::line())
                                                .flex()
                                                .flex_col()
                                                .items_center()
                                                .gap(px(12.0))
                                                .child(
                                                    img("sprites/filo-sleeping.svg")
                                                        .w(px(69.0))
                                                        .h(px(63.0)),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(13.0))
                                                        .text_color(theme::faint())
                                                        .text_center()
                                                        .child("Nothing running yet. Describe a task and an agent starts on its own branch."),
                                                )
                                                .child(
                                                    btn("board-first-task", BtnKind::White, true)
                                                        .child("Create the first task")
                                                        .child(kbd(new_kbd.clone(), true))
                                                        .on_click(move |_, _, cx| {
                                                            m_first.update(cx, |m, cx| {
                                                                m.modal = Some(Modal::NewTask);
                                                                cx.notify();
                                                            });
                                                        }),
                                                ),
                                        )
                                    } else {
                                        d.child(
                                            div()
                                                .p(px(24.0))
                                                .rounded(px(12.0))
                                                .border_1()
                                                .border_dashed()
                                                .border_color(theme::line())
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .text_size(px(13.0))
                                                .text_color(theme::faint())
                                                .child(meta.empty),
                                        )
                                    }
                                }),
                        )
                })),
        )
        .into_any_element()
}

fn render_agent_row(
    model: Entity<AppModel>,
    agent: &Agent,
    label: Option<String>,
    now: u64,
    key: usize,
    cx: &gpui::App,
) -> AnyElement {
    let col = column_of(agent.state);
    let mono = theme::font_mono(cx);
    let aid = agent.id.clone();
    let name = label.unwrap_or_else(|| {
        agent
            .bot
            .clone()
            .unwrap_or_else(|| kind_slug(agent.kind).to_string())
    });
    div()
        .id(("arow", key))
        .px(px(8.0))
        .py(px(5.0))
        .rounded(px(6.0))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .cursor_pointer()
        .hover(|s| s.bg(theme::s3()))
        .on_click(move |_, _, cx| {
            model.update(cx, |m, cx| {
                m.open(
                    View::Agent {
                        id: aid.clone(),
                        initial_tab: None,
                    },
                    cx,
                );
            });
        })
        .child(dot(col))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_size(px(13.0))
                .text_color(theme::text())
                .child(name),
        )
        .child(
            div()
                .font_family(mono)
                .text_size(px(11.0))
                .text_color(theme::faint())
                .child(format!(
                    "{} · {}",
                    state_name(col),
                    elapsed(agent.state_since, now)
                )),
        )
        .into_any_element()
}

fn render_race_card(
    model: Entity<AppModel>,
    runners: &[&Agent],
    column: ColumnId,
    now: u64,
    key: usize,
    cx: &gpui::App,
) -> AnyElement {
    let first = runners[0];
    let race_id = first.race.clone().unwrap_or_default();
    let mono = theme::font_mono(cx);
    let usage = &model.read(cx).usage;
    let limit = runners.iter().find_map(|a| limit_note(a, usage, now));
    let m_compare = model.clone();

    div()
        .p(px(14.0))
        .rounded(px(12.0))
        .bg(theme::s2())
        .border_1()
        .border_color(if column == ColumnId::Turn {
            theme::turn()
        } else {
            theme::line()
        })
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .font_family(mono)
                .text_size(px(12.0))
                .text_color(theme::faint())
                .child(format!("race · {}", base_name(&first.project))),
        )
        .child(
            div()
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::text())
                .child(if first.title.is_empty() {
                    "untitled".to_string()
                } else {
                    first.title.clone()
                }),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .children(runners.iter().enumerate().map(|(i, a)| {
                    render_agent_row(model.clone(), a, None, now, key * 100 + i, cx)
                })),
        )
        .when_some(limit, |d, note| {
            d.child(
                div()
                    .text_size(px(12.0))
                    .text_color(theme::turn())
                    .child(note),
            )
        })
        .child(
            btn(("race-cmp", key), BtnKind::Default, true)
                .self_start()
                .child("Compare")
                .on_click(move |_, _, cx| {
                    m_compare.update(cx, |m, cx| {
                        m.open(
                            View::Race {
                                id: race_id.clone(),
                            },
                            cx,
                        );
                    });
                }),
        )
        .into_any_element()
}

fn render_agent_card(
    model: Entity<AppModel>,
    agent: &Agent,
    workers: &[&Agent],
    now: u64,
    key: usize,
    cx: &gpui::App,
) -> AnyElement {
    let column = column_of(agent.state);
    let asking = column == ColumnId::Turn
        || workers
            .iter()
            .any(|w| column_of(w.state) == ColumnId::Turn);
    let time = elapsed(agent.state_since, now);
    let who = agent
        .bot
        .clone()
        .unwrap_or_else(|| kind_slug(agent.kind).to_string());
    let message = if agent.state == AgentState::Exited {
        format!(
            "Exited (code {}).",
            agent
                .exit_code
                .map_or_else(|| "?".into(), |c| c.to_string())
        )
    } else if let Some(w) = &agent.waiting_on {
        format!("Waiting for {w}.")
    } else {
        agent.last_message.clone()
    };
    let reported = workers.iter().filter(|w| w.report.is_some()).count();
    let usage = &model.read(cx).usage;
    let limit = std::iter::once(agent)
        .chain(workers.iter().copied())
        .find_map(|a| limit_note(a, usage, now));

    let mono = theme::font_mono(cx);
    let aid_open = agent.id.clone();
    let aid_diff = agent.id.clone();
    let aid_resume = agent.id.clone();
    let m_open = model.clone();
    let m_diff = model.clone();
    let m_resume = model.clone();

    div()
        .id(("acard", key))
        .p(px(14.0))
        .rounded(px(12.0))
        .bg(theme::s2())
        .border_1()
        .border_color(if asking { theme::turn() } else { theme::line() })
        .hover(|s| {
            s.border_color(if asking {
                theme::turn()
            } else {
                theme::line2()
            })
        })
        .flex()
        .flex_col()
        .gap(px(8.0))
        .cursor_pointer()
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
        })
        // Top meta row
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(avatar(agent.bot.as_deref(), 24.0))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .font_family(mono.clone())
                                .text_size(px(13.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::text())
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(who.clone()),
                        )
                        .child(
                            div()
                                .font_family(mono.clone())
                                .text_size(px(12.0))
                                .text_color(theme::faint())
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(base_name(&agent.project).to_string()),
                        ),
                )
                .child(
                    div()
                        .font_family(mono.clone())
                        .text_size(px(12.0))
                        .font_weight(if column == ColumnId::Turn {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(if column == ColumnId::Turn {
                            theme::turn()
                        } else {
                            theme::faint()
                        })
                        .child(if column == ColumnId::Turn && time != "now" {
                            format!("{time} ago")
                        } else {
                            time
                        }),
                ),
        )
        // Title
        .child(
            div()
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .line_height(px(19.5))
                .text_color(theme::text())
                .child(if agent.title.is_empty() {
                    "untitled".to_string()
                } else {
                    agent.title.clone()
                }),
        )
        // Question or last message
        .when_some(agent.question.as_ref(), |d, q| {
            let fits = q.complete && q.detail.lines().count() <= 4 && q.detail.len() <= 240;
            let m_allow = model.clone();
            let m_deny = model.clone();
            let m_open_q = model.clone();
            let aid_q = agent.id.clone();
            let _who_q = who.clone();
            let qid = q.id.clone();

            d.child(
                div()
                    .p(px(10.0))
                    .rounded(px(8.0))
                    .bg(theme::s1())
                    .border_1()
                    .border_color(theme::line())
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(div().text_size(px(13.0)).text_color(theme::text()).child(q.text.clone()))
                    .when(!q.detail.is_empty(), |d| {
                        let snippet: String = q.detail.chars().take(240).collect();
                        d.child(
                            div()
                                .p(px(8.0))
                                .rounded(px(6.0))
                                .bg(theme::sunken())
                                .border_1()
                                .border_color(theme::line())
                                .font_family(mono.clone())
                                .text_size(px(12.0))
                                .text_color(theme::code())
                                .max_h(px(74.0))
                                .overflow_hidden()
                                .child(snippet),
                        )
                    })
                    .when(q.kind == QuestionKind::Choice && fits, |d| {
                        d.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .children(q.options.iter().enumerate().map(|(oi, opt)| {
                                    let m_opt = model.clone();
                                    let aid_opt = agent.id.clone();
                                    let who_opt = who.clone();
                                    let qid_opt = q.id.clone();
                                    btn(("qopt", key * 100 + oi), BtnKind::Default, true)
                                        .w_full()
                                        .child(opt.clone())
                                        .on_click(move |_, _, cx| {
                                            cx.stop_propagation();
                                            send_answer(
                                                m_opt.clone(),
                                                aid_opt.clone(),
                                                who_opt.clone(),
                                                Answer {
                                                    question_id: qid_opt.clone(),
                                                    choice: Some(oi),
                                                    ..Default::default()
                                                },
                                                cx,
                                            );
                                        })
                                })),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .when(q.kind == QuestionKind::Permission && fits, |d| {
                                let aid_a = agent.id.clone();
                                let who_a = who.clone();
                                let qid_a = qid.clone();
                                let aid_d = agent.id.clone();
                                let who_d = who.clone();
                                let qid_d = qid.clone();
                                d.child(
                                    btn(("qallow", key), BtnKind::Turn, true)
                                        .child("Allow")
                                        .on_click(move |_, _, cx| {
                                            cx.stop_propagation();
                                            send_answer(
                                                m_allow.clone(),
                                                aid_a.clone(),
                                                who_a.clone(),
                                                Answer {
                                                    question_id: qid_a.clone(),
                                                    allow: Some(true),
                                                    ..Default::default()
                                                },
                                                cx,
                                            );
                                        }),
                                )
                                .child(
                                    btn(("qdeny", key), BtnKind::Default, true)
                                        .child("Deny")
                                        .on_click(move |_, _, cx| {
                                            cx.stop_propagation();
                                            send_answer(
                                                m_deny.clone(),
                                                aid_d.clone(),
                                                who_d.clone(),
                                                Answer {
                                                    question_id: qid_d.clone(),
                                                    allow: Some(false),
                                                    ..Default::default()
                                                },
                                                cx,
                                            );
                                        }),
                                )
                            })
                            .child(div().flex_1())
                            .child(
                                btn(("qopen", key), BtnKind::Ghost, true)
                                    .child("Open")
                                    .on_click(move |_, _, cx| {
                                        cx.stop_propagation();
                                        m_open_q.update(cx, |m, cx| {
                                            m.open(
                                                View::Agent {
                                                    id: aid_q.clone(),
                                                    initial_tab: None,
                                                },
                                                cx,
                                            );
                                        });
                                    }),
                            ),
                    ),
            )
        })
        .when(agent.question.is_none() && !message.is_empty(), |d| {
            d.child(
                div()
                    .text_size(px(13.0))
                    .text_color(theme::muted())
                    .max_h(px(40.0))
                    .overflow_hidden()
                    .child(message),
            )
        })
        .when_some(limit, |d, note| {
            d.child(
                div()
                    .text_size(px(12.0))
                    .text_color(theme::turn())
                    .child(note),
            )
        })
        // Action buttons (Review diff / Resume)
        .when(column == ColumnId::Done && agent.worktree.is_some(), |d| {
            d.child(
                div()
                    .flex()
                    .flex_row()
                    .child(
                        btn(("cdiff", key), BtnKind::Default, true)
                            .child("Review diff")
                            .on_click(move |_, _, cx| {
                                cx.stop_propagation();
                                m_diff.update(cx, |m, cx| {
                                    m.open(
                                        View::Agent {
                                            id: aid_diff.clone(),
                                            initial_tab: Some(PanelTab::Diff),
                                        },
                                        cx,
                                    );
                                });
                            }),
                    ),
            )
        })
        .when(can_resume(agent), |d| {
            d.child(
                div()
                    .flex()
                    .flex_row()
                    .child(
                        btn(("cresume", key), BtnKind::Default, true)
                            .child("Resume")
                            .on_click(move |_, _, cx| {
                                cx.stop_propagation();
                                m_resume.update(cx, |m, cx| m.resume_agent(aid_resume.clone(), cx));
                            }),
                    ),
            )
        })
        // Workers
        .when(!workers.is_empty(), |d| {
            d.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_size(px(12.0))
                            .text_color(theme::faint())
                            .child(format!(
                                "{} {} · {} reported",
                                workers.len(),
                                if workers.len() == 1 { "worker" } else { "workers" },
                                reported
                            )),
                    )
                    .children(workers.iter().enumerate().map(|(wi, w)| {
                        let lbl = if w.title.is_empty() {
                            "untitled".to_string()
                        } else {
                            w.title.clone()
                        };
                        render_agent_row(model.clone(), w, Some(lbl), now, key * 100 + wi, cx)
                    })),
            )
        })
        // Footer meta
        .child(
            div()
                .pt(px(8.0))
                .border_t_1()
                .border_color(theme::line())
                .font_family(mono)
                .text_size(px(12.0))
                .text_color(theme::faint())
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(agent.branch.clone().unwrap_or_else(|| "no git".into())),
                )
                .when_some(agent.issue.as_ref(), |d, issue| {
                    d.child(format!("#{}", issue.number))
                })
                .when(agent.automation.is_some(), |d| d.child("⏱"))
                .when(agent.saving, |d| d.child("🌿"))
                .when(total_tokens(&agent.total.tokens) > 0, |d| {
                    d.child(estimate(&agent.total))
                })
                .when(agent.added > 0 || agent.removed > 0, |d| {
                    d.child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(4.0))
                            .child(div().text_color(theme::done()).child(format!("+{}", agent.added)))
                            .child(div().text_color(theme::del()).child(format!("−{}", agent.removed))),
                    )
                }),
        )
        .into_any_element()
}
