//! Anomaly's look, in plain Rust: one [`Kit`] per appearance and density, the page's rails
//! ([`Metrics`]), modal widths, keycap geometry and the [`Paint`] every component draws with.
//!
//! The neutral palette, type, elevation and fonts are OpenCode's (`rune-theme-opencode`), so
//! Anomaly's apps sit next to OpenCode without a seam. Everything Anomaly decides on top of that
//! (status colours, radii, density, rails, keycaps, modal widths) is Rust here, checked at
//! compile time where it can be and by the contrast and colour-vision tests where it can't.

mod profiles;

use std::sync::OnceLock;

use rune::{Anim, Color, Curve, Easing, El, TextStyle, text};
use rune_kit::{Kit, Radius, StateColors};

use crate::color::{self, Accent, StatusPalette};
use crate::motion;
use crate::surface::{self, SurfaceLevel};

pub use profiles::UTILITY;
pub use profiles::VAULT;
pub use profiles::WORKSPACE;

pub use crate::color::wcag as contrast;
pub use crate::layout::ShellLayout;

/// How dense a window is. Each profile is a whole set of rails, row heights and radii, drawn
/// from the app that proved it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DensityProfile {
    /// A menu-bar utility's settings window (Hex, Spaceman): 48-point rows on a 32-point rail.
    #[default]
    Utility,
    /// A dense list-and-detail app (Deadbolt): tighter rows, rounder cards.
    Vault,
    /// A roomy workspace window (OpenCode desktop): taller rows and a wider rail.
    Workspace,
}

impl DensityProfile {
    pub const ALL: [DensityProfile; 3] = [Self::Utility, Self::Vault, Self::Workspace];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Utility => "Utility",
            Self::Vault => "Vault",
            Self::Workspace => "Workspace",
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::Utility => 0,
            Self::Vault => 1,
            Self::Workspace => 2,
        }
    }

    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Vault,
            2 => Self::Workspace,
            _ => Self::Utility,
        }
    }

    pub const fn metrics(self) -> Metrics {
        match self {
            Self::Utility => UTILITY,
            Self::Vault => VAULT,
            Self::Workspace => WORKSPACE,
        }
    }
}

/// Corner radii, smallest to largest. Every nested shape is the one outside it less the inset
/// between them, so a profile's radii are chosen together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radii {
    /// Hairline chips and tiny marks.
    pub xs: f32,
    /// Small buttons, sidebar items, value buttons.
    pub sm: f32,
    /// Push buttons, fields, segmented controls.
    pub md: f32,
    /// Cards and the content panel.
    pub lg: f32,
    /// Modals and the command palette's frame.
    pub xl: f32,
}

impl Radii {
    pub const fn kit(self) -> Radius {
        Radius { xs: self.xs, sm: self.sm, md: self.md, lg: self.lg, xl: self.xl }
    }

    const fn ascending(self) -> bool {
        self.xs < self.sm && self.sm < self.md && self.md < self.lg && self.lg < self.xl
    }
}

/// A settings page's measurements. The pane title, section labels and row text share one text
/// rail (`gutter`); cards hang outward by `row_px`, so a row's control ends where a section
/// label's accessory does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    /// The page's text rail: the title's, section labels' and rows'.
    pub gutter: f32,
    pub section_gap: f32,
    /// From a section label to its card.
    pub label_gap: f32,
    /// A row's text inset inside its card, and how far cards hang past the gutter.
    pub row_px: f32,
    /// Clear space above and below a row's copy when its description wraps.
    pub row_py: f32,
    /// Between a row's copy and its controls.
    pub row_gap: f32,
    /// A one-line row.
    pub row_h: f32,
    /// A row with a title and a description.
    pub row_h_described: f32,
    /// A sidebar item and other small controls.
    pub row_h_compact: f32,
    /// The pane header, which also moves the window. Chrome rather than density: it shares the
    /// macOS traffic lights' centre line, so it is the same in every profile.
    pub header_h: f32,
    /// A row's leading glyph, and the column it takes with its gap.
    pub icon: f32,
    pub icon_lead: f32,
    /// A status dot's diameter.
    pub dot: f32,
    pub sidebar_w: f32,
    /// The sidebar's inset, and a navigation item's text inset inside it.
    pub sidebar_px: f32,
    /// A segmented control's side padding in each segment: tighter where the sidebar is narrow.
    pub segment_px: f32,
    /// Between navigation items.
    pub nav_gap: f32,
    /// Cards stop growing here and centre in a wider panel.
    pub content_max: f32,
    /// The content panel's inset on all four sides; the gap beside the sidebar holds its resize
    /// handle. Chrome, the same in every profile.
    pub panel_inset: f32,
    pub radii: Radii,
}

