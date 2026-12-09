//! Sonner-style stacked toasts built directly on [`rune_kit::ToastStack`]:
//! collapsed deck with up to 3 peeking cards, smooth hover-spread expansion, automatic timer
//! pause on hover / pointer-hold / window-hidden, repeat-pulse micro-interaction, and optional
//! action buttons (e.g. Undo). Zero wall-clock calls: everything runs on `Tx::clock` / `Tx::wake_at`.

use std::rc::Rc;

use rune::{
    Color, Cx, Drag, Edge, El, Icon, LiveRegion, Phase, Shadow, Spring, TextStyle, Transition, Tx, col, el,
    icon, row, text,
};
use rune_kit::{Kit, ToastEffect, ToastEvent, ToastPage, ToastStack, glyphs};

use crate::theme::{Paint, Tone};

/// Default auto-dismiss duration in seconds.
pub const DEFAULT_DURATION: f64 = 4.0;
/// Toast card width in points.
pub const TOAST_WIDTH: f32 = 356.0;
/// Fallback height for frame 0 before Rune reports a toast's measured layout size.
const FALLBACK_HEIGHT: f32 = 54.0;
/// Duration of the subtle repeat-pulse bump when the front toast is triggered again.
const PULSE_SECS: f64 = 0.22;
/// Spring for stack expand/collapse movement (matches Sonner's 280ms curve).
const STACK_SPRING: Spring = Spring::new(0.28, 0.0);
/// Spring for the repeat-pulse bump.
const PULSE_SPRING: Spring = Spring::new(0.16, 0.15);
/// The status glyph, on the title's first line.
const ICON: f32 = 16.0;
/// The action pill and the close button share one corner.
const ACTION_H: f32 = 24.0;
const CLOSE: f32 = 20.0;
const CLOSE_GLYPH: f32 = 14.0;
const CONTROL_RADIUS: f32 = 6.0;
const ACTION_LABEL: TextStyle = TextStyle::new(12.0, 530.0).lh(16.0);

/// An inline action button on a [`Toast`] (for example `"Undo"`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToastAction {
    pub id: String,
    pub label: String,
}

impl ToastAction {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self { id: id.into(), label: label.into() }
    }
}

/// Payload for one toast in a [`ToastHost`].
#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    /// Coalescing key: showing the same key while it's in front updates in place and pulses.
    pub key: String,
    pub title: String,
    pub description: Option<String>,
    pub tone: Tone,
    pub action: Option<ToastAction>,
    pub closable: bool,
    /// Auto-dismiss seconds (`None` = stays until dismissed).
    pub duration: Option<f64>,
}

impl Toast {
    pub fn new(title: impl Into<String>) -> Self {
        let title = title.into();
        Self {
            key: title.clone(),
            title,
            description: None,
            tone: Tone::Neutral,
            action: None,
            closable: true,
            duration: Some(DEFAULT_DURATION),
        }
    }

    pub fn success(title: impl Into<String>) -> Self {
        Self::new(title).tone(Tone::Success)
    }

    pub fn warning(title: impl Into<String>) -> Self {
        Self::new(title).tone(Tone::Warning)
    }

    pub fn danger(title: impl Into<String>) -> Self {
        Self::new(title).tone(Tone::Danger)
    }

    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = key.into();
        self
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    pub fn action(mut self, id: impl Into<String>, label: impl Into<String>) -> Self {
        self.action = Some(ToastAction::new(id, label));
        self
    }

    pub fn duration(mut self, secs: f64) -> Self {
        self.duration = if secs.is_finite() && secs > 0.0 { Some(secs) } else { None };
        self
    }

    pub fn persistent(mut self) -> Self {
        self.duration = None;
        self
    }

    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }
}

/// App-owned toast stack state backed by [`rune_kit::ToastStack`].
#[derive(Clone, Debug, Default)]
pub struct ToastHost {
    stack: ToastStack<Toast>,
    pulse: Option<(u64, u32, f64)>,
}

