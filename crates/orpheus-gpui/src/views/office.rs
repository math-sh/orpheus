//! Pixel-art Office view matching `app/src/views/Office.tsx` & `app/src/office/`.

use std::time::Duration;

use gpui::{AsyncApp, Context, Entity, FontWeight, MouseMoveEvent, Window, div, img, prelude::*, px, rgb};
use orpheus_core::agent::{Agent, AgentState};
use orpheus_core::bots::Bot;

use crate::assets::avatar_path;
use crate::state::AppModel;
use crate::state::board::column_of;
use crate::state::View;
use crate::theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Activity {
    Coffee,
    Working,
    Waiting,
    Done,
}

impl Activity {
    fn label(self) -> &'static str {
        match self {
            Activity::Coffee => "on break",
            Activity::Working => "working",
            Activity::Waiting => "waiting for you",
            Activity::Done => "done",
        }
    }
}

struct StaffSeat {
    bot_name: String,
    avatar: Option<String>,
    role: String,
    agent_id: Option<String>,
    task_title: String,
    activity: Activity,
    desk_row: usize,
}

pub struct OfficeView {
    model: Entity<AppModel>,
    tick: u64,
    hovered_bot: Option<String>,
}

impl OfficeView {
    pub fn new(model: Entity<AppModel>, cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            loop {
                cx.background_executor().timer(Duration::from_millis(650)).await;
                let ok = this.update(cx, |this, cx| {
                    this.tick = this.tick.wrapping_add(1);
                    cx.notify();
                });
                if ok.is_err() {
                    break;
                }
            }
        })
        .detach();

        Self {
            model,
            tick: 0,
            hovered_bot: None,
        }
    }

    fn build_staff(&self, cx: &gpui::App) -> (Vec<StaffSeat>, bool) {
        let st = self.model.read(cx);
        let bots: Vec<&Bot> = st.bots.iter().collect();
        if bots.is_empty() {
            let demo = vec![
                ("lume", Some("fox"), "Architect", Activity::Working, "Split daemon protocol"),
                ("kora", Some("owl"), "Reviewer", Activity::Waiting, "Confirm git push"),
                ("pip", Some("frog"), "Builder", Activity::Done, "Add GPUI board view"),
                ("milo", Some("cat"), "Helper", Activity::Coffee, ""),
            ];
            let seats = demo
                .into_iter()
                .enumerate()
                .map(|(i, (name, av, role, act, title))| StaffSeat {
                    bot_name: name.into(),
                    avatar: av.map(String::from),
                    role: role.into(),
                    agent_id: None,
                    task_title: title.into(),
                    activity: act,
                    desk_row: i / 3,
                })
                .collect();
            return (seats, true);
        }

        let mut agents: Vec<&Agent> = st.agents.values().collect();
        agents.sort_by_key(|a| std::cmp::Reverse(a.state_since));

        let seats = bots
            .into_iter()
            .enumerate()
            .map(|(i, bot)| {
                let bot_agents: Vec<&Agent> = agents
                    .iter()
                    .copied()
                    .filter(|a| a.bot.as_deref() == Some(bot.name.as_str()))
                    .collect();
                let main = bot_agents
                    .iter()
                    .copied()
                    .find(|a| a.state == AgentState::NeedsYou)
                    .or_else(|| {
                        bot_agents
                            .iter()
                            .copied()
                            .find(|a| a.state == AgentState::Working || a.state == AgentState::Starting)
                    })
                    .or_else(|| {
                        bot_agents
                            .iter()
                            .copied()
                            .find(|a| a.state == AgentState::Done)
                    })
                    .or_else(|| bot_agents.first().copied());

                let activity = match main {
                    Some(a) => match column_of(a.state) {
                        crate::state::board::ColumnId::Turn => Activity::Waiting,
                        crate::state::board::ColumnId::Working => Activity::Working,
                        crate::state::board::ColumnId::Done => Activity::Done,
                        crate::state::board::ColumnId::Idle => Activity::Coffee,
                    },
                    None => Activity::Coffee,
                };

                StaffSeat {
                    bot_name: bot.name.clone(),
                    avatar: bot.avatar.clone().or_else(|| Some(bot.name.clone())),
                    role: bot.role.clone(),
                    agent_id: main.map(|a| a.id.clone()),
                    task_title: main.map(|a| a.title.clone()).unwrap_or_default(),
                    activity,
                    desk_row: i / 3,
                }
            })
            .collect();
        (seats, false)
    }
}

