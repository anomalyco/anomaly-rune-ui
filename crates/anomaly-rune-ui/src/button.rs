//! Anomaly's push button: one squircle mold, lit from the same overhead light as the cards
//! around it.
//!
//! Every button is cut on continuous corners, so it never shows a circular arc beside a
//! squircle card or field, and its edge is a half-point top-lit rim drawn inside the shape
//! ([`El::border_gradient`]) rather than an outer spread ring, so the edge is one crisp step at
//! every corner. Each [`ButtonTone`] is a whole material in both appearances:
//!
//! - **Primary**: a soft, matte off-white with deep ink in dark (bright enough to lead, never
//!   a glare), rich near-black with white ink in light. One per view, for the action the view
//!   exists to take.
//! - **Neutral**: raised charcoal with a quiet rim in dark, white paper in light. Everything
//!   else.
//! - **Danger**: a calm danger wash with a danger rim and danger ink, for a destructive action
//!   that has already been asked about.
//! - **Ghost** and **GhostMuted**: no surface until the pointer arrives.
//!
//! Hover arrives at once and leaves on the kit's short ease, a press sinks the button on the
//! shared tactile spring ([`crate::motion::tactile_press`]), and focus shows only from the
//! keyboard. A disabled button dims, stops taking focus and ignores the pointer.
//!
//! ```ignore
//! Button::new("Save").tone(ButtonTone::Primary).on_press(|s: &mut App| s.save()).build(p)
//! Button::new(if s.copied { "Copied" } else { "Copy password" })
//!     .rolling("copy")
//!     .help("Copy to the clipboard")
//!     .shortcut("cmd+c")
//!     .on_press(|s: &mut App, tx: &mut Tx| s.copy(tx))
//!     .build(p)
//! ```

use rune::{Color, El, Icon, IntoPressHandler, Shadow, Tx, TxHandler, icon, row, text};
use rune_headless::format_shortcut;
use rune_kit::{ButtonMetrics, ControlSize, RollingText};

use crate::color::{mix_srgb, srgb};
use crate::motion;
use crate::surface::RIM;
use crate::theme::Paint;

/// The primary surface and its ink as `(dark, light)` sRGB: a matte off-white with deep ink
/// in dark, rich near-black with white ink in light.
pub const PRIMARY_FILL: (u32, u32) = (0xe4e4e7, 0x1a1a1c);
pub const PRIMARY_INK: (u32, u32) = (0x111111, 0xffffff);
/// Opacity of a button that can't be pressed now.
pub const DISABLED_ALPHA: f32 = 0.45;
/// Between a leading glyph and the label.
const ICON_GAP: f32 = 6.0;

/// What a button is for, and so what it is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ButtonTone {
    /// A raised neutral surface: most buttons.
    #[default]
    Neutral,
    /// The one action a view exists to take ("Save", "Done", "Install and Relaunch").
    Primary,
    /// Transparent at rest, in body ink: a toolbar or inline action.
    Ghost,
    /// [`Self::Ghost`] in muted ink, for a secondary inline action.
    GhostMuted,
    /// A destructive action ("Sign Out", "Delete"): a danger wash, rim and ink.
    Danger,
}

impl ButtonTone {
    pub const ALL: [ButtonTone; 5] = [Self::Neutral, Self::Primary, Self::Ghost, Self::GhostMuted, Self::Danger];