impl Metrics {
    /// A card's edge from the panel's: the gutter less the row inset.
    pub const fn card_edge(self) -> f32 {
        self.gutter - self.row_px
    }

    /// Where a row's title starts when it has a leading icon.
    pub const fn title_rail(self) -> f32 {
        self.row_px + self.icon_lead
    }

    /// The width cards get in a full-sidebar window `width` wide.
    pub const fn card_w(self, width: f32) -> f32 {
        let room = width - self.sidebar_w - 2.0 * self.panel_inset - 2.0 * self.card_edge();
        if room > self.content_max { self.content_max } else { room }
    }

    /// The width cards get in a compact-nav window (`< 800` pt wide), where the sidebar has
    /// collapsed into a top bar and the panel spans the full window width.
    pub const fn compact_card_w(self, width: f32) -> f32 {
        let room = width - 2.0 * self.panel_inset - 2.0 * self.card_edge();
        if room > self.content_max { self.content_max } else { room }
    }
}

/// The pane header's height: its centre line is the traffic lights', 8 + 48 / 2 = 32 pt down.
pub const HEADER_H: f32 = 48.0;
/// The content panel's inset from the window and the sidebar, on all four sides.
pub const PANEL_INSET: f32 = 8.0;
/// The content panel's corner, drawn continuous.
pub const PANEL_RADIUS: f32 = 10.0;

/// The settings window: the size it opens at and the smallest it gets.
/// Below [`ShellLayout::COMPACT_NAV_WIDTH`] (`800` pt) the sidebar collapses to a top bar;
/// below [`ShellLayout::STACKED_ROW_WIDTH`] (`520` pt) settings rows stack controls below copy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    pub size: (f32, f32),
    pub min: (f32, f32),
}

pub const WINDOW: Window = Window { size: (980.0, 680.0), min: (520.0, 480.0) };

/// Full-sidebar reference width used to check desktop rail invariants.
const DESKTOP_REF_W: f32 = 860.0;

/// A modal's width. A modal is a small page and reuses the page's rails: cards at the card
/// edge, its title and footer on the text rail.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ModalWidth {
    /// A confirmation, a short list.
    Narrow = 460,
    /// A form, or a preview over one card of rows.
    Medium = 560,
    /// Two columns, or a long reference list.
    Wide = 640,
}

impl ModalWidth {
    pub const fn px(self) -> f32 {
        self as u16 as f32
    }
}

/// A modal's vertical rhythm, and how far it stays from the edges it centres in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModalRhythm {
    pub top: f32,
    pub bottom: f32,
    pub gap: f32,
    pub margin: f32,
}

pub const MODAL: ModalRhythm = ModalRhythm { top: 20.0, bottom: 16.0, gap: 16.0, margin: 24.0 };

/// A shortcut's keys: low-profile caps in a recessed tray. Each nested corner is the one
/// outside it less the inset between them (see [`crate::keycaps::KeySize`] for the sizes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Keys {
    /// The cap's rim beside and above the face.
    pub rim: f32,
    /// Between the keys of a chord.
    pub gap: f32,
    /// Between a tray's edge and its keys.
    pub tray_pad: f32,
    /// Between a recorder's hover fill and the tray inside it.
    pub focus_pad: f32,
}

pub const KEYS: Keys = Keys { rim: 0.5, gap: 3.0, tray_pad: 3.0, focus_pad: 2.0 };

