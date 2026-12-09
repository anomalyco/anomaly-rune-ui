//! An action menu: a short list of commands in a top-lit floating surface anchored to the button
//! that opened it (a row's `⋯`, a toolbar's overflow, a context menu).
//!
//! It is cut from the same cloth as a [`crate::Picker`]'s listbox: a [`SurfaceLevel::Floating`]
//! surface on the large corner with rows inset [`PAD`] points so their corners run concentric
//! with it. It moves on [`motion::menu`]: whole in the frame it is asked for, since a menu opened
//! many times a day should never wait on an animation, then a crisp shrink-and-fade back into its
//! trigger on close (a plain fade under Reduce Motion).
//!
//! Rows take the pointer at once and let go on a short ease-out. One row paints at a time: the
//! pointer's hover while the pointer steers, the keyboard's highlight once a key moves it, and a
//! pointer resting over the menu takes it back only once it really moves. A leading glyph rests muted and
//! sharpens under the pointer; shortcuts sit at the end as miniature keycaps; a destructive item
//! speaks in the danger ink with a faint wash under the pointer rather than a red block. Hairline
//! separators group related commands.
//!
//! The menu holds keyboard focus while open, its highlighted item the active descendant: ↑ ↓ Home
//! End move (skipping separators and disabled items), Enter or Space choose, Escape, Tab or a
//! press outside close, and focus goes back to the trigger. What is open and highlighted is the
//! app's, in a [`MenuState`]:
//!
//! ```ignore
//! let menu = ActionMenu::new("row-actions", &ACTIONS, &s.row_menu, |s: &mut App| &mut s.row_menu)
//!     .label("Row actions")
//!     .on_choose(|s: &mut App, id, _| s.run(id));
//! let more = menu.trigger(icon_button(&icons::MORE).key("more"));
//! menu.mount(p, "more", &mut layer);
//! ```

mod state;

pub use state::MenuEntry;
pub use state::MenuItem;
pub use state::MenuKey;
pub use state::MenuState;

use std::rc::Rc;

use rune::{Align, Anim, Curve, Easing, El, HasPopup, Key, KeyEvent, PointerEvent, Side, Tx, col, el, icon, row, text};

use crate::color::WASH;
use crate::motion;
use crate::surface::{self, SurfaceLevel};
use crate::theme::Paint;
use state::enabled;

/// The menu's inset around its rows; a row's corner is the surface's less this.
pub const PAD: f32 = 4.0;
/// Between the trigger and the menu.
const GAP: f32 = 4.0;
/// Between consecutive rows.
const ROW_GAP: f32 = 1.0;
/// A row's leading glyph, its check, and the gap after the glyph.
const GLYPH: f32 = 14.0;
const GLYPH_GAP: f32 = 8.0;
/// A row's text inset inside its highlight: the glyph's left edge at `PAD + ROW_PL`.
const ROW_PL: f32 = 8.0;
const ROW_PR: f32 = 6.0;
/// A separator's band: a hairline centred in this much space, so groups breathe evenly.
const SEPARATOR_H: f32 = 9.0;
/// The shortcut chips' height: the search field's miniature caps.
const CAP_H: f32 = 18.0;
/// How long a row's hover takes to let go.
const HOVER_OUT: f32 = 0.10;

type Access<S> = Rc<dyn Fn(&mut S) -> &mut MenuState>;
type Choose<S> = Rc<dyn Fn(&mut S, &str, &mut Tx)>;

/// An action menu. Build it in the view each frame: [`Self::trigger`] wires the app's button,
/// and [`Self::mount`] pushes the open menu onto `layer`, which the app mounts at the root.
pub struct ActionMenu<'a, S> {
    key: String,
    entries: &'a [MenuEntry],
    state: &'a MenuState,
    access: Access<S>,
    label: String,
    placement: (Side, Align),
    min_width: f32,
    on_choose: Option<Choose<S>>,
}

