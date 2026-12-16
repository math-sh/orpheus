//! Reusable GPUI single-line and multi-line text input with full IME,
//! selection, clipboard, and Enter/Escape support.

use std::ops::Range;
use std::rc::Rc;

use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, Element, ElementId, ElementInputHandler,
    Entity, EntityInputHandler, FocusHandle, Focusable, GlobalElementId, KeyBinding, LayoutId,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point,
    ShapedLine, SharedString, Style, TextAlign, TextRun, UTF16Selection, UnderlineStyle, Window,
    actions, div, fill, point, prelude::*, px, relative, rgba, size,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::theme;

actions!(
    orpheus_text_input,
    [
        Backspace,
        Delete,
        Left,
        Right,
        Up,
        Down,
        SelectLeft,
        SelectRight,
        SelectAll,
        Home,
        End,
        Paste,
        Cut,
        Copy,
        Submit,
        Newline,
        EscapeKey,
    ]
);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, Some("OrpheusTextInput")),
        KeyBinding::new("delete", Delete, Some("OrpheusTextInput")),
        KeyBinding::new("left", Left, Some("OrpheusTextInput")),
        KeyBinding::new("right", Right, Some("OrpheusTextInput")),
        KeyBinding::new("up", Up, Some("OrpheusTextInput")),
        KeyBinding::new("down", Down, Some("OrpheusTextInput")),
        KeyBinding::new("shift-left", SelectLeft, Some("OrpheusTextInput")),
        KeyBinding::new("shift-right", SelectRight, Some("OrpheusTextInput")),
        KeyBinding::new("ctrl-a", SelectAll, Some("OrpheusTextInput")),
        KeyBinding::new("cmd-a", SelectAll, Some("OrpheusTextInput")),
        KeyBinding::new("home", Home, Some("OrpheusTextInput")),
        KeyBinding::new("end", End, Some("OrpheusTextInput")),
        KeyBinding::new("ctrl-v", Paste, Some("OrpheusTextInput")),
        KeyBinding::new("cmd-v", Paste, Some("OrpheusTextInput")),
        KeyBinding::new("ctrl-x", Cut, Some("OrpheusTextInput")),
        KeyBinding::new("cmd-x", Cut, Some("OrpheusTextInput")),
        KeyBinding::new("ctrl-c", Copy, Some("OrpheusTextInput")),
        KeyBinding::new("cmd-c", Copy, Some("OrpheusTextInput")),
        KeyBinding::new("enter", Submit, Some("OrpheusTextInput")),
        KeyBinding::new("shift-enter", Newline, Some("OrpheusTextInput")),
        KeyBinding::new("escape", EscapeKey, Some("OrpheusTextInput")),
    ]);
}

type TextCallback = Rc<dyn Fn(&str, &mut Window, &mut App)>;
type WindowCallback = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct TextField {
    pub focus_handle: FocusHandle,
    pub content: String,
    pub placeholder: SharedString,
    pub multiline: bool,
    pub submit_on_enter: bool,
    pub monospace: bool,
    pub text_size_px: f32,
    pub min_height_px: Option<f32>,
    pub max_height_px: Option<f32>,
    pub borderless: bool,
    pub selected_range: Range<usize>,
    pub selection_reversed: bool,
    pub marked_range: Option<Range<usize>>,
    last_lines: Vec<LineLayout>,
    last_bounds: Option<Bounds<Pixels>>,
    is_selecting: bool,
    on_change: Option<TextCallback>,
    on_submit: Option<TextCallback>,
    on_escape: Option<WindowCallback>,
}

#[derive(Clone)]
struct LineLayout {
    byte_range: Range<usize>,
    shaped: ShapedLine,
    y_top: Pixels,
    height: Pixels,
}