    /// The tone's material in `p`'s appearance.
    pub fn material(self, p: Paint) -> ButtonMaterial {
        let c = &p.k.c;
        let dark = p.dark();
        let (white, black) = (Color::WHITE, Color::BLACK);
        match (self, dark) {
            (Self::Primary, true) => ButtonMaterial {
                fill: srgb(PRIMARY_FILL.0),
                hover: srgb(0xefefef),
                pressed: srgb(0xd6d6da),
                rim: Some((white.alpha(0.25), black.alpha(0.08))),
                glint: None,
                contact: Some(black.alpha(0.36)),
                ink: srgb(PRIMARY_INK.0),
                icon: srgb(PRIMARY_INK.0),
                lit: None,
            },
            (Self::Primary, false) => ButtonMaterial {
                fill: srgb(PRIMARY_FILL.1),
                hover: srgb(0x2c2c30),
                pressed: srgb(0x111113),
                rim: Some((white.alpha(0.22), black.alpha(0.30))),
                glint: Some(white.alpha(0.14)),
                contact: Some(black.alpha(0.16)),
                ink: srgb(PRIMARY_INK.1),
                icon: srgb(PRIMARY_INK.1),
                lit: None,
            },
            (Self::Neutral, true) => ButtonMaterial {
                fill: srgb(0x262628),
                hover: srgb(0x2f2f32),
                pressed: srgb(0x212123),
                rim: Some((white.alpha(0.14), white.alpha(0.07))),
                glint: None,
                contact: Some(black.alpha(0.32)),
                ink: c.text_base,
                icon: c.icon_base,
                lit: None,
            },
            (Self::Neutral, false) => ButtonMaterial {
                fill: srgb(0xffffff),
                hover: srgb(0xf6f6f7),
                pressed: srgb(0xeeeeee),
                rim: Some((black.alpha(0.08), black.alpha(0.15))),
                glint: None,
                contact: Some(black.alpha(0.06)),
                ink: c.text_base,
                icon: c.icon_base,
                lit: None,
            },
            (Self::Danger, _) => {
                let signal = c.danger.icon;
                // The signal is lighter than a dark ground and darker than a light one, so the
                // stronger edge goes on top in dark and underneath in light: lit from above in both.
                let (strong, quiet) = DANGER_RIM;
                let (top, bottom) = if dark { (strong, quiet) } else { (quiet, strong) };
                // In dark the wash lifts the ground toward the status ink's own lightness, so a
                // button's ink sits a step lighter than a line of danger copy.
                let ink = if dark { mix_srgb(c.danger.fg, white, DANGER_LIFT) } else { c.danger.fg };
                ButtonMaterial {
                    fill: signal.alpha(DANGER_WASH.0),
                    hover: signal.alpha(wash_step(DANGER_WASH.0, DANGER_WASH.1)),
                    pressed: signal.alpha(wash_step(DANGER_WASH.0, DANGER_WASH.2)),
                    rim: Some((signal.alpha(top), signal.alpha(bottom))),
                    glint: None,
                    contact: None,
                    ink,
                    icon: ink,
                    lit: None,
                }
            }
            (Self::Ghost | Self::GhostMuted, _) => {
                let muted = self == Self::GhostMuted;
                ButtonMaterial {
                    fill: Color::TRANSPARENT,
                    hover: c.hover,
                    pressed: c.pressed,
                    rim: None,
                    glint: None,
                    contact: None,
                    ink: if muted { c.text_muted } else { c.text_base },
                    icon: if muted { c.icon_muted } else { c.icon_base },
                    // Muted ink brightens to body ink under the pointer, so it reads on the wash.
                    lit: muted.then_some(c.text_base),
                }
            }
        }
    }
}

/// A danger button's wash: this much of the danger signal at rest, hovered and pressed.
pub const DANGER_WASH: (f32, f32, f32) = (0.12, 0.18, 0.22);
/// How far a dark danger button's ink is lifted from the danger copy ink toward white.
pub const DANGER_LIFT: f32 = 0.25;
/// A danger button's rim in the danger signal, `(strong, quiet)`: the strong edge on top in
/// dark and along the bottom in light.
pub const DANGER_RIM: (f32, f32) = (0.30, 0.18);

/// The overlay alpha that takes a `from` wash to a `to` wash of the same colour.
fn wash_step(from: f32, to: f32) -> f32 {
    if from >= 1.0 { 0.0 } else { ((to - from) / (1.0 - from)).clamp(0.0, 1.0) }
}

