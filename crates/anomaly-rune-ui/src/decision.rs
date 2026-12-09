//! A decision card: the floating sheet that asks a person to approve or deny what a program wants
//! to do. Header (emblem, title, description, status pill), **verified facts** on a lifted card,
//! **unverified claims** sunk in a recessed well under a heading they can't leave out (so a caller
//! that writes "Verified" still lands in the well), optional candidates, and the modal footer.
//! A [`SettleGuard`] keeps approval off for [`DEFAULT_SETTLE_SECS`] after the prompt appears, so a
//! pointer already moving or a held Return never answers it.
//!
//! ```ignore
//! s.guard.arm_tx(tx); // when the prompt appears; `s.guard.tick(now)` from the poll hook
//! DecisionCard::new("grant", "Allow access to “GitHub”?")
//!     .fact_mono("Process", "/usr/bin/git")
//!     .unverified_note("Requested by caller · Unverified", s.reason.clone())
//!     .settle_ready(s.guard.is_ready())
//!     .on_deny(|s: &mut App, _| s.deny())
//!     .on_approve(|s: &mut App, tx| s.approve(tx))
//!     .build(p)
//! ```

use std::rc::Rc;

use rune::machine::{Attempt, Effects, Seq};
use rune::{Color, El, Icon, Key, KeyEvent, Shadow, Tx, TxHandler, col, el, icon, row, text};
use rune_headless::Dialog;

use crate::button::{Button, ButtonTone};
use crate::modal::{self, MODAL_RADIUS};
use crate::status_pill::StatusPill;
use crate::surface::{self, SurfaceLevel};
use crate::theme::{MODAL, ModalWidth, Paint, Tone};

/// How long a fresh prompt ignores approval, in seconds on [`Tx::clock`]: longer than a double
/// click or a key's auto-repeat delay, short enough that nobody waits on it.
pub const DEFAULT_SETTLE_SECS: f64 = 0.4;

/// Where a [`SettleGuard`] stands: no prompt, a prompt settling until `ready_at` (seconds on
/// [`Tx::clock`]), or a prompt that has been still long enough to answer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SettlePhase {
    #[default]
    Idle,
    Armed { attempt: Attempt, ready_at: f64 },
    Ready,
}

/// What happens to a [`SettleGuard`]: a prompt appears or changes, its timer comes due, it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SettleEvent {
    Arm { now: f64 },
    Due { attempt: Attempt, now: f64 },
    Reset,
}

/// What a [`SettleGuard`] asks of its caller: wake the window then ([`Tx::wake_at`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SettleEffect {
    WakeAt(f64),
}

/// Click armor for a prompt: approval stays off until the prompt has been on screen for its
/// settle duration. A timer whose attempt the guard no longer holds changes nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SettleGuard {
    phase: SettlePhase,
    seq: Seq,
    secs: f64,
}

impl Default for SettleGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl SettleGuard {
    /// An idle guard that settles for [`DEFAULT_SETTLE_SECS`].
    pub fn new() -> Self {
        Self { phase: SettlePhase::Idle, seq: Seq::default(), secs: DEFAULT_SETTLE_SECS }
    }

    /// An idle guard that settles for `secs`; a negative or non-finite duration keeps the default.
    pub fn with_duration(secs: f64) -> Self {
        let secs = if secs.is_finite() && secs >= 0.0 { secs } else { DEFAULT_SETTLE_SECS };
        Self { secs, ..Self::new() }
    }

    pub fn phase(&self) -> SettlePhase {
        self.phase
    }

