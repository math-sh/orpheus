//! Native GPUI terminal emulator backed by `alacritty_terminal` and daemon PTY streams.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};

use alacritty_terminal::Term;
use alacritty_terminal::event::{Event as TermEvent, EventListener};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Point as TermPoint, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{Config, TermMode, viewport_to_point};
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor, Processor, Rgb};
use gpui::{
    App, Bounds, ClipboardEntry, ClipboardItem, Context, CursorStyle, ExternalPaths, FocusHandle,
    Focusable, Font, FontStyle, FontWeight, Hsla, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, ScrollDelta, ScrollEvent, SharedString,
    TextAlign, TextRun, UnderlineStyle, Window, canvas, div, fill, point, prelude::*, px, rgb,
    rgba, size,
};
use orpheus_core::client::{Client, Terminal as DaemonTerminal};

use crate::daemon_client;
use crate::rpc;
use crate::state::board::insert_paths;
use crate::theme;

#[derive(Clone)]
struct TermDims {
    cols: usize,
    lines: usize,
}

impl Dimensions for TermDims {
    fn total_lines(&self) -> usize {
        self.lines
    }
    fn screen_lines(&self) -> usize {
        self.lines
    }
    fn columns(&self) -> usize {
        self.cols
    }
}

#[derive(Clone)]
struct EventProxy {
    tx: mpsc::Sender<TermEvent>,
}

impl EventListener for EventProxy {
    fn send_event(&self, event: TermEvent) {
        let _ = self.tx.send(event);
    }
}

pub struct TerminalView {
    pub agent_id: String,
    pub focus_handle: FocusHandle,
    client: Client,
    data_dir: PathBuf,
    agent_keys: bool,
    pub gone: bool,
    term: Term<EventProxy>,
    parser: Processor,
    event_rx: mpsc::Receiver<TermEvent>,
    _attachment: Option<DaemonTerminal>,
    cols: u16,
    rows: u16,
    cell_width: Pixels,
    cell_height: Pixels,
    last_bounds: Option<Bounds<Pixels>>,
    selecting: bool,
}

impl TerminalView {
    pub fn new(
        agent_id: String,
        client: Client,
        data_dir: PathBuf,
        agent_keys: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let (event_tx, event_rx) = mpsc::channel();
        let proxy = EventProxy { tx: event_tx };
        let cols = 100usize;
        let rows = 30usize;
        let term = Term::new(Config::default(), &TermDims { cols, lines: rows }, proxy);

        let mut view = Self {
            agent_id: agent_id.clone(),
            focus_handle: cx.focus_handle(),
            client: client.clone(),
            data_dir,
            agent_keys,
            gone: false,
            term,
            parser: Processor::new(),
            event_rx,
            _attachment: None,
            cols: cols as u16,
            rows: rows as u16,
            cell_width: px(7.8),
            cell_height: px(18.0),
            last_bounds: None,
            selecting: false,
        };
        view.attach_stream(cx);
        view
    }

    pub fn attach_stream(&mut self, cx: &mut Context<Self>) {
        let (tx, rx) = mpsc::channel::<Option<Vec<u8>>>();
        let tx_chunk = tx.clone();
        match self.client.attach(&self.agent_id, move |bytes| {
            let _ = tx_chunk.send(Some(bytes));
        }) {
            Ok(handle) => {
                self._attachment = Some(handle);
                self.gone = false;
                let rx = Arc::new(Mutex::new(rx));
                let agent_id = self.agent_id.clone();
                let client = self.client.clone();
                cx.spawn(async move |this, cx| {
                    let mut first = true;
                    loop {
                        let rx_clone = rx.clone();
                        let batch = cx
                            .background_executor()
                            .spawn(async move {
                                let guard = rx_clone.lock().unwrap();
                                let Ok(first_msg) = guard.recv() else {
                                    return None;
                                };
                                let mut chunks = vec![first_msg];
                                while let Ok(more) = guard.try_recv() {
                                    chunks.push(more);
                                    if chunks.len() >= 32 {
                                        break;
                                    }
                                }
                                Some(chunks)
                            })
                            .await;
                        let Some(chunks) = batch else {
                            break;
                        };
                        let res = this.update(cx, |this, cx| {
                            for bytes in chunks.into_iter().flatten() {
                                this.parser.advance(&mut this.term, &bytes);
                                if first {
                                    // Discard queries generated during replay.
                                    while this.event_rx.try_recv().is_ok() {}
                                    first = false;
                                } else {
                                    while let Ok(ev) = this.event_rx.try_recv() {
                                        if let TermEvent::PtyWrite(reply) = ev {
                                            this.send_input(&reply, cx);
                                        }
                                    }
                                }
                            }
                            cx.notify();
                        });
                        if res.is_err() {
                            break;
                        }
                    }
                })
                .detach();

                // Kick a resize so TUI apps redraw cleanly.
                let c = self.cols;
                let r = self.rows;
                cx.background_executor()
                    .spawn(async move {
                        let _ = rpc::pty_resize(&client, &agent_id, c, r.saturating_sub(1).max(1));
                        let _ = rpc::pty_resize(&client, &agent_id, c, r);
                    })
                    .detach();
            }
            Err(_) => {
                self.gone = true;
                cx.notify();
            }
        }
    }