/// A button tone's surface: its fill, the overlays that take it to its hovered and pressed
/// fills, its top-lit rim, an optional catch-light, its contact shadow and its inks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonMaterial {
    pub fill: Color,
    /// Drawn over the fill while hovered (opaque where the hovered fill is a solid colour).
    pub hover: Color,
    /// Drawn over the fill while pressed, in place of `hover`.
    pub pressed: Color,
    /// The half-point rim's `(top, bottom)` colours.
    pub rim: Option<(Color, Color)>,
    /// A half-point glint along the top inner edge.
    pub glint: Option<Color>,
    /// A one-point contact shadow under the button.
    pub contact: Option<Color>,
    pub ink: Color,
    pub icon: Color,
    /// The ink (label and glyph) while hovered, focused or pressed, when it brightens.
    pub lit: Option<Color>,
}

impl ButtonMaterial {
    /// The label's ink at rest, hovered and pressed.
    pub fn inks(&self) -> [Color; 3] {
        let lit = self.lit.unwrap_or(self.ink);
        [self.ink, lit, lit]
    }

    /// The fill as seen over an opaque `ground`, at rest, hovered and pressed.
    pub fn seen(&self, ground: Color) -> [Color; 3] {
        let rest = rune_kit::over(self.fill, ground);
        [rest, rune_kit::over(self.hover, rest), rune_kit::over(self.pressed, rest)]
    }
}

/// How big a button is. Both are cut from the kit's push-button table, so a row of them never
/// changes the height of the row they sit in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ButtonSize {
    /// A settings row's or a modal footer's button: the kit's large push button.
    #[default]
    Regular,
    /// A compact button in a dense toolbar or a section label's line.
    Small,
}

impl ButtonSize {
    pub const ALL: [ButtonSize; 2] = [Self::Regular, Self::Small];

    /// The button's height: the kit's large push button for Regular, its regular one for Small.
    pub fn height(self, p: Paint) -> f32 {
        let table = p.k.metrics.button.unwrap_or_else(|| ButtonMetrics::kit(p.k));
        match self {
            Self::Regular => table.get(ControlSize::Large).height,
            Self::Small => table.get(ControlSize::Regular).height,
        }
    }

    /// Padding either side of the label.
    pub const fn padding_x(self) -> f32 {
        match self {
            Self::Regular => 12.0,
            Self::Small => 8.0,
        }
    }

    /// The corner: the profile's medium radius, or its small one.
    pub fn radius(self, p: Paint) -> f32 {
        match self {
            Self::Regular => p.m.radii.md,
            Self::Small => p.m.radii.sm,
        }
    }

    fn glyph(self) -> f32 {
        match self {
            Self::Regular => 16.0,
            Self::Small => 14.0,
        }
    }
}

/// Paints `tone`'s material on `el` on `radius`, drawn continuous: fill, rim, catch-light and
/// contact shadow, plus live hover and press overlays when `live`. Focus, press and disabled
/// behaviour are the caller's ([`Button`] adds them all).
pub fn dress(el: El, p: Paint, tone: ButtonTone, radius: f32, live: bool) -> El {
    let m = tone.material(p);
    let mut el = el.radius(radius).continuous_corners().fill(m.fill);
    if let Some((top, bottom)) = m.rim {
        el = el.border_gradient(RIM, top, bottom);
    }
    if let Some(color) = m.contact {
        el = el.box_shadow(Shadow { y: 1.0, blur: 2.0, color, ..Shadow::default() });
    }
    if let Some(color) = m.glint {
        el = el.box_shadow(Shadow { y: 0.5, color, inset: true, ..Shadow::default() });
    }
    if live { p.k.interactive_with(el, m.hover, m.pressed) } else { el }
}

