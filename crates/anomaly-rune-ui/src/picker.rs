//! A picker: one choice from a short list, in a top-lit floating listbox that grows out of its
//! trigger.
//!
//! The trigger is a `combobox` (`aria-expanded`, `aria-haspopup="listbox"`), either a quiet
//! inline pill for a settings row ([`PickerStyle::Inline`]) or a bordered field for forms and
//! modals ([`PickerStyle::Field`]). Its chevron turns over as the list opens. The list is
//! anchored to the trigger (flipping and clamping to the window), lit as a
//! [`SurfaceLevel::Floating`] surface, and moves on [`motion::popover`]. It holds keyboard focus
//! while open with the highlighted option as its active descendant: ↑ ↓ Home End move, Enter
//! or Space choose, Escape or a press outside close, and typing jumps to a label. Focus goes back
//! to the trigger when it closes. One row paints at a time: the pointer's hover while the pointer
//! steers, the keyboard's highlight once a key moves it, and a pointer resting over the rows (or
//! rows scrolled under it) takes the highlight back only once it really moves.
//!
//! What is open and highlighted is the app's, in a [`PickerState`]:
//!
//! ```ignore
//! Picker::new("language", &LANGUAGES, Some(&s.language), &s.language_picker, |s: &mut App| {
//!     &mut s.language_picker
//! })
//! .label("Language")
//! .on_choose(|s: &mut App, id, _| s.language = id.to_owned())
//! .build(p, layer)
//! ```

mod state;

pub use state::PickerOption;
pub use state::PickerState;
pub use state::TYPEAHEAD_RESET;
pub(crate) use state::PointerGate;

use std::f32::consts::PI;
use std::rc::Rc;

use rune::{
    Align, Anim, El, HasPopup, Key, KeyEvent, PointerEvent, ScrollSpec, Side, Tx, WheelEvent, col, el, icon, row, text,
};

use crate::motion;
use crate::surface::{self, SurfaceLevel};
use crate::theme::Paint;

/// The listbox's inset around its rows; a row's corner is the surface's less this.
const PAD: f32 = 4.0;
/// Between the trigger and the listbox.
const GAP: f32 = 4.0;
/// Between consecutive rows.
const ROW_GAP: f32 = 1.0;
/// Rows the listbox shows before it scrolls: the half row fading under the edge says so.
const VISIBLE_ROWS: f32 = 8.5;
/// How far the listbox's edges fade while rows are scrolled under them.
const FADE: f32 = 14.0;
/// The chevron's and the check's glyph size, and the check's column.
const GLYPH: f32 = 14.0;
const CHECK_COLUMN: f32 = 16.0;

/// How a picker's trigger looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PickerStyle {
    /// A quiet pill at a settings row's end: just the value and a chevron until hovered.
    #[default]
    Inline,
    /// A bordered, top-lit field for forms and modals.
    Field,
}

type Access<S> = Rc<dyn Fn(&mut S) -> &mut PickerState>;
type Choose<S> = Rc<dyn Fn(&mut S, &str, &mut Tx)>;

/// A single-choice picker. Build it in the view each frame; it pushes its open listbox onto
/// `layer`, which the app mounts at the window root.
pub struct Picker<'a, S> {
    key: String,
    options: &'a [PickerOption],
    current: Option<&'a str>,
    state: &'a PickerState,
    access: Access<S>,
    style: PickerStyle,
    placeholder: String,
    label: Option<String>,
    placement: Option<(Side, Align)>,
    min_width: f32,
    width: Option<f32>,
    on_choose: Option<Choose<S>>,
}