// The rails and the concentric radius table, checked at compile time for every profile.
const fn profile_holds(m: Metrics) -> bool {
    m.card_edge() > 0.0
        && m.icon_lead > m.icon
        && m.row_h_described > m.row_h
        && m.row_h > m.row_h_compact
        && m.radii.ascending()
        // A Medium modal clears the sidebar over the content panel at desktop width.
        && ModalWidth::Medium.px() + 2.0 * MODAL.margin <= DESKTOP_REF_W - m.sidebar_w - 2.0 * m.panel_inset
        // A Narrow modal fits inside the smallest compact window with full margin.
        && ModalWidth::Narrow.px() + 2.0 * MODAL.margin <= WINDOW.min.0
        // Compact cards stay usable at the smallest window.
        && m.compact_card_w(WINDOW.min.0) >= 440.0
        // A small tray of keys fits inside a one-line row.
        && crate::keycaps::KeySize::Small.tray_h() <= m.row_h
        // Cards stop at the content width in a wide window.
        && m.card_w(1600.0) == m.content_max
}
const _: () = assert!(profile_holds(UTILITY));
const _: () = assert!(profile_holds(VAULT));
const _: () = assert!(profile_holds(WORKSPACE));
// Utility is Hex's and Spaceman's page: a 16-point card edge, 592-point cards at desktop
// reference width (the panel inset on all four sides), and a keycap tray exactly as tall as a
// sidebar item.
const _: () = assert!(UTILITY.card_edge() == 16.0);
const _: () = assert!(UTILITY.card_w(DESKTOP_REF_W) == 592.0);
const _: () = assert!(crate::keycaps::KeySize::Small.tray_h() == UTILITY.row_h_compact);
const _: () = assert!(WINDOW.size.0 >= WINDOW.min.0 && WINDOW.size.1 >= WINDOW.min.1);

/// The kit for one appearance and density, built once per window blend mode. Get it in the
/// view (or through [`Paint::new`]) rather than keeping it across a `Tx::set_srgb_blend`.
pub fn kit(dark: bool, profile: DensityProfile) -> &'static Kit {
    static KITS: [[[OnceLock<Kit>; 2]; 3]; 2] =
        [const { [const { [const { OnceLock::new() }; 2] }; 3] }; 2];
    let srgb = rune::theme::blends_srgb();
    KITS[dark as usize][profile.index()][srgb as usize].get_or_init(|| build(dark, profile))
}

/// Builds the kit [`kit`] caches: OpenCode's neutrals, type and elevation with Anomaly's status
/// colours, radii and component behaviour.
pub fn build(dark: bool, profile: DensityProfile) -> Kit {
    let mut k = rune_theme_opencode::kit(dark).clone();
    // Calm status roles: a few percent of each signal over the card, verified inks for words
    // and line icons, and crisp signals for dots (see `crate::color`).
    let status = StatusPalette::for_appearance(dark);
    let card = k.c.bg_base;
    k.c.success = status.success.over(card);
    k.c.warning = status.warning.over(card);
    k.c.danger = status.danger.over(card);
    k.c.info = status.info.over(card);
    // A calm steel-blue accent for on tracks, focus rings and accent copy (see `Accent`).
    let accent = Accent::for_appearance(dark);
    (k.c.bg_accent, k.c.border_focus) = (accent.fill, accent.focus);
    (k.c.text_accent, k.c.icon_accent) = (accent.ink, accent.ink);
    k.radius = profile.metrics().radii.kit();
    // A checked box is an on switch in miniature: the accent with the knob's light mark, never
    // the grey of a disabled control. Neutral buttons keep their own fill.
    k.metrics.checkbox = Some(rune_kit::CheckboxColors {
        fill: accent.fill, border: accent.fill, mark: k.c.knob_on, ..rune_kit::CheckboxColors::kit(&k)
    });
    // A segmented control sizes segments to their labels when an equal share would cut one.
    k.segments_fit_labels = true;
    let segmented = k.metrics.segmented.unwrap_or_else(|| rune_kit::SegmentedMetrics::kit(&k));
    k.metrics.segmented = Some(rune_kit::SegmentedMetrics { padding_x: profile.metrics().segment_px, ..segmented });
    // Anomaly's large push buttons sit on the profile's md corner with 12 pt side padding, so
    // call sites never patch `.px(12.0).radius(p.m.radii.md)` after building a button.
    let mut buttons = k.metrics.button.unwrap_or_else(|| rune_kit::ButtonMetrics::kit(&k));
    buttons.large.padding_x = 12.0;
    buttons.large.radius = profile.metrics().radii.md;
    k.metrics.button = Some(buttons);
    // Raw kit buttons and fields keep Anomaly's primary and crisp inner edges (see `button`).
    crate::button::retune_kit(&mut k);
    // Popovers close on Escape wherever focus is, as menus and modals do.
    k.popover_escape = true;
    // One motion grammar (see `crate::motion`): controls and overlays on SWIFT, folds on
    // DISCLOSURE, hover arriving at once and leaving on a short ease-out, presses on POP_PRESS.
    k.motion.control = motion::SWIFT.enter;
    k.motion.overlay = motion::SWIFT.enter;
    k.motion.disclosure = motion::DISCLOSURE.enter;
    k.motion = k.motion.hover_motion(Anim::INSTANT, Curve::tween(0.10, Easing::EASE_OUT));
    k.motion = k.motion.press_motion(motion::POP_PRESS.enter, motion::POP_PRESS.exit);
    k
}