impl ToastHost {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.stack.entries().is_empty()
    }

    pub fn len(&self) -> usize {
        self.stack.entries().len()
    }

    pub fn is_expanded(&self) -> bool {
        self.stack.stack().expanded()
    }

    pub fn is_pulsing(&self, id: u64) -> bool {
        self.pulse.is_some_and(|(target, _, _)| target == id)
    }

    /// Shows `toast` at `tx.clock()`, coalescing with any existing toast sharing `toast.key`,
    /// pulsing if it's already in front, and scheduling `tx.wake_at`. Returns the toast's id.
    pub fn push(&mut self, toast: Toast, tx: &mut Tx) -> u64 {
        let now = tx.clock();
        let key = toast.key.clone();
        let secs = toast.duration;
        let live = if toast.tone == Tone::Danger { LiveRegion::Assertive } else { LiveRegion::Polite };
        let announcement = match &toast.description {
            Some(desc) => format!("{} — {desc}", toast.title),
            None => toast.title.clone(),
        };
        let effects = self.stack.step(ToastEvent::Shown { key, options: toast, secs, now });
        self.apply_effects(effects, now, tx);
        tx.announce(announcement, live);
        self.stack.front().map_or(0, |e| e.id)
    }

    /// Dismisses one toast (`Some(id)`) or every toast (`None`).
    pub fn dismiss(&mut self, id: Option<u64>, tx: &mut Tx) {
        let now = tx.clock();
        let effects = self.stack.step(ToastEvent::Dismissed { id, now });
        if let Some(target) = id {
            if self.pulse.is_some_and(|(p_id, _, _)| p_id == target) {
                self.pulse = None;
            }
        } else {
            self.pulse = None;
        }
        self.apply_effects(effects, now, tx);
    }

    /// Pauses all auto-dismiss timers while the window is hidden and resumes them when visible.
    pub fn set_visible(&mut self, visible: bool, tx: &mut Tx) {
        let now = tx.clock();
        let page = if visible { ToastPage::Shown } else { ToastPage::Hidden };
        let effects = self.stack.step(ToastEvent::Page { page, now });
        self.apply_effects(effects, now, tx);
    }

    pub fn pointer_over(&mut self, tx: &mut Tx) {
        let now = tx.clock();
        let effects = self.stack.step(ToastEvent::PointerOver { now });
        self.apply_effects(effects, now, tx);
    }

    pub fn pointer_left(&mut self, tx: &mut Tx) {
        let now = tx.clock();
        let effects = self.stack.step(ToastEvent::PointerLeft { now });
        self.apply_effects(effects, now, tx);
    }

    pub fn pressed(&mut self, tx: &mut Tx) {
        let now = tx.clock();
        let effects = self.stack.step(ToastEvent::Pressed { now });
        self.apply_effects(effects, now, tx);
    }

    pub fn released(&mut self, tx: &mut Tx) {
        let now = tx.clock();
        let effects = self.stack.step(ToastEvent::Released { now });
        self.apply_effects(effects, now, tx);
    }

    /// Call from your window's `poll(now, tx)` hook: expires auto-dismissed toasts and repeat
    /// pulses, returning `true` when the visible stack changed.
    pub fn tick(&mut self, now: f64, tx: &mut Tx) -> bool {
        let mut changed = false;
        if let Some((_, _, until)) = self.pulse
            && now >= until
        {
            self.pulse = None;
            changed = true;
        }
        let effects = self.stack.step(ToastEvent::Tick { now });
        for effect in effects {
            match effect {
                ToastEffect::Closed(_) => changed = true,
                ToastEffect::WakeAt(due) => tx.wake_at(due),
                ToastEffect::Pulse(_) => {}
            }
        }
        changed
    }

    fn apply_effects(&mut self, effects: rune::machine::Effects<ToastEffect>, now: f64, tx: &mut Tx) {
        for effect in effects {
            match effect {
                ToastEffect::Pulse(id) => {
                    let generation = self.pulse.map_or(1, |(_, g, _)| g.wrapping_add(1));
                    let until = now + PULSE_SECS;
                    self.pulse = Some((id, generation, until));
                    tx.wake_at(until);
                }
                ToastEffect::WakeAt(due) => tx.wake_at(due),
                ToastEffect::Closed(_) => {}
            }
        }
    }
}

