# W8 Platform Lifecycle Privacy and Cost

[Source in Parallax Space](https://chatgpt.com/space/page_0fb65f642ba48191b070301045ed0531)

**Partial · 29 November 2026.** Builds and installer/docs are in place; physical recording, lifecycle and cost gates remain open.

Validate the release that users would actually install, including a low-spec Windows laptop, macOS and Linux. Measure the recorder and deterministic marker processing separately from the metadata tracker. No model training, inference service or model API budget is part of Parallax.

The server can enforce a minimum agent version with `PARALLAX_MIN_AGENT_VERSION` (unset means no version floor). `PARALLAX_LATEST_AGENT_VERSION` can identify the latest signed agent release in the update-required response; when unset it uses the workspace release version. A below-minimum event upload receives HTTP 426 before event or credit writes. The daemon keeps recording to its local queue; when self-updates are enabled, its signed-release updater verifies the update before restarting and resuming uploads. Historical accounting remains governed by [W1](w1-policy-consent-and-data-contracts.md) and [W4](w4-accounting-coverage-and-time-cuts.md).

[Back to the phase checklist](../checklist.md) · [Implementation documents](../implementation.md)

# What is in place

- [x] GitHub PR checks cover Rust, site and extension. The Nest artifact build passed. Public one-line install paths are documented; neither CI nor the presence of an installer proves the physical release matrix.

- [x] The plan has scenario estimates, not a measured all-in cost or proof that all platforms meet the same capture guarantees.

# Work still open

- [ ] On each supported OS check signing, installation, update/uninstall, offline recovery, permissions, restart, deletion, expiry, and backup restore without resurrecting revoked data.

- [ ] Audit shipped dependencies and product network calls for AI SDKs, model runtimes and inference endpoints. Verify the tracking and submission/review flows do not need a model, provider credentials or a running coding agent. Use the expected Parallax network services for the end-to-end test; this is not a claim that submission itself works offline.

- [ ] Measure text readability, CPU/RAM/battery, bytes per hour, outage behavior and review effort on real recorded sessions.

- [ ] Validate an all-in forecast below $500/month at 15,488 monthly active users and 109,759 tracked hours/month. Include storage, egress/operations, backups, processing and headroom.

# Done when

Publish the physical matrix and measurements against the budget. Do not promote a simulated, unsigned or untested case to production-ready.

# Sources

[Consolidated plan, workstream W8](../archive/plan-2026-11-28/01-consolidated-implementation-plan.md) · [PR validation](https://github.com/jeremy341/Parallax/actions/runs/46282126083) · [Nest artifact build](https://github.com/jeremy341/Parallax/actions/runs/46282731673) · [Public install](https://parallax.dino.icu/install)
