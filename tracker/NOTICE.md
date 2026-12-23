# Notice

This project, Parallax, is a modified version of Kairos, a focus-time tracker released under the GNU Affero General Public License v3.0 (see `LICENSE`).

- Upstream project: https://github.com/hackclub/kairos
- Upstream commit this copy was taken from: `500b7cf3264c1f8a77fea2fb843b0ecaf627304b`
- Tracking and server features synchronized through Kairos v0.1.27 at `34d9f23b4401ff2c52c60ce65fefedfc76d28670`.
- The counting rule `credit_v11` in `crates/core/src/credit.rs`, and the tests marked "Kairos" in `crates/core/tests/kairos_v11.rs`, are adapted from Kairos v0.1.63 at `7c5c88797e601d613f35d4344474afab9f846c59` (`crates/core/src/credit.rs`, `crates/core/tests/credit.rs`), under the same licence. Nothing else but the next item was synchronized from that version.
- In `crates/core/src/sources/claude.rs`, with `wakes_thread` in `crates/core/src/sources/t3code.rs` and `UserLine::Wake` in `crates/core/src/parse.rs`, turns a finished background or delegated task wakes the agent for, prompts T3 Code queues mid-turn, and keeping turns over a restart follow Kairos's reader at the same commit.
- Upstream authors and copyright notices are retained where the licence requires them. Kairos is not endorsed by, and does not endorse, this modified version.

Modifications, including renaming, removal of upstream branding, and any new modules, are described in `CHANGES.md`.

Parallax is distributed under the same AGPL-3.0 terms. If you run a modified version as a network service, the AGPL requires you to offer its source to its users.