    /// The one transition. Arming starts a fresh attempt; a clock that isn't finite leaves it idle.
    pub fn step(&mut self, event: SettleEvent) -> Effects<SettleEffect> {
        match (self.phase, event) {
            (_, SettleEvent::Arm { now }) if !now.is_finite() => self.phase = SettlePhase::Idle,
            (_, SettleEvent::Arm { now }) => {
                let (attempt, ready_at) = (self.seq.next(), now + self.secs);
                self.phase = SettlePhase::Armed { attempt, ready_at };
                return Effects::one(SettleEffect::WakeAt(ready_at));
            }
            (SettlePhase::Armed { attempt, ready_at }, SettleEvent::Due { attempt: due, now })
                if attempt == due && now >= ready_at =>
            {
                self.phase = SettlePhase::Ready;
            }
            (_, SettleEvent::Reset) => self.phase = SettlePhase::Idle,
            _ => {}
        }
        Effects::none()
    }

    /// A prompt appeared at `now`: pass the returned [`SettleEffect::WakeAt`] to [`Tx::wake_at`].
    pub fn arm(&mut self, now: f64) -> Effects<SettleEffect> {
        self.step(SettleEvent::Arm { now })
    }

    /// [`Self::arm`] at [`Tx::clock`], carrying its wake out.
    pub fn arm_tx(&mut self, tx: &mut Tx) {
        self.arm(tx.clock()).into_iter().for_each(|SettleEffect::WakeAt(due)| tx.wake_at(due));
    }

    /// Feeds the current attempt's timer at `now`. Returns `true` only as the guard becomes
    /// ready, so a poll hook built on it asks for one frame.
    pub fn tick(&mut self, now: f64) -> bool {
        let SettlePhase::Armed { attempt, .. } = self.phase else { return false };
        let _ = self.step(SettleEvent::Due { attempt, now });
        self.is_ready()
    }

    /// The prompt went away.
    pub fn reset(&mut self) {
        let _ = self.step(SettleEvent::Reset);
    }

    pub fn is_ready(&self) -> bool {
        self.phase == SettlePhase::Ready
    }

    /// Seconds until approval opens: the whole duration while idle, none once ready.
    pub fn remaining(&self, now: f64) -> f64 {
        match self.phase {
            SettlePhase::Armed { ready_at, .. } if now.is_finite() => (ready_at - now).clamp(0.0, self.secs),
            SettlePhase::Idle | SettlePhase::Armed { .. } => self.secs,
            SettlePhase::Ready => 0.0,
        }
    }
}

// `ModalPanel`'s rhythm: room above the title and under the body (with, without a footer), the
// footer's padding and gap, its tray as `(dark, light)` black, the emblem and its gap.
const HEADER_TOP: f32 = 22.0;
const BODY_BOTTOM: (f32, f32) = (20.0, 22.0);
const FOOTER: (f32, f32) = (14.0, 8.0);
const TRAY: (f32, f32) = (0.16, 0.028);
const EMBLEM: (f32, f32) = (34.0, 14.0);
/// Hairlines: a whisper of white in dark, of black on paper.
pub const HAIRLINE: f32 = 0.06;
/// A fact's label column.
const FACT_LABEL_W: f32 = 104.0;
/// The unverified well's sunk ground as `(dark, light)` black, and the most lines it shows.
pub const WELL: (f32, f32) = (0.18, 0.035);
pub const WELL_LINES: usize = 6;
/// A selected candidate: the accent's wash as `(dark, light)`, its rim's `(strong, quiet)` edges.
const SELECTED_WASH: (f32, f32) = (0.16, 0.10);
const SELECTED_RIM: (f32, f32) = (0.50, 0.34);

/// Plain builder setters: `name(value)` stores `value`'s conversion in the field of the same name.
macro_rules! setters {
    ($($(#[$doc:meta])* $name:ident($arg:ty) => $value:expr;)*) => {$(
        $(#[$doc])*
        pub fn $name(mut self, $name: $arg) -> Self {
            self.$name = $value;
            self
        }
    )*};
}

/// One choice in a decision card (which account, which key, which device).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CandidateOption {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub badge: Option<String>,
}

impl CandidateOption {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self { id: id.into(), title: title.into(), ..Self::default() }
    }

    setters! {
        subtitle(impl Into<String>) => Some(subtitle.into());
        badge(impl Into<String>) => Some(badge.into());
    }
}