/// Element key for one toast card (also used for `Cx::layout_size` height reads).
pub fn toast_key(id: u64) -> String {
    format!("toast-card-{id}")
}

type HostAccess<S> = Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut ToastHost>;
type ActionHandler<S> = Rc<dyn Fn(&mut S, u64, &str, &mut Tx)>;

/// Mounts a [`ToastHost`] as a Sonner-style stacked overlay in the bottom-right corner.
pub struct ToastOverlay<S> {
    host: ToastHost,
    access: HostAccess<S>,
    on_action: Option<ActionHandler<S>>,
    inset_right: f32,
    inset_bottom: f32,
}

impl<S: 'static> ToastOverlay<S> {
    pub fn new(
        host: &ToastHost,
        access: impl for<'a> Fn(&'a mut S) -> &'a mut ToastHost + 'static,
    ) -> Self {
        Self {
            host: host.clone(),
            access: Rc::new(access),
            on_action: None,
            inset_right: 20.0,
            inset_bottom: 20.0,
        }
    }

    /// Invoked when a toast's action button is pressed: `(state, toast_id, action_id, tx)`.
    /// The toast is automatically dismissed after the action runs.
    pub fn on_action(mut self, handler: impl Fn(&mut S, u64, &str, &mut Tx) + 'static) -> Self {
        self.on_action = Some(Rc::new(handler));
        self
    }

    pub fn inset(mut self, right: f32, bottom: f32) -> Self {
        if right.is_finite() && right >= 0.0 {
            self.inset_right = right;
        }
        if bottom.is_finite() && bottom >= 0.0 {
            self.inset_bottom = bottom;
        }
        self
    }

    pub fn mount(self, p: Paint, cx: &Cx<S>, layer: &mut Vec<El>) {
        if self.host.is_empty() {
            return;
        }
        let entries = self.host.stack.entries();
        let heights: Vec<(u64, f32)> = entries
            .iter()
            .map(|entry| {
                let measured = cx.layout_size(&toast_key(entry.id)).map_or(FALLBACK_HEIGHT, |sz| sz[1].max(44.0));
                (entry.id, measured)
            })
            .collect();
        let height_of = |id: u64| -> f32 {
            heights.iter().find(|(eid, _)| *eid == id).map_or(FALLBACK_HEIGHT, |(_, h)| *h)
        };

        let mut stack_height: f32 = FALLBACK_HEIGHT;
        let mut cards = Vec::with_capacity(entries.len());

        for entry in entries {
            let Some(placement) = self.host.stack.place(entry.id, height_of) else { continue };
            if placement.visible {
                stack_height = stack_height.max(placement.lift + placement.height);
            }
            let pulsing = !p.reduced_motion && self.host.is_pulsing(entry.id);
            let scale = if pulsing { placement.scale * 1.028 } else { placement.scale };
            let depth = if self.host.is_expanded() { 0 } else { placement.index };
            let card =
                build_card(p, entry.id, &entry.options, placement.content, depth, &self.access, &self.on_action);
            let mut slot = col()
                .key(format!("toast-slot-{}", entry.id))
                .w(TOAST_WIDTH)
                .pin(None, None, Some(0.0), Some(0.0))
                .offset(0.0, -placement.lift)
                .origin(0.5, 0.0)
                .scale(scale)
                .opacity(if placement.visible { 1.0 } else { 0.0 })
                .motion(if pulsing { PULSE_SPRING } else { STACK_SPRING })
                .transition(Transition::move_edge(Edge::Bottom))
                .child(card);
            if !self.host.is_expanded() && placement.index > 0 {
                slot = slot.h(placement.height).clip_rounded(radius(p));
            }
            cards.push(slot);
        }

        let hover_acc = Rc::clone(&self.access);
        let drag_acc = Rc::clone(&self.access);
        let region = el()
            .key("toast-region")
            .role("region")
            .label("Notifications")
            .pin(None, None, Some(self.inset_right), Some(self.inset_bottom))
            .w(TOAST_WIDTH)
            .h(stack_height)
            .on_hover_change(move |s: &mut S, over, tx: &mut Tx| {
                tx.local_only();
                if over {
                    hover_acc(s).pointer_over(tx);
                } else {
                    hover_acc(s).pointer_left(tx);
                }
            })
            .on_drag(move |s: &mut S, drag: &mut Drag, tx: &mut Tx| {
                tx.local_only();
                match drag.phase {
                    Phase::Down => drag_acc(s).pressed(tx),
                    Phase::Move => {}
                    Phase::Up => drag_acc(s).released(tx),
                }
            })
            .children(cards);

        layer.push(region);
    }
}

