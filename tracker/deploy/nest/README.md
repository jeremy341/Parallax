# Run Parallax on Nest

Parallax uses `https://parallax.dino.icu` as its public origin. The Nest reverse proxy forwards that domain to port `18787` on the container. The server's built-in default is `127.0.0.1:8787`; this deployment binds Parallax to `18787`.

## Proxy address and rate limits

The server trusts `X-Forwarded-For` only when the TCP peer matches `PARALLAX_TRUSTED_PROXY`. The setting is unset by default, so forwarded headers are ignored. If the Nest proxy connects to the app from one shared address, requests from all visitors then use the same per-IP rate-limit buckets.

Before configuring production, confirm the exact proxy peer address or CIDR on Nest and put that value in `/etc/parallax/server.env` as `PARALLAX_TRUSTED_PROXY`, or run `PARALLAX_TRUSTED_PROXY=<address> sh provision.sh`, which adds it only when the file has none. To see the address the proxy connects from, load `https://parallax.dino.icu/healthz` from outside and run `ss -tn 'sport = :18787'` on the container at once; the peer column holds it. The server logs a warning at startup while the public URL is `https` and the setting is missing. Keep port `18787` reachable only from the proxy. The proxy must append the actual connecting address at the right side of `X-Forwarded-For`; the server walks trusted hops from right to left. `Forwarded` is not used. Do not set `loopback` or a broad network range unless the actual peer and ingress rules confirm it is safe.

## Server and sign-in

