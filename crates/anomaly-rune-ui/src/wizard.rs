//! Pieces for a multi-step flow (onboarding, an import, pairing a device) that drop straight into
//! a [`crate::modal::ModalPanel`]'s body or an onboarding pane.
//!
//! - [`StepIndicator`]: "Step 2 of 4 · Connect device" in tabular caption copy over a segmented
//!   bar on continuous corners: steps done in a soft accent, the current one in the full accent,
//!   those to come in a quiet translucent wash. Assistive technology reads it as a progress bar.
//! - [`DropZone`]: a calm lifted capsule that takes a dragged file, with a glyph, a title, a line
//!   of description, an optional button that opens a file picker instead, and quiet hints for
//!   where each source exports from. While a file is dragged over it (`hovering`) its rim lights
//!   in the accent over a soft accent wash, and its glyph takes the accent; nothing glows.
//!
//! ```ignore
//! StepIndicator::new("steps", s.step, 4).label("Choose a file").build(p)
//! DropZone::new("import", "Drop an export here")
//!     .subtitle("1PUX, CSV or Bitwarden JSON")
//!     .icon(&icons::UPLOAD)
//!     .hovering(s.drag_over)
//!     .tip("1Password 8", "File › Export › 1PUX")
//!     .action("Choose File…", |s: &mut App| s.pick_file())
//!     .secondary_action("Cancel", |s: &mut App| s.cancel_import())
//!     .rolling_title("import-title") // "Drop passwords to import" → "Reading file…" rolls in place
//!     .build(p)
//! ```

use rune::{Align, Color, El, Icon, Tx, TxHandler, col, el, icon, row, text};

use crate::button::{Button, ButtonTone, DISABLED_ALPHA};
use crate::surface::{self, SurfaceLevel};
use crate::theme::Paint;

/// The progress bar: each segment's height and the gap between segments.
pub const SEGMENT_H: f32 = 4.0;
pub const SEGMENT_GAP: f32 = 4.0;
/// Between the caption and the bar.
const CAPTION_GAP: f32 = 8.0;
/// A step already done: this much of the accent, so the current step stands out from the run.
pub const DONE_ALPHA: f32 = 0.45;
/// A step still to come: a translucent neutral, as `(dark, light)`.
pub const UPCOMING: (f32, f32) = (0.10, 0.08);

/// Where a multi-step flow stands. Build it in the view; the host keeps the step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepIndicator {
    key: String,
    current: usize,
    total: usize,
    label: Option<String>,
}

/// What a step's segment shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StepState {
    Done,
    Current,
    Upcoming,
}

impl StepIndicator {
    /// Step `current` (from zero) of `total`. A flow always has at least one step, and `current`
    /// is held inside it.
    pub fn new(key: impl Into<String>, current: usize, total: usize) -> Self {
        let total = total.max(1);
        Self { key: key.into(), current: current.min(total - 1), total, label: None }
    }

    /// What the current step is for ("Connect device"), after the count.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        let label = label.into();
        self.label = (!label.trim().is_empty()).then_some(label);
        self
    }

    /// The current step, from zero, after clamping.
    pub fn current(&self) -> usize {
        self.current
    }

    pub fn total(&self) -> usize {
        self.total
    }

    /// "Step 2 of 4", or "Step 2 of 4 · Connect device" with a label.
    pub fn caption(&self) -> String {
        let count = format!("Step {} of {}", self.current + 1, self.total);
        match &self.label {
            Some(label) => format!("{count} · {label}"),
            None => count,
        }
    }

    /// What step `index`'s segment shows.
    pub fn state(&self, index: usize) -> StepState {
        match index.cmp(&self.current) {
            std::cmp::Ordering::Less => StepState::Done,
            std::cmp::Ordering::Equal => StepState::Current,
            std::cmp::Ordering::Greater => StepState::Upcoming,
        }
    }

    /// A segment's fill for `state`.
    pub fn segment_fill(p: Paint, state: StepState) -> Color {
        let accent = p.k.c.bg_accent;
        match state {
            StepState::Done => accent.alpha(accent.a * DONE_ALPHA),
            StepState::Current => accent,
            StepState::Upcoming => surface::tint(p, UPCOMING.0, UPCOMING.1),
        }
    }

    pub fn build(self, p: Paint) -> El {
        let caption = self.caption();
        let font = p.tabular(p.meta());
        let segments = (0..self.total).map(|index| {
            let fill = Self::segment_fill(p, self.state(index));
            el().key(format!("segment-{index}")).h(SEGMENT_H).grow(1.0).min_w(0.0).radius(SEGMENT_H / 2.0).fill(fill)
        });
        let bar = row().key("bar").w_full().gap(SEGMENT_GAP).a11y_hidden();
        let bar = bar.children(segments.map(El::continuous_corners));
        let text_el = text(caption.clone()).key("caption").font(font).color(p.muted()).truncate().a11y_hidden();
        col()
            .key(self.key)
            .w_full()
            .gap(CAPTION_GAP)
            .role("progressbar")
            .label(self.label.unwrap_or_else(|| "Progress".to_owned()))
            .a11y_value(caption)
            .range_value((self.current + 1) as f64, 1.0, self.total as f64)
            .child(text_el)
            .child(bar)
    }
}

