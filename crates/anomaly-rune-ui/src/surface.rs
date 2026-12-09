//! One light source for every raised surface: overhead, like a studio softbox above the desk.
//!
//! Every elevated surface (the content panel, a card, a floating listbox, an overlay) is drawn
//! the same way, so a window reads as one lit scene rather than a stack of unrelated boxes:
//!
//! - **A top-lit half-point rim.** A border whose colour runs from a slightly brighter top edge
//!   to a quieter bottom edge ([`El::border_gradient`]): the top takes a little more light, the
//!   sides ease down, the bottom grounds the shape. It stays understated in dark, a line you
//!   notice only when you look for it, never a glowing edge. In light mode the rim is a faint
//!   ink that deepens toward the bottom, so the shape sits on the page instead of floating on a
//!   uniform line.
//!   A card is the exception: a softly lifted capsule fill under a whisper rim, nearly flat.
//! - **Shadows that grow with height**: none for a card, a tight contact line for the panel,
//!   then a key and an ambient fall as a surface rises toward the pointer.
//! - **Frosted glass for what floats** ([`SurfaceLevel::Floating`] and [`SurfaceLevel::Overlay`]):
//!   the window behind is blurred ([`El::backdrop_blur`]) under a dense, nearly opaque tint, so
//!   the colour of what sits underneath breathes through while the words on the glass keep their
//!   full contrast. An overlay that holds a whole task (a modal, the command palette) is the
//!   densest glass on the tightest blur: bright headings and focus rings behind it never smear
//!   into grey blotches under its rows. Under Reduce Transparency Rune skips the blur and the
//!   tint alone carries it.
//!
//! ```ignore
//! let card = surface::apply(col().key("card"), p, SurfaceLevel::Card, p.m.radii.lg);
//! ```

use rune::{Color, El, Shadow, TextStyle, row, text};

use crate::color::{mix_srgb, srgb};
use crate::theme::Paint;

/// How high a surface sits above the window. Each step up firms its rim a little, lifts its fill
/// (in dark) and lengthens its shadow, all under the same overhead light.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SurfaceLevel {
    /// The content panel beside the sidebar: the page itself.
    Panel,
    /// A card of rows on the page.
    #[default]
    Card,
    /// A listbox, popover or search results: floats over the page, near the pointer.
    Floating,
    /// A modal, the command palette or a toast: the highest thing in the window.
    Overlay,
}

impl SurfaceLevel {
    pub const ALL: [SurfaceLevel; 4] = [Self::Panel, Self::Card, Self::Floating, Self::Overlay];

    /// The level's own ground: the page's surface for the panel, and a capsule a soft step off
    /// it for a card (a lifted charcoal in dark, a pale tray on the white page in light). Floating and
    /// overlay surfaces are frosted glass: a dense translucent tint over the blurred window
    /// ([`Self::backdrop_blur`]), a raised grey in dark and paper in light, denser for an
    /// overlay that holds a whole task (a modal, the palette) than for a list near the pointer.
    /// In dark the overlay is the lightest ground in the window, a calm charcoal with a breath
    /// of cool in its grey: a step above the panel behind it, never a bright slab.
    pub fn fill(self, p: Paint) -> Color {
        match (self, p.dark()) {
            (Self::Floating, true) => srgb(0x1c_1c_1e).alpha(GLASS_FLOATING.0),
            (Self::Overlay, true) => srgb(0x1d_1d_1f).alpha(GLASS_OVERLAY.0),
            (Self::Floating, false) => Color::WHITE.alpha(GLASS_FLOATING.1),
            (Self::Overlay, false) => Color::WHITE.alpha(GLASS_OVERLAY.1),
            (Self::Card, true) => srgb(0x1b_1b_1d),
            (Self::Card, false) => srgb(0xf7_f7_f8),
            (Self::Panel, _) => p.k.c.bg_base,
        }
    }

    /// How far the window behind is blurred, in points (CSS `backdrop-filter: blur()`): only
    /// the glass levels blur; the page and its cards are opaque. The overlay's tint is dense
    /// enough to carry it, so its blur stays tight: a wide one only spreads whatever bright shape
    /// sits behind into a muddy smudge across the rows.
    pub fn backdrop_blur(self) -> Option<f32> {
        match self {
            Self::Floating => Some(18.0),
            Self::Overlay => Some(14.0),
            Self::Panel | Self::Card => None,
        }
    }

    /// The rim's `(top, bottom)` colours: a touch brighter where the light lands, painted over
    /// the level's own fill. A card's rim is a whisper, nearly flat: its lifted fill already
    /// sets it off the page.
    pub fn rim(self, p: Paint) -> (Color, Color) {
        self.rim_over(p, over_page(p, self.fill(p)))
    }