    pub fn focus_entity(term: &gpui::Entity<Self>, window: &mut Window, cx: &mut App) {
        let handle = term.read(cx).focus_handle.clone();
        window.focus(&handle, cx);
    }

    pub fn send_input(&self, data: &str, cx: &App) {
        if data.is_empty() {
            return;
        }
        let client = self.client.clone();
        let id = self.agent_id.clone();
        let data = data.to_string();
        cx.background_executor()
            .spawn(async move {
                let _ = rpc::pty_input(&client, &id, &data);
            })
            .detach();
    }

    pub fn paste_text(&self, text: &str, cx: &App) {
        if text.is_empty() {
            return;
        }
        if self.term.mode().contains(TermMode::BRACKETED_PASTE) {
            let wrapped = format!("\x1b[200~{text}\x1b[201~");
            self.send_input(&wrapped, cx);
        } else {
            self.send_input(text, cx);
        }
    }

    fn resize_if_needed(&mut self, width: Pixels, height: Pixels, cx: &mut Context<Self>) {
        let pad_x = px(20.0);
        let pad_y = px(12.0);
        let usable_w = (width - pad_x * 2.0).max(px(40.0));
        let usable_h = (height - pad_y * 2.0).max(px(40.0));
        let new_cols = (f32::from(usable_w) / f32::from(self.cell_width)).floor().max(10.0) as u16;
        let new_rows = (f32::from(usable_h) / f32::from(self.cell_height)).floor().max(4.0) as u16;
        if new_cols != self.cols || new_rows != self.rows {
            self.cols = new_cols;
            self.rows = new_rows;
            self.term.resize(TermDims {
                cols: new_cols as usize,
                lines: new_rows as usize,
            });
            let client = self.client.clone();
            let id = self.agent_id.clone();
            cx.background_executor()
                .spawn(async move {
                    let _ = rpc::pty_resize(&client, &id, new_cols, new_rows);
                })
                .detach();
        }
    }

    fn point_for_position(&self, pos: Point<Pixels>) -> Option<TermPoint> {
        let bounds = self.last_bounds?;
        let pad_x = px(20.0);
        let pad_y = px(12.0);
        let rel_x = (pos.x - bounds.left() - pad_x).max(px(0.0));
        let rel_y = (pos.y - bounds.top() - pad_y).max(px(0.0));
        let col = (f32::from(rel_x) / f32::from(self.cell_width))
            .floor()
            .min(self.cols.saturating_sub(1) as f32) as usize;
        let row = (f32::from(rel_y) / f32::from(self.cell_height))
            .floor()
            .min(self.rows.saturating_sub(1) as f32) as usize;
        Some(viewport_to_point(
            self.term.grid().display_offset(),
            TermPoint::new(row, Column(col)),
        ))
    }

