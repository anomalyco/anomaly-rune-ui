//! The command palette's quiet parts: group headings, the empty list, rules, the foot's keys,
//! matched-letter spans and the sidebar pill that opens it.

use rune::{Color, El, Shadow, Span, el, icon, row, text, col};

use super::{FOOT_CAP_H, FOOT_H, HEADING_H, INSET, MATCH_WEIGHT, PAD};
use crate::color::mix_srgb;
use crate::surface::{self, SurfaceLevel};
use crate::theme::Paint;

/// A half-point ring just inside the shape.
pub(super) fn inner_rim(p: Paint, dark: f32, light: f32) -> Shadow {
    Shadow { spread: 0.5, color: surface::tint(p, dark, light), inset: true, ..Shadow::default() }
}

/// A group's quiet label. Sticky, it pins under the search line on the frame's own glass,
/// resolved opaque so rows scrolling under it never show through.
pub(super) fn heading(p: Paint, label: &str, sticky: bool) -> El {
    let heading = row()
        .key(format!("palette-heading-{label}"))
        .role("heading")
        .level(3)
        .w_full()
        .h(HEADING_H)
        .px(INSET)
        .pb(6.0)
        .items_end()
        .child(text(label.to_owned()).font(p.tag()).color(p.faint()));
    if !sticky {
        return heading;
    }
    let glass = SurfaceLevel::Overlay.fill(p);
    let fill = if glass.a >= 1.0 { glass } else { mix_srgb(p.k.c.bg_base, glass.alpha(1.0), glass.a) };
    heading.sticky_top(0.0).fill(fill)
}

/// What the empty list means and the way out: a quieter search, or the step's way back.
pub(super) fn empty(p: Paint, in_step: bool) -> El {
    let hint = if in_step {
        "Try a different word, or press ⌫ to go back."
    } else {
        "Try a different or shorter word."
    };
    col()
        .key("palette-empty")
        .role("status")
        .w_full()
        .py(28.0)
        .gap(6.0)
        .items_center()
        .child(icon(p.k.glyph.search, 20.0).key("glyph").color(p.k.c.icon_faint).mb(4.0).a11y_hidden())
        .child(text("No matching commands").key("title").font(p.strong()).color(p.muted()))
        .child(text(hint).key("hint").font(p.description()).color(p.faint()))
}

pub(super) fn rule(p: Paint, key: &str) -> El {
    el().key(key).w_full().h(p.hair.max(0.5)).fill(surface::tint(p, 0.07, 0.07)).a11y_hidden()
}

pub(super) fn footer(p: Paint, count: usize, in_step: bool) -> El {
    let hint = |key: &str, keys: &[&str], label: &str| {
        row()
            .key(key)
            .gap(6.0)
            .center_y()
            .child(surface::mini_caps(p, "keys", keys, FOOT_CAP_H))
            .child(text(label.to_owned()).font(p.meta()).color(p.muted()))
    };
    row()
        .key("palette-foot")
        .w_full()
        .h(FOOT_H)
        .px(PAD + INSET)
        .gap(16.0)
        .center_y()
        .fill(surface::tint(p, 0.02, 0.02))
        // With nothing listed there's nothing to move to or run.
        .children((count > 0).then(|| hint("hint-move", &["↑", "↓"], "Navigate")))
        .children((count > 0).then(|| hint("hint-run", &["↵"], "Run")))
        .children(in_step.then(|| hint("hint-back", &["⌫"], "Back")))
        .child(el().key("space").grow(1.0))
        .child(
            text(if count == 1 { "1 command".to_owned() } else { format!("{count} commands") })
                .key("count")
                .font(p.tabular(p.meta()))
                .color(p.faint()),
        )
}

/// Spans that brighten and embolden the matched characters of `title`.
pub fn highlight(title: &str, indices: &[usize], color: Color) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    for (at, (byte, ch)) in title.char_indices().enumerate() {
        if indices.binary_search(&at).is_err() {
            continue;
        }
        let (start, end) = (byte as u32, (byte + ch.len_utf8()) as u32);
        match spans.last_mut() {
            Some(last) if last.end == start => last.end = end,
            _ => spans.push(Span { start, end, color: Some(color), weight: Some(MATCH_WEIGHT), ..Span::default() }),
        }
    }
    spans
}

/// The sidebar pill that opens the palette: a search glyph, a label and its keys.
pub fn palette_trigger(p: Paint, key: &str, label: &str, keys: &[&str]) -> El {
    let k = p.k;
    let c = &k.c;
    let pill = row()
        .key(key.to_owned())
        .role("button")
        .label(label.to_owned())
        .h(p.m.row_h_compact)
        .pl(p.m.sidebar_px)
        .pr(5.0)
        .gap(8.0)
        .center_y()
        .focusable(true)
        // A click opens the palette, which takes focus itself; no ring flashes on the pill.
        .keyboard_focus_only()
        .focus_ring(2.0, 0.0, c.border_focus)
        .child(icon(k.glyph.search, 14.0).key("icon").color(c.icon_muted).a11y_hidden())
        .child(
            text(label.to_owned())
                .key("label")
                .font(p.row_title())
                .color(p.muted())
                .grow(1.0)
                .truncate()
                .a11y_hidden(),
        )
        .child(surface::mini_caps(p, "keys", keys, 18.0));
    k.interactive(surface::control_field(pill, p, p.m.radii.md, false))
}
