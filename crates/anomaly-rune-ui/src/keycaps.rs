//! The one drawing of a shortcut's keys: low-profile scissor keys after Apple's Magic Keyboard,
//! a flat face on a cap whose skirt shows below it, resting in a tray recessed into the card. A
//! held key sinks its face into the skirt; the key's bounds never change, so a chord never
//! shifts the layout around it.

use rune::{Color, Edge, El, Shadow, Shortcut, Spring, SpringPair, TextStyle, Transition, col, row, text};
use rune_kit::Kit;

use crate::theme::{KEYS, Paint};

/// How big a key is: `Small` in a row's tray and a recorder, `Large` in an explainer or a
/// keyboard strip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum KeySize {
    #[default]
    Small,
    Large,
}

impl KeySize {
    /// Height, skirt included.
    pub const fn height(self) -> f32 {
        match self {
            Self::Small => 22.0,
            Self::Large => 28.0,
        }
    }

    /// A one-glyph key is square.
    pub const fn min_width(self) -> f32 {
        self.height()
    }

    /// The skirt showing below a key at rest.
    pub const fn skirt(self) -> f32 {
        match self {
            Self::Small => 1.5,
            Self::Large => 2.0,
        }
    }

    /// A press sinks the face most of the way, leaving a hairline of skirt.
    pub const fn travel(self) -> f32 {
        self.skirt() - KEYS.rim
    }

    pub const fn face_radius(self) -> f32 {
        match self {
            Self::Small => 4.0,
            Self::Large => 5.0,
        }
    }

    /// Beside the legend on the face.
    pub const fn face_px(self) -> f32 {
        match self {
            Self::Small => 6.0,
            Self::Large => 8.0,
        }
    }

    /// The face's corner plus the rim around it.
    pub const fn cap_radius(self) -> f32 {
        self.face_radius() + KEYS.rim
    }

    /// Concentric with the caps inside it.
    pub const fn tray_radius(self) -> f32 {
        self.cap_radius() + KEYS.tray_pad
    }

    /// A recorder's hover and listening fill, round the tray.
    pub const fn button_radius(self) -> f32 {
        self.tray_radius() + KEYS.focus_pad
    }

    pub const fn tray_h(self) -> f32 {
        self.height() + 2.0 * KEYS.tray_pad
    }

    pub const fn legend(self) -> TextStyle {
        match self {
            Self::Small => TextStyle::new(11.0, 400.0).lh(14.0),
            Self::Large => TextStyle::new(13.0, 400.0).lh(16.0),
        }
    }
}

// The concentric radius table: face, cap, tray, recorder.
const _: () = assert!(KeySize::Small.cap_radius() == 4.5);
const _: () = assert!(KeySize::Small.tray_radius() == 7.5);
const _: () = assert!(KeySize::Small.button_radius() == 9.5);
const _: () = assert!(KeySize::Large.tray_radius() == 8.5);
const _: () = assert!(KeySize::Small.tray_h() == 28.0 && KeySize::Large.tray_h() == 34.0);
const _: () = assert!(KeySize::Small.travel() > 0.0 && KeySize::Large.travel() < KeySize::Large.skirt());

/// A face sinks fast and comes back up a little slower, both without bounce.
pub const KEY_DOWN: Spring = Spring::new(0.08, 0.0);
pub const KEY_UP: Spring = Spring::new(0.18, 0.0);
/// The old legend is gone before the key's width closes over it.
const LEGEND_OUT: Spring = Spring::new(0.1, 0.0);

/// The keys' material, from the kit: in light a warm off-white face on a cap that shades to warm
/// grey; in dark a space-black face on a cap that falls to the deepest background.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    pub cap_top: Color,
    pub cap_bottom: Color,
    pub face: Color,
    pub ink: Color,
    /// The tight shadow under the cap and the soft one it casts at rest.
    pub contact: f32,
    pub cast: f32,
}

impl Material {
    pub fn new(k: &Kit) -> Self {
        let c = &k.c;
        if k.dark {
            Self {
                cap_top: c.layer_03.mix(c.layer_04, 0.35),
                cap_bottom: c.bg_deep,
                face: c.bg_base.mix(c.layer_01, 0.6),
                ink: c.text_base.mix(c.text_faint, 0.15),
                contact: 0.8,
                cast: 0.5,
            }
        } else {
            Self {
                cap_top: c.white,
                cap_bottom: c.layer_04.mix(c.text_faint, 0.28).mix(c.warning.fg, 0.05),
                face: c.layer_02.mix(c.warning.bg, 0.35),
                ink: c.text_base.mix(c.text_muted, 0.15),
                contact: 0.2,
                cast: 0.12,
            }
        }
    }
}

/// One key in a tray whose keys can be down: which key it is, its legend, and whether it is
/// down. A key keeps its place by its id, so when a chord changes only its last key, the others
/// stay where they are and that key's legend rolls over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub id: String,
    pub legend: String,
    pub down: bool,
}

impl Held {
    pub fn new(id: impl Into<String>, legend: impl Into<String>, down: bool) -> Self {
        Self { id: id.into(), legend: legend.into(), down }
    }
}

/// One key. `down` sinks the face into the skirt, tightens the cap's shadow and shades the face
/// toward its bottom edge.
pub fn keycap(p: Paint, key: impl Into<String>, label: &str, size: KeySize, down: bool) -> El {
    cap(p, key.into(), label, size, down, false)
}

