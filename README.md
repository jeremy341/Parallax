# Parallax

Parallax is a local project time tracker. It uses foreground activity and input to estimate focus time, with agent runtime reported separately when agent integrations are enabled.

## Windows quick start

From the repository root, build and start the tracker in local mode:

```powershell
cd tracker
cargo build --locked --release -p parallax-cli -p parallax-agent
Start-Process -FilePath .\target\release\parallaxd.exe -ArgumentList '--local' -WindowStyle Hidden
.\target\release\parallax.exe status
```

Work in a project, then run `.\target\release\parallax.exe report` or `.\target\release\parallax.exe verify` from `tracker/`. Use `pause 30m` and `resume` with the same executable to control tracking. To stop the daemon, choose **Quit Parallax** from its tray menu.

`tracker/` contains the active Rust workspace. `upstream-reference/` is the pinned upstream source snapshot. See the [tracker README](tracker/README.md) for setup and [the notice](tracker/NOTICE.md) for upstream attribution.
