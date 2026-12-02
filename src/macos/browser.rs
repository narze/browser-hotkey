use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2_app_kit::{NSRunningApplication, NSWorkspace, NSWorkspaceOpenConfiguration};
use objc2_foundation::{NSArray, NSBundle, NSDictionary, NSError, NSString, NSURL, ns_string};

use super::{complete_default_change, report};

#[derive(Clone, Copy)]
pub enum Scheme {
    Https,
    Http,
}

impl Scheme {
    fn name(self) -> &'static NSString {
        match self {
            Self::Https => ns_string!("https"),
            Self::Http => ns_string!("http"),
        }
    }

    fn sample_url(self) -> Retained<NSURL> {
        let url = match self {
            Self::Https => ns_string!("https://example.com"),
            Self::Http => ns_string!("http://example.com"),
        };
        NSURL::URLWithString(url).expect("built-in HTTP(S) URL is valid")
    }
}

pub fn default_for(workspace: &NSWorkspace, scheme: Scheme) -> Option<Retained<NSURL>> {
    workspace.URLForApplicationToOpenURL(&scheme.sample_url())
}

pub fn same_application(left: &NSURL, right: &NSURL) -> bool {
    if left == right {
        return true;
    }
    let left = left
        .URLByResolvingSymlinksInPath()
        .and_then(|url| url.path());
    let right = right
        .URLByResolvingSymlinksInPath()
        .and_then(|url| url.path());
    left.is_some() && left == right
}

fn is_default(workspace: &NSWorkspace, browser: &NSURL, scheme: Scheme) -> bool {
    default_for(workspace, scheme).is_some_and(|default| same_application(&default, browser))
}

pub fn activate(workspace: &NSWorkspace, application: &NSURL) {
    let config = NSWorkspaceOpenConfiguration::new();
    config.setActivates(true);
    config.setAddsToRecentItems(false);
    // Open the application itself so the shortcut never sends it a URL.
    let done = RcBlock::new(|_: *mut NSRunningApplication, error: *mut NSError| {
        if let Some(error) = error_description(error) {
            DispatchQueue::main().exec_async(move || report(&error));
        }
    });
    workspace.openApplicationAtURL_configuration_completionHandler(
        application,
        &config,
        Some(&done),
    );
}

pub fn can_set_default(workspace: &NSWorkspace, application: &NSURL) -> bool {
    let Some(bundle) = NSBundle::bundleWithURL(application) else {
        return false;
    };
    // Hammerspoon declares browser types for URL automation.
    if bundle.bundleIdentifier().as_deref() == Some(ns_string!("org.hammerspoon.Hammerspoon")) {
        return false;
    }
    declares_html_viewer(&bundle)
        && [Scheme::Https, Scheme::Http].into_iter().all(|scheme| {
            workspace
                .URLsForApplicationsToOpenURL(&scheme.sample_url())
                .iter()
                .any(|candidate| same_application(&candidate, application))
        })
}

fn declares_html_viewer(bundle: &NSBundle) -> bool {
    let Some(types) = bundle
        .objectForInfoDictionaryKey(ns_string!("CFBundleDocumentTypes"))
        .and_then(|value| value.downcast::<NSArray>().ok())
    else {
        return false;
    };

    types.iter().any(|entry| {
        let Ok(entry) = entry.downcast::<NSDictionary>() else {
            return false;
        };
        let string = |key| {
            entry
                .objectForKey(key)
                .and_then(|value| value.downcast::<NSString>().ok())
        };
        let array_contains = |key, expected| {
            entry
                .objectForKey(key)
                .and_then(|value| value.downcast::<NSArray>().ok())
                .is_some_and(|values| {
                    values
                        .iter()
                        .any(|value| value.downcast::<NSString>().ok().as_deref() == Some(expected))
                })
        };
        string(ns_string!("CFBundleTypeRole")).as_deref() == Some(ns_string!("Viewer"))
            && !matches!(
                string(ns_string!("LSHandlerRank")).as_deref(),
                Some(rank) if rank == ns_string!("Alternate") || rank == ns_string!("None")
            )
            && (array_contains(ns_string!("LSItemContentTypes"), ns_string!("public.html"))
                || array_contains(ns_string!("CFBundleTypeExtensions"), ns_string!("html")))
    })
}

pub fn set_default(workspace: &NSWorkspace, browser: &NSURL, name: String) {
    if is_default(workspace, browser, Scheme::Https) && is_default(workspace, browser, Scheme::Http)
    {
        complete_default_change(&format!("{name} is already the default browser"));
    } else {
        set_scheme(workspace, browser, name, Scheme::Https);
    }
}

fn set_scheme(workspace: &NSWorkspace, browser: &NSURL, name: String, scheme: Scheme) {
    if is_default(workspace, browser, scheme) {
        continue_change(workspace, browser, name, scheme);
        return;
    }
    let Some(path) = browser.path().map(|path| path.to_string()) else {
        complete_default_change("The browser has no application path");
        return;
    };
    let done = RcBlock::new(move |error: *mut NSError| {
        let error = error_description(error);
        let path = path.clone();
        let name = name.clone();
        DispatchQueue::main().exec_async(move || {
            if let Some(error) = error {
                complete_default_change(&format!("Could not set {name} as default: {error}"));
            } else {
                continue_change(
                    &NSWorkspace::sharedWorkspace(),
                    &NSURL::fileURLWithPath_isDirectory(&NSString::from_str(&path), true),
                    name,
                    scheme,
                );
            }
        });
    });
    workspace.setDefaultApplicationAtURL_toOpenURLsWithScheme_completionHandler(
        browser,
        scheme.name(),
        Some(&done),
    );
}

fn continue_change(workspace: &NSWorkspace, browser: &NSURL, name: String, scheme: Scheme) {
    match scheme {
        Scheme::Https => set_scheme(workspace, browser, name, Scheme::Http),
        Scheme::Http => {
            if is_default(workspace, browser, Scheme::Https)
                && is_default(workspace, browser, Scheme::Http)
            {
                complete_default_change(&format!("Default browser set to {name}"));
            } else {
                complete_default_change(&format!(
                    "macOS did not confirm {name} as the default browser"
                ));
            }
        }
    }
}

fn error_description(error: *mut NSError) -> Option<String> {
    // AppKit supplies a nullable, live NSError for the duration of the callback.
    unsafe { error.as_ref() }.map(|error| error.localizedDescription().to_string())
}
