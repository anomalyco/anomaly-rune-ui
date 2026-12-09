//! The one modal shell. A modal is a small page: its cards sit at the page's card edge, its title
//! on the text rail and its footer's buttons end on the control rail. The footer's default button
//! closes it, as do Escape and (for non-alert modals) a press outside; a reference sheet can also
//! carry a close button beside its title ([`ModalPanel::close_button`]). It is an
//! [`SurfaceLevel::Overlay`] surface, lit like the command palette and toasts, and it grows in
//! from its centre over a fading scrim ([`motion::modal_panel`], [`motion::modal_scrim`]).
//! A form's fields say what's wrong under themselves ([`field_error`]), folding the message open
//! in place rather than shaking the sheet.

use rune::{Color, El, GrowthSpec, Icon, ScrollSpec, Transition, Tx, TxHandler, col, el, icon, row, text};
use rune_headless::Dialog;
use rune_kit::Kit;

use crate::motion;
use crate::settings::SidebarState;
use crate::surface::{self, SurfaceLevel};
use crate::theme::{MODAL, ModalWidth, PANEL_INSET, PANEL_RADIUS, Paint, Tone};

/// How far a modal's scrolling body reaches past its cards on every side. A scroll area clips to
/// its own box, and a raised card's 0.5-point ring and soft drops sit just outside the card: with
/// the clip on the card's edge the straight runs of the ring were cut while its rounded corners,
/// which curve inside the box, survived as stray arcs. The body bleeds out by this much and pads
/// back in, so cards keep their rail and their whole edge.
const BODY_BLEED: f32 = 8.0;
/// The close button's hit area, its glyph, and the width of the glyph's ink (the cross).
const CLOSE: f32 = 24.0;
const CLOSE_GLYPH: f32 = 14.0;
const CLOSE_INK: f32 = 8.0;
/// How far the close button sinks while pressed.
const PRESS_SCALE: f32 = 0.97;

/// A field error's glyph, the gap after it, and its words' inset: a field's own text inset, so
/// the message starts where the field's words do.
const ERROR_GLYPH: f32 = 12.0;
const ERROR_GAP: f32 = 6.0;
const ERROR_INSET: f32 = 8.0;
/// The room between a field and its message, inside the fold so a field without one takes none.
const ERROR_TOP: f32 = 6.0;
/// How deep the fold's moving edge feathers.
const ERROR_FEATHER: f32 = 8.0;

/// A small alert: a ring with an exclamation mark, drawn in the message's ink.
static ALERT: Icon = Icon {
    name: "field-alert",
    view: 24.0,
    body: r#"<circle cx="12" cy="12" r="9" fill="none" stroke="currentColor" stroke-width="2"/><path d="M12 7.5v5.5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><circle cx="12" cy="16.6" r="1.25" fill="currentColor"/>"#,
};

/// A translucent neutral: white at `dark` in dark mode, black at `light` in light mode.
fn tint(k: &Kit, dark: f32, light: f32) -> Color {
    if k.dark { k.light(dark) } else { k.dark_a(light) }
}

/// What a modal's scrim covers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ScrimBounds {
    /// The whole window, sidebar included.
    Window,
    /// Only the content panel: the sidebar stays visible and genuinely interactive beside it
    /// (via `El::modal_scope("panel")`), collapsing cleanly to full-window when `< 800` pt wide.
    #[default]
    ContentInset,
}

/// A modal's panel: a title on the text rail, body content at the card edge, a focus shield so
/// empty-space clicks never blur fields, and an optional footer.
pub struct ModalPanel {
    key: String,
    title: String,
    description: Option<String>,
    width: ModalWidth,
    role: &'static str,
    body: Vec<El>,
    footer: Vec<El>,
    footer_lead: Option<El>,
    close: Option<TxHandler>,
}