fn cap(p: Paint, key: String, label: &str, size: KeySize, down: bool, rolls: bool) -> El {
    let k = p.k;
    let m = Material::new(k);
    let pressed = if down { 1.0 } else { 0.0 };
    let travel = size.travel() * pressed;
    let face_height = size.height() - KEYS.rim - size.skirt();
    let legend = text(label.to_owned()).font(size.legend()).color(m.ink).a11y_hidden();
    let legend = if rolls {
        legend
            .key(format!("legend-{label}"))
            .transition(roll().springs(SpringPair::new(KEY_UP, LEGEND_OUT)))
    } else {
        legend.key("legend")
    };
    let mut face = row()
        .key("face")
        .min_w(size.min_width() - 2.0 * KEYS.rim)
        .h(face_height)
        .px(size.face_px())
        .center()
        .radius(size.face_radius())
        .continuous_corners()
        .fill(m.face)
        .gradient(k.light(0.03 - 0.03 * pressed), k.dark_a(0.02 + 0.06 * pressed))
        .child(legend);
    if rolls {
        face = face.clip_rounded(size.face_radius());
    }
    // Shadow offsets never spring, so the resting and pressed casts are two layers that trade
    // strength.
    let cast = |y: f32, blur: f32, strength: f32| Shadow {
        y,
        blur,
        color: k.dark_a(m.cast * strength),
        ..Shadow::default()
    };
    let cap = col()
        .key("cap")
        .px(KEYS.rim)
        .pt(KEYS.rim)
        .pb(size.skirt() - travel)
        .radius(size.cap_radius())
        .continuous_corners()
        .fill(m.cap_bottom)
        .gradient(m.cap_top, m.cap_bottom)
        .shadow(0.5, 0.5, k.dark_a(m.contact))
        .box_shadow(cast(size.skirt(), 2.0 * size.skirt(), 1.0 - pressed))
        .box_shadow(cast(KEYS.rim, 2.0, pressed))
        .child(face);
    col()
        .key(key)
        .label(label.to_owned())
        .h(size.height())
        .pt(travel)
        .motion(if down { KEY_DOWN } else { KEY_UP })
        .child(cap)
}

/// The recess a chord's keys rest in, lit from above so its top edge falls into shadow. The well
/// clips its keys, so while it springs to a new chord's width they never poke out.
pub fn tray(p: Paint, key: impl Into<String>, size: KeySize, keys: impl IntoIterator<Item = El>) -> El {
    let k = p.k;
    let c = &k.c;
    let (top, bottom, rim, well) = if k.dark {
        (c.bg_deep, c.bg_base.mix(c.layer_01, 0.7), k.light(0.07), 0.6)
    } else {
        (c.layer_04.mix(c.layer_03, 0.35), c.layer_03.mix(c.layer_02, 0.6), k.dark_a(0.07), 0.14)
    };
    let radius = size.tray_radius();
    row()
        .key(key)
        .padding(KEYS.tray_pad)
        .gap(KEYS.gap)
        .center_y()
        .radius(radius)
        .continuous_corners()
        .clip_rounded(radius)
        .fill(bottom)
        .gradient(top, bottom)
        .border(p.hair.max(0.5), rim)
        .box_shadow(Shadow { y: 1.0, blur: 2.5, color: k.dark_a(well), inset: true, ..Shadow::default() })
        .children(keys)
}

/// A chord's keys at rest in one tray. Keys a new chord adds rise into the well and keys it drops
/// leave through its top.
pub fn keycaps(p: Paint, key: impl Into<String>, size: KeySize, legends: &[String]) -> El {
    tray(
        p,
        key,
        size,
        legends
            .iter()
            .enumerate()
            .map(|(index, legend)| keycap(p, format!("keycap{index}"), legend, size, false).transition(roll())),
    )
    .label(legends.concat())
}

/// A shortcut's keys at rest, as the current keyboard layout labels them.
pub fn chord(p: Paint, key: impl Into<String>, size: KeySize, shortcut: &Shortcut) -> El {
    keycaps(p, key, size, &shortcut.keycaps())
}

/// A tray whose keys can be down and stay put from one chord to the next: a key the next chord
/// adds springs in between its neighbours as they part, one it drops leaves as they close up,
/// and the tray's width follows them.
pub fn tray_held(p: Paint, key: impl Into<String>, size: KeySize, keys: &[Held]) -> El {
    tray(
        p,
        key,
        size,
        keys.iter().map(|held| {
            cap(p, format!("keycap-{}", held.id), &held.legend, size, held.down, true)
                .transition(Transition::scale(0.96).springs(SpringPair::new(KEY_UP, KEY_DOWN)))
        }),
    )
    .motion(KEY_UP)
}

/// Quiet copy in a tray's slot ("Not set", "Type a shortcut…"), as tall as a tray so swapping it
/// for keys never moves the row.
pub fn tray_placeholder(p: Paint, key: impl Into<String>, size: KeySize, copy: &str) -> El {
    row()
        .key(key)
        .h(size.tray_h())
        .px(8.0)
        .center()
        .child(text(copy.to_owned()).key("placeholder").font(p.row_title()).color(p.faint()))
}

/// In from the bottom, out through the top, inside the tray's clip.
pub fn roll() -> Transition {
    Transition::push(Edge::Bottom)
}
