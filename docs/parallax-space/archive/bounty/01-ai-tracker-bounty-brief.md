# Hack Club AI Tracker bounty: brief and source guide

Public Slack snapshot: **27 November 2026**. This is a synthesis, not a new set of rules. Zach Latta's original posts and clarifications are reproduced separately.

## The bounty

**$10,000 USD** for the first qualifying open-source tool that measures time teenagers spend in productive struggle while building with AI. Zach said there is [no calendar deadline](https://hackclub.slack.com/archives/C0C78SG9L/p1795288393406019?thread_ts=1795045430.905499&cid=C0C78SG9L). The tool can be new or an improvement to Hackatime or Lapse. It does not have to be built on Hackatime. [Original announcement](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795045121671029) · [Earlier vision post](https://hackclub.slack.com/archives/C01FXNNF6F2/p1794951285026219)

### What actually wins

- The original post and a direct clarification say **1,000 weighted projects in the Hack Club Unified Projects DB**. Raw hours, installations, or local logs alone do not count: programs need to use the tool and the projects need to make it into the database. [Projects clarification](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795045523264749?thread_ts=1795045121.671029&cid=C01FXNNF6F2)
- Zach also says **10,000 hours must actually make it into the YSWS DB**. Both statements are preserved in the verbatim file. I did not find an authoritative conversion or a statement that one number replaces the other. Confirm what qualifies, how weighted projects are counted, and which database records count before relying on an adoption target. [Hours clarification](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795045778156379?thread_ts=1795045121.671029&cid=C01FXNNF6F2)
- I did not find a Zach-authored winner announcement in the public sources reviewed. That does not verify the current status. [Community progress discussion](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795697127142249)

## Zach's 11 requirements, condensed

| # | Requirement | What to demonstrate |
|---|---|---|
| 1 | Open source under **AGPLv3** | A public, appropriately licensed codebase. |
| 2 | Accurately track productive struggle | Measure what the person does to build and learn, not merely agent runtime. |
| 3 | Valuable on its own | Users want it for self-improvement even if they never submit to a Hack Club program. |
| 4 | Passive tracking | Works without remembering a manual timer, including short sessions and project switching. |
| 5 | Central server | Accounts, public-by-default user profiles, projects, Git integration, and a dashboard that updates in real time. |
| 6 | Privacy-friendly | Most privacy-conscious users would feel comfortable installing and using it. |
| 7 | AI model and harness coverage | All models and harnesses, or the popular ones initially with a plugin path for the rest. |
| 8 | Platform and hardware support | Windows, macOS, Linux, and low-spec computers. |
| 9 | Trustworthiness | Submitted time should closely match actual hours of productive struggle, not inflated time or unreported AI use. |
| 10 | External auditability | Program authors, reviewers, or Fraud Squad can validate submitted hours. Logged and submitted hours may have different privacy guarantees. |
| 11 | Hosting at scale | At most **$500/month** for **15,488 monthly active users** logging **109,759 hours/month**. |

Source: [Zach's original requirements](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795045121671029).

## Official clarifications

- **Passive does not mean one specific design.** Zach said a sufficiently good lookback mode could count if it satisfies the original passive-use story. Journaling can be valid evidence for YSWS generally, but the bounty itself is for passive tracking. [Lookback](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795045644256149?thread_ts=1795045121.671029&cid=C01FXNNF6F2) · [Journaling](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795061974111769?thread_ts=1795045121.671029&cid=C01FXNNF6F2)
- **Measure human effort without penalizing beginners.** Zach distinguished time spent working on the project from autonomous agent runtime. He said beginner progress is as valuable as advanced progress. He suggested starting with basic time tracking before trying to infer productive struggle. [Runtime](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795060641291879?thread_ts=1795045121.671029&cid=C01FXNNF6F2) · [Beginners](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795061754832879?thread_ts=1795045121.671029&cid=C01FXNNF6F2) · [Start with tracking](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795059459178809?thread_ts=1795045121.671029&cid=C01FXNNF6F2)
- **Privacy examples are not mandates.** The original post distinguishes routine local logging from evidence explicitly submitted for review. Zach discussed a possible local-only webcam approach with user review before submission. Neither webcam recording nor screenshots are required by the original rules. [Privacy discussion](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795057878009229?thread_ts=1795045121.671029&cid=C01FXNNF6F2)
- **AI may be used to build the tracker.** It still needs to meet the original requirements. Support for AI-assisted hardware work is a bonus, not required. [Building with AI](https://hackclub.slack.com/archives/C0C78SG9L/p1795093843220999?thread_ts=1795045430.905499&cid=C0C78SG9L) · [Hardware](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795059697305449?thread_ts=1795045121.671029&cid=C01FXNNF6F2)
- **Program adoption matters.** Zach said Quality and Integrity would guide program authors on using new trackers besides Hackatime. He also pointed to hosting for program collaborations, within reasonable usage. Neither statement removes the original hosting-at-scale requirement. [Program guidance](https://hackclub.slack.com/archives/C07MUPSKYUS/p1795046090239659?thread_ts=1795045228.133379&cid=C07MUPSKYUS) · [Hosting](https://hackclub.slack.com/archives/C07MUPSKYUS/p1795046065919549?thread_ts=1795045228.133379&cid=C07MUPSKYUS)

## Eligibility and payouts

- Current Hack Clubbers, alumni, teen contractors, and staff can participate. Individuals or teams can win. Teams need one leader to submit and communicate the payout split.
- Existing contractors generally cannot log contract work on the bounty unless Zach approves. Staff who pursue it entirely outside their normal workday are eligible for $10,000. Staff pursuing it during the workday are eligible for $5,000. [Original eligibility terms](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795045121671029)
- Zach said entrants may work on the tracker for a You Ship, We Ship program. If they win, the value already paid out to all winning team members through YSWS is deducted from the bounty, using the program's cost per hour in the Unified DB. His example was $200 of value reducing $10,000 to $9,800. [YSWS payout clarification](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795061513336329?thread_ts=1795045121.671029&cid=C01FXNNF6F2)

## Projects and discussion hubs

These are useful leads from community posts, not a list of approved submissions or winners.

| Lead | What the public Slack discussion says |
|---|---|
| **Steer** | Ellie's tracker for human activity around coding agents such as Claude Code, Codex, Cursor, Copilot, and OpenCode, excluding time the agent runs alone. The author says prompts stay local and only counts and times are sent. [Launch post](https://hackclub.slack.com/archives/C0M8PUPU6/p1795358891669829) · [Testing call](https://hackclub.slack.com/archives/C09N6SULAKF/p1795377007925909) |
| **Kairos / Hideout** | Obay's tracker was announced for AI-made projects in Hideout. In #hq, Obay distinguished tracking time from judging productive struggle and discussed using other context for review. [Hideout announcement](https://hackclub.slack.com/archives/C0710J7F4U9/p1795535975748849) · [#hq discussion](https://hackclub.slack.com/archives/C0C78SG9L/p1795549843343499) · [#kairos](https://hackclub.slack.com/archives/C0CLHGJ4CE7) |
| **Tally** | A builder reported their site and first users in #time-problem. [Builder update](https://hackclub.slack.com/archives/C0CK14DLT1U/p1795720147844189) |
| **Builder discussions** | #bounty-hunter pointed participants to the existing #time-problem channel. Additional discussions covered adoption, review, and concerns about proof and program access. [Channel redirect](https://hackclub.slack.com/archives/C0CLNE19UCT/p1795679909453649) · [#time-problem](https://hackclub.slack.com/archives/C0CK14DLT1U) |

If you're building an entry, the biggest risk is building a tracker without a path to qualifying database records. Confirm the counting and reviewer process with a program partner early, then validate passive tracking and privacy with real short sessions, project switching, and periods where the agent runs on its own. This is a recommendation, not a separate bounty requirement.

## Archive map and coverage

| File | Contents |
|---|---|
| [02-zach-latta-verbatim.md](02-zach-latta-verbatim.md) | Full original announcement, linked vision post, and 35 Zach-authored posts/replies/forwards in all. |
| [03-zrl-land-announcement-thread.md](03-zrl-land-announcement-thread.md) | Full thread as returned by Slack: one parent and **3,993 replies**. |
| [04-bounty-cross-post-thread.md](04-bounty-cross-post-thread.md) | Full cross-post thread as returned by Slack: one parent and **254 replies**. |
| [05-related-public-discussions.md](05-related-public-discussions.md) | Related public threads, project channels, relevant replies from the earlier vision thread, and more workspace-wide Slack matches. |

Coverage: public channels only. I paginated both announcement threads and used author, channel, and topic searches for other material. Slack search cannot guarantee that every standalone mention is indexed or returned. Forwards may have clipped previews, and attachment binaries and linked web pages were not exported.