enum WellBody {
    Note(String),
    Custom(El),
}

/// Where a candidate row sits, for its press and arrow keys; [`Wire`] hooks both up for `S`.
struct Slot {
    ids: Rc<[String]>,
    index: usize,
    card: String,
}

type Wire = Rc<dyn Fn(El, Slot) -> El>;

/// A floating approval card. See the module docs.
#[derive(Default)]
pub struct DecisionCard {
    key: String,
    title: String,
    subtitle: Option<String>,
    emblem: Option<(&'static Icon, Tone)>,
    status: Option<El>,
    width: Option<ModalWidth>,
    level: Option<SurfaceLevel>,
    facts_label: Option<String>,
    facts: Vec<(String, String, bool)>,
    unverified: Option<(String, WellBody)>,
    candidates_label: Option<String>,
    candidates: Vec<CandidateOption>,
    selected: Option<String>,
    select: Option<Wire>,
    footer_lead: Option<El>,
    approve_label: Option<String>,
    approve_tone: Option<ButtonTone>,
    approve: Option<TxHandler>,
    deny_label: Option<String>,
    deny: Option<TxHandler>,
    settle_ready: Option<bool>,
}

impl DecisionCard {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self { key: key.into(), title: title.into(), ..Self::default() }
    }

    setters! {
        /// One short paragraph under the title.
        subtitle(impl Into<String>) => Some(subtitle.into());
        /// A status pill or countdown at the end of the title's line.
        status(El) => Some(status);
        /// [`ModalWidth::Narrow`] by default.
        width(ModalWidth) => Some(width);
        /// The surface [`Self::build`] lights it as: [`SurfaceLevel::Overlay`] by default.
        level(SurfaceLevel) => Some(level);
        /// A quiet label over the facts, behind a check ("Verified by Deadbolt").
        facts_label(impl Into<String>) => Some(facts_label.into());
        /// What the candidates are, for assistive technology ("Accounts").
        candidates_label(impl Into<String>) => Some(candidates_label.into());
        selected(Option<&str>) => selected.map(str::to_owned);
        /// Quiet content at the footer's start (a "Remember for this app" switch).
        footer_lead(El) => Some(footer_lead);
        approve_label(impl Into<String>) => Some(approve_label.into());
        /// [`ButtonTone::Primary`] by default; [`ButtonTone::Danger`] for a destructive grant.
        approve_tone(ButtonTone) => Some(approve_tone);
        deny_label(impl Into<String>) => Some(deny_label.into());
        /// Whether the prompt has settled ([`SettleGuard::is_ready`]); approval stays off until then.
        settle_ready(bool) => Some(settle_ready);
    }

    /// A leading emblem: `glyph` on a squircle washed in `tone`, as a modal's.
    pub fn icon(mut self, glyph: &'static Icon, tone: Tone) -> Self {
        self.emblem = Some((glyph, tone));
        self
    }

    /// A fact the host checked, in body ink.
    pub fn fact(mut self, label: impl Into<String>, value: impl Into<String>) -> Self {
        self.facts.push((label.into(), value.into(), false));
        self
    }

    /// A fact set in monospace (a path, a fingerprint, a command).
    pub fn fact_mono(mut self, label: impl Into<String>, value: impl Into<String>) -> Self {
        self.facts.push((label.into(), value.into(), true));
        self
    }

    /// What the caller claims but the host can't check, sunk in a well under `heading`.
    pub fn unverified_well(mut self, heading: impl Into<String>, body: El) -> Self {
        self.unverified = Some((heading.into(), WellBody::Custom(body)));
        self
    }