impl ModalPanel {
    pub fn new(key: impl Into<String>, title: impl Into<String>, width: ModalWidth) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            description: None,
            width,
            role: "dialog",
            body: Vec::new(),
            footer: Vec::new(),
            footer_lead: None,
            close: None,
        }
    }

    /// An urgent confirmation dialog (`role="alertdialog"`). Pair with
    /// [`ModalSheet::click_outside`]`(false)` so accidental backdrop clicks don't dismiss it.
    pub fn alert(key: impl Into<String>, title: impl Into<String>, width: ModalWidth) -> Self {
        Self { role: "alertdialog", ..Self::new(key, title, width) }
    }

    /// One short paragraph under the title, on the text rail (linked via `aria-describedby`).
    pub fn description(mut self, copy: impl Into<String>) -> Self {
        self.description = Some(copy.into());
        self
    }

    /// Body content: cards, sections, columns. It sits on the card edge and scrolls cleanly on
    /// short windows.
    pub fn body(mut self, content: El) -> Self {
        self.body.push(content);
        self
    }

    /// A footer button, in order; the last is the default action.
    pub fn button(mut self, button: El) -> Self {
        self.footer.push(button);
        self
    }

    /// A close button on the title's line, its glyph ending on the control rail. For sheets a
    /// person reads and leaves (a shortcut reference); an alert keeps to its footer's choices.
    pub fn close_button<S: 'static>(mut self, close: impl Fn(&mut S) + 'static) -> Self {
        self.close = Some(TxHandler::new(move |s: &mut S, _: &mut Tx| close(s)));
        self
    }

    /// Quiet content at the footer's start (a hint, a "Don't ask again" switch).
    pub fn footer_lead(mut self, lead: El) -> Self {
        self.footer_lead = Some(lead);
        self
    }

    pub fn build(self, p: Paint) -> El {
        let m = p.m;
        let desc_key = format!("{}-description", self.key);
        let has_desc = self.description.is_some();
        let title = text(self.title.clone()).key("title").role("heading").level(1).font(p.title()).color(p.text());
        let title = match self.close {
            Some(close) => row()
                .key("title-row")
                .w_full()
                .gap(8.0)
                .center_y()
                .child(title.grow(1.0).shrink().truncate())
                .child(close_button(p, close)),
            None => title,
        };
        let heading = col()
            .key("heading")
            .mx(m.row_px)
            .gap(4.0)
            .child(title)
            .children(
                self.description.map(|copy| {
                    text(copy).key(desc_key.clone()).font(p.description()).color(p.muted()).wrap()
                }),
            );
        let body = (!self.body.is_empty()).then(|| {
            col()
                .key("modal-body")
                .shrink()
                .min_h(0.0)
                .mx(-BODY_BLEED)
                .my(-BODY_BLEED)
                .padding(BODY_BLEED)
                .scroll(ScrollSpec { stick_bottom: false })
                .gap(MODAL.gap)
                .children(self.body)
        });
        let footer = (!self.footer.is_empty() || self.footer_lead.is_some()).then(|| {
            row()
                .key("footer")
                .mx(m.row_px)
                .gap(8.0)
                .center_y()
                .child(match self.footer_lead {
                    Some(lead) => lead.grow(1.0).shrink(),
                    None => el().key("footer-space").grow(1.0),
                })
                .children(self.footer)
        });

        let mut panel = col()
            .key(self.key)
            .role(self.role)
            .label(self.title)
            .w_full()
            .max_w(self.width.px())
            .pt(MODAL.top)
            .px(m.card_edge())
            .pb(MODAL.bottom)
            .gap(MODAL.gap)
            .radius(m.radii.xl)
            .continuous_corners()
            // Its rim and shadows come from the sheet that mounts it.
            .fill(SurfaceLevel::Overlay.fill(p))
            // Keep focused controls active when clicking empty panel space (with tx.live_only()).
            .child(Dialog::focus_shield())
            .child(heading)
            .children(body)
            .children(footer);
        if has_desc {
            panel = panel.described_by(desc_key);
        }
        panel
    }
}

