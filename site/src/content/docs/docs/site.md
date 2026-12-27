---
title: "The website"
description: "How this site is built and where its numbers come from."
---

The website uses React with Tailwind CSS, built to static pages by Astro. Some charts use components from [Bklit UI](https://bklit.com/); the dashboard’s credited-time breakdown and interval timeline use the Parallax UI. These docs use [Starlight](https://starlight.astro.build/).

## Run it

```sh
cd site
npm ci
npm run dev
```

`npm run build` writes the finished site to `site/dist`. Search in these docs only works in a build, not in the development server.

The hosted site serves the landing page and docs alongside the [dashboard](/app/). The dashboard uses signed-in, same-origin API requests to the Rust server. [Installation](/docs/install/) lives in the docs. The signed-in [leaderboard](/app/leaderboard/) and role-gated staff review and admin tools live inside the dashboard. A program's reviewers use a separate tool at [/programs/](/programs/). To try either without an account or tracker data, open `/app/?demo=1` or `/programs/?demo=1` for labeled sample data.

## Where the numbers come from

The home page's day graph and the two figures beside it are a made-up example, labelled as one there. They are in `site/src/lib/example-day.ts`.

`site/src/data/day.json` holds one real day from the author's log, counted under the older V8 rule. Only the previous home page draws it, on the `/hero-preview/` routes that exist during development. The file holds totals and amounts per time bin, with no project names or text. The sample log line in these docs does show one real timestamp.

To make it again, run this from the top of the repository on a **copy** of a log folder:

```sh
python site/scripts/export-day.py YYYY-MM-DD LOG_DIR PARALLAX_BIN
```

## Adding a docs page

Add a Markdown file in `site/src/content/docs/docs/` with a `title` and a `description`, then add it to the sidebar in `site/astro.config.mjs`.