1. Run `sh tracker/deploy/nest/provision.sh` on the Nest container as root. This prepares the `parallax` PostgreSQL database and service account, the protected `/etc/parallax/server.env`, and `parallax.service`.
2. Register a Hack Club Auth app at [Developer Apps](https://auth.hackclub.com/developer/apps). Register `https://parallax.dino.icu/auth/callback` and allow `openid profile email slack_id verification_status`. Put the Client ID and Client Secret in `/etc/parallax/server.env` as `HCA_CLIENT_ID` and `HCA_CLIENT_SECRET`. Systemd reads that file before switching to the unprivileged service user.
3. Build the Linux server binary and install it to `/srv/parallax/parallax-server` with mode `0755`. Enable and start `parallax.service` after the credentials are in place. `curl --fail http://127.0.0.1:18787/healthz` checks server and database readiness.
4. In the Nest [Domains dashboard](https://dashboard.hackclub.app), point `parallax.dino.icu` at `18787`. Verify `https://parallax.dino.icu/healthz` and open `/auth/login` to check the Hack Club Auth flow.

The CLI links a device after browser approval. The daemon then sends activity events to `POST /api/v1/events` on this Parallax server using the device token. Hack Club Auth supplies identity. It does not receive tracker events.

## Review desk

The desk under `/review` is a Node app beside the server ([`review/`](../../../review/README.md)). The automatic deploy
below does not build or update it: do these steps by hand, and again after a desk change.

1. On Linux x86-64 (the same as the container), in `review/`: `bun install --frozen-lockfile && bun run build`.
2. Copy `review/.next/standalone/` to `/srv/parallax/review` on the container, owned by root and readable by all.
3. Install Node 20.9 or newer as `/usr/bin/node`. Debian bookworm's own package is too old.
4. Install [`parallax-review.service`](parallax-review.service) in `/etc/systemd/system/`, then
   `systemctl daemon-reload && systemctl enable --now parallax-review.service`.
5. Add `PARALLAX_REVIEW_APP=http://127.0.0.1:18788` to `/etc/parallax/server.env` and restart `parallax.service`.
6. Open `https://parallax.dino.icu/review`. Without the desk running that page says it is not answering; the rest of
   Parallax is not affected.

The desk listens on loopback only. Do not point a domain at port `18788`.

## Installer release

Set these GitHub Actions settings before publishing a release:

| Setting | Value |
| --- | --- |
| Variable `PARALLAX_PUBLIC_URL` | `https://parallax.dino.icu` |
| Variable `PARALLAX_RELEASE_PUBKEY` | The public Ed25519 release verification key |
| Environment `release` | Required reviewers, and deployment tags limited to `v*` |
| `release` environment secret `PARALLAX_SIGNING_KEY` | The matching private release signing seed |
| `release` environment secret `PARALLAX_P256_SIGNING_KEY` | The installers' private key, once [INSTALLER-KEY.md](../../docs/INSTALLER-KEY.md) has been followed |

Keep the two signing keys only as secrets of the `release` environment; delete any repository-level copies. The comment at the top of [release.yml](../../../.github/workflows/release.yml) has the steps.

Run the **release** workflow as a dry run first. To publish, dispatch it with publishing enabled at the tag that matches the tracker version. The updater uses the public key compiled into the official binaries. The `nest-build.yml` workflow currently requires `PARALLAX_RELEASE_PUBKEY` for every server artifact so the install page can recognize the signed manifest.

For manual promotion, verify the release archive with `parallax-release verify --dist <extracted-release> --pubkey <public-key> --version <version>`. Then place its contents in `/srv/parallax/downloads/<version>/` and write that version to the regular file `/srv/parallax/downloads/LATEST`. If the automatic release timer is enabled, it performs this promotion after verifying the published bundle. The [install guide](https://parallax.dino.icu/docs/install/) shows current signed-release availability and the one-line commands.


## Automatic deploy from GitHub `main`

This is separate from the version-tag release workflow for signed desktop
installers. `nest-build.yml` runs on `main`, builds the Linux server with the
existing Bookworm Docker target, and builds the Astro homepage, docs, and
dashboard. It uploads the exact commit as a private GitHub Actions artifact.
It does not deploy from pull requests or publish desktop installers.

Before enabling the timer, merge the intended production source (including
`tracker/`, `site/`, and this workflow), get the initial service running
with real OAuth credentials, and verify its health. Set the GitHub repository
variable `PARALLAX_RELEASE_PUBKEY` to the desktop release verification key;
the current `nest-build.yml` workflow requires it for every server artifact.
Do not put OAuth credentials in GitHub.

Create a fine-grained GitHub access token limited to this repository with
**Actions: read** and **Contents: read** only. Store it only on Nest in
`/etc/parallax/github-actions.token`, owned by root and mode 0600. Use an
editor or secure no-echo input, not a command-line argument or chat. No
Nest SSH key, deploy-write credential, or OAuth secret is used by Actions.

From a reviewed copy of these three files on Nest, install the helper and
units without automatically activating them:

```sh
install -d -o root -g root -m 0755 /usr/local/lib/parallax
install -o root -g root -m 0644 deploy_from_main.py /usr/local/lib/parallax/deploy_from_main.py
install -o root -g root -m 0644 parallax-deploy.service parallax-deploy.timer /etc/systemd/system/
systemctl daemon-reload
```

When a verified `main` build has passed and the current service is healthy:

```sh
systemctl start parallax-deploy.service
journalctl -u parallax-deploy.service -n 30 --no-pager
systemctl enable --now parallax-deploy.timer
```

The helper looks only at the current `main` SHA and its successful
`nest-build.yml` run, verifies the artifact digest and contents, then switches
the binary and bundled site together. It leaves OAuth, downloads, and the
unrelated port 8787 untouched. On a failed local health check it restores the
previous launcher and stops retrying that same artifact. A new workflow run
produces a new artifact, which replaces the failed bundle of that commit once it
has passed the same checks, unless something is still running from or mounted in
that bundle. After a successful promotion with a managed rollback,
the helper keeps the live bundle and the previous launcher’s bundle, and prunes
only older managed commit bundles under `/srv/parallax/deploy`. It leaves
published downloads, manual fallback files, mounted or running releases, and
failed-artifact markers alone. Use the systemd unit to run deployments so the
host lock also covers retention. Binary rollback does not reverse database schema
migrations: maintain a backup and verify migration compatibility before rollout.
For migrations 0021 to 0026 follow [the deploy and rollback note](../../docs/deploy-v11.md).
Disable future deploys with `systemctl disable --now parallax-deploy.timer`.

## Automatic delivery of signed desktop releases

The optional `parallax-release.timer` pulls the latest stable release from GitHub,
separately from the server/dashboard deployment. After attaching the signed desktop
bundle to a stable version tag, no manual copying is needed while the timer is enabled.
The helper verifies the pinned Ed25519 public key and every signed file before it
updates `LATEST`. It then checks `/api/install-status` for Windows, Linux and macOS;
if any platform is not available, it restores the previous pointer. It retains the
previous bundle and never downgrades.

To enable it, place the same **public** verification key used by the official
updater in `/etc/parallax/release.pub` (root-owned, mode 0644). Install
`promote_release.py` in `/usr/local/lib/parallax/` and the matching service and timer
in `/etc/systemd/system/` as root. The live downloads directory must already use
a regular `LATEST` file, not a symlink. After `systemctl daemon-reload`, run
`systemctl start parallax-release.service` and verify the journal and public
`/api/install-status`. Then run `systemctl enable --now parallax-release.timer`.
Disable the timer before an operator rollback so it does not re-promote the release.
No signing key, SSH key, or GitHub token is installed for this public pull service.

## Upload receipts (off by default)

Set `PARALLAX_SERVER_KEY` to sign [upload receipts](../../docs/receipts.md). Keep the value out of the repository and
back it up: a lost key only means a new key id.

## Proof pictures (off by default)

The server asks for and stores [proof pictures](../../docs/proof.md) only when `PARALLAX_PROOF_DIR` is set. Do not set
it until the privacy text says that pictures can be uploaded. The service may not write outside its state directory, so
give it one with `systemctl edit parallax.service`:

```ini
[Service]
StateDirectory=parallax-proof
StateDirectoryMode=0700
Environment=PARALLAX_PROOF_DIR=/var/lib/parallax-proof
```

Check the free disk space first and set `PARALLAX_PROOF_MAX_BYTES` below it (default 2 GiB).

