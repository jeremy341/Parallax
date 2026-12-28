import { describe, expect, test } from "bun:test";
import { renderMarkdown } from "@/lib/markdown";
import { isWebLink } from "@/lib/safeUrl";
import { securityHeaders } from "@/lib/security";

test("only plain web addresses are links", () => {
  for (const ok of ["https://example.com/a?b=1#c", "http://localhost:3000"]) expect(isWebLink(ok)).toBe(true);
  for (const bad of ["javascript:alert(1)", "data:text/html,x", "//evil.example", "/path", "https:/x", "http://a b", "https://a\\b", "https://a\n.example", "", null]) {
    expect(isWebLink(bad)).toBe(false);
  }
});

describe("markdown", () => {
  test("raw HTML stays text", () => {
    const html = renderMarkdown("<script>alert(1)</script> <img src=x onerror=a>\n```\n<b>\n```\n# <i>x</i>\n> <u>y</u>");
    for (const tag of ["<script", "<img", "<b>", "<i>", "<u>"]) expect(html).not.toContain(tag);
    expect(html).toContain("&lt;script&gt;");
  });

  test("bad links become words, good ones open safely", () => {
    for (const url of ["javascript:alert(1)", "data:text/html,x", "//evil.example/x", "/relative"]) {
      expect(renderMarkdown(`[click](${url})`)).not.toContain("<a ");
    }
    expect(renderMarkdown("[repo](https://github.com/a/b)")).toContain('rel="noopener noreferrer"');
  });

  test("quotes cannot leave an attribute, and pictures are only links", () => {
    expect(renderMarkdown('[x](https://a.example/"onmouseover="y)')).not.toContain('"onmouseover');
    expect(renderMarkdown("![cat](https://a.example/cat.png)")).not.toContain("<img");
  });

  test("lists, headings and code", () => {
    expect(renderMarkdown("# A\n- **b**\n- `c_d_`\n\n1. e")).toBe("<h1>A</h1><ul><li><strong>b</strong></li><li><code>c_d_</code></li></ul><ol><li>e</li></ol>");
  });
});

test("the policy lets no inline script run and nothing frames the desk", () => {
  const policy = securityHeaders("abc", false)["Content-Security-Policy"];
  const scripts = policy.split("; ").find((part) => part.startsWith("script-src"))!;
  expect(scripts).toBe("script-src 'self' 'nonce-abc' 'strict-dynamic'");
  expect(policy).toContain("frame-ancestors 'none'");
});
