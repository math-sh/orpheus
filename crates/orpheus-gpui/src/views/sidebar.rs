//! Left navigation sidebar matching `app/src/components/Sidebar.tsx`.

use std::collections::HashSet;

use gpui::{AnyElement, Div, ElementId, Entity, FontWeight, SharedString, Stateful, div, img, prelude::*, px};
use orpheus_core::agent::Agent;

use crate::state::board::{
    ColumnId, base_name, column_of, limit_warnings, nested, now_ms, provider_label, sessions_of,
    state_name,
};
use crate::state::shortcuts::{Action, combo_for};
use crate::state::{AppModel, Modal, View};
use crate::theme;
use crate::ui::primitives::{BtnKind, btn, dot, kbd, pmark};
use crate::views::welcome::pick_and_add_project;

fn nav_row(id: impl Into<ElementId>, active: bool) -> Stateful<Div> {
    let base = div()
        .id(id)
        .w_full()
        .h(px(32.0))
        .px(px(10.0))
        .rounded(px(8.0))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .text_size(px(14.0))
        .cursor_pointer()
        .hover(|s| s.bg(theme::s2()).text_color(theme::text()));
    if active {
        base.bg(theme::s2())
            .text_color(theme::text())
            .font_weight(FontWeight::MEDIUM)
    } else {
        base.text_color(theme::muted())
    }
}

