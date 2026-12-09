//! Settings controls that sit inside cards: [`SettingsSelect`] (wrapping `rune_kit::Select`
//! with full listbox accessibility) and [`SettingsDisclosure`] (a clipped fold on
//! [`DISCLOSURE_SPRING`]).

use std::f32::consts::FRAC_PI_2;
use std::rc::Rc;

use rune::{Anim, El, Icon, Spring, SpringPair, Transition, Tx, TxHandler, col, el, icon, row, text};
use rune_headless::Disclosure;
use rune_kit::{Placement, Select, SelectAppearance};

use crate::motion;
use crate::theme::Paint;

/// The critically damped `0.26s` spring a disclosure folds open and shut on. One spring both
/// ways, so reversing mid-fold keeps its velocity and never jolts.
pub const DISCLOSURE_SPRING: Spring = Spring::new(0.26, 0.0);
/// Depth of the moving bottom-edge feather while a disclosure folds open or shut.
pub const DISCLOSURE_FEATHER: f32 = 12.0;
/// Closing rows stay opaque until this share of their exit is left, then fade: by then the
/// fold has clipped them away.
const FOLD_FADE: f32 = 0.05;

type OpenFn<S> = Rc<dyn Fn(&mut S, bool)>;
type SelectFn<S> = Rc<dyn Fn(&mut S, usize, &mut Tx)>;

/// An inline select control for a [`crate::SettingsRow`], wrapping [`rune_kit::Select`] so
/// keyboard navigation, typeahead, `aria-haspopup`, `aria-expanded`, `aria-controls`,
/// Escape-to-close, and focus return all work automatically.
pub struct SettingsSelect<S> {
    key: String,
    name: String,
    options: Vec<String>,
    selected: usize,
    open: bool,
    min_width: f32,
    on_open: Option<OpenFn<S>>,
    on_select: Option<SelectFn<S>>,
}

impl<S: 'static> SettingsSelect<S> {
    pub fn new<T: AsRef<str>>(
        key: impl Into<String>,
        name: impl Into<String>,
        options: &[T],
        selected: usize,
    ) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            options: options.iter().map(|o| o.as_ref().to_owned()).collect(),
            selected,
            open: false,
            min_width: 220.0,
            on_open: None,
            on_select: None,
        }
    }

    /// Controls whether the popup is open and wires open/close state changes.
    pub fn open(mut self, open: bool, set_open: impl Fn(&mut S, bool) + 'static) -> Self {
        self.open = open;
        self.on_open = Some(Rc::new(set_open));
        self
    }

    /// Callback invoked with the newly picked option index.
    pub fn on_select(mut self, choose: impl Fn(&mut S, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(move |s, index, _| choose(s, index)));
        self
    }

    /// [`Self::on_select`] with [`Tx`].
    pub fn on_select_tx(mut self, choose: impl Fn(&mut S, usize, &mut Tx) + 'static) -> Self {
        self.on_select = Some(Rc::new(choose));
        self
    }

    pub fn min_width(mut self, width: f32) -> Self {
        if width.is_finite() && width > 0.0 {
            self.min_width = width;
        }
        self
    }

    pub fn build(self, p: Paint, layer: &mut Vec<El>) -> El {
        let current = self.options.get(self.selected).map(String::as_str);
        let open_now = self.open;
        let mut select = Select::new(self.key, &self.options)
            .appearance(SelectAppearance::Inline)
            .placement(Placement::BottomEnd)
            .menu_min_width(self.min_width)
            .label(self.name)
            .current(current)
            .open(open_now);
        if let Some(ref on_open) = self.on_open {
            let toggle = Rc::clone(on_open);
            let close = Rc::clone(on_open);
            select = select
                .on_toggle(move |s: &mut S| toggle(s, !open_now))
                .on_close(move |s: &mut S| close(s, false));
        }
        if let Some(on_select) = self.on_select {
            let options = Rc::new(self.options);
            let on_open = self.on_open.clone();
            select = select.on_choose(move |s: &mut S, chosen: &str, tx: &mut Tx| {
                if let Some(index) = options.iter().position(|opt| opt == chosen) {
                    on_select(s, index, tx);
                }
                if let Some(ref set_open) = on_open {
                    set_open(s, false);
                }
            });
        }
        select.build(p.k, layer)
    }
}

/// A smooth disclosure sub-section backed by [`rune_headless::Disclosure`] for full
/// `aria-expanded`, `aria-controls`, and `role="region"` accessibility. Fits cleanly inside a
/// [`crate::SettingsCard`] or standalone below a card.
///
/// Its rows keep their natural height inside a clipped fold, and a toggle moves the whole change
/// on [`DISCLOSURE_SPRING`]: the fold, the card around it and every section below it travel
/// together, monotonically, with a feathered edge only while moving. The caret turns a quarter on
/// the same spring. Under Reduce Motion the layout lands at once and the rows fade.
pub struct SettingsDisclosure {
    key: String,
    title: String,
    open: bool,
    icon: Option<&'static Icon>,
    summary: Option<String>,
    rows: Vec<El>,
    toggle: Option<TxHandler>,
}

