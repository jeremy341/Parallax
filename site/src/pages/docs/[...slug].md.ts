// Every docs page as plain Markdown, for "View as Markdown" and "Copy as Markdown".
import type { APIRoute, GetStaticPaths } from "astro";
import { getCollection } from "astro:content";

export const getStaticPaths: GetStaticPaths = async () =>
  (await getCollection("docs"))
    .filter((entry) => entry.id.startsWith("docs/"))
    .map((entry) => ({ params: { slug: entry.id.slice("docs/".length) }, props: { entry } }));

export const GET: APIRoute = ({ props }) =>
  new Response(`# ${props.entry.data.title}\n\n${props.entry.body ?? ""}`, {
    headers: { "content-type": "text/markdown; charset=utf-8" },
  });
