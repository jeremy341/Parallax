# Parallax bounty requirements and acceptance

**Goal:** be the first qualifying tracker for Hack Club’s $10,000 bounty. Official launch criterion: **1,000 weighted projects in the Unified Projects DB**. Zach separately said **10,000 tracked hours must make it into the YSWS DB**. Track both independently until the organizers clarify the relationship in writing. No calendar deadline was stated. The editable checklist in the Parallax Space is the source of truth for task status; this file defines evidence.

| ID | What Zach requires | Evidence Parallax needs before marking done |
|---|---|---|
| R01 | AGPLv3 open source | Public tagged source for all bounty components, license files and dependency/notice inventory, reproducible build instructions. |
| R02 | Accurately track productive struggle for teenagers building with AI | Human-time estimate validated against labeled sessions, reviewer comparison and beginner/fairness breakdown. Separate measured and uncertain time. |
| R03 | Valuable without program incentives | Testers use it for their own projects and report that the Today/Trends views help them understand habits or improve. |
| R04 | Passive, including bursts and project switching | Fresh-install smoke test: no manual timer; short and long sessions, idle, and switching map to the right project without double counting. |
| R05 | Central service with accounts, public-by-default user profiles, projects, Git and real-time stats | Two-user acceptance test plus an update-latency report from ingest to dashboard. Public profiles expose only the approved fields. |
| R06 | Privacy-conscious people would install it | Data inventory, default-payload review, contributor/tester feedback, and verified pause, exclusion, export, and deletion. |
| R07 | All models and harnesses, or popular ones plus a plugin path | Coverage matrix tied to pilot usage; adapter spec, sample adapter, fixtures, and graceful behavior on unsupported versions. |
| R08 | Windows, macOS and Linux, including low-spec hardware | Signed install/start-at-login/update/uninstall smoke tests, a real low-spec Windows benchmark, and idle footprint numbers. |
| R09 | Trustworthy submitted hours | Replayable totals with explicit unknown, consistency across dashboard and export, independently reviewed error cases, and documented limitations. |
| R10 | External audit of submitted hours | Reviewer can open an explicitly submitted packet, reconcile credited time, inspect gaps, and record a verdict without access to private routine history. |
| R11 | At most $500/month at 15,488 MAU and 109,759 logged hours/month | Versioned load scenario, measured results, infrastructure prices and all-in monthly estimate with margin. |

## Decision log

| Decision | Proposed default | What closes it |
|---|---|---|
| Award counting | Never infer that 1 weighted project equals 10 hours | Authorized answer covering weights, qualifying hours, duplicates and DB reporting |
| Audit standard | Evidence packet, no continuous recordings | Program reviewers agree what is sufficient and complete an independent pilot |
| Human time | Bounded capture with an explicit unknown bucket | Replay and participant validation meet agreed gates |
| Dashboard | Replace demo data through existing endpoints before adding features | Real two-device recording appears correctly across the app |
| Licensing | Keep an open-source release gate | Verify source provenance, repository license and notices before release |

Sources: [Zach’s announcement](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795045121671029), [projects clarification](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795045523264749?thread_ts=1795045121.671029&cid=C01FXNNF6F2), [hours clarification](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795045778156379?thread_ts=1795045121.671029&cid=C01FXNNF6F2), [no deadline](https://hackclub.slack.com/archives/C0C78SG9L/p1795288393406019?thread_ts=1795045430.905499&cid=C0C78SG9L).