    /// [`Self::unverified_well`] holding the caller's words, clipped to [`WELL_LINES`] lines.
    pub fn unverified_note(mut self, heading: impl Into<String>, copy: impl Into<String>) -> Self {
        self.unverified = Some((heading.into(), WellBody::Note(copy.into())));
        self
    }

    /// A choice. With any candidates, approval also waits until one of them is selected.
    pub fn candidate(mut self, option: CandidateOption) -> Self {
        self.candidates.push(option);
        self
    }

    /// Choosing a candidate by a press or the arrow keys: `f(state, id, tx)`.
    pub fn on_select<S: 'static>(mut self, f: impl Fn(&mut S, String, &mut Tx) + 'static) -> Self {
        let f = Rc::new(f);
        self.select = Some(Rc::new(move |row: El, slot: Slot| {
            let (press, keys, id) = (Rc::clone(&f), Rc::clone(&f), slot.ids.get(slot.index).cloned().unwrap_or_default());
            let row = row.on_press(move |s: &mut S, tx: &mut Tx| press(s, id.clone(), tx));
            row.on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| {
                let Some(next) = step_candidate(slot.index, slot.ids.len(), ev) else { return false };
                let Some(id) = slot.ids.get(next) else { return false };
                tx.focus(candidate_key(&slot.card, next), true);
                keys(s, id.clone(), tx);
                true
            })
        }));
        self
    }

    /// The primary answer: `f(state, tx)`, only once [`Self::can_approve`].
    pub fn on_approve<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.approve = Some(TxHandler::new(f));
        self
    }

    /// The safe answer: `f(state, tx)`. Escape on the card gives it too.
    pub fn on_deny<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.deny = Some(TxHandler::new(f));
        self
    }

    /// Whether approve can be pressed: settled, and a candidate chosen when there are any.
    pub fn can_approve(&self) -> bool {
        let chosen = self.selected.as_deref().is_some_and(|id| self.candidates.iter().any(|c| c.id == id));
        self.settle_ready != Some(false) && (chosen || self.candidates.is_empty())
    }

    /// The card lit as its [`Self::level`] surface, to float on its own.
    pub fn build(self, p: Paint) -> El {
        let level = self.level.unwrap_or(SurfaceLevel::Overlay);
        surface::apply(self.build_for_sheet(p), p, level, MODAL_RADIUS)
    }

    /// The card with its fill but no rim or shadows, for a [`crate::modal::ModalSheet`] to light.
    pub fn build_for_sheet(mut self, p: Paint) -> El {
        let level = self.level.unwrap_or(SurfaceLevel::Overlay);
        let ground = ground_of(p, level);
        let can_approve = self.can_approve();
        let heading = self.heading(p);
        let facts = (!self.facts.is_empty()).then(|| self.facts_card(p));
        let well = self.unverified.take().map(|(heading, body)| unverified(p, ground, heading, body));
        let candidates = (!self.candidates.is_empty()).then(|| self.candidate_list(p, ground));
        let actions = self.actions(p, can_approve);
        let bottom = if actions.is_some() { BODY_BOTTOM.0 } else { BODY_BOTTOM.1 };
        let content = col().key("decision-content").w_full().pt(HEADER_TOP).px(p.m.card_edge()).pb(bottom).gap(MODAL.gap);
        let content = content.child(heading).children(facts).children(well).children(candidates);
        let footer = actions.map(|buttons| footer_band(p, ground, self.footer_lead.take(), buttons));
        let card = col().key(self.key.clone()).role("alertdialog").label(self.title.clone()).w_full();
        let card = card.max_w(self.width.unwrap_or(ModalWidth::Narrow).px()).radius(MODAL_RADIUS).continuous_corners();
        let mut card = card.fill(level.fill(p)).child(Dialog::focus_shield()).child(content).children(footer);
        if self.subtitle.is_some() {
            card = card.described_by(format!("{}-subtitle", self.key));
        }
        match self.deny {
            Some(deny) => card.on_escape_handler(deny),
            None => card,
        }
    }

    fn heading(&mut self, p: Paint) -> El {
        let title = text(self.title.clone()).key("title").role("heading").level(1).font(modal::title_font(p));
        let title = title.color(p.text()).wrap();
        let title = match self.status.take() {
            Some(status) => {
                let title = title.grow(1.0).shrink().min_w(0.0);
                row().key("title-row").w_full().gap(8.0).center_y().child(title).child(status)
            }
            None => title,
        };
        let subtitle = self.subtitle.clone().map(|copy| text(copy).key(format!("{}-subtitle", self.key)));
        let subtitle = subtitle.map(|copy| copy.font(p.description()).color(p.muted()).wrap());
        let words = col().key("heading-words").gap(4.0).child(title).children(subtitle);
        let Some((glyph, tone)) = self.emblem else { return words.key("heading").mx(p.m.row_px) };
        let words = words.grow(1.0).shrink().min_w(0.0);
        row().key("heading").mx(p.m.row_px).gap(EMBLEM.1).items_start().child(emblem(p, glyph, tone)).child(words)
    }

    fn facts_card(&mut self, p: Paint) -> El {
        let m = p.m;
        let ground = ground_of(p, SurfaceLevel::Card);
        let said = self.facts_label.clone().unwrap_or_else(|| "Verified details".to_owned());
        let label = self.facts_label.take().map(|copy| {
            let check = icon(p.k.glyph.check_small, 12.0).key("glyph").color(p.tone_mark(Tone::Success));
            let copy = text(copy).key("copy").font(p.meta()).color(p.muted());
            row().key("facts-label").mx(m.row_px).gap(5.0).center_y().a11y_hidden().child(check).child(copy)
        });
        let list = col().key("facts").w_full().role("list").label(said);
        let mut card = surface::apply(list, p, SurfaceLevel::Card, m.radii.lg);
        for (index, (label, value, mono)) in self.facts.drain(..).enumerate() {
            if index > 0 {
                card = card.child(hairline(p, ground, format!("fact-sep-{index}")));
            }
            let said = format!("{label}: {value}");
            let label = text(label).key("label").font(p.description()).color(p.muted()).w(FACT_LABEL_W).truncate();
            let value = text(value).key("value").font(if mono { p.mono() } else { p.row_title() }).color(p.text());
            let value = value.grow(1.0).shrink().min_w(0.0).wrap();
            let fact = row().key(format!("fact-{index}")).role("listitem").label(said).w_full().px(m.row_px).py(8.0);
            card = card.child(fact.gap(m.row_gap).items_start().child(label.a11y_hidden()).child(value.a11y_hidden()));
        }
        col().key("facts-section").w_full().gap(6.0).children(label).child(card)
    }

    fn candidate_list(&mut self, p: Paint, ground: Color) -> El {
        let count = self.candidates.len();
        let ids: Rc<[String]> = self.candidates.iter().map(|c| c.id.clone()).collect();
        let label = self.candidates_label.clone().unwrap_or_else(|| "Choices".to_owned());
        let mut list = col().key("candidates").w_full().gap(4.0).role("radiogroup").label(label);
        for (index, option) in self.candidates.drain(..).enumerate() {
            let selected = self.selected.as_deref() == Some(option.id.as_str());
            let row = candidate_row(p, ground, &self.key, &option, selected, (index, count));
            list = list.child(match &self.select {
                Some(wire) => {
                    let slot = Slot { ids: Rc::clone(&ids), index, card: self.key.clone() };
                    let live = p.k.interactive(row).focusable(true).focus_on_press();
                    wire(live.focus_ring(2.0, 0.0, p.k.c.border_focus), slot)
                }
                None => row,
            });
        }
        list
    }

    fn actions(&mut self, p: Paint, can_approve: bool) -> Option<Vec<El>> {
        if self.approve.is_none() && self.deny.is_none() {
            return None;
        }
        let deny_label = self.deny_label.take().unwrap_or_else(|| "Deny".to_owned());
        let deny = self.deny.clone().map(|press| Button::new(deny_label).key("deny").on_press_handler(press).build(p));
        let approve = self.approve.take().map(|press| {
            let label = self.approve_label.take().unwrap_or_else(|| "Approve".to_owned());
            let button = Button::new(label).key("approve").tone(self.approve_tone.unwrap_or(ButtonTone::Primary));
            let button = button.disabled(!can_approve).on_press_handler(press).build(p);
            if self.settle_ready == Some(false) { button.description("Available in a moment.") } else { button }
        });
        Some(deny.into_iter().chain(approve).collect())
    }
}

