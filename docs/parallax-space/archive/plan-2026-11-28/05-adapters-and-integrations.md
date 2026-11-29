# Adapters and integrations

Maintain Trajectory-derived adapters inside Parallax, with provenance and no required upstream runtime. Keep real Hackatime heartbeat compatibility separate from Parallax's authoritative ledger and external acceptance records.

Planning baseline: 28 November 2026. See [Consolidated implementation plan](01-consolidated-implementation-plan.md) for decisions, sources and exact status. These are design and acceptance criteria, not a shipment claim.

## 2. What exists in the code, and what remains planned

### 2.1 Repository state must be reconciled first

The source snapshots inspected are:

| Component | Pinned revision | Finding |
|---|---|---|
| Parallax main | ac1b1dd4ca00053ad2d5cc7db106a49af2a1a1c2 | Does not contain the integrated accounting module at the audited path. |
| Parallax final integration snapshot | 395271c4cd77be161a259f7ff261b0a7142f8fb4 | Contains accounting, consent/review, product, operations, and related integrated work. |
| Original Kairos fork baseline | 500b7cf3264c1f8a77fea2fb843b0ecaf627304b | Substantial upstream reuse is acknowledged in the fork's notice. |
| Inspected upstream Kairos | 4949983e8304f86a728d01e0da07b145edfdf4e1 | V9 attribution improvements exist beyond the fork's V8 calculation. |
| Inspected Hackatime | f4e27107e9e24bb309fb21d5fea01af8d220f9a6 | Heartbeat duration and ingestion behavior were audited. |
| Inspected Trajectory | 54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4 | Public plugin/installer/docs material is available; full engine/viewer source is not in the inspected tree. |

Fresh read-only checks on 28 November found PRs 2–7 closed and merged, but into a chain of different base branches. PR7 merged into the operations branch, not directly into main. Main and the final integration snapshot were divergent. “All PRs are open” and “everything is already on main” are both inaccurate descriptions of that inspected state. [Parallax PR7][s-pr7] [Parallax main][s-main] [Integration snapshot][s-integration]

The first implementation task is to reconcile that integrated work into the intended release branch, review the combined diff, preserve attribution, and verify it as one product. This planning pass did not perform a merge.

The inspected integration CI run reports success at 395271c4cd77be161a259f7ff261b0a7142f8fb4; the separately recorded native-build run reports success at 068836907a198e578c6c79f28c3835de514f6ecd. That is evidence about those named workflows, not a claim that this planning task reran their tests or verified recording on physical machines. Detailed test counts in the integration record are recorded results, not fresh executions here. Its real HTTP/browser flow used sealed synthetic activity events; it is useful pipeline evidence, not a completed screen-recording pilot. [Integration CI][s-ci] [Native-build CI][s-native-ci]

### 2.2 Existing components worth retaining

- Rust collection/core logic and existing platform/harness adapters.
- Compact one-second presence information represented by a 60-bit minute mask.
- Local event persistence and synchronization machinery.
- Existing Axum/PostgreSQL server and Astro/React frontend; do not rewrite the frontend simply to match a new diagram.
- Integrated overlap accounting and explicit human-only, human+agent, agent-only, and unknown categories.
- Consent/review concepts, replay, export, operational fixtures, and compatibility machinery where verified.

The fork still substantially reuses Kairos. Reuse is sensible; correctness and clear provenance matter more than artificially making the code look unrelated. [Fork notice][s-notice] [Integrated accounting][s-accounting]

### 2.3 Gaps that must not be called completed

- A complete cross-platform rolling visual recorder and submission editor.
- A live end-to-end recorded-evidence submission reviewed independently.
- Browser/context controls that consistently govern pixels, metadata, AI inspection, and exports.
- Validated productive-struggle inference.
- Native Parallax versions of selected Trajectory integrations.
- Cross-platform low-spec recording performance.
- A measured all-in hosting budget for mandatory submitted media.
- Confirmed program adoption and official accepted-hours/project totals.

The current struggle module is explicitly a prototype with placeholder constants; attempt–observation–revision and novelty rules have missing dependencies. Existing “real recording” milestones in older specifications sometimes mean an actual activity trace, not screen video. Synthetic pipeline fixtures do not prove a visual recorder exists. [Struggle prototype][s-struggle]

