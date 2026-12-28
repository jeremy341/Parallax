import { renderMarkdown } from "@/lib/markdown";

// The renderer escapes everything first, so this HTML holds only its own tags.
export function Markdown({ text }: { text: string }) {
  return <div className="hc-markdown" dangerouslySetInnerHTML={{ __html: renderMarkdown(text) }} />;
}
