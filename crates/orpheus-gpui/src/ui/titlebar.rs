//! Client-side window decorations and desktop-adaptive titlebar controls.

#[cfg(target_os = "linux")]
use std::path::Path;
use std::path::PathBuf;
use std::sync::OnceLock;

use gpui::{
    AnyElement, App, BoxShadow, Corners, CursorStyle, Decorations, ElementId, IntoElement,
    MouseButton, Pixels, ResizeEdge, SharedString, Tiling, Window, WindowButton,
    WindowButtonLayout, WindowControlArea, WindowControls, div, img, point, prelude::*, px, rgba,
    svg,
};

use crate::state::View;
use crate::theme;

pub const SHADOW_SIZE: Pixels = px(12.0);
pub const BORDER_RADIUS: Pixels = px(12.0);
pub const TITLEBAR_HEIGHT: Pixels = px(36.0);

const CLOSE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="black" stroke-width="1.5" stroke-linecap="round"><path d="M3.5 3.5l9 9M12.5 3.5l-9 9"/></svg>"#;
const MINIMIZE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="black" stroke-width="1.5" stroke-linecap="round"><path d="M3 8.5h10"/></svg>"#;
const MAXIMIZE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="black" stroke-width="1.5" stroke-linejoin="round"><rect x="3.5" y="3.5" width="9" height="9" rx="1.5"/></svg>"#;
const RESTORE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="black" stroke-width="1.4" stroke-linejoin="round"><rect x="2.5" y="5.5" width="8" height="8" rx="1.5"/><path d="M5.5 5.5V3.5a1 1 0 0 1 1-1h6a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1h-1"/></svg>"#;

#[derive(Clone)]
struct ButtonImages {
    normal: PathBuf,
    hover: PathBuf,
    active: PathBuf,
    backdrop: PathBuf,
    backdrop_hover: PathBuf,
}

struct ThemeButtons {
    close: ButtonImages,
    minimize: ButtonImages,
    maximize: ButtonImages,
    restore: ButtonImages,
}

fn theme_buttons() -> Option<&'static ThemeButtons> {
    static BUTTONS: OnceLock<Option<ThemeButtons>> = OnceLock::new();
    BUTTONS.get_or_init(detect_theme_buttons).as_ref()
}

fn detect_theme_buttons() -> Option<ThemeButtons> {
    #[cfg(target_os = "linux")]
    {
        detect_linux_theme_buttons()
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

#[cfg(target_os = "linux")]
fn detect_linux_theme_buttons() -> Option<ThemeButtons> {
    let name = gtk_theme_name()?;
    let suffix = if prefers_dark_theme(&name) {
        "-dark"
    } else {
        ""
    };
    let dir = find_theme_assets_dir(&name, suffix)?;
    let close = button_images(&dir, "close", suffix)?;
    let minimize = button_images(&dir, "minimize", suffix)?;
    let maximize = button_images(&dir, "maximize", suffix)?;
    let restore = button_images(&dir, "restore", suffix).unwrap_or_else(|| maximize.clone());
    Some(ThemeButtons {
        close,
        minimize,
        maximize,
        restore,
    })
}

#[cfg(target_os = "linux")]
fn gtk_theme_name() -> Option<String> {
    if let Ok(raw) = std::env::var("GTK_THEME") {
        let name = raw.split(':').next().unwrap_or("").trim();
        if !name.is_empty() {
            return Some(name.to_string());
        }
    }
    if let Ok(output) = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "gtk-theme"])
        .output()
        && output.status.success()
    {
        let name = String::from_utf8_lossy(&output.stdout)
            .trim()
            .trim_matches(|c| c == '\'' || c == '"')
            .to_string();
        if !name.is_empty() {
            return Some(name);
        }
    }
    let home = std::env::var_os("HOME")?;
    for rel in [
        ".config/gtk-4.0/settings.ini",
        ".config/gtk-3.0/settings.ini",
    ] {
        if let Some(name) = read_ini_value(&PathBuf::from(&home).join(rel), "gtk-theme-name") {
            return Some(name);
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn prefers_dark_theme(theme_name: &str) -> bool {
    if theme_name.to_ascii_lowercase().contains("dark") {
        return true;
    }
    if let Ok(output) = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "color-scheme"])
        .output()
        && output.status.success()
        && String::from_utf8_lossy(&output.stdout)
            .to_ascii_lowercase()
            .contains("prefer-dark")
    {
        return true;
    }
    let Some(home) = std::env::var_os("HOME") else {
        return false;
    };
    [
        ".config/gtk-4.0/settings.ini",
        ".config/gtk-3.0/settings.ini",
    ]
    .into_iter()
    .any(|rel| {
        read_ini_value(
            &PathBuf::from(&home).join(rel),
            "gtk-application-prefer-dark-theme",
        )
        .is_some_and(|value| value.eq_ignore_ascii_case("true"))
    })
}

#[cfg(target_os = "linux")]
fn read_ini_value(path: &Path, key: &str) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    text.lines().find_map(|line| {
        let (k, v) = line.split_once('=')?;
        (k.trim() == key).then(|| v.trim().trim_matches('"').to_string())
    })
}

