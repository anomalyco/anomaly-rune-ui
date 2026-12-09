use super::*;

#[test]
fn dev_sits_between_beta_and_nightly_and_wears_the_early_ink() {
    assert_eq!(Channel::ALL.map(Channel::label), ["Stable", "Beta", "Dev", "Nightly"]);
    assert_eq!(Channel::Dev.tone(), Channel::Nightly.tone());
    assert_ne!(Channel::Dev.tone(), Channel::Stable.tone());
}

#[test]
fn downloading_and_disabled_say_their_own_words_and_offer_their_own_buttons() {
    let downloading = UpdateStatus::Downloading;
    assert_eq!(downloading.line(), ("Downloading update…".to_owned(), Tone::Muted));
    assert_eq!(downloading.action(), ("Downloading…", false, false));

    // A disabled updater is quiet, not a failure, and its reason is the app's own sentence.
    let disabled = UpdateStatus::Disabled { reason: "Updates run from the dev build only.".to_owned() };
    assert_eq!(disabled.line(), ("Updates run from the dev build only.".to_owned(), Tone::Muted));
    assert_eq!(disabled.action(), ("Disabled", false, false));

    // Every state owns a distinct key, so a status swaps whole instead of dissolving.
    let keys = [
        UpdateStatus::UpToDate.key(),
        UpdateStatus::Checking.key(),
        UpdateStatus::Downloading.key(),
        UpdateStatus::Available { version: "2.5".to_owned() }.key(),
        UpdateStatus::Disabled { reason: "off".to_owned() }.key(),
        UpdateStatus::Failed { reason: "offline".to_owned() }.key(),
    ];
    let mut unique = keys.to_vec();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), keys.len());
}