/// A candidate row's key: `{card}-candidate-{index}`.
pub fn candidate_key(card: &str, index: usize) -> String {
    format!("{card}-candidate-{index}")
}

/// Where an arrow, Home or End moves from `index` among `count` candidates, wrapping.
fn step_candidate(index: usize, count: usize, ev: &KeyEvent) -> Option<usize> {
    if count == 0 || ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
        return None;
    }
    match ev.key {
        Key::Down | Key::Right => Some((index + 1) % count),
        Key::Up | Key::Left => Some((index + count - 1) % count),
        Key::Home => Some(0),
        Key::End => Some(count - 1),
        _ => None,
    }
}

/// A candidate row: title and subtitle, an optional badge, and a check while selected, on a crisp
/// accent wash under an accent rim lit from above.
fn candidate_row(p: Paint, ground: Color, card: &str, option: &CandidateOption, selected: bool, at: (usize, usize)) -> El {
    let (c, m) = (&p.k.c, p.m);
    let title = text(option.title.clone()).key("title").font(p.row_title()).color(p.text()).truncate();
    let subtitle = option.subtitle.clone().map(|copy| text(copy).key("subtitle").font(p.description()).color(p.muted()));
    let subtitle = subtitle.map(|copy| copy.truncate().a11y_hidden());
    let words = col().key("words").grow(1.0).shrink().min_w(0.0).gap(2.0).child(title.a11y_hidden()).children(subtitle);
    let badge = option.badge.clone().map(|label| StatusPill::new(label).key("badge").compact(true).build(p).a11y_hidden());
    let mark = selected.then(|| icon(p.k.glyph.check_small, 14.0).key("mark").color(c.icon_accent));
    let check = el().key("check").size(14.0, 14.0).center().a11y_hidden().children(mark);
    let said = option.subtitle.as_ref().map_or_else(|| option.title.clone(), |sub| format!("{}, {sub}", option.title));
    let row_el = row().key(candidate_key(card, at.0)).w_full().px(10.0).py(8.0).gap(10.0).center_y();
    let row_el = row_el.radius(m.radii.md).continuous_corners().role("radio").label(said).checked(selected);
    let row_el = row_el.position_in_set(at.0 + 1, at.1).child(words).children(badge).child(check);
    if !selected {
        return row_el;
    }
    let (wash, (strong, quiet)) = (if p.dark() { SELECTED_WASH.0 } else { SELECTED_WASH.1 }, SELECTED_RIM);
    let (top, bottom) = if p.dark() { (strong, quiet) } else { (quiet, strong) };
    let accent = c.bg_accent;
    let fill = rune::theme::for_blend(accent.alpha(wash), ground);
    row_el.fill(fill).border_gradient(surface::RIM, accent.alpha(top), accent.alpha(bottom))
}