    /// [`Self::rim`] over a caller's opaque `ground` (a custom fill, a control's wash): the same
    /// light, resolved for the window's blend mode instead of over the level's own fill.
    pub fn rim_over(self, p: Paint, ground: Color) -> (Color, Color) {
        let (top, bottom) = if p.dark() {
            match self {
                Self::Panel => (0.11, 0.08),
                Self::Card => (0.075, 0.065),
                Self::Floating => (0.14, 0.09),
                Self::Overlay => (0.15, 0.10),
            }
        } else {
            match self {
                Self::Panel => (0.07, 0.10),
                Self::Card => (0.08, 0.08),
                Self::Floating => (0.07, 0.12),
                Self::Overlay => (0.08, 0.13),
            }
        };
        let ink = if p.dark() { Color::WHITE } else { Color::BLACK };
        (blended(ink.alpha(top), ground), blended(ink.alpha(bottom), ground))
    }

    /// The level's drop shadows as `(y, blur, black alpha)`, farthest first: an ambient fall, a
    /// key shadow and a contact line, fewer for the low levels. A card casts none: its lifted
    /// fill and hairline rim sit on the page cleanly, with no dark fringe around the capsule.
    pub fn drops(self, p: Paint) -> &'static [(f32, f32, f32)] {
        match (self, p.dark()) {
            (Self::Panel, true) => &[(2.0, 4.0, 0.30), (1.0, 2.0, 0.30)],
            (Self::Card, _) => &[],
            (Self::Floating, true) => &[(12.0, 28.0, 0.48), (4.0, 10.0, 0.36), (1.0, 2.0, 0.42)],
            (Self::Overlay, true) => &[(24.0, 60.0, 0.56), (8.0, 20.0, 0.38), (1.0, 2.0, 0.42)],
            (Self::Panel, false) => &[(2.0, 4.0, 0.04), (1.0, 2.0, 0.06)],
            (Self::Floating, false) => &[(12.0, 28.0, 0.12), (4.0, 10.0, 0.08), (1.0, 2.0, 0.06)],
            (Self::Overlay, false) => &[(24.0, 60.0, 0.14), (8.0, 20.0, 0.10), (1.0, 2.0, 0.06)],
        }
    }
}

/// The rim's width: half a point, a single device pixel on a Retina display.
pub const RIM: f32 = 0.5;

/// The glass tint's opacity as `(dark, light)`: dense enough that the blurred window reads as a
/// soft wash of colour, never as shapes competing with the words on top. An overlay is nearly
/// solid: only a breath of the window's colour comes through.
pub const GLASS_FLOATING: (f32, f32) = (0.95, 0.93);
pub const GLASS_OVERLAY: (f32, f32) = (0.98, 0.97);

/// Where a pane header's hairline fades in as the body scrolls under it, in points of scroll:
/// invisible at rest, whole once a row has slipped under the header.
pub const SCROLL_RULE: (f32, f32) = (2.0, 18.0);

/// The opacity of a header's hairline with its body scrolled `scroll_y` points: 0 at rest,
/// rising linearly across [`SCROLL_RULE`] to 1.
pub fn scroll_rule_opacity(scroll_y: f32) -> f32 {
    let (from, to) = SCROLL_RULE;
    if scroll_y.is_finite() { ((scroll_y - from) / (to - from)).clamp(0.0, 1.0) } else { 0.0 }
}

/// The page a surface sits on: the content panel's ground, which a glass fill thins over and a
/// drop shadow lands on.
fn page(p: Paint) -> Color {
    p.k.c.bg_base
}

/// `fill` as it shows over the page: unchanged when opaque, its translucency composited the way
/// the window paints it (sRGB-space, as every authored alpha here is).
fn over_page(p: Paint, fill: Color) -> Color {
    if fill.a >= 1.0 { fill } else { crate::color::mix_srgb(page(p), fill.alpha(1.0), fill.a) }
}

/// `c`, authored for sRGB blending as CSS colours are, as it paints over the opaque `ground` in
/// the window's blend mode: unchanged in an sRGB-blending window, its alpha re-solved in one that
/// blends in linear light. A rim or a shadow left as a raw alpha would read a step too bright or
/// too dark in that window, a seam along every edge.
fn blended(c: Color, ground: Color) -> Color {
    rune::theme::for_blend(c, ground)
}

/// Lights `el` as a `level` surface with its own fill and `radius`, drawn continuous.
pub fn apply(el: El, p: Paint, level: SurfaceLevel, radius: f32) -> El {
    apply_fill(el, p, level, radius, level.fill(p))
}

/// [`apply`] over a custom `fill` (a tinted wash, a translucent material).
pub fn apply_fill(el: El, p: Paint, level: SurfaceLevel, radius: f32, fill: Color) -> El {
    let (top, bottom) = level.rim_over(p, over_page(p, fill));
    let mut el = el.fill(fill).radius(radius).continuous_corners().border_gradient(RIM, top, bottom);
    if let Some(sigma) = level.backdrop_blur() {
        el = el.backdrop_blur(sigma);
    }
    for &(y, blur, alpha) in level.drops(p) {
        let color = blended(Color::BLACK.alpha(alpha), page(p));
        el = el.box_shadow(Shadow { y, blur, color, ..Shadow::default() });
    }
    el
}