    fn handle_paste(&self, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else {
            return;
        };
        for entry in item.entries() {
            match entry {
                ClipboardEntry::String(s) => {
                    self.paste_text(s.text(), cx);
                    return;
                }
                ClipboardEntry::Image(img) if self.agent_keys => {
                    let ext = match img.format() {
                        gpui::ImageFormat::Png => "png",
                        gpui::ImageFormat::Jpeg => "jpeg",
                        gpui::ImageFormat::Gif => "gif",
                        gpui::ImageFormat::Webp => "webp",
                        _ => continue,
                    };
                    if let Ok(path) = daemon_client::save_attachment(&self.data_dir, img.bytes(), ext) {
                        self.paste_text(&insert_paths("", 0, &[path]), cx);
                        return;
                    }
                }
                ClipboardEntry::ExternalPaths(paths) => {
                    let list: Vec<String> = paths
                        .paths()
                        .iter()
                        .map(|p| p.to_string_lossy().into_owned())
                        .collect();
                    if !list.is_empty() {
                        self.paste_text(&insert_paths("", 0, &list), cx);
                        return;
                    }
                }
                _ => {}
            }
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.gone {
            return;
        }
        let ks = &event.keystroke;
        let m = &ks.modifiers;

        // Copy / Paste shortcuts
        if (m.control && m.shift && ks.key.eq_ignore_ascii_case("c"))
            || (m.platform && ks.key.eq_ignore_ascii_case("c"))
        {
            if let Some(selected) = self.term.selection_to_string() {
                cx.write_to_clipboard(ClipboardItem::new_string(selected));
            }
            cx.stop_propagation();
            return;
        }
        if (m.control && m.shift && ks.key.eq_ignore_ascii_case("v"))
            || (self.agent_keys && m.control && !m.shift && !m.alt && ks.key.eq_ignore_ascii_case("v"))
            || (m.platform && ks.key.eq_ignore_ascii_case("v"))
        {
            self.handle_paste(cx);
            cx.stop_propagation();
            return;
        }

        if let Some(seq) = encode_keystroke(ks, self.term.mode().contains(TermMode::APP_CURSOR)) {
            if self.term.grid().display_offset() > 0 {
                self.term.scroll_display(Scroll::Bottom);
            }
            self.send_input(&seq, cx);
            cx.stop_propagation();
        }
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle, cx);
        if let Some(pt) = self.point_for_position(event.position) {
            let ty = match event.click_count {
                2 => SelectionType::Semantic,
                3 => SelectionType::Lines,
                _ => SelectionType::Simple,
            };
            self.term.selection = Some(Selection::new(ty, pt, Side::Left));
            self.selecting = true;
            cx.notify();
        }
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.selecting
            && let Some(pt) = self.point_for_position(event.position)
            && let Some(sel) = self.term.selection.as_mut()
        {
            sel.update(pt, Side::Right);
            cx.notify();
        }
    }

    fn on_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.selecting {
            self.selecting = false;
            if let Some(sel) = self.term.selection.as_ref()
                && sel.is_empty()
            {
                self.term.selection = None;
            }
            cx.notify();
        }
    }

    fn on_scroll_wheel(
        &mut self,
        event: &ScrollEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let lines = match event.delta {
            ScrollDelta::Lines(p) => p.y.round() as i32,
            ScrollDelta::Pixels(p) => (f32::from(p.y) / f32::from(self.cell_height)).round() as i32,
        };
        if lines != 0 {
            self.term.scroll_display(Scroll::Delta(lines));
            cx.notify();
        }
    }
}

