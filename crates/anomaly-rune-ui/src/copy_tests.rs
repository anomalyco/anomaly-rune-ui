use rune::Tx;

use super::*;

#[test]
fn copy_button_state_ticks_for_default_duration() {
    let mut state = CopyButtonState::new();
    let mut tx = Tx::default();
    assert!(!state.is_copied());

    state.trigger_tx(COPY_DURATION, &mut tx);
    assert!(state.is_copied());
    assert!(!state.poll(COPY_DURATION - 0.1));
    assert!(state.is_copied());
    assert!(state.poll(COPY_DURATION));
    assert!(!state.is_copied());
}
