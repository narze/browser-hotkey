mod browser;

use std::cell::RefCell;
use std::ptr::NonNull;
use std::time::Instant;

use block2::RcBlock;
use browser_hotkey::{Shortcut, ShortcutAction};
use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{Code, HotKey, Modifiers},
};
use objc2::{MainThreadMarker, rc::Retained, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSImage, NSMenu, NSMenuItem,
    NSRunningApplication, NSStatusBar, NSVariableStatusItemLength, NSWorkspace,
    NSWorkspaceApplicationKey, NSWorkspaceDidActivateApplicationNotification,
};
use objc2_foundation::{NSNotification, NSOperationQueue, NSString, ns_string};

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

struct State {
    started: Instant,
    shortcut: Shortcut,
    current: Option<Retained<NSRunningApplication>>,
    previous: Option<Retained<NSRunningApplication>>,
    status: Retained<NSMenuItem>,
    changing_default: bool,
}

impl State {
    fn record_activation(&mut self, app: Retained<NSRunningApplication>) {
        if app.activationPolicy() == NSApplicationActivationPolicy::Regular
            && self.current.as_ref().is_none_or(|current| current != &app)
        {
            self.previous = self.current.replace(app);
        }
    }
}

pub fn run() {
    let mtm = MainThreadMarker::new().expect("AppKit must run on the main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let status_item =
        NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
    if let Some(button) = status_item.button(mtm) {
        if let Some(icon) = NSImage::imageWithSystemSymbolName_accessibilityDescription(
            ns_string!("globe"),
            Some(ns_string!("Browser Hotkey")),
        ) {
            button.setImage(Some(&icon));
        } else {
            button.setTitle(ns_string!("Browser"));
        }
        button.setToolTip(Some(ns_string!("Browser Hotkey")));
    }

    let menu = NSMenu::new(mtm);
    let status = menu_label(&menu, "Browser Hotkey", mtm);
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    menu_label(&menu, "Tap Hyper+C to switch", mtm);
    menu_label(&menu, "Hold Hyper+C to set default", mtm);
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    // NSApplication handles terminate:, which takes one sender argument.
    let quit = unsafe {
        menu.addItemWithTitle_action_keyEquivalent(
            ns_string!("Quit Browser Hotkey"),
            Some(sel!(terminate:)),
            ns_string!(""),
        )
    };
    /* NSApplication is retained for the duration of the event loop. */
    unsafe { quit.setTarget(Some(&app)) };
    status_item.setMenu(Some(&menu));

    let workspace = NSWorkspace::sharedWorkspace();
    let mut state = State {
        started: Instant::now(),
        shortcut: Shortcut::default(),
        current: None,
        previous: None,
        status,
        changing_default: false,
    };
    if let Some(front) = workspace.frontmostApplication() {
        state.record_activation(front);
    }
    STATE.with_borrow_mut(|slot| *slot = Some(state));

    let center = workspace.notificationCenter();
    let activation = RcBlock::new(|notification: NonNull<NSNotification>| {
        // Notification Center supplies a live notification for this invocation.
        let notification = unsafe { notification.as_ref() };
        if let Some(app) = notification
            .userInfo()
            .and_then(|info| info.objectForKey(unsafe { NSWorkspaceApplicationKey }))
            .and_then(|app| app.downcast::<NSRunningApplication>().ok())
        {
            STATE.with_borrow_mut(|state| {
                if let Some(state) = state {
                    state.record_activation(app);
                }
            });
        }
    });
    // Observe AppKit's activation notification on the main queue.
    let observer = unsafe {
        center.addObserverForName_object_queue_usingBlock(
            Some(NSWorkspaceDidActivateApplicationNotification),
            None,
            Some(&NSOperationQueue::mainQueue()),
            &activation,
        )
    };

    let hotkey = HotKey::new(
        Some(Modifiers::META | Modifiers::ALT | Modifiers::CONTROL | Modifiers::SHIFT),
        Code::KeyC,
    );
    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        if event.id == hotkey.id() {
            handle_hotkey(event.state);
        }
    }));
    let hotkey = GlobalHotKeyManager::new().and_then(|manager| {
        manager.register(hotkey)?;
        Ok(manager)
    });
    match &hotkey {
        Ok(_) => report("Hyper+C is ready"),
        Err(error) => {
            eprintln!("Browser Hotkey could not register Hyper+C: {error}");
            report("Hyper+C is unavailable. Free it and reopen the app.");
        }
    }

    app.run();

    drop(hotkey);
    // This token was returned by the same notification center above.
    unsafe { center.removeObserver(observer.as_ref()) };
    STATE.with_borrow_mut(|state| *state = None);
}

fn menu_label(menu: &NSMenu, title: &str, mtm: MainThreadMarker) -> Retained<NSMenuItem> {
    let item = NSMenuItem::new(mtm);
    item.setTitle(&NSString::from_str(title));
    item.setEnabled(false);
    menu.addItem(&item);
    item
}

fn handle_hotkey(edge: HotKeyState) {
    let action = STATE.with_borrow_mut(|state| {
        let state = state.as_mut()?;
        let now = state.started.elapsed();
        match edge {
            HotKeyState::Pressed => {
                state.shortcut.press(now);
                None
            }
            HotKeyState::Released => state.shortcut.release(now),
        }
    });
    match action {
        Some(ShortcutAction::ToggleBrowser) => toggle_browser(),
        Some(ShortcutAction::SetDefaultBrowser) => set_front_browser(),
        None => {}
    }
}

fn toggle_browser() {
    let workspace = NSWorkspace::sharedWorkspace();
    let Some(default) = browser::default_for(&workspace, browser::Scheme::Https) else {
        report("macOS has no default web browser");
        return;
    };
    let front = workspace.frontmostApplication();
    let previous = STATE.with_borrow_mut(|state| {
        let state = state
            .as_mut()
            .expect("shortcut is registered after state setup");
        if let Some(front) = front.clone() {
            state.record_activation(front);
        }
        state.previous.clone()
    });

    if front
        .and_then(|app| app.bundleURL())
        .is_some_and(|url| browser::same_application(&url, &default))
    {
        let Some(previous) = previous.filter(|app| !app.isTerminated()) else {
            report("No previous app to return to");
            return;
        };
        if let Some(url) = previous.bundleURL() {
            browser::activate(&workspace, &url);
        }
    } else {
        browser::activate(&workspace, &default);
    }
}

fn set_front_browser() {
    let workspace = NSWorkspace::sharedWorkspace();
    let Some(app) = workspace.frontmostApplication() else {
        report("No frontmost app found");
        return;
    };
    let name = app
        .localizedName()
        .map_or_else(|| String::from("This app"), |name| name.to_string());
    let Some(url) = app
        .bundleURL()
        .filter(|url| browser::can_set_default(&workspace, url))
    else {
        report(&format!("{name} is not a supported browser"));
        return;
    };

    let should_start = STATE.with_borrow_mut(|state| {
        let state = state
            .as_mut()
            .expect("shortcut is registered after state setup");
        !std::mem::replace(&mut state.changing_default, true)
    });
    if should_start {
        report(&format!("Checking default browser for {name}…"));
        browser::set_default(&workspace, &url, name);
    }
}

fn report(message: &str) {
    eprintln!("{message}");
    STATE.with_borrow(|state| {
        if let Some(state) = state {
            state.status.setTitle(&NSString::from_str(message));
        }
    });
}

fn complete_default_change(message: &str) {
    STATE.with_borrow_mut(|state| {
        if let Some(state) = state {
            state.changing_default = false;
        }
    });
    report(message);
}
