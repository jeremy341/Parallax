---
title: "Build from source"
description: "There is no installer yet. Build both programs with Rust."
---

There is no installer and no download yet. You build two programs from source: `parallax`, the command line, and `parallaxd`, the background program.

## Before you start

- [Rust](https://rustup.rs/), installed with `rustup`.
- Git.
- Access to the repository. It is private at the moment, so cloning only works if you have been given access.

:::note
The build has been checked on Windows. Code for macOS and Linux is in the repository, but this copy has not been built or run there.
:::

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

Neither command records or changes anything. Read [First look](/docs/first-look/) before you start the background program, and [Install and uninstall](/docs/install/) before you run `parallax install`.
