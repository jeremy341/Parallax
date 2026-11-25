# Parallax architecture, first version (V1 prototype)

Status: **prototype for local evaluation. Not production, not a stack decision.** Scope is set by ARCHITECTURE_DECISION.md (proposed). Language for this prototype is Python 3.14 with the standard library only, chosen because it runs on Windows with no installs and is easy to test. This choice is reversible and is not a stack decision.

## 1. Pipeline

```
collectors (adapters) → observation store (append-only, hash-chained)
                      → feature extraction (per interval, versioned)
                      → rule engine (deterministic, versioned tables)
                      → claim store  +  judgement store (kept separate)
                      → metrics, report, CLI
```

Nothing in the pipeline calls a model. Every rule table has a version string and is hand-written.

## 2. Components and owners (one agent each)

| Module (under `prototype/src/parallax/`) | Responsibility |
|---|---|
| `schema.py` | Shared types: Event, Interval, Claim, Judgement. Written first; everything else imports it. |
| `kairos_adapter.py` | Read Kairos's local hash-chained JSON log (pinned commit 500b7cf) and convert its events to Parallax Events. Maps only content-free kinds. |
| `store.py` | Append-only SQLite observation store. Hash chain, verify, iterate by time range. |
| `features.py` | Per-interval features: attended seconds from presence, input share from the 60-bit mask, observed prompt-writing time, agent wait, prompt-to-reply timings. Labelled fallback where input is missing. |
| `rules.py` | Tier 1 attended intervals; exclusions E1–E4; candidate evidence P1–P3; builds Claims with range and unknown. Parameters in `params_v1.json`. |
| `claims.py`, `judgements.py` | Claim and judgement persistence (separate tables). |
| `metrics.py` | Metric catalogue in code, with version and validation status per metric (see METRICS.md). |
| `cli.py` | `ingest-kairos`, `build-claims`, `report`, `verify`. |
| `tests/` and `fixtures/` | Synthetic scripted sessions. Each counterexample from TIER2_SPEC §3 has a fixture. |

## 3. Event schema (content-free)

Every event is one JSON object. Stored with a hash chain: `hash = sha256(prev_hash + canonical_json(event without hash))`.

```
Event { v: 1, ts: float (unix s), source: "kairos"|"hook"|"editor"|"cmd",
        kind: str, session: str|null, project: str|null, payload: object,
        prev: str, hash: str }
```

Kinds and payloads (no content, ever):
- `present` {input: "hex60"|null}: per-second input mask, bit i = input in second [ts-60+i, ts-59+i).
- `focus` {class: "editor"|"terminal"|"browser"|"agent"|"other"}.
- `idle` {}.
- `prompt` {words: int, pasted: bool}: counts only.
- `agent_start` {}, `reply_done` {reply_words: int}.
- `answered` {asked: float, shown_words: int, answer_words: int}.
- `file_save` {count: int}; `diff` {added: int, removed: int}.
- `cmd` {cmd_class, exit_ok: bool|null, dur_s, test_delta: int|null, err_sig: str|null}. Optional, opt-in, Tier 2.

## 4. Claim schema

```
Claim { schema: 1, claim_id, rule_version, interval: [start, end),
        attended_s, range: {lower_s, upper_s}, unknown_s,
        exclusions: [{rule, start, end, reason}],
        candidates: [{rule, start, end}],
        evidence_digests: [str], status: "computed" }
```

Invariants checked by tests:
- `attended_s + ...` never exceeds interval length; `upper_s = attended_s − union(exclusions)`.
- `lower_s = union(candidates)` and `lower_s ≤ upper_s`.
- `unknown_s` is the time with no usable signal; it is never counted as attended or as struggle.
- Same events + same rule_version + same params → identical claims (determinism).

## 5. Judgement schema (separate store)

```
Judgement { claim_id, reviewer_id, label: "genuine"|"routine"|"unclear", reason, ts }
```

Judgements never modify observations or claims.

## 6. Scope for V1 prototype

In: Kairos adapter, observation store, feature extraction, Tier 1 rules, E1–E4 and P1–P3 as placeholder rules with parameters marked `placeholder`, claim builder, judgement store, metrics catalogue, CLI, synthetic fixtures, tests.

Out: any collector that runs on your machine, screen capture, network, server, accounts, OAuth, any model, any Hackatime write.

Real command and test collection is out of scope for this prototype. Its schema exists so rules can be tested against synthetic `cmd` events.

## 7. Verification standard

- All unit tests pass with `py -3 -m pytest` (or `unittest`, if pytest is absent).
- Every rule has a test for its kill criterion's counterexample, or a documented gap.
- No parameter is set by intuition. Everything in `params_v1.json` is marked `placeholder`.
- The Kairos adapter is tested against records produced by Kairos's own serialisation in its test suite, not against guessed formats.

## 8. Known gaps (must be stated, not hidden)

- Whether `present.input` is populated on Windows is unverified (see ARCHITECTURE_DECISION.md §8).
- Kairos's log format is pinned to commit 500b7cf; any other version must fail loudly.
- Placeholder rules have not been validated. Their output is a hypothesis.