fn build_card<S: 'static>(
    p: Paint,
    id: u64,
    toast: &Toast,
    show_content: bool,
    depth: usize,
    access: &HostAccess<S>,
    on_action: &Option<ActionHandler<S>>,
) -> El {
    let k = p.k;
    let role = if toast.tone == Tone::Danger { "alert" } else { "status" };
    let title_style = p.strong();
    let line = title_style.line_px();
    let mut copy = col()
        .key("copy")
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(2.0)
        .child(text(toast.title.clone()).key("title").font(title_style).color(p.text()).wrap());
    if let Some(ref desc) = toast.description {
        copy = copy.child(text(desc.clone()).key("desc").font(p.description()).color(p.muted()).wrap());
    }

    // The mark sits on the title's first line, not the middle of a two-line block.
    let mark = el()
        .key("tone")
        .size(ICON, line)
        .center()
        .child(icon(tone_glyph(toast.tone), ICON).key("glyph").color(tone_ink(p, toast.tone)))
        .a11y_hidden();

    let action_el = toast.action.as_ref().map(|act| {
        let acc = Rc::clone(access);
        let handler = on_action.clone();
        let action_id = act.id.clone();
        row()
            .key("action")
            .role("button")
            .label(act.label.clone())
            .h(ACTION_H)
            // Centred on the title's line, which is shorter than the pill.
            .mt((line - ACTION_H) / 2.0)
            .px(10.0)
            .center()
            .radius(CONTROL_RADIUS)
            .continuous_corners()
            .fill(tint(k, 0.08, 0.05))
            .hover(tint(k, 0.14, 0.09))
            .box_shadow(rim(k, 0.06, 0.08, true))
            .focusable(true)
            .focus_ring(2.0, 1.0, k.c.border_focus)
            .on_press_tx(move |s: &mut S, tx: &mut Tx| {
                if let Some(ref cb) = handler {
                    cb(s, id, &action_id, tx);
                }
                acc(s).dismiss(Some(id), tx);
            })
            .child(text(act.label.clone()).font(ACTION_LABEL).color(p.text()).a11y_hidden())
    });

    let close_el = toast.closable.then(|| {
        let acc = Rc::clone(access);
        row()
            .key("close")
            .role("button")
            .label("Dismiss notification")
            .size(CLOSE, CLOSE)
            .mt((line - CLOSE) / 2.0)
            // Its glyph, not its hit area, lines up with the card's inset.
            .mr(-(CLOSE - CLOSE_GLYPH) / 2.0)
            .center()
            .radius(CONTROL_RADIUS)
            .continuous_corners()
            .hover(tint(k, 0.08, 0.06))
            .focusable(true)
            .focus_ring(2.0, 0.0, k.c.border_focus)
            .on_press_tx(move |s: &mut S, tx: &mut Tx| acc(s).dismiss(Some(id), tx))
            .child(icon(k.glyph.close, CLOSE_GLYPH).color(k.c.icon_faint).a11y_hidden())
    });

    let inner = row()
        .key("inner")
        .w_full()
        .gap(10.0)
        .items_start()
        // Cards behind the front one show only their shell; the stack's spring fades their
        // words back in as it spreads.
        .opacity(content_opacity(show_content, depth))
        .child(mark)
        .child(copy)
        .children(action_el)
        .children(close_el);

    let mut card = row()
        .key(toast_key(id))
        .role(role)
        .label(toast.title.clone())
        .w(TOAST_WIDTH)
        .px(14.0)
        .py(12.0)
        .radius(radius(p))
        .continuous_corners()
        .fill(deck_fill(k, depth))
        .child(inner);
    if let Some(ref desc) = toast.description {
        card = card.description(desc.clone());
    }
    lift(k, card, depth)
}