/// `level`'s fill as it shows over the page, for blend-aware washes and hairlines on it.
fn ground_of(p: Paint, level: SurfaceLevel) -> Color {
    let fill = level.fill(p);
    if fill.a >= 1.0 { fill } else { crate::color::mix_srgb(p.k.c.bg_base, fill.alpha(1.0), fill.a) }
}

/// An edge-to-edge half-point rule over `ground`, resolved for the window's blend mode.
fn hairline(p: Paint, ground: Color, key: String) -> El {
    let ink = if p.dark() { Color::WHITE } else { Color::BLACK };
    el().key(key).w_full().h(p.hair.max(0.5)).fill(rune::theme::for_blend(ink.alpha(HAIRLINE), ground)).a11y_hidden()
}

/// The well for what a caller claims: sunk into the sheet (a darker ground whose stronger edge is
/// along its bottom, its top lip in shadow), a warning glyph and its heading over the words.
fn unverified(p: Paint, ground: Color, heading: String, body: WellBody) -> El {
    let fill = rune::theme::for_blend(Color::BLACK.alpha(if p.dark() { WELL.0 } else { WELL.1 }), ground);
    let seen = rune_kit::over(fill, ground);
    let (lit, quiet) = surface::control_rim_over(p, seen);
    let lip = rune::theme::for_blend(Color::BLACK.alpha(if p.dark() { 0.30 } else { 0.06 }), seen);
    let glyph = icon(&rune_kit::glyphs::WARNING, 12.0).key("glyph").color(p.tone_mark(Tone::Warning));
    let copy = text(heading.clone()).key("copy").font(p.tag()).color(p.muted());
    let head = row().key("unverified-heading").gap(6.0).center_y().a11y_hidden().child(glyph).child(copy);
    let body = match body {
        WellBody::Note(copy) => {
            let copy = text(copy).key("unverified-copy").font(p.description()).color(p.muted());
            copy.wrap().max_lines(WELL_LINES).w_full()
        }
        WellBody::Custom(body) => body,
    };
    let well = col().key("unverified").role("note").label(heading).w_full().px(12.0).py(10.0).gap(6.0);
    let well = well.radius(p.m.radii.lg).continuous_corners().fill(fill).border_gradient(surface::RIM, quiet, lit);
    well.box_shadow(Shadow { y: 1.0, blur: 2.0, color: lip, inset: true, ..Shadow::default() }).child(head).child(body)
}

