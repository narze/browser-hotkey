use std::time::Duration;

use browser_hotkey::{Shortcut, ShortcutAction};

#[test]
fn a_tap_switches_to_the_default_browser() {
    let mut shortcut = Shortcut::default();
    shortcut.press(Duration::from_secs(1));

    assert_eq!(
        shortcut.release(Duration::from_millis(1100)),
        Some(ShortcutAction::ToggleBrowser)
    );
}

#[test]
fn a_hold_sets_the_default_once_even_if_key_down_repeats() {
    let mut shortcut = Shortcut::default();
    shortcut.press(Duration::from_secs(1));
    shortcut.press(Duration::from_millis(1400));

    assert_eq!(
        shortcut.release(Duration::from_millis(1450)),
        Some(ShortcutAction::SetDefaultBrowser)
    );
    assert_eq!(shortcut.release(Duration::from_millis(1500)), None);
}
