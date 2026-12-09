//! The resizable, collapsible sidebar: its state, the drag handle in the seam beside the panel,
//! and the one floating toggle that rides the sidebar's edge to its collapsed spot past the
//! macOS traffic lights.

use std::rc::Rc;

use rune::{Anim, AnimExt, Curve, Cursor, Drag, Easing, El, Phase, Spring, Tx, el, icon};
use rune_theme_opencode::icons;

use super::shell_style::ShellStyle;
use crate::theme::{HEADER_H, PANEL_INSET, Paint, UTILITY};

/// The narrowest and widest a dragged sidebar gets.
pub const SIDEBAR_MIN: f32 = 180.0;
pub const SIDEBAR_MAX: f32 = 380.0;
/// The sidebar's open and close, the panel beside it and the toggle that rides its edge.
pub const SIDEBAR_SPRING: Spring = Spring::new(0.3, 0.0);
/// Where the zoom button ends, with the lights on the header's centre line.
pub const TRAFFIC_LIGHTS_END: f32 = 85.0;
/// The collapsed toggle's box: from the header's padding (18) to past the lights.
pub const COLLAPSED_SLOT: f32 = TRAFFIC_LIGHTS_END + 16.0 - 18.0 + 32.0;
/// How far a closed sidebar's contents dim at the end of their flight.
pub const FADE_FLOOR: f32 = 0.5;
/// The sidebar's content inset from the seam.
pub const EDGE: f32 = 2.0;

/// The toggle's box, its top (on the header's centre line) and its glyph.
const TOGGLE: f32 = 28.0;
const TOGGLE_TOP: f32 = PANEL_INSET + (HEADER_H - TOGGLE) / 2.0;
const TOGGLE_GLYPH: f32 = 20.0;
/// The collapsed toggle's left edge, and where its box ends.
const COLLAPSED_X: f32 = 18.0 + COLLAPSED_SLOT - 4.0 - TOGGLE;
const COLLAPSED_END: f32 = COLLAPSED_X + TOGGLE;
/// Between the collapsed toggle and the pane title.
const TITLE_CLEARANCE: f32 = 12.0;
/// The resize handle's hit area across the seam, and its pill.
const HANDLE_W: f32 = PANEL_INSET;
const PILL: (f32, f32) = (4.0, 40.0);

const _: () = assert!(COLLAPSED_X > TRAFFIC_LIGHTS_END, "the collapsed toggle clears the lights");
const _: () = assert!(TOGGLE_TOP + TOGGLE / 2.0 == PANEL_INSET + HEADER_H / 2.0);
const _: () = assert!(SIDEBAR_MIN < UTILITY.sidebar_w && UTILITY.sidebar_w < SIDEBAR_MAX);

/// Whether the sidebar is open, how wide it is, and the width a drag started from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarState {
    pub open: bool,
    pub width: f32,
    drag: Option<f32>,
}

impl Default for SidebarState {
    fn default() -> Self {
        Self::new(UTILITY.sidebar_w)
    }
}

impl SidebarState {
    /// An open sidebar `width` points wide, within [`SIDEBAR_MIN`]..=[`SIDEBAR_MAX`].
    pub fn new(width: f32) -> Self {
        Self { open: true, width: clamp(width), drag: None }
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
    }

