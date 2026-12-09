//! How the settings window frames its sidebar and its content: [`ShellStyle`], and the
//! geometry and paint each style gives the shell, its sidebar controls, its navigation and a
//! modal's content-inset scrim.

use rune::{Color, El, Shadow, col, el};

use super::sidebar::{EDGE, SIDEBAR_MIN, SidebarState};
use crate::color::srgb;
use crate::surface::{self, RIM};
use crate::theme::{PANEL_INSET, PANEL_RADIUS, Paint};

/// How the settings window frames its sidebar and its content.
///
/// Every style keeps the same behaviour: the sidebar collapses and expands on the same spring,
/// drags between [`SIDEBAR_MIN`](super::SIDEBAR_MIN) and [`SIDEBAR_MAX`](super::SIDEBAR_MAX),
/// and gives way to the compact top bar below `800` pt.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ShellStyle {
    /// Recessed sidebar beside a floating rounded content panel.
    #[default]
    FloatingPanel,
    /// Full-bleed content beside a flush sidebar separated by a crisp 0.5pt hairline.
    FlushHairline,
    /// Full-bleed content beside a sculpted floating rounded sidebar island.
    FloatingSidebar,
}

/// How far the island stands in from the window's top, left and bottom edges.
pub(crate) const ISLAND_INSET: f32 = PANEL_INSET;
/// The island's corner, drawn continuous.
pub(crate) const ISLAND_RADIUS: f32 = 12.0;
/// The island's content inset from its own edges.
const ISLAND_PAD: f32 = 8.0;
/// The air between the island and the content pane's own edge.
const ISLAND_GAP: f32 = 4.0;
/// The flush sidebar's content inset from its hairline.
const FLUSH_END: f32 = 10.0;
/// The island's drops as `(y, blur, black alpha)` in (dark, light), farthest first.
const ISLAND_DROPS: [[(f32, f32, f32); 2]; 2] = [[(8.0, 24.0, 0.40), (1.0, 3.0, 0.30)], [(6.0, 20.0, 0.07), (1.0, 3.0, 0.05)]];
/// The macOS traffic lights start 19 points in and 25 points down; the island frames them with
/// its own padding to spare on both axes.
const _: () = assert!(ISLAND_INSET + ISLAND_PAD < 19.0 && ISLAND_INSET + ISLAND_PAD < 25.0, "the island frames the lights");
/// How far past the window's left edge a collapsed island travels, so its shadow leaves too.
pub(crate) const ISLAND_CLEAR: f32 = ISLAND_DROPS[0][0].0 + ISLAND_DROPS[0][0].1;

/// How navigation items dress in a style.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct NavLook {
    pub radius: f32,
    pub height: f32,
    pub icon: f32,
    pub selected_fill: Color,
    /// Every glyph takes the accent, as tinted sidebar symbols do.
    pub accent_icons: bool,
    /// The selected title sets in the strong weight.
    pub strong_selected: bool,
}

impl ShellStyle {
    pub const ALL: [ShellStyle; 3] = [Self::FloatingPanel, Self::FlushHairline, Self::FloatingSidebar];

