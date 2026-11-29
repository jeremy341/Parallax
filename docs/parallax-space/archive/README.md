# Previous Specs and Research

> Historical/source snapshot. Not current product policy or instructions for coding agents.

[Source in Parallax Space](https://chatgpt.com/space/page_ecb4e9b7462081918eb35236aac3a0aa)

Historical reference, not current policy. The earlier metadata-only design remains useful as a personal mode or legacy policy; it does not qualify as the new recorded-evidence submission workflow. Never relabel old records as recorded evidence.

[Competition and strategy research](competition-and-strategy.md)

# Previous working files

**Competitive research:** [Read the bounty discussion and competitor comparison](competition-and-strategy.md) · [Download Markdown](historical/competition-and-strategy-source.md)

- [Requirements and acceptance](historical/requirements-and-acceptance.md) — All 11 rules, what counts as proof, and decisions that still need an answer.

- [Tracking and API specification](historical/tracking-and-api-specification.md) — The event pipeline, four activity buckets, replay, and dashboard behavior.

- [Privacy and reviewer evidence](historical/privacy-and-reviewer-evidence.md) — Routine data boundaries, the user-approved packet, and access checks.

- [Validation and release](historical/validation-and-release.md) — Test fixtures, measurable pass criteria, and the release record.

- [Pilot and adoption](historical/pilot-and-adoption.md) — Program pilot, rollout stop conditions, and the confirmed-project ledger.

- [Hosting and operations](historical/hosting-and-operations.md) — Target traffic, a load-test plan, recovery, and the $500 budget worksheet.

- [Bounty submission packet](historical/bounty-submission-packet.md) — The final evidence bundle, eligibility checks, and submission readiness.

# Earlier engineering checklist

- [ ] Run the restored server’s test suite against PostgreSQL.

- [ ] Return real activity history from the server so the dashboard can show past days and date ranges.

- [ ] Return when you were active, when an agent was running, and when those periods overlapped. Keep agent-only time out of counted work time.

- [ ] Connect the dashboard to live data. Verify that date ranges, filters, and the activity calendar show recorded activity and that accounts with no history show an empty state.

[Merged dashboard pull request](https://github.com/jeremy341/Parallax/pull/1) · [Parallax feature inventory](https://github.com/jeremy341/Parallax/blob/main/FEATURES.md)

# Build order

## 1. First milestone: live tracking and a pilot

- [ ] **P01 · Confirm a pilot and the counting rule.** Done when a program contact and reviewer agree what counts, how they’ll assess it, and how they’ll confirm the Unified DB record. Get the organizers’ answer on the 1,000-project and 10,000-hour statements in writing.

- [x] **P02 · Verify the restored server.** Done when PostgreSQL migrations and the integration suite run against a disposable database with results saved by commit. [Passing CI at commit `395271c`](https://github.com/jeremy341/Parallax/actions/runs/46065796282).

- [ ] **P03 · Connect the real dashboard.** Done when one actual recording feeds Today, Trends and Projects without demo flags, and date ranges, filters, the activity calendar, and empty accounts show correct data. **Status:** Live data wiring passed with synthetic activity in [PR #5](https://github.com/jeremy341/Parallax/pull/5). A participant recording is still needed to close this item.

- [x] **P04 · Make time totals reconcile.** Done when the API, UI and replay agree on human-only, human + agent, agent-only and unknown time. Count overlap once; never credit agent-only time. Pass fixtures for short sessions, switching projects, parallel devices, retries and offline resync. Verified with automated accounting and replay fixtures on the [integration branch](https://github.com/jeremy341/Parallax/pull/7).

- [ ] **P05 · Validate on real sessions.** Done when beginners and experienced builders run consented pilot sessions and the team records overcount, undercount, and unknown time against self-reports and reviewer assessments. Set expansion thresholds with reviewers.

## 2. Ship an audit path without exposing routine activity

- [ ] Default to collecting only the event metadata needed for timing and project attribution. Keep prompt text, screenshots, keystrokes, and source contents out of routine upload. Show users what is collected, and make pause, export, deletion, and retention controls easy to find.

- [ ] Let users preview and explicitly submit an evidence packet for a specific project. Start with an activity timeline, aggregated signals, Git/test milestones when available, and gaps or low-confidence intervals. Keep routine logs separate from reviewer-visible evidence and restrict reviewer access.

- [ ] Have reviewers independently assess a pilot sample. Measure false positives and false negatives, especially unattended agent runs, multitasking, and beginner work. Treat signals as evidence, not proof of learning. Don’t rank effort by prompt count, token count, code volume, or project complexity.

## 3. Expand only after the pilot works

- [ ] Publish the client, server, and bounty-relevant components under AGPLv3, with setup and contribution docs. Provide a documented adapter interface and choose the first tools based on pilot usage. Start with two high-usage harnesses if the pilot supports it, then add the others without tying scoring to a model vendor.

- [ ] Deliver the central accounts, projects, Git integration, public-by-default profiles, and dashboard updates. Clearly separate information users choose to show on a profile from private activity and audit evidence.

- [ ] Package and smoke-test Windows, macOS, and Linux builds, including a low-spec Windows machine. Measure capture overhead, battery, memory, disk, and reliability during sleep, restart, and offline periods.

- [ ] Load-test and price the server for **15,488 monthly active users and 109,759 logged hours/month** with a **$500/month cap**. Use compact event batches and rollups; include database, storage, backups, and bandwidth in the cost estimate.

## 4. Turn usage into accepted projects

- [ ] Get the pilot’s first accepted records into the Unified DB before scaling adoption. Reconcile Parallax’s records against accepted projects and hours, including duplicates, rejected cases, and corrections.

- [ ] Track rollout in stages: first accepted record, first cohort, then participating programs and accepted totals. Report weighted projects and accepted hours separately against **1,000** and **10,000**.

- [ ] Agree on a submission lead if entering as a team. Check contractor/staff rules and record any YSWS incentives that would be deducted from a winning payout. Assemble the rule-by-rule evidence, releases, pilot results, cost measurements, and confirmed DB totals before claiming the bounty.