    pub fn set_width(&mut self, width: f32) {
        self.width = clamp(width);
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Follows the resize handle 1:1: from the width at the press, by the pointer's travel; a
    /// cancelled drag (Escape) puts the width back.
    pub fn drag(&mut self, d: &Drag) {
        self.drag_from(d, SIDEBAR_MIN);
    }

    /// [`Self::drag`] in `style`, no narrower than [`ShellStyle::sidebar_min`].
    pub fn drag_in(&mut self, d: &Drag, p: Paint, style: ShellStyle) {
        self.drag_from(d, style.sidebar_min(p));
    }

    fn drag_from(&mut self, d: &Drag, min: f32) {
        match d.phase {
            Phase::Down => self.drag = Some(self.width.max(min)),
            Phase::Move => self.width = clamp(self.drag.unwrap_or(self.width) + d.dx).max(min),
            Phase::Up => {
                if d.cancelled()
                    && let Some(from) = self.drag
                {
                    self.width = from;
                }
                self.drag = None;
            }
        }
    }

    /// The floating content panel's left edge in a full-sidebar window.
    pub fn panel_left(&self) -> f32 {
        if self.open { self.width + PANEL_INSET } else { PANEL_INSET }
    }

    /// The width the sidebar's own controls get, inside its insets, in the default
    /// [`ShellStyle::FloatingPanel`]. See [`Self::room_in`].
    pub fn room(&self, p: Paint) -> f32 {
        self.room_in(p, ShellStyle::FloatingPanel)
    }

    /// The width the sidebar's own controls get in `style`, inside its insets (the floating
    /// sidebar's inset from the window and its own padding included), so a foot control sized
    /// to it never clips.
    pub fn room_in(&self, p: Paint, style: ShellStyle) -> f32 {
        style.room(p, self.width)
    }

    /// This sidebar as `style` draws it: no narrower than [`ShellStyle::sidebar_min`].
    pub(crate) fn fitted(self, p: Paint, style: ShellStyle) -> Self {
        Self { width: self.width.max(style.sidebar_min(p)), ..self }
    }
}

fn clamp(width: f32) -> f32 {
    if width.is_finite() { width.clamp(SIDEBAR_MIN, SIDEBAR_MAX) } else { UTILITY.sidebar_w }
}

/// Room the pane header keeps before its title so the title clears the collapsed toggle,
/// wherever `style` starts the header.
pub(crate) fn title_clearance(p: Paint, open: bool, style: ShellStyle) -> f32 {
    let left = style.collapsed_header_left();
    if open { 0.0 } else { (COLLAPSED_END + TITLE_CLEARANCE - left - p.m.gutter).max(0.0) }
}

pub(crate) type Access<S> = Rc<dyn Fn(&mut S) -> &mut SidebarState>;

/// The seam's resize handle: an 8-point hit area between the sidebar and the pane (centred on a
/// flush hairline), with a pill that waits a moment before showing on hover and tracks the
/// pointer with no spring lag.
pub(crate) fn resize_handle<S: 'static>(p: Paint, state: SidebarState, style: ShellStyle, access: Access<S>) -> El {
    let c = &p.k.c;
    let enter = Curve::tween(0.15, Easing::cubic(0.2, 0.8, 0.2, 1.0)).delay(0.2);
    let exit = Curve::tween(0.11, Easing::cubic(0.4, 0.0, 1.0, 1.0));
    let dragging = state.is_dragging();
    el().key("sidebar-resize")
        .absolute(style.handle_x(state.width, HANDLE_W), 0.0)
        .w(HANDLE_W)
        .h_full()
        .center()
        .cursor(Cursor::ResizeColumn)
        .hover_group()
        .hover_motion(enter, exit)
        .on_drag(move |s: &mut S, d: &mut Drag, tx: &mut Tx| {
            tx.instant();
            access(s).drag_in(d, p, style);
        })
        .child(
            el().key("pill")
                .size(PILL.0, PILL.1)
                .radius(PILL.0 / 2.0)
                .fill(if dragging { c.icon_base } else { c.icon_muted })
                .group_opacity(if dragging { 1.0 } else { 0.0 }, 1.0)
                .a11y_hidden(),
        )
}

/// The toggle's left edge: on the sidebar content's end edge in `style` while open, past the
/// traffic lights while collapsed.
pub(crate) fn toggle_x(p: Paint, state: SidebarState, style: ShellStyle) -> f32 {
    if state.open { state.width - style.sidebar_px(p).1 - TOGGLE } else { COLLAPSED_X }
}

/// One toggle that reads as the sidebar header's and the collapsed one: it rides the sidebar's
/// edge to the collapsed spot past the traffic lights while its glyph cross-fades.
pub(crate) fn toggle<S: 'static>(p: Paint, state: SidebarState, style: ShellStyle, access: Access<S>) -> El {
    let c = &p.k.c;
    let open = state.open;
    let x = toggle_x(p, state, style);
    let inset = (TOGGLE - TOGGLE_GLYPH) / 2.0;
    let glyph = |key: &str, glyph, shown: bool| {
        icon(glyph, TOGGLE_GLYPH)
            .key(key.to_owned())
            .color(c.icon_muted)
            .absolute(inset, inset)
            .opacity(if shown { 1.0 } else { 0.0 })
            .opacity_motion(SIDEBAR_SPRING)
            .a11y_hidden()
    };
    el().key("sidebar-toggle")
        .role("button")
        .label(if open { "Hide sidebar" } else { "Show sidebar" })
        .absolute(x, TOGGLE_TOP)
        .size(TOGGLE, TOGGLE)
        .radius(p.m.radii.md)
        .continuous_corners()
        .hover(c.hover)
        .press(c.pressed)
        .hover_motion(Anim::INSTANT, Anim::INSTANT)
        .motion(SIDEBAR_SPRING)
        .focusable(true)
        .focus_ring(2.0, 0.0, c.border_focus)
        .on_press(move |s: &mut S| access(s).toggle())
        .child(glyph("open-glyph", &icons::LAYOUT_LEFT_FULL, open))
        .child(glyph("closed-glyph", &icons::LAYOUT_LEFT, !open))
}

#[cfg(test)]
#[path = "sidebar_tests.rs"]
mod tests;