impl TextField {
    pub fn new(placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            content: String::new(),
            placeholder: placeholder.into(),
            multiline: false,
            submit_on_enter: true,
            monospace: false,
            text_size_px: 14.0,
            min_height_px: None,
            max_height_px: None,
            borderless: false,
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            last_lines: Vec::new(),
            last_bounds: None,
            is_selecting: false,
            on_change: None,
            on_submit: None,
            on_escape: None,
        }
    }

    pub fn multiline(mut self, multiline: bool) -> Self {
        self.multiline = multiline;
        if multiline {
            self.submit_on_enter = false;
        }
        self
    }

    pub fn submit_on_enter(mut self, yes: bool) -> Self {
        self.submit_on_enter = yes;
        self
    }

    pub fn monospace(mut self, mono: bool) -> Self {
        self.monospace = mono;
        self
    }

    pub fn text_size(mut self, px: f32) -> Self {
        self.text_size_px = px;
        self
    }

    pub fn min_height(mut self, px: f32) -> Self {
        self.min_height_px = Some(px);
        self
    }

    pub fn max_height(mut self, px: f32) -> Self {
        self.max_height_px = Some(px);
        self
    }

    pub fn borderless(mut self, borderless: bool) -> Self {
        self.borderless = borderless;
        self
    }

    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.content = text.into();
        let len = self.content.len();
        self.selected_range = len..len;
        self
    }

    pub fn on_change(
        mut self,
        f: impl Fn(&str, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    pub fn on_submit(
        mut self,
        f: impl Fn(&str, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_submit = Some(Rc::new(f));
        self
    }

    pub fn on_escape(
        mut self,
        f: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_escape = Some(Rc::new(f));
        self
    }

    pub fn text(&self) -> &str {
        &self.content
    }

    pub fn set_text(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.content = text.into();
        let len = self.content.len();
        self.selected_range = len..len;
        self.selection_reversed = false;
        self.marked_range = None;
        cx.notify();
    }

    pub fn focus_entity(field: &Entity<Self>, window: &mut Window, cx: &mut App) {
        let handle = field.read(cx).focus_handle.clone();
        window.focus(&handle, cx);
    }

    fn emit_change(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(cb) = &self.on_change {
            let cb = cb.clone();
            let text = self.content.clone();
            cx.defer_in(window, move |_, window, cx| {
                cb(&text, window, cx);
            });
        }
    }

    pub fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    fn move_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        let clamped = offset.min(self.content.len());
        self.selected_range = clamped..clamped;
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn select_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        let offset = offset.min(self.content.len());
        if self.selection_reversed {
            self.selected_range.start = offset;
        } else {
            self.selected_range.end = offset;
        }
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn previous_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .rev()
            .find_map(|(idx, _)| (idx < offset).then_some(idx))
            .unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .find_map(|(idx, _)| (idx > offset).then_some(idx))
            .unwrap_or(self.content.len())
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;
        for ch in self.content.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }
        utf8_offset
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;
        for ch in self.content.chars() {
            if utf8_count >= offset {
                break;
            }
            utf8_count += ch.len_utf8();
            utf16_offset += ch.len_utf16();
        }
        utf16_offset
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range.start)..self.offset_from_utf16(range.end)
    }

    fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        if self.content.is_empty() {
            return 0;
        }
        let Some(bounds) = self.last_bounds else {
            return 0;
        };
        if self.last_lines.is_empty() {
            return 0;
        }
        if position.y < bounds.top() {
            return 0;
        }
        for line in &self.last_lines {
            if position.y <= line.y_top + line.height {
                let rel_idx = line.shaped.closest_index_for_x(position.x - bounds.left());
                return (line.byte_range.start + rel_idx).min(line.byte_range.end);
            }
        }
        self.content.len()
    }

    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.previous_boundary(self.cursor_offset()), window, cx);
        } else {
            self.move_to(self.selected_range.start, window, cx);
        }
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.next_boundary(self.selected_range.end), window, cx);
        } else {
            self.move_to(self.selected_range.end, window, cx);
        }
    }

    fn up(&mut self, _: &Up, window: &mut Window, cx: &mut Context<Self>) {
        if !self.multiline {
            return;
        }
        let cur = self.cursor_offset();
        let line_idx = self
            .last_lines
            .iter()
            .position(|l| cur >= l.byte_range.start && cur <= l.byte_range.end)
            .unwrap_or(0);
        if line_idx == 0 {
            self.move_to(0, window, cx);
        } else {
            let x = self.last_lines[line_idx]
                .shaped
                .x_for_index(cur.saturating_sub(self.last_lines[line_idx].byte_range.start));
            let prev = &self.last_lines[line_idx - 1];
            let target = prev.byte_range.start + prev.shaped.closest_index_for_x(x);
            self.move_to(target.min(prev.byte_range.end), window, cx);
        }
    }

    fn down(&mut self, _: &Down, window: &mut Window, cx: &mut Context<Self>) {
        if !self.multiline {
            return;
        }
        let cur = self.cursor_offset();
        let line_idx = self
            .last_lines
            .iter()
            .position(|l| cur >= l.byte_range.start && cur <= l.byte_range.end)
            .unwrap_or(0);
        if line_idx + 1 >= self.last_lines.len() {
            self.move_to(self.content.len(), window, cx);
        } else {
            let x = self.last_lines[line_idx]
                .shaped
                .x_for_index(cur.saturating_sub(self.last_lines[line_idx].byte_range.start));
            let next = &self.last_lines[line_idx + 1];
            let target = next.byte_range.start + next.shaped.closest_index_for_x(x);
            self.move_to(target.min(next.byte_range.end), window, cx);
        }
    }

    fn select_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.previous_boundary(self.cursor_offset()), window, cx);
    }

    fn select_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_boundary(self.cursor_offset()), window, cx);
    }

    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
        self.select_to(self.content.len(), window, cx);
    }

    fn home(&mut self, _: &Home, window: &mut Window, cx: &mut Context<Self>) {
        if self.multiline {
            let cur = self.cursor_offset();
            let start = self.content[..cur].rfind('\n').map_or(0, |i| i + 1);
            self.move_to(start, window, cx);
        } else {
            self.move_to(0, window, cx);
        }
    }

    fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        if self.multiline {
            let cur = self.cursor_offset();
            let end = self.content[cur..]
                .find('\n')
                .map_or(self.content.len(), |i| cur + i);
            self.move_to(end, window, cx);
        } else {
            self.move_to(self.content.len(), window, cx);
        }
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let prev = self.previous_boundary(self.cursor_offset());
            if self.cursor_offset() == prev {
                return;
            }
            self.select_to(prev, window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let next = self.next_boundary(self.cursor_offset());
            if self.cursor_offset() == next {
                return;
            }
            self.select_to(next, window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            let clean = if self.multiline {
                text
            } else {
                text.replace('\n', " ")
            };
            self.replace_text_in_range(None, &clean, window, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        }
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
            self.replace_text_in_range(None, "", window, cx);
        }
    }

    fn submit(&mut self, _: &Submit, window: &mut Window, cx: &mut Context<Self>) {
        if self.submit_on_enter {
            if let Some(cb) = &self.on_submit {
                let cb = cb.clone();
                let text = self.content.clone();
                cx.defer_in(window, move |_, window, cx| {
                    cb(&text, window, cx);
                });
            }
        } else if self.multiline {
            self.replace_text_in_range(None, "\n", window, cx);
        }
    }

    fn newline(&mut self, _: &Newline, window: &mut Window, cx: &mut Context<Self>) {
        if self.multiline {
            self.replace_text_in_range(None, "\n", window, cx);
        } else {
            self.submit(&Submit, window, cx);
        }
    }

    fn escape(&mut self, _: &EscapeKey, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(cb) = &self.on_escape {
            let cb = cb.clone();
            cx.defer_in(window, move |_, window, cx| {
                cb(window, cx);
            });
        }
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.is_selecting = true;
        window.focus(&self.focus_handle, cx);
        if event.modifiers.shift {
            self.select_to(self.index_for_mouse_position(event.position), window, cx);
        } else {
            self.move_to(self.index_for_mouse_position(event.position), window, cx);
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _window: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_selecting {
            self.select_to(self.index_for_mouse_position(event.position), window, cx);
        }
    }
}

