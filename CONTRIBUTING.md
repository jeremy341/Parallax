# Contributing

Start with [plan.md](plan.md) and develop the active `parallax-kairos` workspace. Preserve the `kairos` upstream snapshot, notices and licenses. Keep changes in focused branches with tests and regular commits; open a pull request describing the problem, resulting behavior, verification and remaining limitations. Do not merge or enable auto-merge without the repository owner's instruction.

## Before changing behavior

- Check the existing event schema, hash sealing and replay version. New fields must be intentionally allowed at ingestion and documented in the data map.
- Keep the credit rule versioned. Unattended agent time and unknown recorded coverage cannot be added to counted human time.
- Carve cross-device time globally before filtering. Test the same range through replay, API, UI and evidence export.
- Routine logs, public summaries, review packets and accepted external records have distinct permission boundaries. Add denial tests alongside successful flows.
- Use synthetic fixtures. Keep prompt text, screenshots, credentials, arbitrary commands, source contents, unpublished Slack content and participant data out of commits.

## Checks

Follow [development setup](docs/development.md). The PostgreSQL integration suite needs a throwaway database with `PARALLAX_TEST_DATABASE_URL` set. A missing database is not a passing check. Run `cargo test --locked --workspace` inside `parallax-kairos`, `npm run check`, `npm test` and `npm run build` inside `site`, and `python3 -m unittest discover -s scripts/tests -v` at the root. Format files you change if broader formatting would create unrelated churn.

Store evidence with commit, OS/tool versions, command, expected/actual result and known skips. Physical capture, low-spec performance and program acceptance need measurements. Never call an unexecuted workflow or an example cost sheet a verified result.

## Pull requests

Explain why the change is needed and what users will see. Include migration/rollback implications, linked acceptance criteria, test results and tests needing physical devices or external reviewers. Document dependencies on other PRs. Retain backward-compatible API fields when adding new time buckets. See [adapters](docs/adapters.md), [security](SECURITY.md) and [licenses](docs/licenses.md).
