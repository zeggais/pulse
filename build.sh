#!/bin/sh
set -eu
cd "$(dirname "$0")"
if [ -x .tools/cargo/bin/cargo ]; then
    export CARGO_HOME="$PWD/.tools/cargo" RUSTUP_HOME="$PWD/.tools/rustup"
    export PATH="$CARGO_HOME/bin:$PATH"
fi
cargo build --release --locked
app=Pulse.app/Contents
mkdir -p "$app/MacOS" "$app/Resources"
cp Info.plist "$app/"
cp Pulse.icns "$app/Resources/"
cp target/release/pulse "$app/MacOS/Pulse"
codesign --force --sign - Pulse.app
codesign --verify --strict Pulse.app
