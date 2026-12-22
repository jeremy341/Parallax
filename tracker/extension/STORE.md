# Browser store release guide

This guide covers preparing Parallax for the Chrome Web Store and Firefox Add-ons. Store publication enables browser-managed automatic updates; loading an unpacked extension manually never updates it.

## Listing copy

**Name:** Parallax

**Short description:** Privacy-first browser activity signals for the Parallax local tracker.

**Detailed description:**

> Parallax helps you track project work without sending your browsing history to a website. The extension classifies the active tab in your browser as local testing, optional documentation context, or other, then sends only that coarse category and the browser family to the Parallax agent running on this computer. A local development port is included only for localhost testing so Parallax can match the test to a project.
>
> Page addresses, titles and page content stay in your browser. Documentation context is off unless you opt in. The extension does not record your screen, import browsing history, run AI models, use advertising analytics, or send browsing data to a remote service. Its only network destination is the Parallax agent at `127.0.0.1:24826`.

**Suggested category:** Productivity.

**Single purpose:** Report a privacy-preserving classification of the active browser tab to the user's local Parallax agent so local project tracking can distinguish testing, optional documentation context and other browsing.

## Permission justifications

| Permission | Review justification |
| --- | --- |
| `tabs` | Read the active tab's address in the extension background solely to classify it locally and detect a localhost development port. The extension does not read the tab title or page content, and does not send or store the address. The permission also supports tab activation and URL-change events so the local classification stays current. |
| `alarms` | Retry the local report and check the local agent's extension-version policy on a one-minute schedule, including when the popup is closed. |
| `storage` | Store the user's single optional setting for whether recognized documentation tabs may be reported as a coarse `docs` class. No address, title, history or page content is stored. |
| `http://127.0.0.1:24826/*` host permission | Communicate only with the Parallax agent on the same computer. This local HTTP origin receives the browser family, coarse class, and a port for localhost testing; it is the only network destination declared by the extension. No wildcard remote domain is requested. |

The extension does not request `history`, `activeTab`, scripting, or access to remote websites. Its update link is opened only after the user clicks it; it is not a background data endpoint.

## Privacy practices wording

Use this wording in each store's privacy/data-use form and link the Parallax privacy policy if the store requires a policy URL:

> Parallax Browser Extension processes the active tab address in memory on the user's device to determine a coarse class and, for localhost testing only, a local development port. It does not collect or transmit page addresses, titles, page text, screenshots, browsing history, account credentials or personal profile data. It sends the browser family, coarse class, and optional localhost port only to the Parallax agent at `127.0.0.1:24826`. When the documentation-context setting is enabled, it may send the coarse `docs` class; the domain and address are still not sent. The extension stores only that opt-in boolean. It sends its public extension version to the local agent for compatibility notices. It has no analytics, advertising, third-party network calls or AI inference.

The agent may separately synchronize Parallax tracking data according to the desktop app's own disclosures. Keep the extension listing clear that this extension itself sends its coarse report only to the local agent. Do not describe the extension as an uploader of URLs or browsing history.

## Store assets and screenshots

- Use `src/icons/icon-128.png` as the 128 × 128 listing icon. The package includes 16, 32, 48 and 128 pixel copies for browser surfaces.
- Capture clean desktop screenshots at the store's currently accepted dimensions. Use fictional projects and values, and crop out the browser address bar, account identity, local file paths and unrelated tabs.
- Include the connected popup with a focus-time value and no page address visible.
- Include the optional documentation-context setting in its off state; if showing it on, make the opt-in explicit.
- Include the local-agent-offline message and the local host permission prompt so reviewers can understand setup.
- Include the red **Update required** banner and the quieter **Update available** state using fabricated agent responses.
- Verify every screenshot at its submitted size, with readable text and no real personal or project data.

## Review notes

- Chrome package is Manifest V3 and declares `minimum_chrome_version` as `116`; Firefox keeps its Manifest V3 background-script form and declares `strict_min_version` as `140.0`.
- The Firefox manifest currently has the stable-looking ID `parallax@parallax.example`. Confirm and set the final AMO ID before the first public submission; keep it unchanged after publication so existing installs can receive updates.
- Explain that `tabs` is used for local address classification, but only the derived category and optional local port leave the browser. The store's privacy/data-use form must match the wording above.
- The local-agent host permission intentionally uses loopback HTTP because the agent listens only on this computer. Do not replace it with a broad HTTP or HTTPS host permission.
- The extension reads optional `min_extension_version` and `latest_extension_version` fields from `/v1/status`. The current tracker agent does not return extension-specific update fields, so it shows no version banner and preserves its last known toolbar badge until that support is added. When policy fields are present, `extension_update_url` may provide the update page; `extension_update_origin` may be used instead, in which case the extension opens its `/extension` path. An absent URL falls back to `https://parallax.dino.icu/extension`.
- The update banner is a compatibility notice, not a browser-store update mechanism. Only published store installs receive browser-managed updates.

## Build and publish a version

`tools/package.py` reads `tracker/Cargo.toml`'s `[workspace.package].version`, the same workspace version consumed by `.github/workflows/release.yml`. It writes that version into both the packaged manifest and `version.js`, then produces a zip with `manifest.json` at the archive root and runtime files only.

From the repository root:

```sh
cd tracker/extension
sh build.sh
```

The output is `dist/parallax-chrome-<version>.zip` and `dist/parallax-firefox-<version>.zip`. Before submission:

1. Bump the tracker workspace release version and keep the Rust packages aligned; the release workflow checks the shared version and `v<version>` tag.
2. Run `npm test` in `tracker/extension` and build both archives with `sh build.sh`.
3. Verify each zip has a root-level `manifest.json`, the intended version and no `test/`, `tools/`, development metadata or source tree.
4. Upload the Chrome zip to the Chrome Web Store and the Firefox zip to AMO. Submit each store's review and release the approved version; use the identical workspace version in both stores.
5. The repository release workflow builds extension ZIPs as an optional job and attaches them when available. Packaging or attachment can fail without blocking the desktop release, so check the release assets before claiming a given release includes both files.

After a store listing is published, Chrome and Firefox check for approved store updates and install them automatically in the background. Browser policy, a closed browser or offline use can delay an update. Manually loaded/unpacked extensions never receive store updates: Chrome users can open `chrome://extensions` and click **Reload** under Parallax; Firefox users can open `about:debugging#/runtime/this-firefox` and click **Reload** under Parallax.
