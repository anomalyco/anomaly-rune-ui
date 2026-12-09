//! Anomaly's status colours and the maths that proves them.
//!
//! The neutral chrome is OpenCode's (`rune-theme-opencode`) untouched, so an Anomaly window sits
//! beside OpenCode without a seam. The four status roles are Anomaly's own, because the base
//! theme's saturated state fills read as alarms rather than notes. Each role has three optical
//! materials, never one colour reused at three sizes:
//!
//! - **Ink** for words and line icons: high lightness and moderate chroma in dark, deep and
//!   quiet in light, staggered in lightness so red and green never collapse under deuteranopia
//!   or protanopia.
//! - **Wash** and **rim** for a callout or badge: a few percent of the role's signal over the
//!   card, so a tinted surface reads as stained glass rather than a block of paint.
//! - **Signal** for 7–8 pt status dots: higher chroma, because small fields lose colour.
//!
//! [`wcag`], [`stevens`], [`simulate`] and [`delta_e`] are the gates the tests hold every pair to.

use rune::Color;
use rune_kit::StateColors;

/// How much of a role's signal tints the card under a callout or badge.
pub const WASH: f32 = 0.08;
/// How much of a role's signal tints a callout's or badge's hairline rim.
pub const RIM: f32 = 0.20;

/// An sRGB colour written `0xRRGGBB`, decoded to Rune's linear [`Color`] with the exact IEC
/// 61966-2-1 transfer curve.
pub fn srgb(rgb: u32) -> Color {
    let channel = |shift: u32| decode(((rgb >> shift) & 0xff) as f32 / 255.0);
    Color { r: channel(16), g: channel(8), b: channel(0), a: 1.0 }
}

fn decode(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn encode(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

/// `t` of the way from `a` to `b` in gamma-encoded sRGB, as a browser composites a translucent
/// tint over an opaque card (Rune windows blend in sRGB by default).
pub fn mix_srgb(a: Color, b: Color, t: f32) -> Color {
    let m = |x: f32, y: f32| decode(encode(x) + (encode(y) - encode(x)) * t);
    Color { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b), a: 1.0 }
}

/// One status role's three materials in one appearance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Role {
    /// Words and line icons.
    pub ink: Color,
    /// Status dots and other marks under 10 pt.
    pub signal: Color,
}

impl Role {
    const fn new(ink: Color, signal: Color) -> Self {
        Self { ink, signal }
    }

    /// The role over `card`: a quiet wash, a restrained rim, the ink, and the signal for marks.
    pub fn over(self, card: Color) -> StateColors {
        StateColors {
            bg: mix_srgb(card, self.signal, WASH),
            border: mix_srgb(card, self.signal, RIM),
            fg: self.ink,
            icon: self.signal,
        }
    }
}

/// The four status roles in one appearance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StatusPalette {
    pub success: Role,
    pub warning: Role,
    pub danger: Role,
    pub info: Role,
}

impl StatusPalette {
    /// Dark inks sit high (`L` 0.77–0.86) and step down Ok → Warn → Danger; signals keep the
    /// chroma a 7 pt dot needs.
    pub fn dark() -> Self {
        Self {
            success: Role::new(srgb(0x8de8b8), srgb(0x46c97f)),
            warning: Role::new(srgb(0xfcbe54), srgb(0xf0b429)),
            danger: Role::new(srgb(0xfc9382), srgb(0xeb5a46)),
            info: Role::new(srgb(0x8cb8ff), srgb(0x5b8def)),
        }
    }

    /// Light inks sit low (`L` 0.40–0.48), Danger the deepest so it stays apart from Ok under
    /// deuteranopia; signals are the light theme's dot colours.
    pub fn light() -> Self {
        Self {
            success: Role::new(srgb(0x1d6746), srgb(0x04a341)),
            warning: Role::new(srgb(0x7c4b02), srgb(0xc27c08)),
            danger: Role::new(srgb(0x7f1f29), srgb(0xd0121c)),
            info: Role::new(srgb(0x2558b8), srgb(0x086feb)),
        }
    }

    pub fn for_appearance(dark: bool) -> Self {
        if dark { Self::dark() } else { Self::light() }
    }

    /// Ok, Warn, Danger: the triple a colour-blind reader must still tell apart.
    pub fn triple(self) -> [Role; 3] {
        [self.success, self.warning, self.danger]
    }
}

