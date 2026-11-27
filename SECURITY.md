# Security policy

Parallax handles account identities, project metadata and submitted evidence. Do not include another person's routine history or real participant tokens in a public issue.

Use the repository's **Security → Advisories → Report a vulnerability** flow when private reporting is enabled. If absent, contact the owner through an existing private channel and request a private destination before sending sensitive details. No dedicated security address or response-time commitment has been established here.

Include affected commit, setup, a minimal synthetic reproduction, observed impact and proposed fix if available. Redact cookies, credentials, program/device tokens and private project data. Use accounts and databases you control; a public deployment is not permission to test other users or run load tests.

## Boundaries

- Device upload authentication, schema validation, hash-chain recovery and idempotency.
- Session/CSRF/same-origin checks, public field projection and project visibility.
- Explicit packet consent, reviewer/program scope, expiry, revocation and audit records.
- External acceptance confirmation, duplicate prevention and correction history.
- Retention, deletion, backup expiry and disclosed minimal moderation history.
- Trusted proxy IPs and production HCA-only authentication.

Client hash chains detect internal inconsistency; a dishonest client can fabricate inputs. Signals are evidence, not a guarantee of attention or learning. The prototype productive-struggle score is not an independently validated security boundary.

Release support follows the current development branch and explicit release notes. Do not assume old private builds receive fixes. Operators should pin a verified commit, maintain the source offer, run integration tests, rotate compromised keys and follow [incident procedures](docs/operations.md).
