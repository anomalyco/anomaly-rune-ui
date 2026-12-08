//! The one modal shell. A modal is a small page: its cards sit at the page's card edge, its title
//! on the text rail and its footer's buttons end on the control rail. No close button: the
//! footer's default button closes it, as do Escape and a press outside.

use rune::{El, SpringPair, Transition, col, el, row, text};

use crate::theme::{MODAL, ModalWidth, Paint};

/// What a modal's scrim covers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ScrimBounds {
    /// The whole window, sidebar included.
    Window,
    /// Only the content panel: the sidebar stays visible beside it, and the modal centres over
    /// the pane it belongs to.
    #[default]
    ContentInset,
}

/// A modal's panel: a title on the text rail, body content at the card edge, and a footer.
pub struct ModalPanel {
    key: String,
    title: String,
    description: Option<String>,
    width: ModalWidth,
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
            body: Vec::new(),
            footer: Vec::new(),
            footer_lead: None,
        }
    }

    /// One short paragraph under the title, on the text rail.
    pub fn description(mut self, copy: impl Into<String>) -> Self {
        self.description = Some(copy.into());
        self
    }

    /// Body content: cards, sections, columns. It sits on the card edge.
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
        let heading = col()
            .key("heading")
            .mx(m.row_px)
            .gap(4.0)
            .child(text(self.title.clone()).key("title").role("heading").level(1).font(p.title()).color(p.text()))
            .children(
                self.description
                    .map(|copy| text(copy).key("description").font(p.description()).color(p.muted()).wrap()),
            );
        let footer = row()
            .key("footer")
            .mx(m.row_px)
            .gap(8.0)
            .center_y()
            .child(match self.footer_lead {
                Some(lead) => lead.grow(1.0).shrink(),
                None => el().key("footer-space").grow(1.0),
            })
            .children(self.footer);
        col()
            .key(self.key)
            .role("dialog")
            .label(self.title)
            .w(self.width.px())
            .pt(MODAL.top)
            .px(m.card_edge())
            .pb(MODAL.bottom)
            .gap(MODAL.gap)
            .radius(m.radii.xl)
            .continuous_corners()
            .fill(c.bg_base)
            .border(p.hair, c.border_weak)
            .child(heading)
            .children(self.body)
            .child(footer)
    }
}

/// Mounts `panel` as a modal sheet on `layer` (the overlays `rune_kit::root` draws over the
/// window): a scrim over `bounds` and the panel centred in them, `MODAL.margin` clear of their
/// edges, on the kit's overlay motion. Focus stays inside; Escape or a press outside runs
/// `close`.
pub fn modal_sheet<S: 'static>(
    p: Paint,
    key: &str,
    mut panel: El,
    bounds: ScrimBounds,
    close: impl Fn(&mut S) + Clone + 'static,
    layer: &mut Vec<El>,
) {
    for shadow in p.k.shadow_layers(&p.k.elevation.overlay) {
        panel = panel.box_shadow(shadow);
    }
    let springs = SpringPair::new(p.k.motion.overlay, p.k.motion.overlay);
    let m = p.m;
    let (left, inset, radius) = match bounds {
        ScrimBounds::Window => (0.0, 0.0, 0.0),
        ScrimBounds::ContentInset => (m.sidebar_w, m.panel_inset, m.radii.lg),
    };
    let pin = |e: El| e.pin(Some(left), Some(inset), Some(inset), Some(inset));
    let dismiss = close.clone();
    layer.push(
        pin(el().key(format!("{key}-scrim")))
            .role("none")
            .radius(radius)
            .fill(p.k.c.scrim)
            .on_press(move |s: &mut S| dismiss(s))
            .transition(Transition::opacity().springs(springs))
            .a11y_hidden(),
    );
    layer.push(
        pin(col().key(format!("{key}-layer")))
            .role("none")
            .padding(MODAL.margin)
            .center()
            .transition(Transition::scale(0.96).springs(springs))
            .child(panel.shrink().min_h(0.0).modal(true, close)),
    );
}
