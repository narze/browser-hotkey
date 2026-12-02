# Browser Hotkey

A small macOS menu bar app in Rust for people who use several browsers.

| Shortcut | Action |
| --- | --- |
| Tap **Hyper+C** | Bring the current macOS default browser to the front. If it is already in front, return to the last app observed since launch. |
| Hold **Hyper+C** for at least 450 ms and release | Set the browser in front as the macOS default. Confirm the change if macOS asks. |

Hyper means **Control + Option + Shift + Command**. The shortcut uses the physical C key. Click the globe in the menu bar to see the latest status or quit.

## Install

Requires macOS 12 or later. Download the ZIP for your Mac from [Releases](https://github.com/narze/browser-hotkey/releases), unzip it, and move **Browser Hotkey.app** to Applications. The first release is ad-hoc signed and is not notarized. If macOS blocks it, build from source or use **System Settings → Privacy & Security → Open Anyway** if you trust the download.

If you already use Hyper+C in Keyboard Maestro or another app, disable that shortcut before opening Browser Hotkey. The menu shows a message when macOS reports that the shortcut is in use.

## Build from source

Install Rust 1.85 or later and the Xcode Command Line Tools. From the repository root:

```sh
cargo test --locked
./scripts/build-app.sh
open "target/dist/Browser Hotkey.app"
```

The script packages a native build for the current Mac in `target/dist`.

Browser Hotkey reads the system HTTPS handler on each tap. On a hold, it checks that the foreground app is registered for HTTP and HTTPS and declares itself as an HTML viewer, then uses AppKit to request the change. It uses macOS global hotkeys and does not need Keyboard Maestro, Accessibility, or Input Monitoring.
