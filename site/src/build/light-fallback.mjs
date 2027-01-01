// A browser without light-dark() (before Chrome 123, Safari 17.5, Firefox 120) drops every colour written with it.
// This writes the light one again for those browsers, after each rule that needs it, so colours are written once.
const TEST = "(color: light-dark(red, red))";

/** The value with each light-dark(a, b) replaced by a. */
export function lightOnly(value) {
  let out = value;
  for (let at = out.indexOf("light-dark("); at >= 0; at = out.indexOf("light-dark(")) {
    let depth = 0;
    let comma = -1;
    let end = at + "light-dark".length;
    for (; end < out.length; end++) {
      if (out[end] === "(") depth++;
      else if (out[end] === ")" && --depth === 0) break;
      else if (out[end] === "," && depth === 1 && comma < 0) comma = end;
    }
    if (comma < 0 || end === out.length) return out;
    out = out.slice(0, at) + out.slice(at + "light-dark(".length, comma).trim() + out.slice(end + 1);
  }
  return out;
}

export default function lightFallback() {
  return {
    postcssPlugin: "parallax-light-fallback",
    OnceExit(root, { AtRule }) {
      const rules = [];
      root.walkRules((rule) => {
        if (rule.nodes.some((node) => node.type === "decl" && node.value.includes("light-dark("))) rules.push(rule);
      });
      for (const rule of rules) {
        const copy = rule.clone();
        copy.each((node) => {
          if (node.type === "decl" && node.value.includes("light-dark(")) node.value = lightOnly(node.value);
          else node.remove();
        });
        const fallback = new AtRule({ name: "supports", params: `not ${TEST}` });
        fallback.append(copy);
        rule.after(fallback);
      }
    },
  };
}