/// How much of a card's content shows: all of it on the front card and on every card of a spread
/// stack, none on the cards peeking out behind a collapsed one, where it would be sliced.
fn content_opacity(placed: bool, depth: usize) -> f32 {
    if placed && depth == 0 { 1.0 } else { 0.0 }
}

/// A card's corner: the density's largest, so cards read as their own objects.
fn radius(p: Paint) -> f32 {
    p.m.radii.xl
}

/// The deck's grounds, front to back. Cards behind step toward the window they sit over, so the
/// stack recedes rather than muddies.
fn deck_fill(k: &Kit, depth: usize) -> Color {
    let c = &k.c;
    let front = if k.dark { c.surface_raised } else { c.bg_base };
    match (depth, k.dark) {
        (0, _) => front,
        (1, false) => c.layer_01,
        (_, false) => c.layer_02,
        (1, true) => front.mix(c.bg_base, 0.4),
        (_, true) => front.mix(c.bg_base, 0.7),
    }
}

/// A translucent neutral: white at `dark` in dark mode, black at `light` in light mode.
fn tint(k: &Kit, dark: f32, light: f32) -> Color {
    if k.dark { k.light(dark) } else { k.dark_a(light) }
}

/// A half-point ring: outside the shape, or inside it when `inset`.
fn rim(k: &Kit, dark: f32, light: f32, inset: bool) -> Shadow {
    Shadow { spread: 0.5, color: tint(k, dark, light), inset, ..Shadow::default() }
}

/// A card's depth: a wide ambient bloom and a nearer fall (only the front card blooms), a contact
/// line, a luminous half-point rim inside the edge so a clipped card keeps it, and in dark a
/// catch-light along the top.
fn lift(k: &Kit, card: El, depth: usize) -> El {
    let (bloom, ambient, contact) = if k.dark { (0.28, 0.36, 0.42) } else { (0.06, 0.08, 0.06) };
    let soften = if depth == 0 { 1.0 } else { 0.4 };
    let bloom = if depth == 0 { bloom } else { 0.0 };
    let cast = |y: f32, blur: f32, a: f32| Shadow { y, blur, color: k.dark_a(a * soften), ..Shadow::default() };
    let card = card
        .box_shadow(cast(18.0, 44.0, bloom))
        .box_shadow(cast(8.0, 20.0, ambient))
        .box_shadow(cast(1.0, 3.0, contact))
        .box_shadow(rim(k, 0.12, 0.08, true));
    if k.dark {
        card.box_shadow(Shadow { y: 0.5, color: k.light(0.05), inset: true, ..Shadow::default() })
    } else {
        card
    }
}

/// One semantic glyph per tone, all from one stroked family.
fn tone_glyph(tone: Tone) -> &'static Icon {
    match tone {
        Tone::Success => &glyphs::CIRCLE_CHECK,
        Tone::Warning => &glyphs::WARNING,
        Tone::Danger => &glyphs::CIRCLE_X,
        Tone::Accent | Tone::Neutral | Tone::Muted => &glyphs::INFO,
    }
}

fn tone_ink(p: Paint, tone: Tone) -> Color {
    match tone {
        Tone::Neutral => p.k.c.icon_muted,
        other => p.tone_mark(other),
    }
}
#[cfg(test)]
#[path = "toast_tests.rs"]
mod tests;