impl Render for OfficeView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (staff, demo) = self.build_staff(cx);
        let mono = theme::font_mono(cx);
        let tick = self.tick;
        let hovered_info = self
            .hovered_bot
            .as_deref()
            .and_then(|name| staff.iter().find(|s| s.bot_name == name))
            .map(|s| {
                format!(
                    "{}{} · {}{}",
                    s.bot_name,
                    if s.role.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", s.role)
                    },
                    s.activity.label(),
                    if s.task_title.is_empty() {
                        String::new()
                    } else {
                        format!(" — {}", s.task_title)
                    }
                )
            });

        // Precompute screen-space desk cards + floor canvas
        let cols = 3usize;
        let rows = staff.len().div_ceil(cols).max(1);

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
                            .child("Office"),
                    )
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_size(px(12.0))
                            .text_color(theme::faint())
                            .child(if demo {
                                "demo mode · create bots to populate your office"
                            } else {
                                "click a desk to open the bot or its active task"
                            }),
                    )
                    .child(div().flex_1())
                    .when_some(hovered_info, |d, info| {
                        d.child(
                            div()
                                .font_family(mono.clone())
                                .text_size(px(12.0))
                                .text_color(theme::muted())
                                .child(info),
                        )
                    }),
            )
            // Pixel-art office canvas + interactive desk grid
            .child(
                div()
                    .id("office-scroll")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .bg(theme::sunken())
                    .p(px(24.0))
                    .flex()
                    .flex_col()
                    .gap(px(20.0))
                    // Lounge / Coffee bar pixel strip
                    .child(
                        div()
                            .p(px(14.0))
                            .rounded(px(12.0))
                            .bg(theme::s1())
                            .border_1()
                            .border_color(theme::line())
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(16.0))
                            .child(
                                div()
                                    .font_family(mono.clone())
                                    .text_size(px(12.0))
                                    .text_color(theme::faint())
                                    .child("BREAK ROOM"),
                            )
                            .children(
                                staff
                                    .iter()
                                    .filter(|s| s.activity == Activity::Coffee)
                                    .enumerate()
                                    .map(|(ci, s)| {
                                        let bob = if tick.wrapping_add(ci as u64).is_multiple_of(2) {
                                            px(0.0)
                                        } else {
                                            px(-2.0)
                                        };
                                        div()
                                            .pt(bob)
                                            .px(px(10.0))
                                            .py(px(6.0))
                                            .rounded(px(8.0))
                                            .bg(theme::s2())
                                            .border_1()
                                            .border_color(theme::line())
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(8.0))
                                            .child(
                                                img(avatar_path(s.avatar.as_deref()))
                                                    .size(px(24.0)),
                                            )
                                            .child(
                                                div()
                                                    .font_family(mono.clone())
                                                    .text_size(px(12.0))
                                                    .text_color(theme::muted())
                                                    .child(format!("{} · ☕", s.bot_name)),
                                            )
                                    }),
                            )
                            .when(
                                staff.iter().all(|s| s.activity != Activity::Coffee),
                                |d| {
                                    d.child(
                                        div()
                                            .font_family(mono.clone())
                                            .text_size(px(12.0))
                                            .text_color(theme::faint())
                                            .child("everybody is at their desk"),
                                    )
                                },
                            ),
                    )
                    // Desks floor
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(16.0))
                            .children((0..rows).map(|r| {
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(16.0))
                                    .children(
                                        staff
                                            .iter()
                                            .filter(|s| s.desk_row == r)
                                            .enumerate()
                                            .map(|(di, seat)| {
                                                let active_col = match seat.activity {
                                                    Activity::Waiting => theme::turn(),
                                                    Activity::Done => theme::done(),
                                                    Activity::Working => theme::text(),
                                                    _ => theme::line(),
                                                };
                                                let screen_glow = match seat.activity {
                                                    Activity::Working => {
                                                        if (tick + di as u64).is_multiple_of(2) {
                                                            rgb(0x38bdf8).into()
                                                        } else {
                                                            rgb(0x60a5fa).into()
                                                        }
                                                    }
                                                    Activity::Waiting => theme::turn(),
                                                    Activity::Done => theme::done(),
                                                    _ => theme::s3(),
                                                };
                                                let bname = seat.bot_name.clone();
                                                let bname_click = seat.bot_name.clone();
                                                let aid = seat.agent_id.clone();
                                                let m_open = self.model.clone();

                                                div()
                                                    .id(("office-desk", r * 10 + di))
                                                    .flex_1()
                                                    .min_w(px(220.0))
                                                    .p(px(16.0))
                                                    .rounded(px(12.0))
                                                    .bg(theme::s1())
                                                    .border_1()
                                                    .border_color(active_col)
                                                    .cursor_pointer()
                                                    .hover(|st| st.bg(theme::s2()))
                                                    .on_mouse_move(cx.listener(move |this, _: &MouseMoveEvent, _, cx| {
                                                        if this.hovered_bot.as_deref() != Some(bname.as_str()) {
                                                            this.hovered_bot = Some(bname.clone());
                                                            cx.notify();
                                                        }
                                                    }))
                                                    .on_click(move |_, _, cx| {
                                                        if demo {
                                                            return;
                                                        }
                                                        m_open.update(cx, |m, cx| {
                                                            if let Some(id) = &aid {
                                                                m.open(
                                                                    View::Agent {
                                                                        id: id.clone(),
                                                                        initial_tab: None,
                                                                    },
                                                                    cx,
                                                                );
                                                            } else {
                                                                m.open(
                                                                    View::Bots {
                                                                        bot: Some(bname_click.clone()),
                                                                    },
                                                                    cx,
                                                                );
                                                            }
                                                        });
                                                    })
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(12.0))
                                                    // Pixel desk + monitor art via GPUI canvas
                                                    .child(
                                                        div()
                                                            .h(px(72.0))
                                                            .w_full()
                                                            .rounded(px(8.0))
                                                            .bg(theme::sunken())
                                                            .border_1()
                                                            .border_color(theme::line())
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .justify_center()
                                                            .gap(px(16.0))
                                                            .child(
                                                                img(avatar_path(
                                                                    seat.avatar.as_deref(),
                                                                ))
                                                                .size(px(40.0)),
                                                            )
                                                            // Pixel monitor
                                                            .child(
                                                                div()
                                                                    .w(px(56.0))
                                                                    .h(px(36.0))
                                                                    .p(px(4.0))
                                                                    .rounded(px(4.0))
                                                                    .bg(theme::s3())
                                                                    .border_1()
                                                                    .border_color(theme::line2())
                                                                    .flex()
                                                                    .flex_col()
                                                                    .gap(px(3.0))
                                                                    .child(
                                                                        div()
                                                                            .h(px(3.0))
                                                                            .w(px(32.0))
                                                                            .bg(screen_glow),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .h(px(3.0))
                                                                            .w(px(22.0))
                                                                            .bg(theme::muted()),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .h(px(3.0))
                                                                            .w(px(40.0))
                                                                            .bg(screen_glow),
                                                                    ),
                                                            ),
                                                    )
                                                    // Bot nameplate
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .justify_between()
                                                            .child(
                                                                div()
                                                                    .font_family(mono.clone())
                                                                    .font_weight(FontWeight::SEMIBOLD)
                                                                    .child(seat.bot_name.clone()),
                                                            )
                                                            .child(
                                                                div()
                                                                    .font_family(mono.clone())
                                                                    .text_size(px(11.0))
                                                                    .text_color(if seat.activity == Activity::Waiting {
                                                                        theme::turn()
                                                                    } else if seat.activity == Activity::Done {
                                                                        theme::done()
                                                                    } else {
                                                                        theme::faint()
                                                                    })
                                                                    .child(seat.activity.label()),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(12.0))
                                                            .text_color(theme::muted())
                                                            .h(px(18.0))
                                                            .overflow_hidden()
                                                            .whitespace_nowrap()
                                                            .child(if seat.task_title.is_empty() {
                                                                seat.role.clone()
                                                            } else {
                                                                seat.task_title.clone()
                                                            }),
                                                    )
                                            }),
                                    )
                            })),
                    ),
            )
    }
}