/// A field's inline error, placed straight after the field (no gap: the fold carries its own
/// top room). With a `message` it folds open under the field on the disclosure spring with a
/// feathered edge, a quiet 12-point danger line behind a small alert glyph, its words starting
/// where the field's do; with `None` it folds shut to nothing. The message is an alert, so
/// assistive technology reads it as it appears. Under Reduce Motion it lands at once.
///
/// ```ignore
/// col().key("name").child(label).child(input).child(field_error(p, "name-error", s.name_error.as_deref()))
/// ```
pub fn field_error(p: Paint, key: impl Into<String>, message: Option<&str>) -> El {
    let key = key.into();
    let content = message.map(|copy| {
        let ink = p.danger();
        let line = p.description();
        // On the first line's centre, however the message wraps.
        let lift = ((line.line_height - ERROR_GLYPH) / 2.0).max(0.0);
        let fade = if p.reduced_motion { Transition::none() } else { Transition::opacity().springs(motion::DISCLOSURE) };
        row()
            .key("message")
            .w_full()
            .pt(ERROR_TOP)
            .pl(ERROR_INSET)
            .gap(ERROR_GAP)
            .items_start()
            .role("alert")
            .label(copy.to_owned())
            .transition(fade)
            .child(icon(&ALERT, ERROR_GLYPH).key("glyph").color(p.tone_mark(Tone::Danger)).mt(lift).a11y_hidden())
            .child(text(copy.to_owned()).key("copy").font(line).color(ink).wrap().grow(1.0).shrink().min_w(0.0).a11y_hidden())
    });
    if p.reduced_motion {
        return col().key(key).w_full().children(content);
    }
    let glide = if message.is_some() { motion::DISCLOSURE.enter } else { motion::DISCLOSURE.exit };
    let fold = col().key(format!("{key}-fold")).w_full().fold_glide(glide).fold_feather(ERROR_FEATHER).children(content);
    col().key(key).w_full().growth(GrowthSpec::default()).child(fold)
}

/// The close button: a quiet rounded square that washes on hover, its glyph pulled out so the
/// ink, not the hit area, ends on the control rail.
fn close_button(p: Paint, close: TxHandler) -> El {
    let k = p.k;
    let c = &k.c;
    let button = k.interactive_with(
        row()
            .key("close")
            .role("button")
            .label("Close")
            .size(CLOSE, CLOSE)
            .mr(-(CLOSE - CLOSE_INK) / 2.0)
            .center()
            .radius(p.m.radii.md)
            .continuous_corners()
            .focusable(true)
            .focus_ring(2.0, 0.0, c.border_focus)
            .on_press(close)
            .child(icon(k.glyph.close, CLOSE_GLYPH).key("glyph").color(c.icon_muted).a11y_hidden()),
        tint(k, 0.07, 0.05),
        tint(k, 0.11, 0.08),
    )
    .keyboard_focus_only();
    if p.reduced_motion { button } else { button.press_scale(PRESS_SCALE) }
}

/// Mounts a [`ModalPanel`] on `layer` over a scrim with overlay motion, optional `ContentInset`
/// modal scoping (`El::modal_scope("panel")`), outside-click policy, in-flight dismissal lock,
/// and `focus_return`.
pub struct ModalSheet {
    key: String,
    panel: El,
    bounds: ScrimBounds,
    click_outside: bool,
    close_disabled: bool,
    focus_return: Option<String>,
    close: Option<TxHandler>,
    panel_left: Option<f32>,
}

impl ModalSheet {
    pub fn new(key: impl Into<String>, panel: El) -> Self {
        Self {
            key: key.into(),
            panel,
            bounds: ScrimBounds::ContentInset,
            click_outside: true,
            close_disabled: false,
            focus_return: None,
            close: None,
            panel_left: None,
        }
    }

    /// Follows a live sidebar: a `ContentInset` scrim starts where the panel does, at the
    /// sidebar's current width or the window's inset when it is collapsed.
    pub fn sidebar(mut self, sidebar: &SidebarState) -> Self {
        self.panel_left = Some(sidebar.panel_left());
        self
    }

    pub fn bounds(mut self, bounds: ScrimBounds) -> Self {
        self.bounds = bounds;
        self
    }

