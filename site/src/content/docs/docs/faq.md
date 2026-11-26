---
title: "FAQ"
description: "Short answers."
---

## Can I install it?

Not with an installer yet. You can [build it from source](/docs/build-from-source/).

## Is it free?

Yes. It is licensed AGPL-3.0.

## Does it use AI to judge my work?

No. There is no model in the tracker. It records events and applies a written rule.

## Does it know I was really working?

No. It can show that input happened, that agents ran and that files changed. It cannot tell whether the time was well spent.

## Can an agent running alone add time?

We have not ruled it out. The report keeps "Agent runtime" separate from "Human active time", but the rule uses agent turns while it decides what to count. A turn that never gets a reply can run for up to 4 hours in that accounting, and we have not checked every path from there to the total.

## Where does my data go?

There is no Parallax server, so the log stays on your disk. If your editor sends WakaTime heartbeats through Parallax, they are passed on to where they went before. See [Privacy](/docs/privacy/).

## Is this a Hack Club product?

No. Parallax is not an official Hack Club product.