impl SettingsDisclosure {
    pub fn new(key: impl Into<String>, title: impl Into<String>, open: bool) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            open,
            icon: None,
            summary: None,
            rows: Vec::new(),
            toggle: None,
        }
    }

    /// Leading 16-point glyph on the rows' shared icon spine.
    pub fn icon(mut self, glyph: &'static Icon) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Quiet summary copy shown beside the chevron (for example `"3 settings"`).
    pub fn summary(mut self, summary: impl Into<String>) -> Self {
        self.summary = Some(summary.into());
        self
    }

    /// Appends one child row revealed when open (separated by hairlines).
    pub fn row(mut self, row: El) -> Self {
        self.rows.push(row);
        self
    }

    /// Appends multiple child rows revealed when open.
    pub fn rows(mut self, rows: impl IntoIterator<Item = El>) -> Self {
        self.rows.extend(rows);
        self
    }

    pub fn on_toggle<S: 'static>(mut self, f: impl Fn(&mut S) + 'static) -> Self {
        self.toggle = Some(TxHandler::new(move |s: &mut S, _: &mut Tx| f(s)));
        self
    }

    pub fn on_toggle_tx<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.toggle = Some(TxHandler::new(f));
        self
    }

    pub fn build(self, p: Paint) -> El {
        let m = p.m;
        let c = &p.k.c;
        let lead = match self.icon {
            Some(glyph) => row()
                .key("lead")
                .gap(m.icon_lead - m.icon)
                .center_y()
                .grow(1.0)
                .child(icon(glyph, m.icon).key("icon").color(c.icon_base).a11y_hidden())
                .child(text(self.title.clone()).key("title").font(p.row_title()).color(p.text()).a11y_hidden()),
            None => text(self.title.clone()).key("title").font(p.row_title()).color(p.text()).grow(1.0).a11y_hidden(),
        };
        // One caret that turns a quarter on the fold's own spring, rather than two glyphs that
        // swap: the turn is part of the same motion as the fold.
        let turn: Anim = if p.reduced_motion { Anim::INSTANT } else { DISCLOSURE_SPRING.into() };
        let chevron = icon(p.k.glyph.caret_right, 14.0)
            .key("chevron")
            .color(c.icon_muted)
            .rotate(if self.open { FRAC_PI_2 } else { 0.0 })
            .rotate_motion(turn);
        let trailing = row()
            .key("trailing")
            .gap(6.0)
            .center_y()
            .a11y_hidden()
            .children(self.summary.map(|copy| text(copy).key("summary").font(p.meta()).color(p.muted())))
            .child(chevron);
        let trigger_visual = p.k.interactive(
            row()
                .w_full()
                .min_h(m.row_h)
                .px(m.row_px)
                .py(m.row_py)
                .gap(m.row_gap)
                .center_y()
                .child(lead)
                .child(trailing),
        )
        .focus_ring(2.0, -2.0, c.border_focus);

        let rows = self.rows;
        let mut disclosure = Disclosure::new(self.key.clone(), self.open)
            .label(self.title)
            .trigger(trigger_visual)
            .content_with(move || {
                let mut inner = col().w_full();
                for (index, row) in rows.into_iter().enumerate() {
                    inner = inner.child(
                        el().key(format!("dsep{index}"))
                            .h(p.hair)
                            .mx(m.row_px)
                            .fill(c.border_muted)
                            .a11y_hidden(),
                    );
                    inner = inner.child(row);
                }
                inner
            });
        if let Some(toggle) = self.toggle {
            // The whole change moves on the fold's spring: the fold, the card around it and
            // everything below it travel together, so no edge lags another or turns back.
            let reduced = p.reduced_motion;
            disclosure = disclosure.on_toggle_handler(TxHandler::from_erased(move |s, tx| {
                if !reduced {
                    tx.motion(DISCLOSURE_SPRING);
                }
                toggle.call(s, tx);
            }));
        }
        let (trigger, content) = disclosure.build_parts();
        // A click toggles without lighting the focus ring; Tab still shows it.
        let trigger = trigger.keyboard_focus_only();
        // The rows keep their natural height inside a clipped fold whose height springs. Opening,
        // they are uncovered from the top as the fold grows, fading in on the same spring.
        // Closing, they stay whole and in place, cut by the fold's falling edge, and fade only
        // in the last instant, so nothing ever shows below the card.
        let fold_in = if p.reduced_motion {
            Transition::opacity().springs(motion::REDUCED)
        } else {
            Transition::asymmetric(Transition::opacity(), Transition::identity().fade_last(FOLD_FADE))
                .springs(SpringPair::new(DISCLOSURE_SPRING, DISCLOSURE_SPRING))
        };
        let fold = col()
            .key(format!("{}-fold", self.key))
            .w_full()
            .clip_fade(0.0, 0.0, 0.0, DISCLOSURE_FEATHER)
            .clip_fade_while_moving()
            .children(content.map(|content| content.transition(fold_in)));
        // Clipped to whatever corners its card gives it, so the trigger's hover wash and the rows'
        // fills follow the card's rounded edge when the disclosure is its first or last row.
        col().key(self.key).w_full().clip_rounded(0.0).child(trigger).child(fold)
    }
}