The current review design also needs extension from aggregate supported seconds to explicit accepted source-time ranges. A recording cut cannot be reconciled reliably against a mutable aggregate alone.

## 11. Owning the Trajectory-derived code

### 11.1 Final integration decision

Copy a pinned subset of published source, modify it for Parallax, and maintain it as part of the Parallax release. A normal installation must work on a machine that has never installed Trajectory.

The inspected public repository has 185 entries and useful plugin/interception source. It does not contain the full core capture/history-parser engine or the full viewer source. Its contribution guide describes public distribution material generated from a separate source repository. Therefore the plan cannot be “copy the complete Trajectory product.” [Public source scope][s-traj-scope] [Pinned tree][s-traj-tree]

### 11.2 Concrete reuse inventory

The proposed destination paths below describe work to create, not files already added by this planning pass.

| Published source | Keep/adapt | Proposed ownership |
|---|---|---|
| OpenCode server.ts | Client entry points, event-stream/lifecycle mappings and filtering | Parallax OpenCode adapter |
| OpenCode src/capture-runtime.ts | Native session, prompt, tool, permission, model and usage event mapping | Extract lifecycle mapping; replace transport and content handling |
| OpenCode src/capture-queue.ts | Bounded queue, delivery IDs, retries, loss reporting and shutdown behavior | Shared capture-core package after transport refactor |
| OpenCode src/capture-state.ts | Bounded detached state and serialization protections | Shared capture-core helper |
| Kilo lifecycle and entry code | Client-specific event mapping | Separate adapter with shared queue/state |
| Pi async-queue.ts | Bounded ordered work and terminal-event handling | Optional shared/Pi helper |
| Pi agent-run.ts | Request/run identity and observed model-state projection | Own normalization and aggregation |
| Pi session-identity.ts | Session transitions and bounded identity reads | Namespaced Parallax identities |
| Pi subagent-evidence.ts | Explicit child relationships and coverage reporting | Parallax event schema |
| Pi index.ts | Selected lifecycle subscriptions | Remove product tools and original runtime defaults |
| Claude/Codex public hook manifests | Event coverage and invocation templates | Generate Parallax-native hooks |
| Selected pure interception helpers | SSE/timing utilities if later needed | Deferred, separately scoped implementation |

OpenCode/Kilo queue and state files are identical at the inspected source revision, so maintain one shared copy rather than duplicating forks. Client-specific lifecycle behavior remains separately tested. [OpenCode source][s-traj-opencode] [Kilo source][s-traj-kilo] [Pi source][s-traj-pi]

### 11.3 Remove actual runtime coupling

Changing package names or a URL is insufficient. The inspected OpenCode/Kilo code discovers Trajectory home/binary paths, targets its local capture server, supplies product-specific headers, and can start its executable. The queue itself expects a Trajectory-home header. Pi defaults likewise invoke the binary and use its configuration and product tools. [OpenCode runtime][s-traj-runtime] [Capture queue][s-traj-queue] [Pi entry point][s-traj-pi-index]

Replace those paths with a Parallax-owned sink:

```typescript
interface CaptureSink {
  append(event: ParallaxEvent): Promise<CaptureReceipt>;
  flush(deadlineMs: number): Promise<FlushResult>;
  capabilities(): CaptureCapabilities;
}
```

The native mapping layer must know nothing about Datadog destinations, Trajectory homes, external credentials, or an upstream daemon. The sink uses restricted OS IPC or an authenticated loopback protocol with bounded messages, schema validation, and durable acknowledgments.

Telemetry failure must never approve an agent tool call, reject a user's tool call, corrupt protocol stdout, or hang the coding client. Record capture loss instead.

### 11.4 Apply privacy before buffering

Project incoming native events into the allowed schema **before** queue serialization, retained maps, debug logs, or disk.

A metadata-only event should not retain prompt text temporarily in a long-lived object and merely remove it at upload. Some native hooks may deliver content to the process even when Parallax discards it; describe that transient boundary accurately.

Structured content references are created only under the selected project/session permission. The visual recorder has its own separate content boundary and settings.

Do not inherit Trajectory's full-local-transcript policy, publish destinations, enterprise exemptions, incognito semantics, cost dashboards, or security-agent features. Its published privacy behavior is materially different from this plan. [Trajectory privacy][s-traj-privacy]

