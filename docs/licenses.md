# License and dependency inventory

Root `LICENSE` and `parallax-kairos/LICENSE` contain GNU AGPLv3. Active Cargo package metadata declares `AGPL-3.0-or-later`. Preserve `parallax-kairos/NOTICE.md`, its upstream commit attribution and `CHANGES.md`; do not remove the `kairos/` snapshot's copyright/license files.

Separately licensed frontend assets retain their own notices, including `site/src/components/charts/patterns/LICENSE-visx-pattern`. Fonts and dependencies have their own package metadata; the root license does not relicense them. Keep vendored files' original notices and verify any copied source has compatible provenance.

```sh
python3 scripts/license_inventory.py --output artifacts/licenses.json
```

The inventory reads `cargo metadata --locked` and `site/package-lock.json`, records package/version/license/source, and lists missing declarations. Run after installing/fetching dependencies; unavailable metadata is a failure, not an empty inventory. Review missing/custom/license-file entries manually and retain the resolved license texts in the release distribution as required. An SPDX string list is a review aid, not a full legal compliance certification.

Before release, verify package versions match lockfiles, include applicable notices with binary and web distributions, and make the deployed version's complete corresponding source available to service users. Publishing a private-repository URL without access is insufficient. Do not change repository visibility as a side effect of a code PR.
