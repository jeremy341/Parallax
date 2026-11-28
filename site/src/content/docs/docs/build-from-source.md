---
title: "Build from source"
description: "Build the Parallax command-line tool and background tracker with Rust."
---

Build from source if you want to edit Parallax, use it locally, or try it before a verified download is available for your computer. For the hosted one-line installer, see [Install and uninstall](/docs/install/).

## Before you start

- [Rust](https://rustup.rs/), installed with `rustup`.
- Git.
- Access to the [Parallax repository](https://github.com/jeremy341/Parallax).

The tracker has Windows, macOS, and Linux backends. Building a binary does not verify its tracking behavior on that platform.

## Build

```sh
git clone https://github.com/jeremy341/Parallax
cd Parallax/tracker
cargo build --locked --release -p parallax-cli -p parallax-agent
```

The two programs are written to `target/release/`. On Windows they are `parallax.exe` and `parallaxd.exe`.

## Check that it runs

```sh
./target/release/parallax --version
./target/release/parallax --help
```

Neither command starts tracking. Read [First look](/docs/first-look/) to start in local mode. To sync a source-built tracker with the hosted dashboard, use the explicit server URL in [Install and uninstall](/docs/install/).