impl Focusable for TerminalView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for TerminalView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.gone {
            return div()
                .size_full()
                .bg(theme::sunken())
                .flex()
                .items_center()
                .justify_center()
                .text_color(theme::faint())
                .child("Terminal session has exited.")
                .into_any_element();
        }

        let entity_measure = cx.entity();
        let entity_paint = entity_measure.clone();
        let mono = theme::font_mono(cx);

        div()
            .size_full()
            .bg(theme::sunken())
            .track_focus(&self.focus_handle)
            .cursor(CursorStyle::IBeam)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_scroll(cx.listener(Self::on_scroll_wheel))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _window, cx| {
                let list: Vec<String> = paths
                    .paths()
                    .iter()
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect();
                if !list.is_empty() {
                    this.paste_text(&insert_paths("", 0, &list), cx);
                }
            }))
            .child(
                canvas(
                    move |bounds, window, cx| {
                        let font_size = px(13.0);
                        let line_height = px(18.5);
                        let sample_font = Font {
                            family: mono.clone(),
                            features: Default::default(),
                            fallbacks: None,
                            weight: FontWeight::NORMAL,
                            style: FontStyle::Normal,
                        };
                        let run = TextRun {
                            len: 1,
                            font: sample_font,
                            color: theme::code(),
                            background_color: None,
                            underline: None,
                            strikethrough: None,
                        };
                        let shaped = window
                            .text_system()
                            .shape_line("M".into(), font_size, &[run], None);
                        let cell_w = shaped.width.max(px(6.0));
                        entity_measure.update(cx, |this, cx| {
                            this.cell_width = cell_w;
                            this.cell_height = line_height;
                            this.last_bounds = Some(bounds);
                            this.resize_if_needed(bounds.size.width, bounds.size.height, cx);
                        });
                    },
                    move |bounds, _, window, cx| {
                        let pad_x = px(20.0);
                        let pad_y = px(12.0);
                        let font_size = px(13.0);
                        let mono_family = theme::font_mono(cx);

                        struct GlyphDraw {
                            origin: Point<Pixels>,
                            ch: String,
                            font: Font,
                            fg: Hsla,
                            underline: Option<UnderlineStyle>,
                        }

                        let (bg_quads, glyphs, cursor_quad) = {
                            let this = entity_paint.read(cx);
                            let cell_w = this.cell_width;
                            let cell_h = this.cell_height;
                            let focused = this.focus_handle.is_focused(window);
                            let content = this.term.renderable_content();
                            let display_offset = content.display_offset as i32;
                            let selection = content.selection;
                            let cursor = content.cursor;
                            let colors = content.colors;

                            let mut bg_quads = Vec::new();
                            let mut glyphs = Vec::new();

                            for indexed in content.display_iter {
                                let cell = indexed.cell;
                                if cell.flags.contains(Flags::WIDE_CHAR_SPACER)
                                    || cell.flags.contains(Flags::LEADING_WIDE_CHAR_SPACER)
                                {
                                    continue;
                                }
                                let row = indexed.point.line.0 + display_offset;
                                if row < 0 {
                                    continue;
                                }
                                let col = indexed.point.column.0;
                                let x = bounds.left() + pad_x + cell_w * col as f32;
                                let y = bounds.top() + pad_y + cell_h * row as f32;
                                let w = if cell.flags.contains(Flags::WIDE_CHAR) {
                                    cell_w * 2.0
                                } else {
                                    cell_w
                                };

                                let mut fg = resolve_color(cell.fg, colors, true);
                                let mut bg = resolve_color(cell.bg, colors, false);
                                if cell.flags.contains(Flags::INVERSE) {
                                    std::mem::swap(&mut fg, &mut bg);
                                }
                                if cell.flags.contains(Flags::DIM) {
                                    fg = fg.opacity(0.65);
                                }

                                let is_selected =
                                    selection.is_some_and(|s| s.contains(indexed.point));
                                if is_selected {
                                    bg_quads.push((
                                        Bounds::new(point(x, y), size(w, cell_h)),
                                        Hsla::from(rgba(0xffffff33)),
                                    ));
                                } else if bg != theme::sunken() {
                                    bg_quads.push((Bounds::new(point(x, y), size(w, cell_h)), bg));
                                }

                                let ch = cell.c;
                                if ch != ' ' && !cell.flags.contains(Flags::HIDDEN) {
                                    let font = Font {
                                        family: mono_family.clone(),
                                        features: Default::default(),
                                        fallbacks: None,
                                        weight: if cell.flags.contains(Flags::BOLD) {
                                            FontWeight::BOLD
                                        } else {
                                            FontWeight::NORMAL
                                        },
                                        style: if cell.flags.contains(Flags::ITALIC) {
                                            FontStyle::Italic
                                        } else {
                                            FontStyle::Normal
                                        },
                                    };
                                    let underline = cell
                                        .flags
                                        .intersects(Flags::ALL_UNDERLINES)
                                        .then_some(UnderlineStyle {
                                            color: Some(fg),
                                            thickness: px(1.0),
                                            wavy: cell.flags.contains(Flags::UNDERCURL),
                                        });
                                    glyphs.push(GlyphDraw {
                                        origin: point(x, y),
                                        ch: ch.to_string(),
                                        font,
                                        fg,
                                        underline,
                                    });
                                }
                            }

                            let cursor_quad = if cursor.shape != CursorShape::Hidden {
                                let row = cursor.point.line.0 + display_offset;
                                if row >= 0 {
                                    let x = bounds.left()
                                        + pad_x
                                        + cell_w * cursor.point.column.0 as f32;
                                    let y = bounds.top() + pad_y + cell_h * row as f32;
                                    let cursor_bounds = match cursor.shape {
                                        CursorShape::Beam if focused => {
                                            Bounds::new(point(x, y), size(px(2.0), cell_h))
                                        }
                                        CursorShape::Underline if focused => Bounds::new(
                                            point(x, y + cell_h - px(2.0)),
                                            size(cell_w, px(2.0)),
                                        ),
                                        _ => Bounds::new(point(x, y), size(cell_w, cell_h)),
                                    };
                                    let color = if focused {
                                        theme::text().opacity(0.75)
                                    } else {
                                        theme::faint().opacity(0.35)
                                    };
                                    Some((cursor_bounds, color))
                                } else {
                                    None
                                }
                            } else {
                                None
                            };

                            (bg_quads, glyphs, cursor_quad)
                        };

                        let cell_h = entity_paint.read(cx).cell_height;
                        for (rect, color) in bg_quads {
                            window.paint_quad(fill(rect, color));
                        }
                        for g in glyphs {
                            let len = g.ch.len();
                            let run = TextRun {
                                len,
                                font: g.font,
                                color: g.fg,
                                background_color: None,
                                underline: g.underline,
                                strikethrough: None,
                            };
                            let shaped = window.text_system().shape_line(
                                SharedString::from(g.ch),
                                font_size,
                                &[run],
                                None,
                            );
                            let _ = shaped.paint(
                                g.origin,
                                cell_h,
                                TextAlign::Left,
                                None,
                                window,
                                cx,
                            );
                        }
                        if let Some((rect, color)) = cursor_quad {
                            window.paint_quad(fill(rect, color));
                        }
                    },
                )
                .size_full(),
            )
            .into_any_element()
    }
}