### 11.5 Components we must build

- Authenticated local collector and durable writer.
- Native event normalization and session/turn reconstruction.
- Client-version-aware history parsers where needed.
- Stable identities and live/history deduplication.
- Model/actor/coverage handling with honest unknown values.
- Consent-aware content storage and deletion.
- Human-time accounting, which Trajectory does not supply.
- Media alignment and source-time edit manifests.
- Evidence marker rules and the reviewer interface.
- Parallax installation, updates, repair, and uninstall.

The public Pi helper states that an upstream Go mapper owns canonical aggregation; that implementation is absent from the inspected tree. We therefore own aggregation rather than assuming a copied helper contains the whole behavior. [Pi run mapping][s-traj-run]

### 11.6 Scope exclusions

Do not initially copy the complete network interceptors that patch request paths and capture full request/response bodies. Prefer native hooks and supported client events. Do not copy automatic provider credential discovery, installed-extension inventories, or pricing-catalog scans simply because they exist upstream.

Do not import Datadog UI assets on the assumption that every listed dependency is covered by the repository's root license. The third-party inventory references a Druids UI package with a separate EULA label, while the inspected tree lacks that UI/EULA material. Build the interface in the existing Parallax stack. [Third-party inventory][s-traj-thirdparty]

### 11.7 Provenance and maintenance

For each copied file, retain the upstream URL, commit, original path/blob identity, destination, modification record, and maintainer. Preserve applicable LICENSE/NOTICE and modified-file notices. Inventory the actual dependencies retained by our subset. Keep Parallax's own project licensing structure and the existing Kairos attribution intact. [Trajectory license][s-traj-license] [Trajectory notice][s-traj-notice]

Maintain a reconstructible patch series or baseline snapshot. Upstream changes are reviewed inputs, not automatic runtime updates. Pin client compatibility and adapter versions independently from the upstream plugin version.

The inspected public tree does not provide a normal unit-test corpus for all copied helpers even where package scripts reference tests. Build Parallax's own meaningful contract fixtures.

Release gates include: no Trajectory execution/download/config requirement; no Datadog egress; no full-content retention in metadata mode; retry/import deduplication; host failure isolation; and correct unknown/mixed-model/subagent handling.

### 11.8 Optional one-time import

Existing users may choose local Trajectory session files for a bounded, direct-file migration. Never auto-import an entire history directory, execute embedded content, launch Trajectory, or upload an unreviewed archive.

Preserve format/source versions and reject unsupported formats visibly. Importing historical agent activity cannot recreate human attention or missing video. Such records remain historical agent context unless contemporary supporting evidence actually exists.

Normal native-history reconciliation must honor the permission revisions and capture-disabled periods applicable to the original event. Recheck current permission before retaining, analyzing, or uploading a backfilled item. A native client may continue writing its own logs while Parallax is paused; resuming Parallax must not import that private interval automatically. A separately requested retrospective import needs an explicit scope/consent revision and preview; it is not an implicit exception for every background backfill.

## 12. Overall component architecture

```mermaid
flowchart TD
    A["Native desktop and browser sensors"] --> C["Local event journal"]
    B["Parallax-owned agent adapters"] --> C
    R["Native visual recorder"] --> M["Encrypted ring and session archive"]
    C --> L["Versioned human-time ledger"]
    C --> E["Evidence episode index"]
    M --> E
    L --> U["Timeline and submission editor"]
    E --> U
    U --> P["Approved immutable packet"]
    P --> S["Axum service and PostgreSQL"]
    P --> O["Private media object store"]
    S --> V["Reviewer view and decisions"]
    O --> V
    L --> H["Hackatime compatibility and reconciliation"]
```

### 12.1 Client

Use the existing Rust tracker/core, native capture bindings, compact event journal, and durable outbox. Add a recorder module, privacy projection, source-time media manifest, and optional agent adapter packages.

The system must remain useful without a local large model or dedicated GPU. Heavy content analysis is an optional bounded job.

### 12.2 Server and data

Retain Axum/PostgreSQL and the current Astro/React product surface. Store media in private object storage and relational manifests/decisions in PostgreSQL. Keep opaque object keys, short-lived authorized access, access audit events, and program-scoped reviewer grants.

