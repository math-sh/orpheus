//! Archived tasks view matching `app/src/views/Archive.tsx`.

use gpui::{AsyncApp, Context, Entity, FontWeight, Window, div, img, prelude::*, px};
use orpheus_core::hub::Archived;

use crate::rpc;
use crate::state::AppModel;
use crate::state::board::{base_name, format_timestamp, kind_slug};
use crate::theme;
use crate::ui::primitives::{BtnKind, avatar, btn};

pub struct ArchiveView {
    model: Entity<AppModel>,
    list: Option<Vec<Archived>>,
}

impl ArchiveView {
    pub fn new(model: Entity<AppModel>, cx: &mut Context<Self>) -> Self {
        let mut view = Self { model, list: None };
        view.load(cx);
        view
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        let client = self.model.read(cx).client.clone();
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { rpc::list_archived(&client) })
                .await;
            let _ = this.update(cx, |this, cx| match res {
                Ok(list) => {
                    this.list = Some(list);
                    cx.notify();
                }
                Err(e) => {
                    this.model
                        .update(cx, |m, cx| m.fail("Could not list archived tasks", e, cx));
                }
            });
        })
        .detach();
    }

    fn restore(&mut self, id: String, title: String, cx: &mut Context<Self>) {
        let client = self.model.read(cx).client.clone();
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { rpc::unarchive_agent(&client, &id) })
                .await;
            let _ = this.update(cx, |this, cx| match res {
                Ok(_) => {
                    this.load(cx);
                    this.model.update(cx, |m, cx| {
                        let shown = if title.is_empty() { "untitled" } else { &title };
                        m.toast(format!("“{shown}” is back on the board."), None, false, cx);
                    });
                }
                Err(e) => {
                    this.model
                        .update(cx, |m, cx| m.fail("Could not restore the task", e, cx));
                }
            });
        })
        .detach();
    }
}

impl Render for ArchiveView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mono = theme::font_mono(cx);
        let count_str = self
            .list
            .as_ref()
            .filter(|l| !l.is_empty())
            .map(|l| format!("{} {}", l.len(), if l.len() == 1 { "task" } else { "tasks" }))
            .unwrap_or_default();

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
                            .child("Archived"),
                    )
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_size(px(12.0))
                            .text_color(theme::faint())
                            .child(count_str),
                    ),
            )
            .child(
                div()
                    .id("archive-scroll")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .when(self.list.as_ref().is_some_and(Vec::is_empty), |d| {
                        d.child(
                            div()
                                .py(px(60.0))
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(px(12.0))
                                .child(img("sprites/filo.svg").w(px(46.0)).h(px(42.0)))
                                .child(div().text_color(theme::faint()).child("Nothing archived yet.")),
                        )
                    })
                    .when_some(self.list.as_ref(), |d, list| {
                        d.children(list.iter().enumerate().map(|(i, item)| {
                            let a = &item.agent;
                            let who = a
                                .bot
                                .clone()
                                .unwrap_or_else(|| kind_slug(a.kind).to_string());
                            let branch = a
                                .branch
                                .as_deref()
                                .map(|b| format!(" · {b}"))
                                .unwrap_or_default();
                            let wt = if a.worktree.is_some() && !item.worktree_exists {
                                " · worktree removed"
                            } else {
                                ""
                            };
                            let aid = a.id.clone();
                            let title = a.title.clone();

                            div()
                                .p(px(12.0))
                                .rounded(px(10.0))
                                .bg(theme::s2())
                                .border_1()
                                .border_color(theme::line())
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(12.0))
                                .child(avatar(a.bot.as_deref(), 28.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .child(if a.title.is_empty() {
                                                    "untitled".to_string()
                                                } else {
                                                    a.title.clone()
                                                }),
                                        )
                                        .child(
                                            div()
                                                .font_family(mono.clone())
                                                .text_size(px(12.0))
                                                .text_color(theme::faint())
                                                .child(format!(
                                                    "{who} · {}{branch}{wt}",
                                                    base_name(&a.project)
                                                )),
                                        ),
                                )
                                .child(
                                    div()
                                        .font_family(mono.clone())
                                        .text_size(px(12.0))
                                        .text_color(theme::faint())
                                        .child(format_timestamp(a.created_at)),
                                )
                                .child(
                                    btn(("arch-restore", i), BtnKind::Default, true)
                                        .child("Restore")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.restore(aid.clone(), title.clone(), cx);
                                        })),
                                )
                        }))
                    }),
            )
    }
}