/// Retunes the kit's own button and field tokens for anything still drawn by `rune_kit`
/// directly (a raw `rune_kit::Button`, a text field, a select).
///
/// - **The contrast surface is the primary's.** OpenCode's dark contrast button is a mid grey
///   under white ink; here it is the same inverse surface [`ButtonTone::Primary`] draws.
/// - **Edges are drawn inside the shape.** OpenCode draws a button's and a field's edge as
///   outer zero-blur shadows (a half-point spread ring, and a half-point sliver above the top
///   edge). Each anti-aliases on its own outside the fill, so the edge steps twice and haloes
///   round the corners. The same colours drawn as inset layers make one crisp edge.
pub(crate) fn retune_kit(k: &mut rune_kit::Kit) {
    let pick = |pair: (u32, u32)| srgb(if k.dark { pair.0 } else { pair.1 });
    (k.c.bg_contrast, k.c.text_contrast) = (pick(PRIMARY_FILL), pick(PRIMARY_INK));
    let input = inner_edges(k.elevation.input());
    let e = &mut k.elevation;
    e.button_neutral = inner_edges(&e.button_neutral);
    e.button_contrast = inner_edges(&e.button_contrast);
    k.elevation = std::mem::take(&mut k.elevation).with_input(input);
}

/// The tooltip: the help, then the shortcut two spaces after it (or after the label when there's
/// no help), as `rune_kit::Button` writes it.
fn tooltip(help: Option<&str>, label: &str, shortcut: Option<&str>) -> Option<String> {
    let help = help.filter(|h| !h.trim().is_empty());
    let keys = shortcut.map(format_shortcut).filter(|k| !k.is_empty());
    match (help, keys) {
        (Some(help), Some(keys)) => Some(format!("{help}  {keys}")),
        (None, Some(keys)) if !label.trim().is_empty() => Some(format!("{label}  {keys}")),
        (None, Some(keys)) => Some(keys),
        (Some(help), None) => Some(help.to_owned()),
        (None, None) => None,
    }
}

/// `layers` with every outer zero-blur edge (a spread ring, or a sliver offset above) moved
/// inside the shape; soft drops and inset layers pass through untouched.
pub fn inner_edges(layers: &[Shadow]) -> Vec<Shadow> {
    layers
        .iter()
        .map(|s| match *s {
            Shadow { inset: false, blur, x, y, spread, .. } if blur == 0.0 && x == 0.0 => {
                if spread > 0.0 && y == 0.0 {
                    Shadow { inset: true, ..*s }
                } else if spread == 0.0 && y < 0.0 {
                    Shadow { y: -y, inset: true, ..*s }
                } else {
                    *s
                }
            }
            _ => *s,
        })
        .collect()
}

/// Anomaly's push button. See the module docs.
pub struct Button {
    label: String,
    said: Option<String>,
    key: Option<String>,
    tone: ButtonTone,
    size: ButtonSize,
    icon: Option<&'static Icon>,
    disabled: bool,
    min_width: Option<f32>,
    press: Option<TxHandler>,
    rolling: Option<String>,
    focusable: bool,
    help: Option<String>,
    shortcut: Option<String>,
}