fn encode_keystroke(ks: &gpui::Keystroke, app_cursor: bool) -> Option<String> {
    let m = &ks.modifiers;
    let key = ks.key.as_str();

    if m.control && !m.alt && !m.platform && key.len() == 1 {
        let ch = key.chars().next()?;
        if ch.is_ascii_alphabetic() {
            let ctrl = (ch.to_ascii_lowercase() as u8) - b'a' + 1;
            return Some((ctrl as char).to_string());
        }
        return match ch {
            '[' => Some("\x1b".into()),
            '\\' => Some("\x1c".into()),
            ']' => Some("\x1d".into()),
            '^' | '6' => Some("\x1e".into()),
            '_' | '-' => Some("\x1f".into()),
            ' ' => Some("\x00".into()),
            _ => None,
        };
    }

    let seq = match key {
        "enter" => "\r".into(),
        "backspace" => "\x7f".into(),
        "tab" if m.shift => "\x1b[Z".into(),
        "tab" => "\t".into(),
        "escape" => "\x1b".into(),
        "up" => if app_cursor { "\x1bOA" } else { "\x1b[A" }.into(),
        "down" => if app_cursor { "\x1bOB" } else { "\x1b[B" }.into(),
        "right" => if app_cursor { "\x1bOC" } else { "\x1b[C" }.into(),
        "left" => if app_cursor { "\x1bOD" } else { "\x1b[D" }.into(),
        "home" => "\x1b[H".into(),
        "end" => "\x1b[F".into(),
        "delete" => "\x1b[3~".into(),
        "insert" => "\x1b[2~".into(),
        "pageup" => "\x1b[5~".into(),
        "pagedown" => "\x1b[6~".into(),
        "f1" => "\x1bOP".into(),
        "f2" => "\x1bOQ".into(),
        "f3" => "\x1bOR".into(),
        "f4" => "\x1bOS".into(),
        "f5" => "\x1b[15~".into(),
        "f6" => "\x1b[17~".into(),
        "f7" => "\x1b[18~".into(),
        "f8" => "\x1b[19~".into(),
        "f9" => "\x1b[20~".into(),
        "f10" => "\x1b[21~".into(),
        "f11" => "\x1b[23~".into(),
        "f12" => "\x1b[24~".into(),
        _ => {
            let text = ks.key_char.as_deref().or_else(|| {
                if key == "space" {
                    Some(" ")
                } else if key.chars().count() == 1 {
                    Some(key)
                } else {
                    None
                }
            })?;
            if m.alt {
                format!("\x1b{text}")
            } else {
                text.to_string()
            }
        }
    };
    Some(seq)
}