impl Focusable for TextField {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EntityInputHandler for TextField {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selected_range = self.range_from_utf16(&range_utf16);
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.content.encode_utf16().count())
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|r| self.range_from_utf16(r))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());
        let insert = if self.multiline {
            new_text.to_string()
        } else {
            new_text.replace(['\r', '\n'], " ")
        };
        self.content = format!(
            "{}{}{}",
            &self.content[0..range.start],
            insert,
            &self.content[range.end..]
        );
        let pos = range.start + insert.len();
        self.selected_range = pos..pos;
        self.selection_reversed = false;
        self.marked_range.take();
        window.notify_text_input_changed(&self.focus_handle);
        self.emit_change(window, cx);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|r| self.range_from_utf16(r))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());
        self.content = format!(
            "{}{}{}",
            &self.content[0..range.start],
            new_text,
            &self.content[range.end..]
        );
        if !new_text.is_empty() {
            self.marked_range = Some(range.start..range.start + new_text.len());
        } else {
            self.marked_range = None;
        }
        let start_utf16 = self.offset_to_utf16(range.start);
        let len_utf16 = new_text.encode_utf16().count();
        self.selected_range = new_selected_range_utf16
            .map(|sel| {
                self.range_from_utf16(
                    &(start_utf16 + sel.start.min(len_utf16)
                        ..start_utf16 + sel.end.min(len_utf16)),
                )
            })
            .unwrap_or_else(|| range.start + new_text.len()..range.start + new_text.len());
        self.selection_reversed = false;
        window.notify_text_input_changed(&self.focus_handle);
        self.emit_change(window, cx);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let range = self.range_from_utf16(&range_utf16);
        let line = self
            .last_lines
            .iter()
            .find(|l| range.start >= l.byte_range.start && range.start <= l.byte_range.end)?;
        let s = range.start.saturating_sub(line.byte_range.start);
        let e = range
            .end
            .min(line.byte_range.end)
            .saturating_sub(line.byte_range.start);
        Some(Bounds::from_corners(
            point(bounds.left() + line.shaped.x_for_index(s), line.y_top),
            point(bounds.left() + line.shaped.x_for_index(e), line.y_top + line.height),
        ))
    }

    fn selection_bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        self.bounds_for_range(range_utf16, bounds, window, cx)
            .into_iter()
            .collect()
    }

    fn character_index_for_point(
        &mut self,
        pt: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let bounds = self.last_bounds?;
        if !bounds.contains(&pt) {
            return None;
        }
        let utf8 = self.index_for_mouse_position(pt);
        Some(self.offset_to_utf16(utf8))
    }
}

