---
title: "FAQ"
description: "Short answers."
---

## Can I install it?

You can [build it from source](/docs/build-from-source/) and use the included installation command. Use a binary download only when its release, signature and operator are verified; the default example domain is not a service.

## Is it free?

Yes. It is licensed AGPL-3.0.

## Does it use AI to judge my work?

No. There is no model in the tracker. It records events and applies a written rule.

## Does it know I was really working?

No. It can show that input happened, that agents ran and that files changed. It cannot tell whether the time was well spent.

## Can an agent running alone add time?

No. In `credit_v8` an agent turn never adds time, and the report shows "Agent runtime" separately. Turns only limit what else is counted. But a mouse nudge counts as input, so the rule can count time when you were not paying attention. See [What counts today](/docs/counting-rule/#what-counts-today).

## Where does my data go?

The tracker keeps a local event log. Connecting an account uploads typed timing/project metadata to its configured central service. Review packets and public project sharing are separate choices. If your editor sends WakaTime heartbeats through Parallax, they are passed on to their earlier destination. See [Privacy](/docs/privacy/).

## Is this a Hack Club product?

No. Parallax is not an official Hack Club product.
