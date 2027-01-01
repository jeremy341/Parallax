# Browser store release guide

This guide covers preparing Parallax for the Chrome Web Store and Firefox Add-ons. Store publication enables browser-managed automatic updates; loading an unpacked extension manually never updates it.

## Listing copy

**Name:** Parallax

**Short description:** Privacy-first browser activity signals for the Parallax local tracker.

**Detailed description:**

> Parallax helps you track project work without sending your browsing history to a website. The extension classifies the active tab in your browser as local testing, optional documentation context, or other, then sends only that coarse category and the browser family to the Parallax agent running on this computer. A local development port is included only for localhost testing so Parallax can match the test to a project.
>
> If you turn on window kinds in the Parallax app (off by default), the extension also sends what a listed site, or a site you made a rule for in the app, is for (video, social, game, chat, deploying, planning, design, meeting or mail). It decides that from the site's name inside the browser; the name is not sent. The app uploads the category with the rest of your log if your computer is linked.
>
> Page addresses, titles and page content stay in your browser. Documentation context is off unless you opt in. If you do, and allow access to the listed documentation sites (docs.rs, doc.rust-lang.org, developer.mozilla.org, learn.microsoft.com, docs.python.org, developer.apple.com and docs.github.com), the number of words on screen and a scrambled code for which part it is also go to the Parallax app, which uploads them to Parallax with the rest of your log if your computer is linked. The extension does not record your screen, import browsing history, run AI models, use advertising analytics, or send browsing data to a remote service. Its only network destination is the Parallax agent at `127.0.0.1:24826`.

**Suggested category:** Productivity.

**Single purpose:** Tell the user's local Parallax agent what kind of tab is in front and, if the user opts in, how many words of a listed documentation page are on screen, so project tracking can count testing and reading documentation.

## Permission justifications

| Permission | Review justification |
| --- | --- |
| `tabs` | Read the active tab's address in the extension background solely to classify it locally and detect a localhost development port. The extension does not read the tab title or page content, and does not send or store the address. The permission also supports tab activation and URL-change events so the local classification stays current. |
| `alarms` | Retry the local report and check the local agent's extension-version policy on a one-minute schedule, including when the popup is closed. |
| `storage` | Store the optional documentation setting, a random value used to make the part codes, and (for the current session) which tab last reported. No address, title, history or page content is stored. |
| `scripting` (optional) | Asked for only when the user turns the documentation setting on. Registers the content script on the listed sites, and removes it again. |
| `https://` access to the listed documentation sites (optional) | Asked for with `scripting`. The content script counts the words of the page's main text that are on screen. The text does not leave the page. Turning the setting off gives the access back. |
| `http://127.0.0.1:24826/*` host permission | Communicate only with the Parallax agent on the same computer. This local HTTP origin receives the browser family, coarse class, a port for localhost testing and, when the app asks for it, a site category; it is the only network destination declared by the extension. No wildcard remote domain is requested. |

The extension does not request `history` or `activeTab`. At install it asks for no `scripting` and no access to any website. Its update link is opened only after the user clicks it; it is not a background data endpoint.

## Privacy practices wording

Use this wording in each store's privacy/data-use form and link the Parallax privacy policy if the store requires a policy URL:

> Parallax Browser Extension processes the active tab address in memory on the user's device to determine a coarse class and, for localhost testing only, a local development port. It does not collect or transmit page addresses, titles, page text, screenshots, browsing history, account credentials or personal profile data. It sends the browser family, coarse class, and optional localhost port only to the Parallax agent at `127.0.0.1:24826`. When the person has turned on window kinds in the Parallax app, it also sends what a listed site, or a site the person made a rule for in the app, is for, one of a fixed list of categories, decided from the host name inside the browser; the host name is not sent. The agent writes the category to the user's log, which is uploaded with the rest of the log when the computer is linked. When the documentation-context setting is enabled, it may send the coarse `docs` class; the domain and address are still not sent. If the user also allows access to the listed documentation sites, it counts the words of the page text on screen inside the page and sends the agent, for each part, the count (rounded down to fives) and a 16-character code made from a random value kept in the browser, the page address and the part's number. The address and text are not sent or stored. The agent writes these to the user's log, which is uploaded to Parallax with the rest of the log when the computer is linked to an account. It stores the opt-in setting and the random value. It sends its public extension version to the local agent for compatibility notices. It has no analytics, advertising, third-party network calls or AI inference.

The agent separately synchronizes Parallax tracking data according to the desktop app's own disclosures. Keep the extension listing clear that this extension itself sends its reports only to the local agent, and that the agent uploads the word counts and codes with the log. Do not describe the extension as an uploader of URLs or browsing history.

### Firefox data collection permissions

`browsingActivity` stays required, as before. `websiteContent` and `websiteActivity` are optional and asked for only when the user turns the setting on. Mozilla counts as transmission anything handled outside the add-on or the browser, which the local agent is. `websiteContent` covers anything visible on a website; word counts are taken from it, even though no text is sent. `websiteActivity` includes scrolling, and the reports follow what the user scrolls to.

## What the popup reads

The popup asks the app on this computer for today's counted time and the project with most of it, and shows them. It
sends nothing for this. The app names no excluded or hidden project, and answers no website.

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
- Explain that `tabs` is used for local address classification, but only the derived class, the optional local port and, while window kinds are on in the app, a site category leave the browser for it. The content script sends only codes and word counts. The store's privacy/data-use form must match the wording above.
- The manifest description is longer than the 132 characters the Chrome Web Store allows; shorten it before a store upload.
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
