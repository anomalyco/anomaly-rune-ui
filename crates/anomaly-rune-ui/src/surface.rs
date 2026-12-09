//! One light source for every raised surface: overhead, like a studio softbox above the desk.
//!
//! Every elevated surface (the content panel, a card, a floating listbox, an overlay) is drawn
//! the same way, so a window reads as one lit scene rather than a stack of unrelated boxes:
//!
//! - **A top-lit half-point rim.** A border whose colour runs from a brighter top edge to a
//!   quieter bottom edge ([`El::border_gradient`]): the top catches the light, the sides ease
//!   down, the bottom grounds the shape. In light mode the rim is a faint ink that deepens
//!   toward the bottom, so the shape sits on the page instead of floating on a uniform line.
//! - **A catch-light** (dark only, from [`SurfaceLevel::Panel`] up): a half-point inner glint
//!   along the top edge, the way machined glass catches a ceiling light.
//! - **Shadows that grow with height**: a tight contact line for every level, then a key and an
//!   ambient fall as a surface rises toward the pointer.
//!
//! ```ignore
//! let card = surface::apply(col().key("card"), p, SurfaceLevel::Card, p.m.radii.lg);
//! ```

use rune::{Color, El, Shadow, TextStyle, row, text};

use crate::color::mix_srgb;
use crate::theme::Paint;

/// How high a surface sits above the window. Each step up brightens its rim, lifts its fill (in
/// dark) and lengthens its shadow, all under the same overhead light.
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

    /// The level's own ground: the page's surface for the panel and cards; in dark, a raised
    /// tone for floating and overlay surfaces so they read as nearer. In light every surface is
    /// paper and only its rim and shadow say how high it sits.
    pub fn fill(self, p: Paint) -> Color {
        let c = &p.k.c;
        match self {
            Self::Floating | Self::Overlay if p.dark() => c.layer_01,
            _ => c.bg_base,
        }
    }

    /// The rim's `(top, bottom)` colours: brighter where the light lands.
    pub fn rim(self, p: Paint) -> (Color, Color) {
        let (top, bottom) = if p.dark() {
            match self {
                Self::Panel => (0.26, 0.11),
                Self::Card => (0.18, 0.08),
                Self::Floating => (0.26, 0.12),
                Self::Overlay => (0.28, 0.13),
            }
        } else {
            match self {
                Self::Panel => (0.07, 0.13),
                Self::Card => (0.06, 0.12),
                Self::Floating => (0.07, 0.14),
                Self::Overlay => (0.08, 0.15),
            }
        };
        if p.dark() {
            (Color::WHITE.alpha(top), Color::WHITE.alpha(bottom))
        } else {
            (Color::BLACK.alpha(top), Color::BLACK.alpha(bottom))
        }
    }

    /// The half-point catch-light along the top inner edge, in dark only (white on white
    /// paper would only grey the edge).
    pub fn catch_light(self, p: Paint) -> Option<Shadow> {
        let alpha = match self {
            Self::Card => return None,
            Self::Panel | Self::Floating => 0.07,
            Self::Overlay => 0.08,
        };
        p.dark().then(|| Shadow { y: 0.5, color: Color::WHITE.alpha(alpha), inset: true, ..Shadow::default() })
    }

    /// The level's drop shadows as `(y, blur, black alpha)`, farthest first: an ambient fall, a
    /// key shadow and a contact line, fewer for the low levels.
    pub fn drops(self, p: Paint) -> &'static [(f32, f32, f32)] {
        match (self, p.dark()) {
            (Self::Panel, true) => &[(2.0, 4.0, 0.30), (1.0, 2.0, 0.30)],
            (Self::Card, true) => &[(2.0, 4.0, 0.24), (1.0, 2.0, 0.30)],
            (Self::Floating, true) => &[(12.0, 28.0, 0.48), (4.0, 10.0, 0.36), (1.0, 2.0, 0.42)],
            (Self::Overlay, true) => &[(24.0, 60.0, 0.56), (8.0, 20.0, 0.38), (1.0, 2.0, 0.42)],
            (Self::Panel, false) => &[(2.0, 4.0, 0.04), (1.0, 2.0, 0.06)],
            (Self::Card, false) => &[(2.0, 4.0, 0.04), (1.0, 2.0, 0.06)],
            (Self::Floating, false) => &[(12.0, 28.0, 0.12), (4.0, 10.0, 0.08), (1.0, 2.0, 0.06)],
            (Self::Overlay, false) => &[(24.0, 60.0, 0.14), (8.0, 20.0, 0.10), (1.0, 2.0, 0.06)],
        }
    }
}

/// The rim's width: half a point, a single device pixel on a Retina display.
pub const RIM: f32 = 0.5;

/// Lights `el` as a `level` surface with its own fill and `radius`, drawn continuous.
pub fn apply(el: El, p: Paint, level: SurfaceLevel, radius: f32) -> El {
    apply_fill(el, p, level, radius, level.fill(p))
}

/// [`apply`] over a custom `fill` (a tinted wash, a translucent material).
pub fn apply_fill(el: El, p: Paint, level: SurfaceLevel, radius: f32, fill: Color) -> El {
    let (top, bottom) = level.rim(p);
    let mut el = el.fill(fill).radius(radius).continuous_corners().border_gradient(RIM, top, bottom);
    for &(y, blur, alpha) in level.drops(p) {
        el = el.box_shadow(Shadow { y, blur, color: Color::BLACK.alpha(alpha), ..Shadow::default() });
    }
    match level.catch_light(p) {
        Some(glint) => el.box_shadow(glint),
        None => el,
    }
}

/// A small control's top-lit rim (a field, a picker trigger): the card's light, a step quieter.
pub fn control_rim(p: Paint) -> (Color, Color) {
    if p.dark() {
        (Color::WHITE.alpha(0.16), Color::WHITE.alpha(0.07))
    } else {
        (Color::BLACK.alpha(0.09), Color::BLACK.alpha(0.17))
    }
}

/// A small control's ground: a faint wash in dark and paper in light at rest; a step lit while
/// it is `active` (a picker's list or a search's results open), the way a pressed key lifts
/// toward the light.
pub fn control_fill(p: Paint, active: bool) -> Color {
    let c = &p.k.c;
    match (p.dark(), active) {
        (true, false) => Color::WHITE.alpha(0.04),
        (true, true) => Color::WHITE.alpha(0.07),
        (false, false) => c.bg_base,
        (false, true) => rune_kit::over(c.hover, c.bg_base),
    }
}

/// A small control's one-point contact shadow: where it meets the page, not a lift off it.
pub fn control_contact(p: Paint) -> Color {
    Color::BLACK.alpha(if p.dark() { 0.28 } else { 0.05 })
}

/// A field-shaped control (a picker's field, a search field) on `radius`, drawn continuous:
/// [`control_fill`] lit a step while `active`, a top-lit [`control_rim`] and a contact line.
/// Every field in a window is cut from this one mold, so none reads heavier than its neighbour.
pub fn control_field(el: El, p: Paint, radius: f32, active: bool) -> El {
    let (top, bottom) = control_rim(p);
    el.radius(radius)
        .continuous_corners()
        .fill(control_fill(p, active))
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