impl<'a, S: 'static> ActionMenu<'a, S> {
    /// A menu over `entries` whose open state lives in `state`, reached through `access`.
    pub fn new(
        key: impl Into<String>,
        entries: &'a [MenuEntry],
        state: &'a MenuState,
        access: impl Fn(&mut S) -> &mut MenuState + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            entries,
            state,
            access: Rc::new(access),
            label: "Actions".to_owned(),
            placement: (Side::Bottom, Align::Start),
            min_width: 180.0,
            on_choose: None,
        }
    }

    /// The accessible name: what the commands act on ("Row actions").
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Where the menu opens against its trigger; below it from its leading edge by default.
    pub fn placement(mut self, side: Side, align: Align) -> Self {
        self.placement = (side, align);
        self
    }

    /// The menu's narrowest.
    pub fn min_width(mut self, width: f32) -> Self {
        if width.is_finite() && width > 0.0 {
            self.min_width = width;
        }
        self
    }

    /// Choosing an item: `f(state, id, tx)`, after the menu closes.
    pub fn on_choose(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_choose = Some(Rc::new(f));
        self
    }

    /// The menu's element key.
    pub fn menu_key(&self) -> String {
        format!("{}-menu", self.key)
    }

    /// Wires `button` (keyed by the app) to open and close the menu: a press toggles it, and ↓,
    /// ↑, Enter or Space open it with the first (↑: last) item lit.
    pub fn trigger(&self, button: El) -> El {
        let open = self.state.is_open();
        let entries: Rc<[MenuEntry]> = self.entries.into();
        let key_entries = Rc::clone(&entries);
        let (access, key_access) = (Rc::clone(&self.access), Rc::clone(&self.access));
        let button = button
            .has_popup(HasPopup::Menu)
            .expanded(open)
            .focusable(true)
            // A click opens the menu without a ring flashing on the button; Tab still lands.
            .keyboard_focus_only()
            .on_press_tx(move |s: &mut S, _: &mut Tx| access(s).toggle(&entries))
            .on_key(move |s: &mut S, ev: &KeyEvent, _: &mut Tx| {
                let state = key_access(s);
                if state.is_open() || ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                    return false;
                }
                let opens = matches!(&ev.key, Key::Down | Key::Up | Key::Enter)
                    || matches!(&ev.key, Key::Text(t) if t == " ");
                if opens {
                    state.open_from_keyboard(&key_entries);
                    if matches!(ev.key, Key::Up) {
                        state.select_last(&key_entries);
                    }
                }
                opens
            });
        if open { button.controls(self.menu_key()) } else { button }
    }

    /// Pushes the open menu onto `layer`, anchored to the element keyed `trigger_key`. A closed
    /// menu pushes nothing.
    pub fn mount(self, p: Paint, trigger_key: &str, layer: &mut Vec<El>) {
        if self.state.is_open() {
            layer.push(self.surface(p, trigger_key));
        }
    }

    fn surface(&self, p: Paint, trigger_key: &str) -> El {
        let (side, align) = self.placement;
        let entries: Rc<[MenuEntry]> = self.entries.into();
        let look = Look::of(self.entries, self.state);
        let mut menu = col()
            .key(self.menu_key())
            .role("menu")
            .label(self.label.clone())
            .padding(PAD)
            .gap(ROW_GAP)
            .items_stretch()
            .min_w(self.min_width)
            .max_w(self.min_width.max(320.0))
            .anchored_fit(trigger_key.to_owned(), side, align, GAP)
            .focusable(true)
            .no_focus_ring()
            .focus_return(trigger_key.to_owned());
        let mut ordinal = 0;
        for (at, entry) in self.entries.iter().enumerate() {
            menu = menu.child(match entry {
                MenuEntry::Separator => separator(p, at),
                MenuEntry::Item(item) => {
                    ordinal += 1;
                    self.item_row(p, &entries, item, at, (ordinal, look.items), look)
                }
            });
        }
        if let Some(at) = look.lit {
            menu = menu.active_descendant(item_key(&self.key, at));
        }
        let close = Rc::clone(&self.access);
        let (key_access, choose, menu_name) = (Rc::clone(&self.access), self.on_choose.clone(), self.key.clone());
        let menu = menu
            .modal_tx(true, move |s: &mut S, _: &mut Tx| close(s).close())
            .transition(motion::menu(p, side, align))
            .on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| {
                if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                    return false;
                }
                match key_access(s).key(&ev.key, &entries) {
                    MenuKey::Pass => false,
                    MenuKey::Stay | MenuKey::Close => true,
                    MenuKey::Moved(at) => {
                        tx.instant();
                        tx.scroll_into_view(item_key(&menu_name, at));
                        true
                    }
                    MenuKey::Choose(id) => {
                        if let Some(f) = &choose {
                            f(s, &id, tx);
                        }
                        true
                    }
                }
            });
        surface::apply(menu, p, SurfaceLevel::Floating, p.m.radii.lg)
    }

    fn item_row(
        &self,
        p: Paint,
        entries: &Rc<[MenuEntry]>,
        item: &MenuItem,
        at: usize,
        (ordinal, count): (usize, usize),
        look: Look,
    ) -> El {
        let (c, m) = (&p.k.c, p.m);
        let (ink, glyph_rest, glyph_lit, wash) = if item.danger {
            (c.danger.fg, c.danger.fg, c.danger.fg, c.danger.icon.alpha(WASH))
        } else {
            (p.text(), c.icon_muted, c.icon_base, c.hover)
        };
        let lit = look.lit == Some(at);
        let lead = look.icons.then(|| {
            let glyph = item.icon.map(|glyph| {
                icon(glyph, GLYPH).color(if lit { glyph_lit } else { glyph_rest }).group_color(glyph_lit)
            });
            el().key("icon").size(GLYPH, GLYPH).center().a11y_hidden().children(glyph)
        });
        let keys = (!item.shortcut.is_empty()).then(|| surface::mini_caps(p, "keys", &item.shortcut, CAP_H));
        let check = look.checks.then(|| {
            el().key("check").size(GLYPH, GLYPH).center().a11y_hidden().children(
                item.checked.then(|| icon(p.k.glyph.check_small, GLYPH).key("mark").color(c.icon_accent)),
            )
        });
        let mut row_el = row()
            .key(item_key(&self.key, at))
            .h(m.row_h_compact)
            .pl(ROW_PL)
            .pr(ROW_PR)
            .gap(GLYPH_GAP)
            .center_y()
            .radius(row_radius(p))
            .continuous_corners()
            .role(if item.checked { "menuitemcheckbox" } else { "menuitem" })
            .label(item.label.clone())
            .position_in_set(ordinal, count)
            .disabled(item.disabled)
            .children(lead)
            .child(text(item.label.clone()).key("label").font(p.row_title()).color(ink).grow(1.0).shrink().truncate().a11y_hidden())
            .children(keys)
            .children(check);
        if item.checked {
            row_el = row_el.checked(true);
        }
        if !item.shortcut.is_empty() {
            row_el = row_el.description(item.shortcut.join(" "));
        }
        if item.disabled {
            return row_el.layer_opacity(0.45);
        }
        if lit {
            row_el = row_el.fill(wash);
        }
        // While the keyboard steers, its highlight is the only one: a resting pointer's row
        // doesn't light up beside it.
        if !look.keyboard {
            row_el = row_el.hover(wash).hover_group_pointer();
        }
        let (hover_access, press_access) = (Rc::clone(&self.access), Rc::clone(&self.access));
        let hover_entries = Rc::clone(entries);
        let choose = self.on_choose.clone();
        let id = item.id.clone();
        row_el
            .hover_motion(Anim::INSTANT, Curve::tween(HOVER_OUT, Easing::EASE_OUT))
            // Only a pointer that really moves takes the highlight from the keyboard.
            .on_pointer_move_local(move |s: &mut S, ev: PointerEvent, tx: &mut Tx| {
                if hover_access(s).pointer_over(&hover_entries, at, [ev.window_x, ev.window_y]) {
                    tx.local_only();
                } else {
                    tx.live_only();
                }
            })
            .on_press_tx(move |s: &mut S, tx: &mut Tx| {
                press_access(s).close();
                if let Some(f) = &choose {
                    f(s, &id, tx);
                }
            })
    }
}