/// The interactive accent: a switch's or checkbox's on track, the focus ring, and accent copy.
/// OpenCode's electric indigo (`oklch(0.55 0.23 268)`) shouts over a charcoal page, so Anomaly
/// draws the accent from the info role's hue at about half the chroma: a calm steel blue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Accent {
    /// An on track and other filled accent marks (`oklch(0.60 0.12 258)` dark,
    /// `oklch(0.54 0.14 258)` light), with room for a light knob on it.
    pub fill: Color,
    /// The keyboard focus ring: unmistakable on the card and the window in both appearances.
    pub focus: Color,
    /// Accent words and line icons: the info role's ink, so a live prompt reads as one family.
    pub ink: Color,
}

impl Accent {
    pub fn for_appearance(dark: bool) -> Self {
        let info = StatusPalette::for_appearance(dark).info;
        if dark {
            Self { fill: srgb(0x5181c7), focus: srgb(0x8fb9f7), ink: info.ink }
        } else {
            Self { fill: srgb(0x366dbe), focus: srgb(0x3673cb), ink: info.ink }
        }
    }
}
/// The content panel's 0.5 pt ring: OpenCode's `alpha-light-16` in dark, `alpha-dark-8` in light.
pub fn panel_ring(dark: bool) -> Color {
    if dark { Color::WHITE.alpha(0x29 as f32 / 255.0) } else { Color::BLACK.alpha(0x14 as f32 / 255.0) }
}

/// The content panel's two drop shadows: `alpha-dark-30` in dark, `alpha-dark-8` in light.
pub fn panel_shadow(dark: bool) -> Color {
    Color::BLACK.alpha(if dark { 0x4d } else { 0x14 } as f32 / 255.0)
}

/// Relative luminance `Y` of an opaque colour (Rune colours are already linear).
pub fn luminance(c: Color) -> f32 {
    c.luminance()
}

/// WCAG 2.1 contrast ratio of `fg` composited over `bg`, from 1 (none) to 21.
pub fn wcag(fg: Color, bg: Color) -> f32 {
    let fg = rune_kit::over(fg, bg);
    let (a, b) = (fg.luminance(), bg.luminance());
    let (hi, lo) = if a > b { (a, b) } else { (b, a) };
    (hi + 0.05) / (lo + 0.05)
}

/// Polarity-aware perceptual contrast Φ of `fg` over `bg`, from Stevens' brightness power law
/// with a 1% flare veil: positive for dark text on a light ground, negative for light on dark.
/// `|Φ| ≥ 75` reads as body text, `≥ 55` as quiet or status copy, `≥ 34` as faint copy.
pub fn stevens(fg: Color, bg: Color) -> f32 {
    let fg = rune_kit::over(fg, bg);
    let (yf, yb) = (fg.luminance() + 0.01, bg.luminance() + 0.01);
    if yb >= yf { 115.0 * (yb.powf(0.55) - yf.powf(0.55)) } else { -115.0 * (yf.powf(0.62) - yb.powf(0.62)) }
}

/// A full dichromacy to simulate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cvd {
    Deuteranopia,
    Protanopia,
}

impl Cvd {
    pub const ALL: [Cvd; 2] = [Cvd::Deuteranopia, Cvd::Protanopia];

    /// Machado, Oliveira & Fernandes (2009), severity 1, on linear sRGB.
    const fn matrix(self) -> [[f32; 3]; 3] {
        match self {
            Cvd::Deuteranopia => [
                [0.367_322, 0.860_646, -0.227_968],
                [0.280_085, 0.672_501, 0.047_413],
                [-0.011_820, 0.042_940, 0.968_881],
            ],
            Cvd::Protanopia => [
                [0.152_286, 1.052_583, -0.204_868],
                [0.114_503, 0.786_281, 0.099_216],
                [-0.003_882, -0.048_116, 1.051_998],
            ],
        }
    }
}

/// `c` as a reader with `cvd` sees it.
pub fn simulate(c: Color, cvd: Cvd) -> Color {
    let m = cvd.matrix();
    let row = |r: [f32; 3]| (r[0] * c.r + r[1] * c.g + r[2] * c.b).clamp(0.0, 1.0);
    Color { r: row(m[0]), g: row(m[1]), b: row(m[2]), a: c.a }
}

/// Euclidean distance in OKLab (`ΔE_OK`); 0.02 is about one just-noticeable difference.
pub fn delta_e(a: Color, b: Color) -> f32 {
    let (a, b) = (a.to_oklab(), b.to_oklab());
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// OKLab lightness `L`, from 0 (black) to 1 (white).
pub fn lightness(c: Color) -> f32 {
    c.to_oklab()[0]
}