/// The drop zone's padding, and the glyph well, its corner and its glyph.
const ZONE_PY: f32 = 24.0;
const ZONE_PX: f32 = 20.0;
pub const WELL: f32 = 40.0;
const WELL_RADIUS: f32 = 11.0;
const GLYPH: f32 = 20.0;
/// Between the well and the copy, inside the copy, before the action, and before the tips.
const WELL_GAP: f32 = 12.0;
const COPY_GAP: f32 = 4.0;
const ACTION_GAP: f32 = 16.0;
/// Between the secondary and the primary action.
const BUTTON_GAP: f32 = 8.0;
/// The primary and secondary actions' element keys unless [`DropZone::action_key`] says otherwise.
pub const ACTION_KEY: &str = "action";
pub const SECONDARY_ACTION_KEY: &str = "secondary-action";
/// The words' measure.
pub const MEASURE: f32 = 320.0;
/// A file dragged over: the accent's wash as `(dark, light)`, and its rim's `(strong, quiet)` edges.
pub const HOVER_WASH: (f32, f32) = (0.10, 0.06);
pub const HOVER_RIM: (f32, f32) = (0.60, 0.40);

/// How a [`DropZone`] is lit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DropZoneColors {
    pub fill: Color,
    /// The rim's `(top, bottom)`.
    pub rim: (Color, Color),
    pub glyph: Color,
    pub well: Color,
}

impl DropZoneColors {
    /// At rest the card's lifted capsule under its whisper rim; with a file over it, an accent
    /// wash under an accent rim lit from above.
    pub fn of(p: Paint, hovering: bool) -> Self {
        let card = SurfaceLevel::Card.fill(p);
        let well = surface::tint(p, 0.06, 0.05);
        if !hovering {
            let glyph = p.k.c.icon_muted;
            return Self { fill: card, rim: SurfaceLevel::Card.rim_over(p, card), glyph, well };
        }
        let accent = p.k.c.bg_accent;
        let wash = if p.dark() { HOVER_WASH.0 } else { HOVER_WASH.1 };
        let fill = rune_kit::over(rune::theme::for_blend(accent.alpha(wash), card), card);
        let (strong, quiet) = HOVER_RIM;
        let (top, bottom) = if p.dark() { (strong, quiet) } else { (quiet, strong) };
        let rim = (accent.alpha(top), accent.alpha(bottom));
        Self { fill, rim, glyph: p.k.c.icon_accent, well: rune::theme::for_blend(accent.alpha(wash * 1.5), fill) }
    }
}

/// A place to drop a file, or to pick one. See the module docs.
pub struct DropZone {
    key: String,
    title: String,
    subtitle: Option<String>,
    icon: Option<&'static Icon>,
    hovering: bool,
    disabled: bool,
    tips: Vec<(String, String)>,
    action: Option<(String, TxHandler)>,
    action_key: Option<String>,
    secondary: Option<(String, TxHandler)>,
    rolling: Option<String>,
}