#[cfg(target_os = "linux")]
fn find_theme_assets_dir(theme_name: &str, suffix: &str) -> Option<PathBuf> {
    let mut roots = Vec::new();
    if let Some(data_home) = std::env::var_os("XDG_DATA_HOME") {
        roots.push(PathBuf::from(data_home).join("themes"));
    }
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(&home).join(".local/share/themes"));
        roots.push(PathBuf::from(home).join(".themes"));
    }
    if let Some(data_dirs) = std::env::var_os("XDG_DATA_DIRS") {
        roots.extend(std::env::split_paths(&data_dirs).map(|dir| dir.join("themes")));
    } else {
        roots.push(PathBuf::from("/usr/local/share/themes"));
        roots.push(PathBuf::from("/usr/share/themes"));
    }
    for root in roots {
        let theme = root.join(theme_name);
        for sub in ["gtk-3.0/windows-assets", "gtk-4.0/windows-assets"] {
            let dir = theme.join(sub);
            if find_asset_path(&dir, "titlebutton-close", suffix).is_some() {
                return Some(dir);
            }
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn find_asset_path(dir: &Path, stem: &str, suffix: &str) -> Option<PathBuf> {
    let suffixes: &[&str] = if suffix.is_empty() {
        &[""]
    } else {
        &[suffix, ""]
    };
    suffixes.iter().find_map(|suf| {
        let path = dir.join(format!("{stem}{suf}.png"));
        path.is_file().then_some(path)
    })
}

#[cfg(target_os = "linux")]
fn button_images(dir: &Path, kind: &str, suffix: &str) -> Option<ButtonImages> {
    let stem = format!("titlebutton-{kind}");
    let normal = find_asset_path(dir, &stem, suffix)?;
    let hover =
        find_asset_path(dir, &format!("{stem}-hover"), suffix).unwrap_or_else(|| normal.clone());
    let active =
        find_asset_path(dir, &format!("{stem}-active"), suffix).unwrap_or_else(|| hover.clone());
    let backdrop =
        find_asset_path(dir, &format!("{stem}-backdrop"), suffix).unwrap_or_else(|| normal.clone());
    let backdrop_hover = find_asset_path(dir, &format!("{stem}-backdrop-hover"), suffix)
        .unwrap_or_else(|| hover.clone());
    Some(ButtonImages {
        normal,
        hover,
        active,
        backdrop,
        backdrop_hover,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

/// Computes the per-corner radius given tiling and maximization state.
pub fn corner_radii(tiling: Tiling, maximized: bool) -> Corners<Pixels> {
    if maximized {
        return Corners::all(px(0.0));
    }
    Corners {
        top_left: if !tiling.top && !tiling.left {
            BORDER_RADIUS
        } else {
            px(0.0)
        },
        top_right: if !tiling.top && !tiling.right {
            BORDER_RADIUS
        } else {
            px(0.0)
        },
        bottom_left: if !tiling.bottom && !tiling.left {
            BORDER_RADIUS
        } else {
            px(0.0)
        },
        bottom_right: if !tiling.bottom && !tiling.right {
            BORDER_RADIUS
        } else {
            px(0.0)
        },
    }
}

/// Filters a desktop button slot slice according to supported window controls.
pub fn filter_buttons(
    slots: &[Option<WindowButton>],
    controls: WindowControls,
) -> Vec<WindowButton> {
    slots
        .iter()
        .flatten()
        .copied()
        .filter(|b| match b {
            WindowButton::Minimize => controls.minimize,
            WindowButton::Maximize => controls.maximize,
            WindowButton::Close => true,
        })
        .collect()
}

/// Formats the window title for the active view.
pub fn title_for_view(view: &View, agent_title: Option<&str>) -> String {
    match view {
        View::Board => "Orpheus".into(),
        View::Agent { .. } => match agent_title.map(str::trim).filter(|t| !t.is_empty()) {
            Some(title) => format!("Orpheus — {title}"),
            None => "Orpheus".into(),
        },
        View::Race { .. } => "Orpheus — Race".into(),
        View::Bots { .. } => "Orpheus — Bots".into(),
        View::Office => "Orpheus — Office".into(),
        View::Archive => "Orpheus — Archive".into(),
        View::Spend => "Orpheus — Spend".into(),
        View::Automations => "Orpheus — Automations".into(),
        View::Settings => "Orpheus — Settings".into(),
    }
}

fn button_metrics() -> (f32, f32, f32) {
    if theme_buttons().is_some() {
        (8.0, 24.0, 0.0)
    } else {
        (8.0, 26.0, 4.0)
    }
}

fn group_width(count: usize) -> f32 {
    if count == 0 {
        return 0.0;
    }
    let (padding, cell, gap) = button_metrics();
    padding * 2.0 + count as f32 * cell + count.saturating_sub(1) as f32 * gap
}

fn theme_button_images(button: WindowButton, maximized: bool) -> Option<&'static ButtonImages> {
    let buttons = theme_buttons()?;
    Some(match button {
        WindowButton::Close => &buttons.close,
        WindowButton::Minimize => &buttons.minimize,
        WindowButton::Maximize if maximized => &buttons.restore,
        WindowButton::Maximize => &buttons.maximize,
    })
}

fn themed_icon(group: SharedString, images: &ButtonImages, active: bool) -> AnyElement {
    let normal = if active {
        &images.normal
    } else {
        &images.backdrop
    };
    let hover = if active {
        &images.hover
    } else {
        &images.backdrop_hover
    };
    let pressed = if active {
        &images.active
    } else {
        &images.backdrop
    };
    div()
        .relative()
        .w(px(16.0))
        .h(px(16.0))
        .child(
            img(normal.clone())
                .absolute()
                .w(px(16.0))
                .h(px(16.0))
                .group_hover(group.clone(), |style| style.opacity(0.0)),
        )
        .child(
            img(hover.clone())
                .absolute()
                .w(px(16.0))
                .h(px(16.0))
                .opacity(0.0)
                .group_hover(group.clone(), |style| style.opacity(1.0)),
        )
        .child(
            img(pressed.clone())
                .absolute()
                .w(px(16.0))
                .h(px(16.0))
                .opacity(0.0)
                .group_active(group, |style| style.opacity(1.0)),
        )
        .into_any_element()
}

fn control_button(
    id: impl Into<ElementId>,
    group: SharedString,
    button: WindowButton,
    maximized: bool,
    active: bool,
) -> AnyElement {
    let (_, cell, _) = button_metrics();
    let (area, bytes, is_close) = match button {
        WindowButton::Close => (WindowControlArea::Close, CLOSE_SVG, true),
        WindowButton::Minimize => (WindowControlArea::Min, MINIMIZE_SVG, false),
        WindowButton::Maximize => (
            WindowControlArea::Max,
            if maximized { RESTORE_SVG } else { MAXIMIZE_SVG },
            false,
        ),
    };

    let themed = theme_button_images(button, maximized);
    let icon = if let Some(images) = themed {
        themed_icon(group.clone(), images, active)
    } else {
        let icon_color = if active {
            theme::muted()
        } else {
            theme::faint()
        };
        let hover_icon_color = if is_close {
            theme::del()
        } else {
            theme::text()
        };
        svg()
            .data(bytes)
            .size(px(16.0))
            .text_color(icon_color)
            .group_hover(group.clone(), move |style| {
                style.text_color(hover_icon_color)
            })
            .into_any_element()
    };

    let container = div()
        .id(id)
        .group(group)
        .w(px(cell))
        .h(px(cell))
        .rounded(px(6.0))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .window_control_area(area);
    let container = if themed.is_some() {
        container
    } else {
        container
            .when(is_close, |d| {
                d.hover(|s| s.bg(theme::del_soft()))
                    .active(|s| s.bg(theme::del()))
            })
            .when(!is_close, |d| {
                d.hover(|s| s.bg(theme::s3()))
                    .active(|s| s.bg(theme::line()))
            })
    };

    container
        .on_mouse_down(MouseButton::Left, |_, _, cx| {
            cx.stop_propagation();
        })
        .on_click(move |_, window, _| match button {
            WindowButton::Close => window.remove_window(),
            WindowButton::Minimize => window.minimize_window(),
            WindowButton::Maximize => window.zoom_window(),
        })
        .child(icon)
        .into_any_element()
}

fn render_button_group(
    side: Side,
    buttons: &[WindowButton],
    maximized: bool,
    active: bool,
) -> AnyElement {
    let prefix = match side {
        Side::Left => "csd-left",
        Side::Right => "csd-right",
    };
    let (padding, _, gap) = button_metrics();
    div()
        .px(px(padding))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(gap))
        .flex_none()
        .children(buttons.iter().map(|&button| {
            let id = format!("{prefix}-{}", button.id());
            let group = SharedString::from(id.clone());
            control_button(id, group, button, maximized, active)
        }))
        .into_any_element()
}

fn render_titlebar(
    window: &Window,
    cx: &App,
    title: SharedString,
    decorations: Decorations,
    maximized: bool,
) -> AnyElement {
    let active = window.is_window_active();
    let controls = window.window_controls();
    let is_client = matches!(decorations, Decorations::Client { .. });

    let layout = if is_client {
        cx.button_layout().unwrap_or_else(default_button_layout)
    } else {
        WindowButtonLayout {
            left: [None; 3],
            right: [None; 3],
        }
    };

    let left_buttons = filter_buttons(&layout.left, controls);
    let right_buttons = filter_buttons(&layout.right, controls);

    let left_width = if !left_buttons.is_empty() {
        group_width(left_buttons.len())
    } else if !is_client && cfg!(target_os = "macos") {
        72.0
    } else {
        0.0
    };
    let right_width = if right_buttons.is_empty() {
        0.0
    } else {
        group_width(right_buttons.len())
    };

    let title_color = if active {
        theme::muted()
    } else {
        theme::faint()
    };
    let allow_maximize = controls.maximize;
    let allow_menu = controls.window_menu;

    div()
        .id("csd-titlebar")
        .w_full()
        .h(TITLEBAR_HEIGHT)
        .flex_none()
        .bg(theme::s1())
        .border_b_1()
        .border_color(theme::line())
        .flex()
        .flex_row()
        .items_center()
        .window_control_area(WindowControlArea::Drag)
        .on_mouse_down(MouseButton::Left, move |ev, window, _| {
            if ev.click_count >= 2 {
                if allow_maximize {
                    window.zoom_window();
                }
            } else {
                window.start_window_move();
            }
        })
        .on_mouse_down(MouseButton::Right, move |ev, window, _| {
            if allow_menu {
                window.show_window_menu(ev.position);
            }
        })
        .when(!left_buttons.is_empty(), |d| {
            d.child(render_button_group(
                Side::Left,
                &left_buttons,
                maximized,
                active,
            ))
        })
        .when(left_buttons.is_empty() && left_width > 0.0, |d| {
            d.child(div().w(px(left_width)).flex_none())
        })
        .when(left_buttons.is_empty() && right_width > 0.0, |d| {
            // Mirror right controls on the left so the title remains centered.
            d.child(div().w(px(right_width)).flex_none())
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .px(px(10.0))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(title_color)
                        .truncate()
                        .child(title),
                ),
        )
        .when(!right_buttons.is_empty(), |d| {
            d.child(render_button_group(
                Side::Right,
                &right_buttons,
                maximized,
                active,
            ))
        })
        .when(right_buttons.is_empty() && left_width > 0.0, |d| {
            // Mirror left controls on the right so the title remains centered.
            d.child(div().w(px(left_width)).flex_none())
        })
        .into_any_element()
}

fn default_button_layout() -> WindowButtonLayout {
    WindowButtonLayout {
        left: [None; 3],
        right: [
            Some(WindowButton::Minimize),
            Some(WindowButton::Maximize),
            Some(WindowButton::Close),
        ],
    }
}

fn resize_handle(
    id: &'static str,
    edge: ResizeEdge,
    cursor: CursorStyle,
    configure: impl FnOnce(gpui::Stateful<gpui::Div>) -> gpui::Stateful<gpui::Div>,
) -> AnyElement {
    configure(div().id(id))
        .absolute()
        .cursor(cursor)
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            cx.stop_propagation();
            window.start_window_resize(edge);
        })
        .into_any_element()
}

fn add_resize_handles(container: gpui::Div, tiling: Tiling) -> gpui::Div {
    let band = px(6.0);
    let edge_offset = SHADOW_SIZE - px(4.0);
    let corner_offset = SHADOW_SIZE - px(5.0);
    let corner_size = px(12.0);
    let span_inset = SHADOW_SIZE + px(4.0);

    container
        .when(!tiling.top, |d| {
            d.child(resize_handle(
                "csd-resize-t",
                ResizeEdge::Top,
                CursorStyle::ResizeUpDown,
                |h| {
                    h.top(edge_offset)
                        .left(span_inset)
                        .right(span_inset)
                        .h(band)
                },
            ))
        })
        .when(!tiling.bottom, |d| {
            d.child(resize_handle(
                "csd-resize-b",
                ResizeEdge::Bottom,
                CursorStyle::ResizeUpDown,
                |h| {
                    h.bottom(edge_offset)
                        .left(span_inset)
                        .right(span_inset)
                        .h(band)
                },
            ))
        })
        .when(!tiling.left, |d| {
            d.child(resize_handle(
                "csd-resize-l",
                ResizeEdge::Left,
                CursorStyle::ResizeLeftRight,
                |h| {
                    h.left(edge_offset)
                        .top(span_inset)
                        .bottom(span_inset)
                        .w(band)
                },
            ))
        })
        .when(!tiling.right, |d| {
            d.child(resize_handle(
                "csd-resize-r",
                ResizeEdge::Right,
                CursorStyle::ResizeLeftRight,
                |h| {
                    h.right(edge_offset)
                        .top(span_inset)
                        .bottom(span_inset)
                        .w(band)
                },
            ))
        })
        .when(!tiling.top && !tiling.left, |d| {
            d.child(resize_handle(
                "csd-resize-tl",
                ResizeEdge::TopLeft,
                CursorStyle::ResizeUpLeftDownRight,
                |h| h.top(corner_offset).left(corner_offset).size(corner_size),
            ))
        })
        .when(!tiling.top && !tiling.right, |d| {
            d.child(resize_handle(
                "csd-resize-tr",
                ResizeEdge::TopRight,
                CursorStyle::ResizeUpRightDownLeft,
                |h| h.top(corner_offset).right(corner_offset).size(corner_size),
            ))
        })
        .when(!tiling.bottom && !tiling.left, |d| {
            d.child(resize_handle(
                "csd-resize-bl",
                ResizeEdge::BottomLeft,
                CursorStyle::ResizeUpRightDownLeft,
                |h| {
                    h.bottom(corner_offset)
                        .left(corner_offset)
                        .size(corner_size)
                },
            ))
        })
        .when(!tiling.bottom && !tiling.right, |d| {
            d.child(resize_handle(
                "csd-resize-br",
                ResizeEdge::BottomRight,
                CursorStyle::ResizeUpLeftDownRight,
                |h| {
                    h.bottom(corner_offset)
                        .right(corner_offset)
                        .size(corner_size)
                },
            ))
        })
}

/// Wraps the root application body in client-side decorations and a themed titlebar.
pub fn wrap_window(
    window: &mut Window,
    cx: &App,
    title: impl Into<SharedString>,
    body: AnyElement,
) -> AnyElement {
    let decorations = window.window_decorations();
    let maximized = window.is_maximized();
    let active = window.is_window_active();
    let title: SharedString = title.into();

    let titlebar = render_titlebar(window, cx, title, decorations, maximized);

    let effective_tiling = match decorations {
        Decorations::Client { tiling } => Some(if maximized { Tiling::tiled() } else { tiling }),
        Decorations::Server => None,
    };

    let Some(tiling) = effective_tiling else {
        window.set_client_inset(px(0.0));
        window.set_client_corner_radii(Corners::all(px(0.0)));
        return div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::bg())
            .text_color(theme::text())
            .child(titlebar)
            .child(div().flex_1().w_full().min_h_0().relative().child(body))
            .into_any_element();
    };

    let radii = corner_radii(tiling, maximized);
    window.set_client_inset(SHADOW_SIZE);
    window.set_client_corner_radii(radii);

    let border_color = if active {
        theme::line2()
    } else {
        theme::line()
    };

    let shadow = if tiling.is_tiled() || maximized {
        Vec::new()
    } else {
        vec![BoxShadow {
            color: if active {
                rgba(0x00000088).into()
            } else {
                rgba(0x0000004d).into()
            },
            offset: point(px(0.0), px(3.0)),
            blur_radius: px(9.0),
            spread_radius: px(0.0),
            inset: false,
        }]
    };

    let inner = div()
        .size_full()
        .flex()
        .flex_col()
        .bg(theme::bg())
        .text_color(theme::text())
        .overflow_hidden()
        .rounded_tl(radii.top_left)
        .rounded_tr(radii.top_right)
        .rounded_bl(radii.bottom_left)
        .rounded_br(radii.bottom_right)
        .when(!tiling.top, |d| d.border_t_1().border_color(border_color))
        .when(!tiling.bottom, |d| {
            d.border_b_1().border_color(border_color)
        })
        .when(!tiling.left, |d| d.border_l_1().border_color(border_color))
        .when(!tiling.right, |d| d.border_r_1().border_color(border_color))
        .shadow(shadow)
        .child(titlebar)
        .child(div().flex_1().w_full().min_h_0().relative().child(body));

    let outer = div()
        .size_full()
        .relative()
        .when(!tiling.top, |d| d.pt(SHADOW_SIZE))
        .when(!tiling.bottom, |d| d.pb(SHADOW_SIZE))
        .when(!tiling.left, |d| d.pl(SHADOW_SIZE))
        .when(!tiling.right, |d| d.pr(SHADOW_SIZE))
        .child(inner);

    let outer = if !maximized && window.is_resizable() {
        add_resize_handles(outer, tiling)
    } else {
        outer
    };

    outer.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn finds_theme_button_image_set_with_state_fallbacks() {
        let dir =
            std::env::temp_dir().join(format!("orpheus-titlebar-assets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for file in [
            "titlebutton-close-dark.png",
            "titlebutton-close-hover-dark.png",
        ] {
            std::fs::write(dir.join(file), b"png").unwrap();
        }
        let images = button_images(&dir, "close", "-dark").unwrap();
        assert_eq!(images.normal, dir.join("titlebutton-close-dark.png"));
        assert_eq!(images.hover, dir.join("titlebutton-close-hover-dark.png"));
        assert_eq!(images.active, images.hover);
        assert_eq!(images.backdrop, images.normal);
        assert_eq!(images.backdrop_hover, images.hover);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn title_for_view_uses_agent_title_or_falls_back() {
        let agent = View::Agent {
            id: "a1".into(),
            initial_tab: None,
        };
        assert_eq!(
            title_for_view(&agent, Some("  fix parser  ")),
            "Orpheus — fix parser"
        );
        assert_eq!(title_for_view(&agent, Some("   ")), "Orpheus");
        assert_eq!(title_for_view(&agent, None), "Orpheus");
        assert_eq!(title_for_view(&View::Board, None), "Orpheus");
        assert_eq!(title_for_view(&View::Settings, None), "Orpheus — Settings");
    }

    #[test]
    fn gnome_left_button_layout_preserves_order_and_controls() {
        let layout = WindowButtonLayout {
            left: [
                Some(WindowButton::Close),
                Some(WindowButton::Minimize),
                Some(WindowButton::Maximize),
            ],
            right: [None; 3],
        };
        let all = filter_buttons(&layout.left, WindowControls::default());
        assert_eq!(
            all,
            vec![
                WindowButton::Close,
                WindowButton::Minimize,
                WindowButton::Maximize,
            ]
        );

        let no_min = filter_buttons(
            &layout.left,
            WindowControls {
                minimize: false,
                maximize: true,
                fullscreen: true,
                window_menu: true,
            },
        );
        assert_eq!(no_min, vec![WindowButton::Close, WindowButton::Maximize]);
    }

    #[test]
    fn corner_radii_collapse_on_tiled_or_maximized_edges() {
        assert_eq!(
            corner_radii(Tiling::default(), false),
            Corners::all(BORDER_RADIUS)
        );
        assert_eq!(corner_radii(Tiling::default(), true), Corners::all(px(0.0)));
        let left_tiled = Tiling {
            top: true,
            bottom: true,
            left: true,
            right: false,
        };
        assert_eq!(corner_radii(left_tiled, false), Corners::all(px(0.0)));

        let top_only = Tiling {
            top: true,
            ..Tiling::default()
        };
        assert_eq!(
            corner_radii(top_only, false),
            Corners {
                top_left: px(0.0),
                top_right: px(0.0),
                bottom_left: BORDER_RADIUS,
                bottom_right: BORDER_RADIUS,
            }
        );
    }
}
