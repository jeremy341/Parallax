#!/bin/bash
# `cargo check` and the tests of the whole desktop crate on Linux. Only for a throwaway container, see README.md.
set -euo pipefail
[ -f /.dockerenv ] || { echo "Run this in a container." >&2; exit 1; }

export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq --no-install-recommends build-essential pkg-config libwebkit2gtk-4.1-dev libgtk-3-dev \
    librsvg2-dev libxdo-dev libssl-dev libayatana-appindicator3-dev libdbus-1-dev >/dev/null

# A copy, because the build writes beside the sources and they are mounted read-only.
mkdir -p /tmp/desktop
tar -C /src/apps/desktop --exclude=node_modules --exclude=target --exclude=build -cf - . | tar -C /tmp/desktop -xf -
# What the built pages would be: the check does not read them.
mkdir -p /tmp/desktop/build && echo '<!doctype html>' >/tmp/desktop/build/index.html

export CARGO_TARGET_DIR=/tmp/target CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --manifest-path /tmp/desktop/src-tauri/Cargo.toml --locked -j 3 --lib