Public profiles and private review packets use different authorization paths. Preserve the bounty's public-by-default profile requirement as public handle/profile presence with clearly disclosed fields; project details and activity sharing remain separate choices. Public profile presence is not consent to publish recordings, prompts, repository paths, precise schedules, or private project names.

Use bounded recomputation and materialized daily summaries for normal dashboards. A cache is never an independent time authority.

### 12.3 Domain objects

| Object | Purpose |
|---|---|
| Observation | Immutable allowed event facts, source identity and version |
| Permission revision | Sensor/content scope and its effective boundaries |
| Clock map | Monotonic/wall-time relation and uncertainty |
| Derived interval | Project/category/disposition under a named accounting version |
| Capture fragment | Exact source-time media identity and capture-health data |
| Edit manifest | Kept/cut source ranges, spatial redactions and playback mapping |
| Evidence episode | Candidate interpretation linked to events, media and actor |
| Submission revision | Frozen claim ranges, selected evidence and schema/policy versions |
| Review decision | Accepted/pending/reduced ranges, reasons and rubric version |
| External acceptance record | Program/Unified DB confirmation with correction history |
| Export outbox | Immutable destination payload, stable identity and per-item outcomes |
| Access audit | Access to private packets and content |

“Immutable” means changes create new revisions rather than overwriting a submitted record. It does not remove the participant's documented deletion/revocation rights; content deletion can leave a non-content tombstone and a withdrawn/unavailable state where appropriate.

### 12.4 Example event contract

This is a proposed schema, not a claim that the exact fields already exist:

```json
{
  "schema_version": 2,
  "event_id": "opaque-stable-event-id",
  "device_id": "opaque-device",
  "boot_id": "opaque-boot",
  "sequence": 1842,
  "source_client": "example-client",
  "source_client_version": "observed-version",
  "adapter_version": "parallax-adapter-1",
  "native_event_id": "scoped-native-id",
  "monotonic_ms": 938210,
  "clock_map_version": 3,
  "project_id": "opaque-project",
  "actor": "participant",
  "kind": "tool_approval",
  "observation_status": "observed",
  "signal_coverage": {
    "approval_event": "complete",
    "tool_lifecycle": "partial",
    "subagent_relationships": "unknown"
  },
  "loss_reasons": ["tool_start_not_observed"],
  "content_ref": null
}
```

Fields must be bounded and allowlisted. A client-supplied actor label is a reported origin, not cryptographic proof of authorship. Observing one event does not establish complete session coverage. Each signal reports complete, partial, unsupported, or unknown coverage, with bounded content-free loss reasons preserved through adapters, imports, replay, and review. Unknown subagent coverage is not a known zero child count. Unsupported fields remain unknown rather than defaulting to zero.

## 13. Hackatime integration and acceptance reconciliation

### 13.1 Keep the integration promise precise

The audited Kairos design forwards ordinary editor heartbeats to an existing destination and separately exposes derived time through a compatible API. Forwarding heartbeats is not exporting an exact human-time ledger. [Kairos README][s-kairos]

The inspected Hackatime calculation sums capped gaps between ordered heartbeats with a two-minute default timeout. Long gaps can still add up to that timeout. This can differ from Parallax's exact interval union. [Hackatime calculation][s-hackatime]

Example: heartbeats at relative seconds 0, 30, 60, 600, 630, 660 describe two one-minute activity bursts. The simplified capped-gap calculation totals 240 seconds; the two observed intervals total 120 seconds. This illustrates a source-level mismatch, not a claim about every deployed endpoint or dataset.

### 13.2 Near-term contract

- Relay real, authorized editor observations where appropriate.
- Keep agent-origin observations distinct.
- Expose Parallax's own versioned canonical totals and intervals through its API.
- Display the destination's result and the reconciliation difference.
- Preserve a stable retry identity and inspect each bulk item's result.
- Do not fabricate timestamps or insert artificial heartbeat traffic to force a desired total.
- Do not send raw prompts, visual evidence, private browser data, or reviewer judgments through a heartbeat endpoint.

A true interval-import extension requires maintainer agreement and a documented contract. The user has authorized planning that integration, not sending a request or changing Hackatime.

### 13.3 Retry and correction behavior

