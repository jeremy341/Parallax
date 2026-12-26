# The installer signing key

The first-install scripts must verify the release before they run anything. Stock Windows and macOS cannot check the Ed25519 signature the updater uses: Windows has no `openssl`, and the one macOS ships is too old. Both can check ECDSA P-256, so a release can carry a second signature, `manifest.json.p256.sig`, over the same `manifest.json`.

This key is only for the installers. Updates of installed copies keep using the Ed25519 key.

Until the public key below is filled in, releases are signed and installers verify as before: with Ed25519, which needs OpenSSL 3 on the computer (on Windows, the copy inside Git for Windows is found). Without it, nothing is installed.

## Before you start

The server has to serve the new file, and the Nest promotion helper has to accept it:

1. Deploy a server built from a commit that has this page.
2. If `parallax-release.timer` is enabled, install the current `deploy/nest/promote_release.py` in `/usr/local/lib/parallax/` again. The old copy rejects a release that carries the extra file.

## Create the key

On your own computer, in a folder outside any repository (on Windows, use Git Bash):

```sh
openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -out parallax-installer-key.pem
openssl pkey -in parallax-installer-key.pem -pubout -outform DER | openssl base64 -A
```

`parallax-installer-key.pem` is the private key. Do not commit it or paste it anywhere but the secret below. The second command prints the public key: one line of 124 characters starting with `MFkw`.

## Add the secret

In the GitHub repository, create the protected `release` environment described at the top of `.github/workflows/release.yml`, then add an environment secret named `PARALLAX_P256_SIGNING_KEY` with the whole contents of the `.pem` file, including the `BEGIN` and `END` lines:

```sh
gh secret set PARALLAX_P256_SIGNING_KEY --env release < parallax-installer-key.pem
```

Then keep the file somewhere safe and offline, or delete it.

## Pin the public key

Add the public line to [packaging/release-p256.pub](../packaging/release-p256.pub), below the comments, and commit it. That one file is what the release workflow checks its signature against and what the server writes into `install.ps1` and `install.sh`.

## Release

Run the **release** workflow as a dry run, then publish a version. With the public key filled in, publishing fails if the secret is missing or does not match it. After the server has been deployed with the key and the new release is promoted, `https://parallax.dino.icu/download/latest/manifest.json.p256.sig` answers, and the installers work on a computer with no extra software.

## Replacing the key

Make a new pair, replace the secret and the line in `release-p256.pub`, deploy the server and publish a release. Installed copies are not affected. A lost key is replaced the same way.