impl<'a, S: 'static> Picker<'a, S> {
    /// A picker over `options` showing `current` (an option's id), whose open state lives in
    /// `state`, reached in the app's state through `access`.
    pub fn new(
        key: impl Into<String>,
        options: &'a [PickerOption],
        current: Option<&'a str>,
        state: &'a PickerState,
        access: impl Fn(&mut S) -> &mut PickerState + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            options,
            current,
            state,
            access: Rc::new(access),
            style: PickerStyle::Inline,
            placeholder: "Choose…".to_owned(),
            label: None,
            placement: None,
            min_width: 180.0,
            width: None,
            on_choose: None,
        }
    }

    pub fn style(mut self, style: PickerStyle) -> Self {
        self.style = style;
        self
    }

    /// What the trigger shows when `current` matches no option.
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// The accessible name: what the choice is for ("Language").
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Where the listbox opens. By default below the trigger, ending on its end edge for
    /// [`PickerStyle::Inline`] (a row's control rail) and starting on its start edge for
    /// [`PickerStyle::Field`].
    pub fn placement(mut self, side: Side, align: Align) -> Self {
        self.placement = Some((side, align));
        self
    }

    /// The listbox's narrowest.
    pub fn min_width(mut self, width: f32) -> Self {
        if width.is_finite() && width > 0.0 {
            self.min_width = width;
        }
        self
    }

    /// A fixed width for the trigger and the listbox (a [`PickerStyle::Field`] in a form).
    pub fn width(mut self, width: f32) -> Self {
        self.width = (width.is_finite() && width > 0.0).then_some(width);
        self
    }

    /// Choosing an option: `f(state, id, tx)`, after the listbox closes.
    pub fn on_choose(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_choose = Some(Rc::new(f));
        self
    }

    fn side_align(&self) -> (Side, Align) {
        self.placement.unwrap_or(match self.style {
            PickerStyle::Inline => (Side::Bottom, Align::End),
            PickerStyle::Field => (Side::Bottom, Align::Start),
        })
    }

    pub fn build(self, p: Paint, layer: &mut Vec<El>) -> El {
        let options: Rc<[PickerOption]> = self.options.into();
        let current: Option<Rc<str>> = self.current.map(Rc::from);
        let trigger = self.trigger(p, &options, current.clone());
        if self.state.is_open() {
            layer.push(self.listbox(p, options, current));
        }
        trigger
    }

    fn trigger_key(&self) -> String {
        format!("{}-trigger", self.key)
    }

    fn listbox_key(&self) -> String {
        format!("{}-listbox", self.key)
    }

    fn name(&self) -> String {
        self.label.clone().unwrap_or_else(|| self.placeholder.clone())
    }

    fn trigger(&self, p: Paint, options: &Rc<[PickerOption]>, current: Option<Rc<str>>) -> El {
        let (c, m) = (&p.k.c, p.m);
        let open = self.state.is_open();
        let chosen = current.as_deref().and_then(|id| options.iter().find(|o| o.id == id));
        let (value, ink) = match chosen {
            Some(o) => (o.label.clone(), c.text_base),
            None => (self.placeholder.clone(), c.text_faint),
        };
        let turn = if p.reduced_motion { Anim::INSTANT } else { Anim::from(motion::SWIFT.enter) };
        let chevron = el()
            .key("chevron-box")
            .size(CHECK_COLUMN, CHECK_COLUMN)
            .center()
            .a11y_hidden()
            .child(
                icon(p.k.glyph.chevron_down, GLYPH)
                    .key("chevron")
                    .color(c.icon_muted)
                    .rotate(if open { PI } else { 0.0 })
                    .rotate_motion(turn),
            );
        let field = self.style == PickerStyle::Field;
        let font = if field { p.row_title() } else { p.label() };
        let mut visual = row()
            .key(self.trigger_key())
            .h(if field { m.row_h_compact + 4.0 } else { m.row_h_compact })
            .pl(if field { 8.0 } else { 10.0 })
            .pr(if field { 8.0 } else { 6.0 })
            .gap(6.0)
            .center_y()
            .children(chosen.and_then(|o| o.icon).map(|glyph| {
                icon(glyph, m.icon).key("value-icon").color(c.icon_base).a11y_hidden()
            }))
            .child(text(value.clone()).key("value").font(font).color(ink).truncate().shrink().a11y_hidden());
        visual = if field {
            let sized = match self.width {
                Some(w) => visual.w(w),
                None => visual.w_full(),
            };
            // The same mold as every field: lit a step while its list is open, and a discrete
            // button that gives under the finger.
            let mold = surface::control_field(sized.child(el().key("spacer").grow(1.0).min_w(0.0)), p, m.radii.md, open)
                .focus_ring(2.0, 1.0, c.border_focus);
            motion::tactile_press(mold, p)
        } else {
            let pill = visual.radius(m.radii.sm).continuous_corners().focus_ring(2.0, 2.0, c.border_focus);
            if open { pill.fill(c.hover) } else { pill }
        };
        visual = p.k.interactive(visual.child(chevron));

        let access = Rc::clone(&self.access);
        let (toggle_options, toggle_current) = (Rc::clone(options), current.clone());
        let (key_options, key_current) = (Rc::clone(options), current);
        let key_access = Rc::clone(&self.access);
        let mut trigger = visual
            .role("combobox")
            .label(self.name())
            .a11y_value(value)
            .expanded(open)
            .has_popup(HasPopup::Listbox)
            .focusable(true)
            // A click opens the list without a ring flashing on the trigger; Tab still lands.
            .keyboard_focus_only()
            .on_press_tx(move |s: &mut S, _: &mut Tx| access(s).toggle(&toggle_options, toggle_current.as_deref()))
            .on_key(move |s: &mut S, ev: &KeyEvent, _: &mut Tx| {
                let state = key_access(s);
                if state.is_open() || ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                    return false;
                }
                let opens = matches!(&ev.key, Key::Down | Key::Up | Key::Enter | Key::Home | Key::End)
                    || matches!(&ev.key, Key::Text(t) if t == " ");
                if !opens {
                    return false;
                }
                state.open_from_keyboard(&key_options, key_current.as_deref());
                match ev.key {
                    Key::Home => state.select_first(&key_options),
                    Key::End => state.select_last(&key_options),
                    _ => false,
                };
                true
            });
        if open {
            trigger = trigger.controls(self.listbox_key());
        }
        trigger
    }

    fn listbox(&self, p: Paint, options: Rc<[PickerOption]>, current: Option<Rc<str>>) -> El {
        let m = p.m;
        let (side, align) = self.side_align();
        let row_h = m.row_h_compact;
        let highlighted = self.state.shows_highlight().then(|| self.state.highlighted());
        let mut rows = col().key("rows").padding(PAD).gap(ROW_GAP).items_stretch();
        let keyboard = self.state.shows_highlight();
        for (index, option) in options.iter().enumerate() {
            let selected = current.as_deref() == Some(option.id.as_str());
            let look = RowLook { selected, highlighted: highlighted == Some(index), keyboard, index, count: options.len() };
            rows = rows.child(self.option_row(p, &options, option, look));
        }
        let park = Rc::clone(&self.access);
        let max_h = 2.0 * PAD + VISIBLE_ROWS * (row_h + ROW_GAP);
        let scroller = col()
            .key("scroll")
            .w_full()
            .shrink()
            .min_h(0.0)
            .max_h(max_h)
            .scroll(ScrollSpec { stick_bottom: false })
            .scroll_edge_fade(FADE)
            .scroll_margin(PAD + FADE / 2.0)
            // A wheel or trackpad scroll slides rows under a resting pointer: they mustn't take
            // the keyboard's highlight from it. The scroll itself goes on to the viewport.
            .on_wheel(move |s: &mut S, _: WheelEvent, tx: &mut Tx| {
                park(s).park_pointer();
                tx.live_only();
                false
            })
            .child(rows);

        let close_access = Rc::clone(&self.access);
        let key_access = Rc::clone(&self.access);
        let choose = self.on_choose.clone();
        let list_key = self.key.clone();
        let mut list = col()
            .key(self.listbox_key())
            .role("listbox")
            .label(self.name())
            .shrink()
            .min_h(0.0)
            .anchored_fit(self.trigger_key(), side, align, GAP)
            .focusable(true)
            .no_focus_ring()
            .modal_tx(true, move |s: &mut S, _: &mut Tx| close_access(s).close())
            .focus_return(self.trigger_key())
            .transition(motion::popover(p, side, align))
            .on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| {
                listbox_key(s, ev, tx, &key_access, &options, choose.as_ref(), &list_key)
            })
            .child(scroller);
        // A field's list is as wide as the field (as measured last frame); an inline pill's
        // sizes to its labels.
        let measured = (self.style == PickerStyle::Field)
            .then(|| rune::memo::layout_with(&self.trigger_key(), |r| r[2].to_bits()))
            .flatten()
            .map(f32::from_bits)
            .filter(|w| w.is_finite() && *w > 0.0);
        list = match self.width.or(measured) {
            Some(w) => list.w(w.max(self.min_width)),
            None => list.min_w(self.min_width).max_w(self.min_width.max(360.0)),
        };
        if let Some(index) = highlighted {
            list = list.active_descendant(option_key(&self.key, index));
        }
        surface::apply(list, p, SurfaceLevel::Floating, m.radii.lg)
    }

    fn option_row(&self, p: Paint, options: &Rc<[PickerOption]>, option: &PickerOption, look: RowLook) -> El {
        let (c, m) = (&p.k.c, p.m);
        let lead = option.icon.map(|glyph| icon(glyph, m.icon).key("icon").color(c.icon_base).a11y_hidden());
        let detail = option.detail.clone().map(|copy| {
            text(copy).key("detail").font(p.description()).color(p.faint()).shrink().truncate().a11y_hidden()
        });
        let check = el().key("check").size(CHECK_COLUMN, CHECK_COLUMN).center().a11y_hidden().children(
            look.selected.then(|| icon(p.k.glyph.check_small, GLYPH).key("mark").color(c.icon_accent)),
        );
        let mut row_el = row()
            .key(option_key(&self.key, look.index))
            .h(m.row_h_compact)
            .pl(8.0)
            .pr(6.0)
            .gap(8.0)
            .center_y()
            .radius((m.radii.lg - PAD).max(0.0))
            .continuous_corners()
            .role("option")
            .label(option.label.clone())
            .position_in_set(look.index + 1, look.count)
            .checked(look.selected)
            .disabled(option.disabled)
            .children(lead)
            .child(
                text(option.label.clone())
                    .key("label")
                    .font(p.row_title())
                    .color(p.text())
                    .grow(1.0)
                    .shrink()
                    .truncate()
                    .a11y_hidden(),
            )
            .children(detail)
            .child(check);
        if option.disabled {
            return row_el.layer_opacity(0.45);
        }
        if look.highlighted {
            row_el = row_el.fill(c.hover);
        }
        // While the keyboard steers, its highlight is the only one: a resting pointer's row
        // doesn't light up beside it.
        if !look.keyboard {
            row_el = row_el.hover(c.hover);
        }
        let (access, track) = (Rc::clone(&self.access), Rc::clone(&self.access));
        let choose = self.on_choose.clone();
        let id = option.id.clone();
        let (options, index) = (Rc::clone(options), look.index);
        row_el
            .hover_motion(Anim::INSTANT, Anim::INSTANT)
            // Only a pointer that really moves takes the highlight from the keyboard.
            .on_pointer_move_local(move |s: &mut S, ev: PointerEvent, tx: &mut Tx| {
                if track(s).pointer_over(&options, index, [ev.window_x, ev.window_y]) {
                    tx.local_only();
                    tx.instant();
                } else {
                    tx.live_only();
                }
            })
            .on_press_tx(move |s: &mut S, tx: &mut Tx| {
                access(s).close();
                if let Some(f) = &choose {
                    f(s, &id, tx);
                }
            })
    }
}

