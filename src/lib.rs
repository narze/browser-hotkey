use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutAction {
    ToggleBrowser,
    SetDefaultBrowser,
}

pub const HOLD_DURATION: Duration = Duration::from_millis(450);

#[derive(Default)]
pub struct Shortcut {
    pressed_at: Option<Duration>,
}

impl Shortcut {
    pub fn press(&mut self, now: Duration) {
        self.pressed_at.get_or_insert(now);
    }

    pub fn release(&mut self, now: Duration) -> Option<ShortcutAction> {
        let elapsed = now.checked_sub(self.pressed_at.take()?)?;
        Some(if elapsed < HOLD_DURATION {
            ShortcutAction::ToggleBrowser
        } else {
            ShortcutAction::SetDefaultBrowser
        })
    }
}
