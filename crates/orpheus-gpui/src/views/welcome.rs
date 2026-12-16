//! First-launch onboarding view matching `app/src/views/Welcome.tsx`.

use gpui::{AnyElement, AsyncApp, FontWeight, div, img, prelude::*, px};

use crate::rpc;
use crate::state::AppModel;
use crate::theme;
use crate::ui::primitives::{BtnKind, btn};

const STEPS: [(&str, &str); 3] = [
    ("Add a project", "Pick a folder with a git repository."),
    (
        "Create a task",
        "Describe what you want; the agent works on a separate branch.",
    ),
    (
        "Answer when it lights up",
        "When an agent needs you, the lyre string turns amber.",
    ),
];

pub fn pick_and_add_project(model: gpui::Entity<AppModel>, cx: &mut gpui::App) {
    let client = model.read(cx).client.clone();
    let weak = model.downgrade();
    let rx = cx.prompt_for_paths(gpui::PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: Some("Choose project folder".into()),
    });
    cx.spawn(async move |cx: &mut AsyncApp| {
        let picked = rx
            .await
            .ok()
            .and_then(Result::ok)
            .flatten()
            .and_then(|v| v.into_iter().next());
        let Some(path) = picked else {
            return;
        };
        let path_str = path.to_string_lossy().into_owned();
        let res = cx
            .background_executor()
            .spawn(async move { rpc::add_project(&client, &path_str) })
            .await;
        let _ = weak.update(cx, |this: &mut AppModel, cx| match res {
            Ok(_) => this.reload_projects(cx),
            Err(e) => this.fail("Could not add the project", e, cx),
        });
    })
    .detach();
}

pub fn render_welcome(model: gpui::Entity<AppModel>, _cx: &mut gpui::App) -> AnyElement {
    let model_btn = model.clone();
    div()
        .flex_1()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .p(px(32.0))
        .child(
            div()
                .w(px(560.0))
                .max_w_full()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(28.0))
                .child(img("sprites/filo-singing.svg").w(px(138.0)).h(px(126.0)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(12.0))
                        .child(
                            div()
                                .text_size(px(38.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::text())
                                .child("Welcome to Orpheus"),
                        )
                        .child(
                            div()
                                .text_size(px(16.0))
                                .text_color(theme::muted())
                                .text_center()
                                .child("Each task gets its own agent and git worktree. You follow along on the board and only step in when it's your turn."),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .p(px(20.0))
                        .rounded(px(14.0))
                        .border_1()
                        .border_color(theme::line())
                        .bg(theme::s1())
                        .flex()
                        .flex_col()
                        .gap(px(16.0))
                        .children(STEPS.iter().enumerate().map(|(i, (title, text))| {
                            div()
                                .flex()
                                .flex_row()
                                .items_start()
                                .gap(px(14.0))
                                .child(
                                    div()
                                        .size(px(28.0))
                                        .rounded_full()
                                        .border_1()
                                        .border_color(if i == 0 {
                                            theme::text()
                                        } else {
                                            theme::line2()
                                        })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(13.0))
                                        .text_color(if i == 0 {
                                            theme::text()
                                        } else {
                                            theme::muted()
                                        })
                                        .flex_none()
                                        .child(format!("{}", i + 1)),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme::text())
                                                .child(*title),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(13.0))
                                                .text_color(theme::muted())
                                                .child(*text),
                                        ),
                                )
                        })),
                )
                .child(
                    btn("welcome-choose-project", BtnKind::White, false)
                        .h(px(40.0))
                        .px(px(18.0))
                        .child("Choose project folder")
                        .on_click(move |_, _, cx| {
                            pick_and_add_project(model_btn.clone(), cx);
                        }),
                ),
        )
        .into_any_element()
}
