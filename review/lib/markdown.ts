// Adapted from loadout; see NOTICE.md. A small Markdown subset. Everything is escaped, so no HTML in the text survives.
// Pictures are shown as links: the desk loads nothing from other hosts.
import { isWebLink } from "./safeUrl";

const ENTITIES: Record<string, string> = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" };
const esc = (s: string) => s.replace(/[&<>"']/g, (c) => ENTITIES[c]);
const anchor = (url: string, inner: string) => `<a href="${esc(url)}" target="_blank" rel="noopener noreferrer">${inner}</a>`;
const SLOT = "\u0000";

const emphasis = (escaped: string) =>
  escaped
    .replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>")
    .replace(/__([^_]+)__/g, "<strong>$1</strong>")
    .replace(/(^|[^*])\*([^*\s][^*]*?)\*/g, "$1<em>$2</em>")
    .replace(/~~([^~]+)~~/g, "<s>$1</s>");

// Code and links are set aside first, so "*" or "_" inside them is never read as emphasis.
function inline(input: string): string {
  const slots: string[] = [];
  const stash = (html: string) => `${SLOT}${slots.push(html) - 1}${SLOT}`;
  const tokens = input
    .replaceAll(SLOT, "")
    .replace(/`([^`]+)`/g, (_m, code: string) => stash(`<code>${esc(code)}</code>`))
    .replace(/!?\[([^\[\]]*)\]\(([^)\s]+)\)/g, (_m, text: string, url: string) =>
      stash(isWebLink(url) ? anchor(url, emphasis(esc(text || url))) : emphasis(esc(text))),
    );
  let html = emphasis(esc(tokens));
  // A slot can hold another one (code inside a link's words).
  for (let i = 0; i < 4 && html.includes(SLOT); i++) html = html.replace(/\u0000(\d+)\u0000/g, (_m, n: string) => slots[Number(n)] ?? "");
  return html.replaceAll(SLOT, "");
}

const RULE = /^\s*([-*_])\1\1+\s*$/;
const BLOCK = /^(#{1,6}\s|```|>\s?|\s*[-*+]\s+|\s*\d+\.\s+)/;

export function renderMarkdown(source: string | null | undefined): string {
  const lines = String(source ?? "").split(/\r?\n/);
  let html = "";
  let list: "ul" | "ol" | null = null;
  const close = () => {
    if (list) html += `</${list}>`;
    list = null;
  };
  const item = (kind: "ul" | "ol", text: string) => {
    if (list !== kind) {
      close();
      html += `<${kind}>`;
      list = kind;
    }
    html += `<li>${inline(text)}</li>`;
  };
  for (let i = 0; i < lines.length; ) {
    const line = lines[i++];
    const heading = line.match(/^(#{1,6})\s+(.*)$/);
    const bullet = line.match(/^\s*[-*+]\s+(.*)$/);
    const number = line.match(/^\s*\d+\.\s+(.*)$/);
    if (line.startsWith("```")) {
      close();
      const code: string[] = [];
      while (i < lines.length && !lines[i].startsWith("```")) code.push(lines[i++]);
      i++;
      html += `<pre><code>${esc(code.join("\n"))}</code></pre>`;
    } else if (heading) {
      close();
      html += `<h${heading[1].length}>${inline(heading[2])}</h${heading[1].length}>`;
    } else if (RULE.test(line)) {
      close();
      html += "<hr />";
    } else if (line.startsWith(">")) {
      close();
      const quote = [line];
      while (i < lines.length && lines[i].startsWith(">")) quote.push(lines[i++]);
      html += `<blockquote>${inline(quote.map((q) => q.replace(/^>\s?/, "")).join(" "))}</blockquote>`;
    } else if (bullet) item("ul", bullet[1]);
    else if (number) item("ol", number[1]);
    else if (!line.trim()) close();
    else {
      close();
      const paragraph = [line];
      while (i < lines.length && lines[i].trim() && !BLOCK.test(lines[i]) && !RULE.test(lines[i])) paragraph.push(lines[i++]);
      html += `<p>${paragraph.map(inline).join("<br />")}</p>`;
    }
  }
  close();
  return html;
}
