//! The settle guard behind [`super::DecisionCard`]: approval stays off until a fresh prompt has
//! been on screen for its settle duration, so a pointer already moving or a held Return never
//! answers it.

use rune::Tx;
use rune::machine::{Attempt, Effects, Seq};

/// How long a fresh prompt ignores approval, in seconds on [`Tx::clock`]: longer than a double
/// click or a key's auto-repeat delay, short enough that nobody waits on it.
pub const DEFAULT_SETTLE_SECS: f64 = 0.4;

/// Where a [`SettleGuard`] stands: no prompt, a prompt settling until `ready_at` (seconds on
/// [`Tx::clock`]), or a prompt that has been still long enough to answer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SettlePhase {
    #[default]
    Idle,
    Armed { attempt: Attempt, ready_at: f64 },
    Ready,
}

/// What happens to a [`SettleGuard`]: a prompt appears or changes, its timer comes due, it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SettleEvent {
    Arm { now: f64 },
    Due { attempt: Attempt, now: f64 },
    Reset,
}

/// What a [`SettleGuard`] asks of its caller: wake the window then ([`Tx::wake_at`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SettleEffect {
    WakeAt(f64),
}

/// Click armor for a prompt: approval stays off until the prompt has been on screen for its
/// settle duration. A timer whose attempt the guard no longer holds changes nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SettleGuard {
    phase: SettlePhase,
    seq: Seq,
    secs: f64,
}

impl Default for SettleGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl SettleGuard {
    /// An idle guard that settles for [`DEFAULT_SETTLE_SECS`].
    pub fn new() -> Self {
        Self { phase: SettlePhase::Idle, seq: Seq::default(), secs: DEFAULT_SETTLE_SECS }
    }

    /// An idle guard that settles for `secs`; a negative or non-finite duration keeps the default.
    pub fn with_duration(secs: f64) -> Self {
        let secs = if secs.is_finite() && secs >= 0.0 { secs } else { DEFAULT_SETTLE_SECS };
        Self { secs, ..Self::new() }
    }

    pub fn phase(&self) -> SettlePhase {
        self.phase
    }

    /// The one transition. Arming starts a fresh attempt; a clock that isn't finite leaves it idle.
    pub fn step(&mut self, event: SettleEvent) -> Effects<SettleEffect> {
        match (self.phase, event) {
            (_, SettleEvent::Arm { now }) if !now.is_finite() => self.phase = SettlePhase::Idle,
            (_, SettleEvent::Arm { now }) => {
                let (attempt, ready_at) = (self.seq.next(), now + self.secs);
                self.phase = SettlePhase::Armed { attempt, ready_at };
                return Effects::one(SettleEffect::WakeAt(ready_at));
            }
            (SettlePhase::Armed { attempt, ready_at }, SettleEvent::Due { attempt: due, now })
                if attempt == due && now >= ready_at =>
            {
                self.phase = SettlePhase::Ready;
            }
            (_, SettleEvent::Reset) => self.phase = SettlePhase::Idle,
            _ => {}
        }
        Effects::none()
    }

    /// A prompt appeared at `now`: pass the returned [`SettleEffect::WakeAt`] to [`Tx::wake_at`].
    pub fn arm(&mut self, now: f64) -> Effects<SettleEffect> {
        self.step(SettleEvent::Arm { now })
    }

    /// [`Self::arm`] at [`Tx::clock`], carrying its wake out.
    pub fn arm_tx(&mut self, tx: &mut Tx) {
        self.arm(tx.clock()).into_iter().for_each(|SettleEffect::WakeAt(due)| tx.wake_at(due));
    }

    /// Feeds the current attempt's timer at `now`. Returns `true` only as the guard becomes
    /// ready, so a poll hook built on it asks for one frame.
    pub fn tick(&mut self, now: f64) -> bool {
        let SettlePhase::Armed { attempt, .. } = self.phase else { return false };
        let _ = self.step(SettleEvent::Due { attempt, now });
        self.is_ready()
    }

    /// The prompt went away.
    pub fn reset(&mut self) {
        let _ = self.step(SettleEvent::Reset);
    }

    pub fn is_ready(&self) -> bool {
        self.phase == SettlePhase::Ready
    }

    /// Seconds until approval opens: the whole duration while idle, none once ready.
    pub fn remaining(&self, now: f64) -> f64 {
        match self.phase {
            SettlePhase::Armed { ready_at, .. } if now.is_finite() => (ready_at - now).clamp(0.0, self.secs),
            SettlePhase::Idle | SettlePhase::Armed { .. } => self.secs,
            SettlePhase::Ready => 0.0,
        }
    }
}
