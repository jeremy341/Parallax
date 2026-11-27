---
title: "Build from source"
description: "Build the tracker, server and dashboard from the active workspace."
---

Build `parallax`, the command line, and `parallaxd`, the background program, from the active workspace. Installer code and CI packages exist; a production-signed public download is not established by this guide.

## Before you start

- [Rust](https://rustup.rs/), installed with `rustup`.
- Git.
- Access to the repository if its visibility requires it.

:::note
Root CI builds Windows, macOS and Linux artifacts. Check the run for your exact commit; a configured workflow is not a completed run, and compilation does not replace physical capture/low-spec validation.
:::

## Build

```sh
git clone https://github.com/jeremy341/Parallax
cd Parallax/parallax-kairos
cargo build --locked --release -p parallax-cli -p parallax-agent
```

The two programs are written to `target/release/`. On Windows they are `parallax.exe` and `parallaxd.exe`.

## Check that it runs

```sh
./target/release/parallax --version
./target/release/parallax --help
```

Neither command records or changes anything. Read [First look](/docs/first-look/) before you start the background program, and [Install and uninstall](/docs/install/) before you run `parallax install`.

## Local service

The repository's `docs/development.md` describes PostgreSQL setup and the Astro proxy. The Rust API listens on port 8787 while the browser uses port 4321; configure `PUBLIC_URL` to the browser's origin so sign-in and CSRF agree. Mock sign-in is only for isolated local accounts. Use the production HCA configuration before hosting for other people.
