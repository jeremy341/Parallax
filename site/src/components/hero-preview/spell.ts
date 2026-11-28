type Letter = "P" | "A" | "R" | "L" | "X";
const letters = ["P", "A", "R", "A", "L", "L", "A", "X"] as const;

export function spell(glyphs: Record<Letter, readonly string[]>, gap: string) {
  return glyphs.P.map((_, row) => letters.map((letter) => glyphs[letter][row]).join(gap));
}
