---
title: "The website"
description: "How this site is built and where its numbers come from."
---

The website uses React with Tailwind CSS, built to static pages by Astro. The charts are [Bklit UI](https://bklit.com/). These docs use [Starlight](https://starlight.astro.build/).

## Run it

```sh
cd site
npm install
npm run dev
```

`npm run build` writes the finished site to `site/dist`. Search in these docs only works in a build, not in the development server.

## Where the numbers come from

The home page shows one real day from the author's log, saved in `site/src/data/day.json`. It holds totals and amounts per time bin, with no project names or text. The sample log line on the home page and in these docs does show one real timestamp.

To make it again, run this from the top of the repository on a **copy** of a log folder:

```sh
python site/scripts/export-day.py YYYY-MM-DD LOG_DIR PARALLAX_BIN
```

## Adding a docs page

Add a Markdown file in `site/src/content/docs/docs/` with a `title` and a `description`, then add it to the sidebar in `site/astro.config.mjs`.