impl Button {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            said: None,
            key: None,
            tone: ButtonTone::Neutral,
            size: ButtonSize::Regular,
            icon: None,
            disabled: false,
            min_width: None,
            press: None,
            rolling: None,
            focusable: true,
            help: None,
            shortcut: None,
        }
    }

    pub fn tone(mut self, tone: ButtonTone) -> Self {
        self.tone = tone;
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// A leading glyph, in the tone's icon ink.
    pub fn icon(mut self, glyph: &'static Icon) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Dims the button and stops it taking focus, hover or presses.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The narrowest the button gets; its label centres in any extra width (a column of
    /// buttons as wide as the widest).
    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = Some(width);
        self
    }

    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// What assistive technology says, when the visible label needs its context ("Allow
    /// Microphone" for "Allow…").
    pub fn label(mut self, said: impl Into<String>) -> Self {
        self.said = Some(said.into());
        self
    }

    /// Shows the label through [`RollingText`] keyed `key`, so a label that changes ("Copy
    /// password" → "Copied") rolls to its new text in the button's font and ink, and the
    /// button's edges follow it. Under Reduce Motion the new label lands at once.
    pub fn rolling(mut self, key: impl Into<String>) -> Self {
        self.rolling = Some(key.into());
        self
    }

    /// Whether the button takes keyboard focus (`true` by default). A disabled button never
    /// does, whatever this says.
    pub fn focusable(mut self, focusable: bool) -> Self {
        self.focusable = focusable;
        self
    }

    /// A tooltip after the hover delay ([`El::help`]), also the accessible description.
    pub fn help(mut self, text: impl Into<String>) -> Self {
        self.help = Some(text.into());
        self
    }

    /// The shortcut that does what the button does, as `rune_kit::Button::shortcut` takes it: a
    /// display string (`"⌘L"`) or an accelerator (`"cmd+l"`). It is appended to the tooltip
    /// ("Lock  ⌘L", or the label when there's no help) and read by assistive technology.
    pub fn shortcut(mut self, keys: impl Into<String>) -> Self {
        self.shortcut = Some(keys.into());
        self
    }

    /// What a press does: `|s: &mut App| ...`, `|s: &mut App, tx: &mut Tx| ...` or a
    /// [`TxHandler`], as [`El::on_press`] takes them.
    pub fn on_press<M>(self, handler: impl IntoPressHandler<M>) -> Self {
        self.on_press_handler(handler.into_tx_handler())
    }

    /// [`Self::on_press`] for a handler that needs the [`Tx`]; kept for existing callers.
    pub fn on_press_tx<S: 'static>(self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_press_handler(TxHandler::new(f))
    }

    pub fn on_press_handler(mut self, handler: TxHandler) -> Self {
        self.press = Some(handler);
        self
    }

    pub fn build(self, p: Paint) -> El {
        let m = self.tone.material(p);
        let size = self.size;
        let font = if self.tone == ButtonTone::GhostMuted { p.row_title() } else { p.strong() };
        let mut el = row()
            .h(size.height(p))
            .px(size.padding_x())
            .gap(ICON_GAP)
            .center()
            .role("button")
            .label(self.said.unwrap_or_else(|| self.label.clone()));
        if let Some(key) = self.key {
            el = el.key(key);
        }
        if let Some(tip) = tooltip(self.help.as_deref(), &self.label, self.shortcut.as_deref()) {
            el = el.help(tip);
        }
        if let Some(help) = self.help.filter(|h| !h.trim().is_empty()) {
            el = el.description(help);
        }
        if let Some(keys) = self.shortcut.as_deref().map(format_shortcut).filter(|k| !k.is_empty()) {
            el = el.shortcut_hint(keys);
        }
        if let Some(width) = self.min_width {
            el = el.min_w(width);
        }
        let live = !self.disabled;
        let lit = m.lit.filter(|_| live);
        let brighten = |el: El| match lit {
            Some(ink) => el.group_color(ink),
            None => el,
        };
        if let Some(glyph) = self.icon {
            el = el.child(brighten(icon(glyph, size.glyph()).key("icon").color(m.icon).a11y_hidden()));
        }
        el = match self.rolling {
            Some(key) => {
                let label = RollingText::new(key, self.label)
                    .font(font)
                    .color(m.ink)
                    .reduced_motion(p.reduced_motion)
                    .build(p.k)
                    .a11y_hidden();
                // The edges spring on the label's own curve, so the padding holds as it rolls.
                let el = if p.reduced_motion { el } else { el.motion(RollingText::SPRING).width_leads() };
                el.child(brighten(label))
            }
            None => el.child(brighten(text(self.label).key("label").font(font).color(m.ink).a11y_hidden())),
        };
        if let Some(ink) = lit {
            el = el.hover_group().press_color(ink);
        }

        let el = dress(el, p, self.tone, size.radius(p), live);
        if self.disabled {
            return el.disabled(true).layer_opacity(DISABLED_ALPHA);
        }
        let mut el = if self.focusable {
            el.focusable(true).keyboard_focus_only().focus_ring(2.0, 0.0, p.k.c.border_focus)
        } else {
            el.focusable(false)
        };
        if let Some(press) = self.press {
            el = el.on_press(press);
        }
        motion::tactile_press(el, p)
    }
}

#[cfg(test)]
#[path = "button_tests.rs"]
mod tests;