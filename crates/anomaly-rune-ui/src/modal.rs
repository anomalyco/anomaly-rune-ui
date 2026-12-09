//! The one modal shell. A modal is a small page: its cards sit at the page's card edge, its title
//! on the text rail and its footer's buttons end on the control rail. No close button: the
//! footer's default button closes it, as do Escape and (for non-alert modals) a press outside.

use rune::{El, ScrollSpec, SpringPair, Transition, Tx, TxHandler, col, el, row, text};
use rune_headless::Dialog;

use crate::theme::{MODAL, ModalWidth, Paint};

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

    /// Quiet content at the footer's start (a hint, a "Don't ask again" switch).
    pub fn footer_lead(mut self, lead: El) -> Self {
        self.footer_lead = Some(lead);
        self
    }

    pub fn build(self, p: Paint) -> El {
        let c = &p.k.c;
        let m = p.m;
        let desc_key = format!("{}-description", self.key);
        let has_desc = self.description.is_some();
        let heading = col()
            .key("heading")
            .mx(m.row_px)
            .gap(4.0)
            .child(text(self.title.clone()).key("title").role("heading").level(1).font(p.title()).color(p.text()))
            .children(
                self.description.map(|copy| {
                    text(copy).key(desc_key.clone()).font(p.description()).color(p.muted()).wrap()
                }),
            );
        let body = (!self.body.is_empty()).then(|| {
            col()
                .key("modal-body")
                .w_full()
                .shrink()
                .min_h(0.0)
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
            .fill(c.bg_base)
            .border(p.hair, c.border_weak)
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
        }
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
        let mut panel = self.panel;
        for shadow in p.k.shadow_layers(&p.k.elevation.overlay) {
            panel = panel.box_shadow(shadow);
        }
        let springs = SpringPair::new(p.k.motion.overlay, p.k.motion.overlay);
        let m = p.m;
        // When the shell has collapsed its sidebar (< 800 pt), ContentInset spans the full window
        // so there is never an un-scrimmed phantom sidebar strip on the left.
        let scoped = self.bounds == ScrimBounds::ContentInset && !p.layout.compact_nav;
        let (left, inset, radius) = if scoped {
            (m.sidebar_w, m.panel_inset, m.radii.lg)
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
                .transition(Transition::opacity().springs(springs))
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

        layer.push(
            pin(col().key(format!("{}-layer", self.key)))
                .role("none")
                .padding(MODAL.margin)
                .center()
                .transition(Transition::scale(0.96).springs(springs))
                .child(modal_panel),
        );
    }
}
