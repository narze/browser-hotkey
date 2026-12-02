#!/bin/sh
set -eu

cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=12.0
case "$(uname -m)" in
    arm64) target=aarch64-apple-darwin ;;
    x86_64) target=x86_64-apple-darwin ;;
    *) echo "This script requires macOS on Apple Silicon or Intel." >&2; exit 1 ;;
esac

# The explicit target and target directory keep the binary path predictable.
cargo build --release --locked --target "$target" --target-dir target
app="target/dist/Browser Hotkey.app"
archive="target/dist/Browser-Hotkey-$target.zip"
mkdir -p "$app/Contents/MacOS"
install -m 755 "target/$target/release/browser-hotkey" "$app/Contents/MacOS/browser-hotkey"
install -m 644 packaging/Info.plist "$app/Contents/Info.plist"
/usr/bin/codesign --force --sign - "$app"
/usr/bin/ditto -c -k --sequesterRsrc --keepParent "$app" "$archive"
printf '\n%s\n%s\n' "$app" "$archive"