/// A colour's job in a line of status copy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tone {
    #[default]
    Muted,
    Neutral,
    Accent,
    Success,
    Warning,
    Danger,
}

// Optical tracking, in points: large type locks up tight, 13 pt reads set, 12 pt as drawn, and
// 11 pt micro labels open a touch so their counters don't clog.
/// Row descriptions and secondary copy (12/440/16, as drawn).
const DESCRIPTION: TextStyle = TextStyle::new(12.0, 440.0).lh(16.0).tracking(0.0);
/// A user-content title and a headline number (18/600/24, tracked in).
const DISPLAY: TextStyle = TextStyle::new(18.0, 600.0).lh(24.0).tracking(-0.22);
/// A document's title leading its own column (22/600/28, tracked in tightest).
const HEADLINE: TextStyle = TextStyle::new(22.0, 600.0).lh(28.0).tracking(-0.35);
/// Tracking for 13 pt interface text, and for 11 pt micro labels.
const UI_TRACKING: f32 = -0.04;
const MICRO_TRACKING: f32 = 0.04;
/// A section label's line: the label's own height, so its card sits `label_gap` under it.
pub const SECTION_LABEL_LINE: f32 = 16.0;

/// Everything a component needs to paint itself: the kit, the density's rails, a device
/// hairline, responsive breakpoints, and motion preference.
#[derive(Clone, Copy, Debug)]
pub struct Paint {
    pub k: &'static Kit,
    pub m: Metrics,
    pub profile: DensityProfile,
    /// One device pixel, in points.
    pub hair: f32,
    pub layout: ShellLayout,
    pub reduced_motion: bool,
}

impl Paint {
    pub fn new(dark: bool, profile: DensityProfile, scale: f32) -> Self {
        let scale = if scale > 0.0 { scale } else { 1.0 };
        Self {
            k: kit(dark, profile),
            m: profile.metrics(),
            profile,
            hair: 1.0 / scale,
            layout: ShellLayout::default(),
            reduced_motion: false,
        }
    }

    /// Preferred entry point in a view: reads system appearance (unless overridden by `dark`),
    /// display scale, responsive breakpoints, and Reduce Motion from `cx`.
    pub fn from_cx<S>(cx: &rune::Cx<S>, dark: Option<bool>, profile: DensityProfile) -> Self {
        let dark = dark.unwrap_or_else(|| cx.system_dark());
        let mut p = Self::new(dark, profile, cx.env().scale);
        p.layout = ShellLayout::measure(cx);
        p.reduced_motion = cx.is_reduced_motion();
        p
    }

    pub fn with_layout(mut self, layout: ShellLayout) -> Self {
        self.layout = layout;
        self
    }

    pub fn with_reduced_motion(mut self, reduced: bool) -> Self {
        self.reduced_motion = reduced;
        self
    }

    pub fn dark(self) -> bool {
        self.k.dark
    }

    /// Pane title and modal title (14/500/21, tracked in).
    pub fn title(self) -> TextStyle {
        self.k.ty.body_medium.tracking(-0.10)
    }
    /// Section label above a card, and a row's value (13/530/16).
    pub fn label(self) -> TextStyle {
        self.k.ty.ui_medium.lh(SECTION_LABEL_LINE).tracking(UI_TRACKING)
    }
    /// Row title, sidebar item and a pressable row (13/440/20).
    pub fn row_title(self) -> TextStyle {
        self.k.ty.ui.tracking(UI_TRACKING)
    }
    /// Button label, a tile's number, the recorder's prompt (13/530/20).
    pub fn strong(self) -> TextStyle {
        self.k.ty.ui_medium.tracking(UI_TRACKING)
    }
    /// Row description, note and empty row (12/440/16).
    pub fn description(self) -> TextStyle {
        DESCRIPTION
    }
    /// Label accessory, sidebar foot and captions (11/440/12, opened a touch).
    pub fn meta(self) -> TextStyle {
        self.k.ty.small.tracking(MICRO_TRACKING)
    }
    /// A count or an initial in a chip (11/530/12, opened a touch).
    pub fn tag(self) -> TextStyle {
        self.k.ty.small_medium.tracking(MICRO_TRACKING)
    }
    pub fn display(self) -> TextStyle {
        DISPLAY
    }
    pub fn headline(self) -> TextStyle {
        HEADLINE
    }
    pub fn mono(self) -> TextStyle {
        self.k.ty.mono
    }
    /// Tabular figures, for a number that changes in place or sits in a column.
    pub fn tabular(self, style: TextStyle) -> TextStyle {
        style.features("'tnum' 1")
    }