impl DropZone {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            subtitle: None,
            icon: None,
            hovering: false,
            disabled: false,
            tips: Vec::new(),
            action: None,
            action_key: None,
            secondary: None,
            rolling: None,
        }
    }

    /// One line under the title: what it takes.
    pub fn subtitle(mut self, copy: impl Into<String>) -> Self {
        self.subtitle = Some(copy.into());
        self
    }

    /// The glyph in the well over the title (a file by default).
    pub fn icon(mut self, glyph: &'static Icon) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Whether a file is being dragged over it now (from the host's file-drag hook).
    pub fn hovering(mut self, hovering: bool) -> Self {
        self.hovering = hovering;
        self
    }

    /// Dims it, ignores a file dragged over it and turns its action off.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// A quiet hint for where `source` exports from ("1Password 8", "File › Export › 1PUX").
    pub fn tip(mut self, source: impl Into<String>, hint: impl Into<String>) -> Self {
        self.tips.push((source.into(), hint.into()));
        self
    }

    /// A neutral button under the copy, for picking a file instead.
    pub fn action<S: 'static>(self, label: impl Into<String>, f: impl Fn(&mut S) + 'static) -> Self {
        self.action_tx(label, move |s: &mut S, _: &mut Tx| f(s))
    }

    pub fn action_tx<S: 'static>(mut self, label: impl Into<String>, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.action = Some((label.into(), TxHandler::new(f)));
        self
    }

    /// The primary action's element key ([`ACTION_KEY`] by default), for a view with more than
    /// one zone or a test that presses it by name.
    pub fn action_key(mut self, key: impl Into<String>) -> Self {
        self.action_key = Some(key.into());
        self
    }

    /// A quiet button beside the action ("Cancel"), keyed [`SECONDARY_ACTION_KEY`].
    pub fn secondary_action<S: 'static>(self, label: impl Into<String>, f: impl Fn(&mut S) + 'static) -> Self {
        self.secondary_action_tx(label, move |s: &mut S, _: &mut Tx| f(s))
    }

    pub fn secondary_action_tx<S: 'static>(mut self, label: impl Into<String>, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.secondary = Some((label.into(), TxHandler::new(f)));
        self
    }

    /// Sets the title as a [`rune_kit::RollingText`] keyed `key`, so a new phase's title ("Drop
    /// passwords to import" → "Reading file…") rolls in place; it lands at once under Reduce
    /// Motion. `key` names the label across frames: keep it stable and unique in the window.
    pub fn rolling_title(mut self, key: impl Into<String>) -> Self {
        self.rolling = Some(key.into());
        self
    }

    /// Whether it shows a file dragged over it: hovering and not disabled.
    pub fn lit(&self) -> bool {
        self.hovering && !self.disabled
    }

    /// The action under the copy, with the quiet secondary before it when there is one.
    fn actions(&mut self, p: Paint) -> Option<El> {
        let disabled = self.disabled;
        let key = self.action_key.take().unwrap_or_else(|| ACTION_KEY.to_owned());
        let primary = self.action.take().map(|(label, press)| {
            Button::new(label).key(key).disabled(disabled).on_press_handler(press).build(p)
        });
        let secondary = self.secondary.take().map(|(label, press)| {
            let button = Button::new(label).key(SECONDARY_ACTION_KEY).tone(ButtonTone::GhostMuted);
            button.disabled(disabled).on_press_handler(press).build(p)
        });
        let buttons = match (secondary, primary) {
            (None, primary) => primary?,
            (Some(secondary), primary) => {
                row().key("actions").gap(BUTTON_GAP).center_y().child(secondary).children(primary)
            }
        };
        Some(buttons.mt(ACTION_GAP - WELL_GAP))
    }

    pub fn build(mut self, p: Paint) -> El {
        let lit = self.lit();
        let colors = DropZoneColors::of(p, lit);
        let glyph = self.icon.unwrap_or(&rune_kit::glyphs::FILE);
        let well = el().key("well").size(WELL, WELL).center().radius(WELL_RADIUS).continuous_corners();
        let well = well.fill(colors.well).a11y_hidden().child(icon(glyph, GLYPH).key("glyph").color(colors.glyph));
        let title = match self.rolling.take() {
            Some(key) => {
                let title = rune_kit::RollingText::new(key, self.title.clone()).font(p.strong()).color(p.text());
                title.reduced_motion(p.reduced_motion).build(p.k)
            }
            None => text(self.title.clone()).key("title").font(p.strong()).color(p.text()).wrap().align(Align::Center),
        };
        let subtitle = self.subtitle.clone().map(|copy| {
            text(copy).key("subtitle").font(p.description()).color(p.muted()).wrap().align(Align::Center)
        });
        let copy = col().key("copy").max_w(MEASURE).gap(COPY_GAP).items_center().child(title).children(subtitle);
        let action = self.actions(p);
        let tips = (!self.tips.is_empty()).then(|| tips(p, &self.tips));
        let (top, bottom) = colors.rim;
        let mut zone = col()
            .key(self.key)
            .role("group")
            .label(self.title)
            .w_full()
            .px(ZONE_PX)
            .py(ZONE_PY)
            .gap(WELL_GAP)
            .items_center()
            .radius(p.m.radii.lg)
            .continuous_corners()
            .fill(colors.fill)
            .border_gradient(surface::RIM, top, bottom)
            .child(well)
            .child(copy)
            .children(action)
            .children(tips);
        if let Some(copy) = self.subtitle {
            zone = zone.description(copy);
        }
        if lit {
            zone = zone.a11y_value("Release to drop");
        }
        if self.disabled { zone.disabled(true).layer_opacity(DISABLED_ALPHA) } else { zone }
    }
}

/// The export hints: one quiet line per source, its name in muted caption ink and where it
/// exports from in faint ink, under the action.
fn tips(p: Paint, tips: &[(String, String)]) -> El {
    let rows = tips.iter().enumerate().map(|(index, (source, hint))| {
        let source = text(source.clone()).key("source").font(p.tag()).color(p.muted());
        let dot = text("·").key("dot").font(p.meta()).color(p.faint()).a11y_hidden();
        let hint = text(hint.clone()).key("hint").font(p.meta()).color(p.faint()).truncate().shrink().min_w(0.0);
        row().key(format!("tip-{index}")).max_w(MEASURE).gap(5.0).center_y().child(source).child(dot).child(hint)
    });
    let list = col().key("tips").role("list").label("Where to export from");
    list.mt(ACTION_GAP - WELL_GAP).gap(3.0).items_center().children(rows)
}

#[cfg(test)]
#[path = "wizard_tests.rs"]
mod tests;