pub fn render_sidebar(model: Entity<AppModel>, cx: &mut gpui::App) -> AnyElement {
    let st = model.read(cx);
    let agents: Vec<&Agent> = st.agents.values().collect();
    let turns = agents
        .iter()
        .filter(|a| column_of(a.state) == ColumnId::Turn)
        .count();
    let bots_working: HashSet<&str> = agents
        .iter()
        .filter(|a| column_of(a.state) == ColumnId::Working)
        .filter_map(|a| a.bot.as_deref())
        .collect();
    let bots_count = st.bots.len();
    let projects = st.projects.clone();
    let filter = st.filter.clone();
    let view = st.view.clone();
    let collapsed = st.collapsed_projects.clone();
    let new_kbd = combo_for(Action::NewTask, &st.settings.shortcuts);
    let search_kbd = combo_for(Action::Search, &st.settings.shortcuts);
    let now = now_ms();
    let warnings = limit_warnings(&st.usage, now);
    let mono = theme::font_mono(cx);

    let logo_path = if turns > 0 {
        "sprites/logo-lit.svg"
    } else {
        "sprites/logo.svg"
    };

    let m_new = model.clone();
    let m_search = model.clone();
    let m_board = model.clone();
    let m_turn = model.clone();
    let m_bots = model.clone();
    let m_office = model.clone();
    let m_archive = model.clone();
    let m_auto = model.clone();
    let m_spend = model.clone();
    let m_add_proj = model.clone();
    let m_limit = model.clone();
    let m_settings = model.clone();

    div()
        .w(px(236.0))
        .h_full()
        .flex_none()
        .p(px(12.0))
        .flex()
        .flex_col()
        .gap(px(14.0))
        // Brand
        .child(
            div()
                .h(px(36.0))
                .px(px(6.0))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .flex_none()
                .child(img(logo_path).w(px(22.0)).h(px(24.0)))
                .child(
                    div()
                        .text_size(px(18.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::text())
                        .child("orpheus"),
                ),
        )
        // Primary action buttons
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .flex_none()
                .child(
                    btn("side-new-task", BtnKind::White, false)
                        .w_full()
                        .justify_between()
                        .child("+ New task")
                        .child(kbd(new_kbd, true))
                        .on_click(move |_, _, cx| {
                            m_new.update(cx, |m, cx| {
                                m.modal = Some(Modal::NewTask);
                                cx.notify();
                            });
                        }),
                )
                .child(
                    btn("side-search", BtnKind::Default, false)
                        .w_full()
                        .justify_between()
                        .text_color(theme::muted())
                        .child("Search")
                        .child(kbd(search_kbd, false))
                        .on_click(move |_, _, cx| {
                            m_search.update(cx, |m, cx| {
                                m.modal = Some(Modal::Palette);
                                cx.notify();
                            });
                        }),
                ),
        )
        // Main navigation
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .flex_none()
                .child(
                    nav_row("nav-board", view == View::Board && filter.is_none())
                        .child(div().flex_1().child("Board"))
                        .child(
                            div()
                                .font_family(mono.clone())
                                .text_size(px(12.0))
                                .text_color(theme::faint())
                                .child(agents.len().to_string()),
                        )
                        .on_click(move |_, _, cx| {
                            m_board.update(cx, |m, cx| {
                                m.filter = None;
                                m.open(View::Board, cx);
                            });
                        }),
                )
                .child(
                    nav_row("nav-turn", false)
                        .text_color(theme::text())
                        .child(dot(ColumnId::Turn))
                        .child(div().flex_1().child("Your turn"))
                        .child(
                            div()
                                .font_family(mono.clone())
                                .text_size(px(12.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::turn())
                                .child(turns.to_string()),
                        )
                        .on_click(move |_, _, cx| {
                            m_turn.update(cx, |m, cx| m.jump_oldest(cx));
                        }),
                )
                .child(
                    nav_row("nav-bots", matches!(view, View::Bots { .. }))
                        .child(div().flex_1().child("Bots"))
                        .child(
                            div()
                                .font_family(mono.clone())
                                .text_size(px(12.0))
                                .text_color(theme::faint())
                                .child(bots_count.to_string()),
                        )
                        .on_click(move |_, _, cx| {
                            m_bots.update(cx, |m, cx| m.open(View::Bots { bot: None }, cx));
                        }),
                )
                .child(
                    nav_row("nav-office", view == View::Office)
                        .child(div().flex_1().child("Office"))
                        .when(!bots_working.is_empty(), |d| {
                            d.child(
                                div()
                                    .font_family(mono.clone())
                                    .text_size(px(12.0))
                                    .text_color(theme::faint())
                                    .child(bots_working.len().to_string()),
                            )
                        })
                        .on_click(move |_, _, cx| {
                            m_office.update(cx, |m, cx| m.open(View::Office, cx));
                        }),
                )
                .child(
                    nav_row("nav-archive", view == View::Archive)
                        .child("Archived")
                        .on_click(move |_, _, cx| {
                            m_archive.update(cx, |m, cx| m.open(View::Archive, cx));
                        }),
                )
                .child(
                    nav_row("nav-automations", view == View::Automations)
                        .child("Automations")
                        .on_click(move |_, _, cx| {
                            m_auto.update(cx, |m, cx| m.open(View::Automations, cx));
                        }),
                )
                .child(
                    nav_row("nav-spend", view == View::Spend)
                        .child("Spend")
                        .on_click(move |_, _, cx| {
                            m_spend.update(cx, |m, cx| m.open(View::Spend, cx));
                        }),
                ),
        )
        // Projects + nested sessions (scrollable)
        .child(
            div()
                .id("side-projects-scroll")
                .flex_1()
                .min_h(px(0.0))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .px(px(10.0))
                        .mb(px(4.0))
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(theme::faint())
                                .child("Projects"),
                        )
                        .child(
                            div()
                                .id("side-add-project")
                                .px(px(6.0))
                                .rounded(px(6.0))
                                .text_size(px(12.0))
                                .text_color(theme::faint())
                                .cursor_pointer()
                                .hover(|s| s.bg(theme::s2()).text_color(theme::text()))
                                .child("+ Add")
                                .on_click(move |_, _, cx| {
                                    pick_and_add_project(m_add_proj.clone(), cx);
                                }),
                        ),
                )
                .children(projects.into_iter().enumerate().map(|(pi, proj)| {
                    let sessions = sessions_of(&agents, &proj);
                    let expanded = !sessions.is_empty() && !collapsed.contains(&proj);
                    let is_filtered = filter.as_deref() == Some(proj.as_str());
                    let m_filter = model.clone();
                    let m_fold = model.clone();
                    let proj_for_filter = proj.clone();
                    let proj_for_fold = proj.clone();
                    let session_rows: Vec<(String, String, ColumnId, usize)> = if expanded {
                        nested(&sessions)
                            .into_iter()
                            .map(|(a, depth)| {
                                (
                                    a.id.clone(),
                                    if a.title.is_empty() {
                                        "untitled".into()
                                    } else {
                                        a.title.clone()
                                    },
                                    column_of(a.state),
                                    depth,
                                )
                            })
                            .collect()
                    } else {
                        Vec::new()
                    };

                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(2.0))
                                .child(
                                    nav_row(("proj", pi), is_filtered)
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .child(pmark(&proj))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .child(SharedString::from(base_name(&proj).to_string())),
                                        )
                                        .child(
                                            div()
                                                .font_family(mono.clone())
                                                .text_size(px(12.0))
                                                .text_color(theme::faint())
                                                .child(sessions.len().to_string()),
                                        )
                                        .on_click(move |_, _, cx| {
                                            m_filter.update(cx, |m, cx| {
                                                let next = if m.filter.as_deref() == Some(proj_for_filter.as_str()) {
                                                    None
                                                } else {
                                                    Some(proj_for_filter.clone())
                                                };
                                                m.filter = next;
                                                m.open(View::Board, cx);
                                            });
                                        }),
                                )
                                .when(!sessions.is_empty(), |d| {
                                    d.child(
                                        div()
                                            .id(("proj-fold", pi))
                                            .w(px(24.0))
                                            .h(px(32.0))
                                            .rounded(px(8.0))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(11.0))
                                            .text_color(theme::faint())
                                            .cursor_pointer()
                                            .hover(|s| s.bg(theme::s2()).text_color(theme::text()))
                                            .child(if expanded { "▾" } else { "▸" })
                                            .on_click(move |_, _, cx| {
                                                m_fold.update(cx, |m, cx| {
                                                    if !m.collapsed_projects.remove(&proj_for_fold) {
                                                        m.collapsed_projects.insert(proj_for_fold.clone());
                                                    }
                                                    cx.notify();
                                                });
                                            }),
                                    )
                                }),
                        )
                        .when(expanded, |d| {
                            d.child(
                                div()
                                    .pl(px(18.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .children(session_rows.into_iter().enumerate().map(
                                        |(si, (aid, title, col, depth))| {
                                            let active = matches!(&view, View::Agent { id, .. } if id == &aid);
                                            let m_open = model.clone();
                                            let _col_name = state_name(col);
                                            nav_row(("sess", pi * 1000 + si), active)
                                                .h(px(28.0))
                                                .text_size(px(13.0))
                                                .pl(px(8.0 + depth as f32 * 14.0))
                                                .child(dot(col))
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w(px(0.0))
                                                        .overflow_hidden()
                                                        .whitespace_nowrap()
                                                        .child(title),
                                                )
                                                .on_click(move |_, _, cx| {
                                                    m_open.update(cx, |m, cx| {
                                                        m.open(
                                                            View::Agent {
                                                                id: aid.clone(),
                                                                initial_tab: None,
                                                            },
                                                            cx,
                                                        );
                                                    });
                                                })
                                        },
                                    )),
                            )
                        })
                })),
        )
        // Footer: plan limit chip + settings
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .flex_none()
                .when(!warnings.is_empty(), |d| {
                    let w = &warnings[0];
                    let pct = w.window.used_percent.floor() as u64;
                    let label = format!(
                        "{} {}: {pct}%",
                        provider_label(w.provider),
                        w.window.label
                    );
                    let is_reached = w.state == crate::state::board::LimitState::Reached;
                    d.child(
                        div()
                            .id("side-limit-chip")
                            .px(px(10.0))
                            .py(px(6.0))
                            .rounded(px(8.0))
                            .border_1()
                            .border_color(if is_reached {
                                theme::del()
                            } else {
                                theme::line2()
                            })
                            .bg(if is_reached {
                                theme::del_soft()
                            } else {
                                theme::s2()
                            })
                            .text_size(px(12.0))
                            .text_color(if is_reached {
                                theme::del()
                            } else {
                                theme::muted()
                            })
                            .cursor_pointer()
                            .child(label)
                            .on_click(move |_, _, cx| {
                                m_limit.update(cx, |m, cx| m.open(View::Spend, cx));
                            }),
                    )
                })
                .child(
                    nav_row("nav-settings", view == View::Settings)
                        .child("Settings")
                        .on_click(move |_, _, cx| {
                            m_settings.update(cx, |m, cx| m.open(View::Settings, cx));
                        }),
                ),
        )
        .into_any_element()
}