    /// A short name for a switch: "Panel", "Hairline" or "Island".
    pub const fn label(self) -> &'static str {
        match self {
            Self::FloatingPanel => "Panel",
            Self::FlushHairline => "Hairline",
            Self::FloatingSidebar => "Island",
        }
    }

    /// Its place in [`Self::ALL`].
    pub const fn index(self) -> usize {
        match self {
            Self::FloatingPanel => 0,
            Self::FlushHairline => 1,
            Self::FloatingSidebar => 2,
        }
    }

    /// The style at `index` in [`Self::ALL`]; the default past its end.
    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or_default()
    }

    /// Whether the content pane runs to the window's edges rather than floating on a panel.
    pub(crate) fn full_bleed(self) -> bool {
        self != Self::FloatingPanel
    }

    /// The window's own ground: recessed under a floating panel, the page itself otherwise.
    pub(crate) fn ground(self, p: Paint) -> Color {
        if self.full_bleed() { p.k.c.bg_base } else { p.k.c.bg_deep }
    }

    /// The sidebar's own fill, where it has one.
    pub(crate) fn sidebar_fill(self, p: Paint) -> Option<Color> {
        let dark = p.dark();
        match self {
            Self::FloatingPanel => None,
            Self::FlushHairline => Some(srgb(if dark { 0x0e_0e_10 } else { 0xf7_f7_f8 })),
            Self::FloatingSidebar => Some(srgb(if dark { 0x1b_1b_1d } else { 0xf3_f3_f5 })),
        }
    }

    /// What the sidebar's controls paint over.
    pub(crate) fn sidebar_ground(self, p: Paint) -> Color {
        self.sidebar_fill(p).unwrap_or_else(|| self.ground(p))
    }

    /// The sidebar content's `(left, right)` inset from its slot's edges (the island's own inset
    /// from the window included). The open toggle ends on the right one.
    pub(crate) fn sidebar_px(self, p: Paint) -> (f32, f32) {
        match self {
            Self::FloatingPanel => (p.m.sidebar_px + EDGE, EDGE),
            Self::FlushHairline => (p.m.sidebar_px + EDGE, FLUSH_END),
            Self::FloatingSidebar => (ISLAND_INSET + ISLAND_PAD, ISLAND_PAD),
        }
    }

    /// The sidebar foot's inset from the window's bottom edge.
    pub(crate) fn sidebar_pb(self) -> f32 {
        match self {
            Self::FloatingSidebar => ISLAND_INSET + ISLAND_PAD + 2.0,
            _ => PANEL_INSET + 8.0,
        }
    }

    /// The narrowest a dragged sidebar gets in this style: [`SIDEBAR_MIN`], plus whatever
    /// padding the style keeps beyond the floating panel's, so its controls never get less room
    /// than the default style gives them.
    pub fn sidebar_min(self, p: Paint) -> f32 {
        let inset = |style: Self| {
            let (left, right) = style.sidebar_px(p);
            left + right
        };
        SIDEBAR_MIN + (inset(self) - inset(Self::FloatingPanel)).max(0.0)
    }

    /// The width a sidebar `width` wide gives its own controls, at no less than its floor.
    pub(crate) fn room(self, p: Paint, width: f32) -> f32 {
        let (left, right) = self.sidebar_px(p);
        width.max(self.sidebar_min(p)) - left - right
    }

    /// The content pane's `(left, top-right-bottom inset, radius)` in the window, for a
    /// content-inset scrim: the floating panel's rounded inset box, or the full-bleed pane.
    pub(crate) fn content_frame(self, sidebar: Option<&SidebarState>, sidebar_w: f32) -> (f32, f32, f32) {
        let width = sidebar.map_or(sidebar_w, |s| if s.open { s.width } else { 0.0 });
        match self {
            Self::FloatingPanel => (sidebar.map_or(sidebar_w + PANEL_INSET, SidebarState::panel_left), PANEL_INSET, PANEL_RADIUS),
            Self::FlushHairline | Self::FloatingSidebar => (width, 0.0, 0.0),
        }
    }

    /// The content pane's own padding before its header: air beside the island.
    pub(crate) fn content_pl(self) -> f32 {
        if self == Self::FloatingSidebar { ISLAND_GAP } else { 0.0 }
    }

    /// Where the pane header starts in the window with the sidebar collapsed.
    pub(crate) fn collapsed_header_left(self) -> f32 {
        match self {
            Self::FloatingPanel => PANEL_INSET,
            _ => self.content_pl(),
        }
    }

    /// The resize handle's left edge for a sidebar `width` wide: filling the gap beside a
    /// floating panel or an island, centred on a flush hairline.
    pub(crate) fn handle_x(self, width: f32, handle_w: f32) -> f32 {
        if self == Self::FlushHairline { width - handle_w / 2.0 } else { width }
    }

    /// The flush sidebar's hairline and the island's rim: a whisper of ink over the sidebar's
    /// fill, solved for the window's blend mode.
    pub(crate) fn seam(self, p: Paint) -> Color {
        let ink = match self {
            Self::FloatingSidebar => surface::tint(p, 0.09, 0.08),
            _ => surface::tint(p, 0.07, 0.08),
        };
        rune::theme::for_blend(ink, self.sidebar_ground(p))
    }

    /// How navigation items dress in this style.
    pub(crate) fn nav(self, p: Paint) -> NavLook {
        let ground = self.sidebar_ground(p);
        let wash = |dark: f32, light: f32| rune::theme::for_blend(surface::tint(p, dark, light), ground);
        let base = NavLook {
            radius: p.m.radii.sm,
            height: p.m.row_h_compact,
            icon: p.m.icon,
            selected_fill: p.k.c.pressed,
            accent_icons: false,
            strong_selected: false,
        };
        match self {
            Self::FloatingPanel => base,
            Self::FlushHairline => {
                NavLook { radius: 6.0, icon: 14.0, selected_fill: wash(0.075, 0.06), strong_selected: true, ..base }
            }
            Self::FloatingSidebar => NavLook {
                radius: 8.0,
                height: p.m.row_h_compact + 2.0,
                selected_fill: wash(0.085, 0.07),
                accent_icons: true,
                ..base
            },
        }
    }
}

/// The sculpted island under a floating sidebar (or the compact top bar): its fill, a
/// half-point rim and a soft ambient fall onto the page.
pub(crate) fn island(p: Paint, key: &str) -> El {
    let style = ShellStyle::FloatingSidebar;
    let ground = style.ground(p);
    let mut shape = col()
        .key(key.to_owned())
        .fill(style.sidebar_ground(p))
        .radius(ISLAND_RADIUS)
        .continuous_corners()
        .border(RIM, style.seam(p));
    let drops = if p.dark() { ISLAND_DROPS[0] } else { ISLAND_DROPS[1] };
    for (y, blur, alpha) in drops {
        let color = rune::theme::for_blend(Color::BLACK.alpha(alpha), ground);
        shape = shape.box_shadow(Shadow { y, blur, color, ..Shadow::default() });
    }
    shape
}

/// The island's shape, filling its sidebar slot less its inset at the top, left and bottom.
pub(crate) fn island_frame(p: Paint) -> El {
    col()
        .key("island-frame")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .pl(ISLAND_INSET)
        .py(ISLAND_INSET)
        .child(island(p, "island").grow(1.0).w_full())
        .a11y_hidden()
}

/// The flush sidebar's one crisp full-height hairline along its end edge, `width` in.
pub(crate) fn hairline(p: Paint, width: f32) -> El {
    let hair = p.hair.max(RIM);
    let style = ShellStyle::FlushHairline;
    el().key("sidebar-seam").absolute(width - hair, 0.0).w(hair).h_full().fill(style.seam(p)).a11y_hidden()
}

/// The compact top bar's foot line in the flush style, `hair` tall along its bottom.
pub(crate) fn bar_rule(p: Paint) -> El {
    let hair = p.hair.max(RIM);
    el().key("topbar-seam").w_full().h(hair).fill(ShellStyle::FlushHairline.seam(p)).a11y_hidden()
}

#[cfg(test)]
#[path = "shell_style_tests.rs"]
mod tests;