impl Render for TextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus_handle.is_focused(window);
        let font_family = if self.monospace {
            theme::font_mono(cx)
        } else {
            theme::font_sans(cx)
        };
        let mut base = div()
            .w_full()
            .key_context("OrpheusTextInput")
            .track_focus(&self.focus_handle)
            .cursor(CursorStyle::IBeam)
            .font_family(font_family)
            .text_size(px(self.text_size_px))
            .line_height(px(self.text_size_px * 1.45))
            .text_color(theme::text())
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::up))
            .on_action(cx.listener(Self::down))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::submit))
            .on_action(cx.listener(Self::newline))
            .on_action(cx.listener(Self::escape))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move));

        if !self.borderless {
            base = base
                .px(px(12.0))
                .py(px(7.0))
                .rounded(px(8.0))
                .bg(theme::s2())
                .border_1()
                .border_color(if focused { theme::line2() } else { theme::line() });
        }
        if let Some(min_h) = self.min_height_px {
            base = base.min_h(px(min_h));
        }
        if let Some(max_h) = self.max_height_px {
            base = base.max_h(px(max_h)).overflow_y_hidden();
        }
        if !self.multiline {
            base = base.h(px(36.0)).flex().items_center();
        }

        base.child(TextFieldElement {
            input: cx.entity(),
        })
    }
}

struct TextFieldElement {
    input: Entity<TextField>,
}

struct TextFieldPrepaint {
    lines: Vec<LineLayout>,
    cursor: Option<PaintQuad>,
    selections: Vec<PaintQuad>,
}

impl Element for TextFieldElement {
    type RequestLayoutState = ();
    type PrepaintState = TextFieldPrepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let input = self.input.read(cx);
        let line_h = window.line_height();
        let line_count = if input.multiline {
            input.content.split('\n').count().max(1)
        } else {
            1
        };
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        style.size.height = (line_h * line_count as f32).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _req: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let input = self.input.read(cx);
        let focused = input.focus_handle.is_focused(window);
        let content = input.content.clone();
        let placeholder = input.placeholder.clone();
        let selected_range = input.selected_range.clone();
        let cursor_idx = input.cursor_offset();
        let marked = input.marked_range.clone();
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line_h = window.line_height();