fn resolve_color(
    color: Color,
    colors: &alacritty_terminal::term::color::Colors,
    is_fg: bool,
) -> Hsla {
    match color {
        Color::Spec(Rgb { r, g, b }) => rgb_u8(r, g, b),
        Color::Indexed(idx) => {
            if let Some(Rgb { r, g, b }) = colors[idx as usize] {
                rgb_u8(r, g, b)
            } else {
                xterm_256(idx)
            }
        }
        Color::Named(named) => {
            if let Some(Rgb { r, g, b }) = colors[named] {
                return rgb_u8(r, g, b);
            }
            match named {
                NamedColor::Foreground | NamedColor::BrightForeground => theme::code(),
                NamedColor::Background => theme::sunken(),
                NamedColor::Cursor => theme::text(),
                NamedColor::Black | NamedColor::DimBlack => rgb(0x111111).into(),
                NamedColor::Red | NamedColor::DimRed => theme::del(),
                NamedColor::Green | NamedColor::DimGreen => theme::done(),
                NamedColor::Yellow | NamedColor::DimYellow => rgb(0xeab308).into(),
                NamedColor::Blue | NamedColor::DimBlue => rgb(0x60a5fa).into(),
                NamedColor::Magenta | NamedColor::DimMagenta => rgb(0xc084fc).into(),
                NamedColor::Cyan | NamedColor::DimCyan => rgb(0x22d3ee).into(),
                NamedColor::White | NamedColor::DimWhite => theme::code(),
                NamedColor::BrightBlack => rgb(0x737373).into(),
                NamedColor::BrightRed => rgb(0xfca5a5).into(),
                NamedColor::BrightGreen => rgb(0x86efac).into(),
                NamedColor::BrightYellow => rgb(0xfde047).into(),
                NamedColor::BrightBlue => rgb(0x93c5fd).into(),
                NamedColor::BrightMagenta => rgb(0xd8b4fe).into(),
                NamedColor::BrightCyan => rgb(0x67e8f9).into(),
                NamedColor::BrightWhite => gpui::white(),
                NamedColor::DimForeground => theme::muted(),
            }
        }
    }
    .into_color_fallback(is_fg)
}

trait ColorFallback {
    fn into_color_fallback(self, _is_fg: bool) -> Hsla;
}

impl ColorFallback for Hsla {
    fn into_color_fallback(self, _is_fg: bool) -> Hsla {
        self
    }
}

fn rgb_u8(r: u8, g: u8, b: u8) -> Hsla {
    let hex = ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
    rgb(hex).into()
}

fn xterm_256(idx: u8) -> Hsla {
    match idx {
        0 => rgb(0x111111).into(),
        1 => theme::del(),
        2 => theme::done(),
        3 => rgb(0xeab308).into(),
        4 => rgb(0x60a5fa).into(),
        5 => rgb(0xc084fc).into(),
        6 => rgb(0x22d3ee).into(),
        7 => theme::code(),
        8 => rgb(0x737373).into(),
        9 => rgb(0xfca5a5).into(),
        10 => rgb(0x86efac).into(),
        11 => rgb(0xfde047).into(),
        12 => rgb(0x93c5fd).into(),
        13 => rgb(0xd8b4fe).into(),
        14 => rgb(0x67e8f9).into(),
        15 => gpui::white(),
        16..=231 => {
            let n = idx - 16;
            let r = n / 36;
            let g = (n % 36) / 6;
            let b = n % 6;
            let ch = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            rgb_u8(ch(r), ch(g), ch(b))
        }
        232..=255 => {
            let v = 8 + (idx - 232) * 10;
            rgb_u8(v, v, v)
        }
    }
}
