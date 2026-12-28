// Text against what it sits on, worked out from styles/tokens.css: 4.5 to 1 in both themes (WCAG 1.4.3).
import { describe, expect, test } from "bun:test";

const css = await Bun.file(new URL("../styles/tokens.css", import.meta.url)).text();
type Rgb = [number, number, number];
const rgb = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)) as Rgb;
function token(name: string, theme: 0 | 1): Rgb {
  const found = css.match(new RegExp(`--${name}: (?:light-dark\\((#\\w{6}), (#\\w{6})\\)|(#\\w{6}));`));
  if (!found) throw new Error(`no token ${name}`);
  return rgb(found[3] ?? found[theme + 1]);
}
const mix = (top: Rgb, share: number, under: Rgb) => top.map((c, i) => c * share + under[i] * (1 - share)) as Rgb;
const light = (colour: Rgb) => {
  const [r, g, b] = colour.map((c) => (c / 255 <= 0.04045 ? c / 255 / 12.92 : ((c / 255 + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
const ratio = (a: Rgb, b: Rgb) => {
  const [hi, lo] = [light(a), light(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
};

/** Every text colour with the fills it is written on, as the styles mix them. */
function pairs(theme: 0 | 1): [string, Rgb, Rgb][] {
  const t = (name: string) => token(name, theme);
  const [canvas, surface, raised, text, muted, accent] = ["canvas", "surface", "raised", "text", "muted", "accent"].map(t);
  const out: [string, Rgb, Rgb][] = [];
  const grounds = { canvas, surface, raised, hover: mix(text, 0.05, surface) };
  for (const ink of ["text", "muted", "accent-text", "ok", "bad", "warn"]) {
    for (const [name, ground] of Object.entries(grounds)) out.push([`${ink} on ${name}`, t(ink), ground]);
  }
  // Tinted badges, callouts, cards and buttons, over a sheet.
  for (const [ink, share] of [["ok", 0.13], ["bad", 0.14], ["warn", 0.15]] as const) {
    const tint = mix(t(ink), share, surface);
    out.push([`${ink} on its tint`, t(ink), tint], [`text on ${ink} tint`, text, tint], [`muted on ${ink} tint`, muted, tint]);
  }
  // Stacked fills: a count inside the tab row, a badge inside a flagged check or a coloured card.
  out.push(["muted on count over raised", muted, mix(text, 0.06, raised)]);
  out.push(["warn badge in a flagged check", t("warn"), mix(t("warn"), 0.15, mix(t("warn"), 0.11, surface))]);
  const accentTint = mix(accent, 0.16, surface);
  out.push(["accent-text on accent tint", t("accent-text"), accentTint], ["text on accent tint", text, accentTint], ["muted on accent tint", muted, accentTint]);
  out.push(["ink on accent", t("accent-ink"), accent], ["ink on accent hover", t("accent-ink"), t("accent-hover")]);
  return out;
}

describe.each([["light", 0], ["dark", 1]] as const)("%s theme", (_, theme) => {
  test("text has at least 4.5 to 1", () => {
    const low = pairs(theme).map(([name, ink, ground]) => [name, Number(ratio(ink, ground).toFixed(2))] as const).filter(([, r]) => r < 4.5);
    expect(low).toEqual([]);
  });
  test("focus rings and field edges have at least 3 to 1", () => {
    for (const ground of ["canvas", "surface"]) expect(ratio(token("focus", theme), token(ground, theme))).toBeGreaterThanOrEqual(3);
  });
});