/// A small control's top-lit rim (a field, a picker trigger): the card's light, a step quieter,
/// painted over the page the control sits on (its own wash is a few percent of it).
pub fn control_rim(p: Paint) -> (Color, Color) {
    control_rim_over(p, page(p))
}

/// [`control_rim`] over a caller's opaque `ground`.
pub fn control_rim_over(p: Paint, ground: Color) -> (Color, Color) {
    let (top, bottom) = if p.dark() { (0.12, 0.06) } else { (0.09, 0.17) };
    let ink = if p.dark() { Color::WHITE } else { Color::BLACK };
    (blended(ink.alpha(top), ground), blended(ink.alpha(bottom), ground))
}

/// A small control's ground: a faint wash in dark and paper in light at rest; a step lit while
/// it is `active` (a picker's list or a search's results open), the way a pressed key lifts
/// toward the light.
pub fn control_fill(p: Paint, active: bool) -> Color {
    let c = &p.k.c;
    match (p.dark(), active) {
        (true, false) => blended(Color::WHITE.alpha(0.04), page(p)),
        (true, true) => blended(Color::WHITE.alpha(0.07), page(p)),
        (false, false) => c.bg_base,
        (false, true) => rune_kit::over(c.hover, c.bg_base),
    }
}

/// A small control's one-point contact shadow: where it meets the page, not a lift off it.
pub fn control_contact(p: Paint) -> Color {
    blended(Color::BLACK.alpha(if p.dark() { 0.28 } else { 0.05 }), page(p))
}

/// A field-shaped control (a picker's field, a search field) on `radius`, drawn continuous:
/// [`control_fill`] lit a step while `active`, a top-lit [`control_rim`] and a contact line.
/// Every field in a window is cut from this one mold, so none reads heavier than its neighbour.
pub fn control_field(el: El, p: Paint, radius: f32, active: bool) -> El {
    let fill = control_fill(p, active);
    let (top, bottom) = control_rim_over(p, page(p));
    el.radius(radius)
        .continuous_corners()
        .fill(fill)
        .border_gradient(RIM, top, bottom)
        .shadow(1.0, 2.0, control_contact(p))
}
/// A tinted note's `(top, bottom)` rim from its role's opaque `base_border`: lifted toward
/// white along the top, settled a touch deeper along the bottom, so a callout obeys the same
/// overhead light as the cards around it while keeping its hue.
pub fn callout_rim(p: Paint, base_border: Color) -> (Color, Color) {
    // Calibrated so a callout's top-to-bottom step matches a card's (about 0.1 in OKLab L).
    let (lift, settle) = if p.dark() { (0.12, 0.10) } else { (0.30, 0.06) };
    (mix_srgb(base_border, Color::WHITE, lift), mix_srgb(base_border, Color::BLACK, settle))
}

/// The tallest miniature keycap that still takes the small legend.
const MINI_CAP_SMALL: f32 = 20.0;

/// A translucent neutral: white at `dark` in dark mode, black at `light` in light mode.
pub fn tint(p: Paint, dark: f32, light: f32) -> Color {
    if p.dark() { p.k.light(dark) } else { p.k.dark_a(light) }
}

/// Miniature keycaps for a shortcut hint at the end of a row (a menu item, a search field, an
/// empty state): one square-or-wider cap `h` points tall per key, on a quiet translucent fill
/// with a half-point inner rim. Single letters are set in capitals, as printed on a key.
pub fn mini_caps<K: AsRef<str>>(p: Paint, key: &str, keys: &[K], h: f32) -> El {
    let small = h < MINI_CAP_SMALL;
    let font = TextStyle { line_height: 12.0, ..p.tag() };
    let font = if small { TextStyle { size: 10.5, ..font } } else { font };
    // Corner and side padding a quarter of the cap's height: 4 pt on an 18 pt cap, 5 on a 20.
    let inset = (h * 0.25).floor();
    let rim = Shadow { spread: 0.5, color: tint(p, 0.05, 0.06), inset: true, ..Shadow::default() };
    row().key(key.to_owned()).gap(if small { 2.0 } else { 3.0 }).center_y().a11y_hidden().children(
        keys.iter().enumerate().map(|(at, legend)| {
            let legend = legend.as_ref();
            let shown = if legend.chars().count() == 1 { legend.to_uppercase() } else { legend.to_owned() };
            row()
                .key(format!("cap-{at}"))
                .min_w(h)
                .h(h)
                .px(inset)
                .center()
                .radius(inset)
                .continuous_corners()
                .fill(tint(p, 0.07, 0.045))
                .box_shadow(rim)
                .child(text(shown).font(font).color(p.muted()))
        }),
    )
}
#[cfg(test)]
#[path = "surface_tests.rs"]
mod tests;