    /// Whether clicking outside the panel dismisses it (`true` by default; pass `false` for
    /// destructive/alert confirmations).
    pub fn click_outside(mut self, enabled: bool) -> Self {
        self.click_outside = enabled;
        self
    }

    /// Locks Escape and outside-click dismissal while an async action is in flight while keeping
    /// the modal focus trap active.
    pub fn close_disabled(mut self, disabled: bool) -> Self {
        self.close_disabled = disabled;
        self
    }

    /// Element key that receives focus back when the modal closes.
    pub fn focus_return(mut self, key: impl Into<String>) -> Self {
        let key = key.into();
        if !key.trim().is_empty() {
            self.focus_return = Some(key);
        }
        self
    }

    pub fn on_close<S: 'static>(mut self, close: impl Fn(&mut S) + 'static) -> Self {
        self.close = Some(TxHandler::new(move |s: &mut S, _: &mut Tx| close(s)));
        self
    }

    pub fn on_close_tx<S: 'static>(mut self, close: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.close = Some(TxHandler::new(close));
        self
    }

    pub fn mount(self, p: Paint, layer: &mut Vec<El>) {
        let m = p.m;
        let panel = surface::apply(self.panel, p, SurfaceLevel::Overlay, m.radii.xl);
        // When the shell has collapsed its sidebar (< 800 pt), ContentInset spans the full window
        // so there is never an un-scrimmed phantom sidebar strip on the left.
        let scoped = self.bounds == ScrimBounds::ContentInset && !p.layout.compact_nav;
        let (left, inset, radius) = if scoped {
            (self.panel_left.unwrap_or(m.sidebar_w + PANEL_INSET), PANEL_INSET, PANEL_RADIUS)
        } else {
            (0.0, 0.0, 0.0)
        };
        let pin = |e: El| e.pin(Some(left), Some(inset), Some(inset), Some(inset));

        // Scrim is purely visual; Rune's `.modal_handler(...)` owns outside-click dismissal so
        // clicking the backdrop never double-invokes `close`.
        layer.push(
            pin(el().key(format!("{}-scrim", self.key)))
                .role("none")
                .radius(radius)
                .continuous_corners()
                .fill(p.k.c.scrim)
                .transition(motion::modal_scrim(p))
                .a11y_hidden(),
        );

        let mut modal_panel = panel.shrink().min_h(0.0);
        modal_panel = match (self.close_disabled, self.close) {
            (false, Some(close)) => modal_panel.modal_handler(self.click_outside, close),
            _ => modal_panel.modal_trap(),
        };
        if scoped {
            modal_panel = modal_panel.modal_scope("panel");
        }
        if let Some(ret) = self.focus_return {
            modal_panel = modal_panel.focus_return(ret);
        }

        // The layer is what mounts and unmounts, and a removed subtree leaves on its root's
        // transition, so the panel's motion lives here. Even padding and `center()` put the
        // panel's centre on the layer's, so scaling the layer about its centre (0.5, 0.5) grows
        // and shrinks the panel about its own.
        layer.push(
            pin(col().key(format!("{}-layer", self.key)))
                .role("none")
                .padding(MODAL.margin)
                .center()
                .transition(motion::modal_panel(p))
                .child(modal_panel),
        );
    }
}

#[cfg(test)]
mod field_error_tests {
    use super::*;
    use crate::theme::DensityProfile;

    #[test]
    fn builds_open_and_shut_in_both_appearances_and_under_reduce_motion() {
        for dark in [false, true] {
            for reduced in [false, true] {
                let p = Paint::new(dark, DensityProfile::Utility, 2.0).with_reduced_motion(reduced);
                let _ = field_error(p, "name-error", Some("A workspace needs a name."));
                let _ = field_error(p, "name-error", None);
            }
        }
    }

    #[test]
    fn the_glyph_sits_on_the_first_line() {
        let p = Paint::new(true, DensityProfile::Utility, 2.0);
        assert!(ERROR_GLYPH <= p.description().line_height, "the glyph fits the message's line");
        assert_eq!(ERROR_INSET, 8.0, "words start where a field's do");
    }
}