    pub fn text(self) -> Color {
        self.k.c.text_base
    }
    pub fn muted(self) -> Color {
        self.k.c.text_muted
    }
    pub fn faint(self) -> Color {
        self.k.c.text_faint
    }
    pub fn accent(self) -> Color {
        self.k.c.text_accent
    }
    pub fn success(self) -> Color {
        self.k.c.success.fg
    }
    pub fn warning(self) -> Color {
        self.k.c.warning.fg
    }
    pub fn danger(self) -> Color {
        self.k.c.danger.fg
    }

    /// The ink for `tone`.
    pub fn tone(self, tone: Tone) -> Color {
        match tone {
            Tone::Muted => self.muted(),
            Tone::Neutral => self.text(),
            Tone::Accent => self.accent(),
            Tone::Success => self.success(),
            Tone::Warning => self.warning(),
            Tone::Danger => self.danger(),
        }
    }

    /// The solid mark (status dot, check) for `tone`: the role's signal, crisper than its ink
    /// so a 7 pt dot never washes out.
    pub fn tone_mark(self, tone: Tone) -> Color {
        let c = &self.k.c;
        match tone {
            Tone::Muted => c.icon_faint,
            Tone::Neutral => c.icon_base,
            Tone::Accent => c.info.icon,
            Tone::Success => c.success.icon,
            Tone::Warning => c.warning.icon,
            Tone::Danger => c.danger.icon,
        }
    }

    /// The tinted wash, rim, ink and signal for a status `tone` (Accent is Info; Muted and
    /// Neutral have none).
    pub fn state(self, tone: Tone) -> Option<StateColors> {
        let c = &self.k.c;
        match tone {
            Tone::Accent => Some(c.info),
            Tone::Success => Some(c.success),
            Tone::Warning => Some(c.warning),
            Tone::Danger => Some(c.danger),
            Tone::Muted | Tone::Neutral => None,
        }
    }

    /// The content panel's 0.5 pt ring.
    pub fn panel_ring(self) -> Color {
        color::panel_ring(self.dark())
    }

    /// The content panel's drop shadows' colour.
    pub fn panel_shadow(self) -> Color {
        color::panel_shadow(self.dark())
    }

    /// A section label: above its card, on the page's text rail. Screen readers move between
    /// sections by it.
    pub fn section_label(self, title: &str) -> El {
        text(title.to_owned())
            .key("section-label")
            .role("heading")
            .level(2)
            .font(self.label())
            .color(self.muted())
    }

    /// The raised card surface on any element: [`SurfaceLevel::Card`] under the shared overhead
    /// light, on the large corner.
    pub fn surface(self, element: El) -> El {
        surface::apply(element, self, SurfaceLevel::Card, self.m.radii.lg)
    }

    /// A status dot in `tone`'s mark colour. Decoration: the text beside it says what it means.
    pub fn dot(self, tone: Tone) -> El {
        rune::el()
            .key("dot")
            .size(self.m.dot, self.m.dot)
            .radius(self.m.dot / 2.0)
            .fill(self.tone_mark(tone))
            .a11y_hidden()
    }

    /// A [`Self::dot`] that breathes, for something live (listening, checking).
    pub fn pulsing_dot(self, tone: Tone) -> El {
        self.dot(tone).looping(PULSE)
    }
}

/// Breathes between full and this opacity every two seconds; full under Reduce Motion.
const PULSE: rune::LoopSpec = rune::LoopSpec::opacity(2.0, 0.0, 1.0, 0.45);

#[cfg(test)]
#[path = "theme_tests.rs"]
mod tests;