/// What the whole menu shares: a glyph column if any item has a glyph, a check column if any
/// item is checked, the keyboard's lit entry, and how many items there are.
#[derive(Clone, Copy)]
struct Look {
    icons: bool,
    checks: bool,
    lit: Option<usize>,
    /// The keyboard steers, so the pointer's hover doesn't paint.
    keyboard: bool,
    items: usize,
}

impl Look {
    fn of(entries: &[MenuEntry], state: &MenuState) -> Self {
        let items = || entries.iter().filter_map(|e| if let MenuEntry::Item(i) = e { Some(i) } else { None });
        Self {
            icons: items().any(|i| i.icon.is_some()),
            checks: items().any(|i| i.checked),
            lit: state.shows_highlight().then_some(state.highlighted()).filter(|&at| enabled(entries, at)),
            keyboard: state.shows_highlight(),
            items: items().count(),
        }
    }
}

/// A row's corner: concentric with the menu's large corner, [`PAD`] inside it.
pub fn row_radius(p: Paint) -> f32 {
    (p.m.radii.lg - PAD).max(0.0)
}

/// A menu item's element key: `{menu}-item-{index}`.
pub fn item_key(menu: &str, index: usize) -> String {
    format!("{menu}-item-{index}")
}

/// A hairline between groups, inset to the rows' text edge and centred in its band.
fn separator(p: Paint, at: usize) -> El {
    el().key(format!("separator-{at}"))
        .role("separator")
        .h(SEPARATOR_H)
        .px(ROW_PL)
        .center_y()
        .child(el().key("hairline").w_full().h(p.hair.max(0.5)).fill(p.k.c.border_muted))
}

#[cfg(test)]
#[path = "menu_tests.rs"]
mod tests;