/// A header emblem, as a modal's: `glyph` on a squircle washed in `tone`, lit from above.
fn emblem(p: Paint, glyph: &'static Icon, tone: Tone) -> El {
    let mark = p.tone_mark(tone);
    let (wash, top, bottom) = if p.dark() { (0.15, 0.38, 0.14) } else { (0.10, 0.16, 0.30) };
    let medallion = row().key("emblem").size(EMBLEM.0, EMBLEM.0).center().radius(9.0).continuous_corners().a11y_hidden();
    let medallion = medallion.fill(mark.alpha(wash)).border_gradient(surface::RIM, mark.alpha(top), mark.alpha(bottom));
    medallion.child(icon(glyph, 16.0).key("glyph").color(mark))
}

/// The footer band, as a modal's: a hairline, then the actions on a faint tray that runs to the
/// card's rounded foot, half a point inside its rim, the buttons ending on the control rail.
fn footer_band(p: Paint, ground: Color, lead: Option<El>, buttons: Vec<El>) -> El {
    let inset = surface::RIM;
    let foot = MODAL_RADIUS - inset;
    let tray = Color::BLACK.alpha(if p.dark() { TRAY.0 } else { TRAY.1 });
    let lead = lead.map_or_else(|| el().key("footer-space").grow(1.0), |lead| lead.grow(1.0).shrink());
    let actions = row().key("footer-actions").w_full().px(p.m.card_edge() + p.m.row_px - inset).py(FOOTER.0);
    let band = col().key("footer").mx(inset).mb(inset).corners([0.0, 0.0, foot, foot]).continuous_corners().fill(tray);
    let actions = actions.gap(FOOTER.1).center_y().child(lead).children(buttons);
    band.child(hairline(p, ground, "footer-rule".to_owned())).child(actions)
}

#[cfg(test)]
#[path = "decision_tests.rs"]
mod tests;