#[derive(Clone, Copy)]
struct RowLook {
    selected: bool,
    highlighted: bool,
    /// The keyboard steers, so the pointer's hover doesn't paint.
    keyboard: bool,
    index: usize,
    count: usize,
}

/// An option row's key: `{picker}-option-{index}`.
pub fn option_key(picker: &str, index: usize) -> String {
    format!("{picker}-option-{index}")
}

/// The open listbox's keys: move, choose, close and type-ahead.
fn listbox_key<S>(
    s: &mut S,
    ev: &KeyEvent,
    tx: &mut Tx,
    access: &Access<S>,
    options: &[PickerOption],
    choose: Option<&Choose<S>>,
    picker: &str,
) -> bool {
    if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
        return false;
    }
    let now = tx.clock();
    let state = access(s);
    let typed_space = matches!(&ev.key, Key::Text(t) if t == " ") && state.typing(now);
    let moved = match &ev.key {
        Key::Down => state.select_next(options),
        Key::Up => state.select_prev(options),
        Key::Home | Key::PageUp => state.select_first(options),
        Key::End | Key::PageDown => state.select_last(options),
        Key::Escape | Key::Tab => {
            state.close();
            return true;
        }
        Key::Enter => return pick(s, tx, access, options, choose),
        Key::Text(t) if t == " " && !typed_space => return pick(s, tx, access, options, choose),
        Key::Text(t) => {
            let mut moved = false;
            for ch in t.chars() {
                moved |= state.type_char(ch, now, options);
            }
            moved
        }
        _ => return false,
    };
    if moved {
        tx.scroll_into_view(option_key(picker, access(s).highlighted()));
    }
    true
}

/// Chooses the highlighted option, closing the listbox first.
fn pick<S>(s: &mut S, tx: &mut Tx, access: &Access<S>, options: &[PickerOption], choose: Option<&Choose<S>>) -> bool {
    let state = access(s);
    let id = state.highlighted_option(options).map(|o| o.id.clone());
    state.close();
    if let (Some(id), Some(f)) = (id, choose) {
        f(s, &id, tx);
    }
    true
}

#[cfg(test)]
#[path = "picker_tests.rs"]
mod tests;