Start with batches of 50 and respect the inspected maximum of 100 items. Use bounded exponential backoff from roughly 2 seconds to 5 minutes with jitter, while honoring Retry-After. Separate permanent errors from transient failures. These are starting implementation choices, not a universal tuning result.

An outer HTTP success does not mean every item was accepted. Keep immutable payloads and retry only unresolved items. Corrections require the destination's supported mechanism; silently retimestamping or resending changed identities is unacceptable.

### 13.4 Accepted hours are a separate record

The review decision should identify exact accepted source-time ranges against a packet revision. The external program confirmation must reference that decision or a documented superseding decision.

Do not allow an independently entered external aggregate to silently exceed the reviewed claim. If an appeal or program action changes the accepted scope, record a new decision/reconciliation revision.

Only externally confirmed records contribute to bounty adoption totals. Record confirmed weighted projects and confirmed accepted hours independently. The inspected messages mention 1,000 weighted projects and separately 10,000 accepted hours; they do not justify assuming one weighted project equals ten hours. [Project criterion][s-projects] [Hours clarification][s-hours]

[s-projects]: https://hackclub.slack.com/archives/C01FXNNF6F2/p1795045523264749
[s-hours]: https://hackclub.slack.com/archives/C01FXNNF6F2/p1795045778156379
[s-main]: https://github.com/jeremy341/Parallax/tree/ac1b1dd4ca00053ad2d5cc7db106a49af2a1a1c2
[s-integration]: https://github.com/jeremy341/Parallax/tree/395271c4cd77be161a259f7ff261b0a7142f8fb4
[s-pr7]: https://github.com/jeremy341/Parallax/pull/7
[s-ci]: https://github.com/jeremy341/Parallax/actions/runs/46065796282
[s-native-ci]: https://github.com/jeremy341/Parallax/actions/runs/46064778795
[s-notice]: https://github.com/jeremy341/Parallax/blob/395271c4cd77be161a259f7ff261b0a7142f8fb4/parallax-kairos/NOTICE.md
[s-accounting]: https://github.com/jeremy341/Parallax/blob/395271c4cd77be161a259f7ff261b0a7142f8fb4/parallax-kairos/crates/core/src/accounting.rs
[s-struggle]: https://github.com/jeremy341/Parallax/blob/395271c4cd77be161a259f7ff261b0a7142f8fb4/parallax-kairos/crates/core/src/struggle.rs
[s-kairos]: https://github.com/hackclub/kairos/blob/4949983e8304f86a728d01e0da07b145edfdf4e1/README.md
[s-hackatime]: https://github.com/hackclub/hackatime/blob/f4e27107e9e24bb309fb21d5fea01af8d220f9a6/app/models/concerns/heartbeatable.rb
[s-traj-scope]: https://github.com/datadog-labs/trajectory/blob/54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4/CONTRIBUTING.md
[s-traj-tree]: https://api.github.com/repos/datadog-labs/trajectory/git/trees/54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4?recursive=1
[s-traj-opencode]: https://github.com/datadog-labs/trajectory/tree/54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4/plugin/trajectory-opencode
[s-traj-runtime]: https://github.com/datadog-labs/trajectory/blob/54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4/plugin/trajectory-opencode/src/capture-runtime.ts
[s-traj-queue]: https://github.com/datadog-labs/trajectory/blob/54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4/plugin/trajectory-opencode/src/capture-queue.ts
[s-traj-kilo]: https://github.com/datadog-labs/trajectory/tree/54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4/plugin/trajectory-kilo/src
[s-traj-pi]: https://github.com/datadog-labs/trajectory/tree/54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4/plugin/trajectory-pi/src
[s-traj-pi-index]: https://github.com/datadog-labs/trajectory/blob/54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4/plugin/trajectory-pi/src/index.ts
[s-traj-run]: https://github.com/datadog-labs/trajectory/blob/54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4/plugin/trajectory-pi/src/agent-run.ts
[s-traj-privacy]: https://github.com/datadog-labs/trajectory/blob/54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4/docs/PRIVACY.md
[s-traj-license]: https://github.com/datadog-labs/trajectory/blob/54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4/LICENSE
[s-traj-notice]: https://github.com/datadog-labs/trajectory/blob/54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4/NOTICE
[s-traj-thirdparty]: https://github.com/datadog-labs/trajectory/blob/54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4/LICENSE-3rdparty.csv
