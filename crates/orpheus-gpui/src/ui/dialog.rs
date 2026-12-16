//! Modal scrim + centered dialog container.

use gpui::{AnyElement, Div, ElementId, MouseButton, Stateful, div, prelude::*, px};

use crate::theme;

pub fn dialog_scrim(
    id: impl Into<ElementId>,
    width_px: f32,
    on_close: impl Fn(&mut gpui::Window, &mut gpui::App) + 'static,
    body: AnyElement,
) -> Stateful<Div> {
    let on_close_bg = std::rc::Rc::new(on_close);
    div()
        .id(id)
        .absolute()
        .inset_0()
        .bg(theme::scrim())
        .flex()
        .flex_col()
        .items_center()
        .pt(px(80.0))
        .occlude()
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            on_close_bg(window, cx);
        })
        .child(
            div()
                .w(px(width_px))
                .max_w(px(720.0))
                .max_h(px(680.0))
                .bg(theme::s1())
                .border_1()
                .border_color(theme::line2())
                .rounded(px(16.0))
                .shadow_lg()
                .overflow_hidden()
                .flex()
                .flex_col()
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .child(body),
        )
}
