//! The shell's navigation: items in the sidebar (or pills in the compact top bar) and the quiet
//! labels over their groups.

use rune::{Anim, Current, El, Icon, Spring, Transition, Tx, TxHandler, col, el, icon, row, text};

use super::shell_style::ShellStyle;
use crate::theme::Paint;

/// The gap between the compact top bar's tabs.
pub(crate) const TAB_GAP: f32 = 2.0;

/// One navigation item in the shell's sidebar (or a compact pill in the `< 800` pt top bar).
///
/// It changes at once: a selection or a hover lands on the next frame, never fades. In the
/// sidebar its hit area takes half the gap to each neighbour, so the pointer is always over one.
pub struct NavItem {
    key: String,
    title: String,
    icon: &'static Icon,
    selected: bool,
    trailing: Option<El>,
    press: Option<TxHandler>,
    shell: ShellStyle,
}

impl NavItem {
    pub fn new(key: impl Into<String>, icon: &'static Icon, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            icon,
            selected: false,
            trailing: None,
            press: None,
            shell: ShellStyle::default(),
        }
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Dresses the item for the shell it sits in: pass the style given to
    /// [`SettingsShell::style`](super::SettingsShell::style). [`ShellStyle::FloatingPanel`] by
    /// default.
    pub fn shell(mut self, style: ShellStyle) -> Self {
        self.shell = style;
        self
    }

    /// A count, badge or keybind at the item's end.
    pub fn trailing(mut self, trailing: El) -> Self {
        self.trailing = Some(trailing);
        self
    }

    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S) + 'static) -> Self {
        self.press = Some(TxHandler::new(move |s: &mut S, _: &mut Tx| f(s)));
        self
    }

    pub fn on_press_tx<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.press = Some(TxHandler::new(f));
        self
    }

    pub fn build(self, p: Paint) -> El {
        let c = &p.k.c;
        let on = self.selected;
        let compact = p.layout.compact_nav;
        let look = self.shell.nav(p);
        let glyph = match (look.accent_icons, on) {
            (true, _) => c.icon_accent,
            (false, true) => c.icon_base,
            (false, false) => c.icon_muted,
        };
        let title = text(self.title.clone())
            .key("title")
            .font(if on && look.strong_selected { p.strong() } else { p.row_title() })
            .color(if on { c.text_base } else { c.text_muted })
            .a11y_hidden();
        let title = if compact { title } else { title.grow(1.0).truncate() };
        let mut pill = row()
            .key("pill")
            .h(look.height)
            .px(if compact { 9.0 } else { p.m.sidebar_px })
            .gap(if compact { 6.0 } else { 8.0 })
            .center_y()
            .radius(look.radius)
            .continuous_corners()
            // The hover wash answers the whole hit area, half-gaps included.
            .child(
                el().key("hover")
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .radius(look.radius)
                    .continuous_corners()
                    .fill(c.hover)
                    .group_opacity(0.0, 1.0)
                    .a11y_hidden(),
            )
            .child(icon(self.icon, look.icon).key("icon").color(glyph).a11y_hidden())
            .child(title)
            .children(self.trailing);
        if on {
            pill = pill.fill(look.selected_fill);
        }
        if !compact {
            pill = pill.w_full();
        }
        // Half the gap above and below belongs to this item; the pill inside it paints.
        let half = if compact { 0.0 } else { p.m.nav_gap / 2.0 };
        let mut item = col()
            .key(self.key)
            .role("button")
            .label(self.title)
            .h(look.height + 2.0 * half)
            .py(half)
            .hover_group()
            .transition(Transition::none())
            .hover_motion(Anim::INSTANT, Anim::INSTANT)
            .group_motion(Anim::INSTANT, Anim::INSTANT)
            // Colours land at once; the item still rides its sidebar's flight.
            .motion(Spring::NONE)
            .child(pill);
        if !compact {
            item = item.w_full();
        }
        if on {
            item = item.current(Current::Page);
        }
        if let Some(press) = self.press {
            item = item.on_press(press);
        }
        // A click selects the page without leaving a ring behind; Tab still lands here.
        item.focusable(true)
            .keyboard_focus_only()
            .focus_selected(on)
            .focus_ring(2.0, -(half + 2.0), c.border_focus)
    }
}

/// A quiet label over a group of navigation items in the sidebar; nothing in the compact top
/// bar (`< 800` pt).
pub fn nav_group(p: Paint, key: impl Into<String>, label: &str) -> El {
    if p.layout.compact_nav {
        // Tabs read as one strip; the groups' labels only sort the sidebar's list. It gives back
        // the strip's gap after it, so it takes no room at all.
        return el().key(key.into()).w(0.0).h(0.0).mr(-TAB_GAP).a11y_hidden();
    }
    text(label.to_owned())
        .key(key.into())
        .role("heading")
        .level(3)
        .font(p.tag())
        .color(p.faint())
        .px(p.m.sidebar_px)
        .pt(10.0)
        .pb(4.0)
}