        let mut lines = Vec::new();
        if content.is_empty() {
            let run = TextRun {
                len: placeholder.len(),
                font: style.font(),
                color: theme::faint(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let shaped = window
                .text_system()
                .shape_line(placeholder, font_size, &[run], None);
            lines.push(LineLayout {
                byte_range: 0..0,
                shaped,
                y_top: bounds.top(),
                height: line_h,
            });
        } else {
            let mut offset = 0usize;
            for (row, seg) in content.split('\n').enumerate() {
                let start = offset;
                let end = start + seg.len();
                let y_top = bounds.top() + line_h * row as f32;
                let seg_str: SharedString = seg.to_string().into();
                let mut runs = Vec::new();
                if let Some(m) = marked.as_ref()
                    && m.end > start
                    && m.start < end
                {
                    let ms = m.start.max(start) - start;
                    let me = m.end.min(end) - start;
                    if ms > 0 {
                        runs.push(TextRun {
                            len: ms,
                            font: style.font(),
                            color: theme::text(),
                            background_color: None,
                            underline: None,
                            strikethrough: None,
                        });
                    }
                    if me > ms {
                        runs.push(TextRun {
                            len: me - ms,
                            font: style.font(),
                            color: theme::text(),
                            background_color: None,
                            underline: Some(UnderlineStyle {
                                color: Some(theme::text()),
                                thickness: px(1.0),
                                wavy: false,
                            }),
                            strikethrough: None,
                        });
                    }
                    if seg.len() > me {
                        runs.push(TextRun {
                            len: seg.len() - me,
                            font: style.font(),
                            color: theme::text(),
                            background_color: None,
                            underline: None,
                            strikethrough: None,
                        });
                    }
                } else {
                    runs.push(TextRun {
                        len: seg.len(),
                        font: style.font(),
                        color: theme::text(),
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    });
                }
                let shaped = window
                    .text_system()
                    .shape_line(seg_str, font_size, &runs, None);
                lines.push(LineLayout {
                    byte_range: start..end,
                    shaped,
                    y_top,
                    height: line_h,
                });
                offset = end + 1;
            }
        }

        let mut selections = Vec::new();
        let mut cursor_quad = None;

        if selected_range.is_empty() {
            if focused {
                let line = lines
                    .iter()
                    .find(|l| cursor_idx >= l.byte_range.start && cursor_idx <= l.byte_range.end)
                    .or_else(|| lines.last());
                if let Some(line) = line {
                    let x = if content.is_empty() {
                        px(0.0)
                    } else {
                        line.shaped
                            .x_for_index(cursor_idx.saturating_sub(line.byte_range.start))
                    };
                    cursor_quad = Some(fill(
                        Bounds::new(
                            point(bounds.left() + x, line.y_top),
                            size(px(1.5), line.height),
                        ),
                        theme::text(),
                    ));
                }
            }
        } else {
            for line in &lines {
                if selected_range.end <= line.byte_range.start
                    || selected_range.start > line.byte_range.end
                {
                    continue;
                }
                let s = selected_range
                    .start
                    .max(line.byte_range.start)
                    - line.byte_range.start;
                let e = selected_range
                    .end
                    .min(line.byte_range.end)
                    - line.byte_range.start;
                if e >= s {
                    selections.push(fill(
                        Bounds::from_corners(
                            point(bounds.left() + line.shaped.x_for_index(s), line.y_top),
                            point(
                                bounds.left() + line.shaped.x_for_index(e),
                                line.y_top + line.height,
                            ),
                        ),
                        rgba(0xffffff33),
                    ));
                }
            }
        }

        TextFieldPrepaint {
            lines,
            cursor: cursor_quad,
            selections,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _req: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );

        for sel in prepaint.selections.drain(..) {
            window.paint_quad(sel);
        }
        for line in &prepaint.lines {
            let _ = line.shaped.paint(
                point(bounds.left(), line.y_top),
                line.height,
                TextAlign::Left,
                None,
                window,
                cx,
            );
        }
        if let Some(cursor) = prepaint.cursor.take() {
            window.paint_quad(cursor);
        }

        self.input.update(cx, |input, _| {
            input.last_lines = prepaint.lines.clone();
            input.last_bounds = Some(bounds);
        });
    }
}
