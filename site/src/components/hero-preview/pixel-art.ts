import { spell } from "./spell";

const arcadeGlyphs = {
  P: ["#####.", "##..##", "##..##", "#####.", "##....", "##....", "##...."],
  A: [".####.", "##..##", "##..##", "######", "##..##", "##..##", "##..##"],
  R: ["#####.", "##..##", "##..##", "#####.", "##.##.", "##..##", "##..##"],
  L: ["##....", "##....", "##....", "##....", "##....", "######", "######"],
  X: ["##..##", "##..##", ".####.", "..##..", ".####.", "##..##", "##..##"],
};

const slantedGlyphs = {
  P: ["####.", "##..#", "##..#", "####.", "##...", "##...", "##...", "##..."],
  A: ["..##.", ".#.##", "#..##", "#..##", "#####", "#..##", "#..##", "#..##"],
  R: ["####.", "##..#", "##..#", "####.", "###..", "##.#.", "##..#", "##..#"],
  L: ["##...", "##...", "##...", "##...", "##...", "##...", "##...", "#####"],
  X: ["#..##", "#..##", ".###.", "..#..", "..#..", ".###.", "#..##", "#..##"],
};

const lampGlyphs = {
  P: ["####.", "#...#", "#...#", "####.", "#....", "#....", "#...."],
  A: [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
  R: ["####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#"],
  L: ["#....", "#....", "#....", "#....", "#....", "#....", "#####"],
  X: ["#...#", "#...#", ".#.#.", "..#..", ".#.#.", "#...#", "#...#"],
};

const ditherGlyphs = {
  P: ["#####..", "#+.+##.", "#+...##", "#+.+##.", "#####..", "#+.....", "#+.....", "##....."],
  A: ["..###..", ".##+##.", "##...##", "##...##", "#######", "#+...##", "##...+#", "##...##"],
  R: ["#####..", "#+.+##.", "#+...##", "#+.+##.", "#####..", "#+##...", "##.##..", "##..###"],
  L: ["##.....", "#+.....", "##.....", "#+.....", "##.....", "#+.....", "##+.+.+", "#######"],
  X: ["##...##", ".#+.+#.", "..###..", "...#...", "..###..", ".#+.+#.", "##...+#", "##...##"],
};

const slantedRows = spell(slantedGlyphs, "..");

export const ditherOutline = {
  name: "Dither Outline",
  description: "Square outlines with a second tone inside the strokes.",
  rows: spell(ditherGlyphs, "."),
  shape: "square",
} as const;

export const pixelWordmarks = {
  "arcade-block": {
    name: "Arcade Block",
    description: "Thick square strokes and broad counters.",
    rows: spell(arcadeGlyphs, "."),
    shape: "square",
  },
  "stepped-italic": {
    name: "Stepped Italic",
    description: "Tall pixel letters that lean in whole steps.",
    rows: slantedRows.map((row, index) => {
      const offset = Math.floor((slantedRows.length - 1 - index) / 2);
      return ".".repeat(offset) + row + ".".repeat(3 - offset);
    }),
    shape: "square",
  },
  "matrix-lamps": {
    name: "Matrix Lamps",
    description: "Round points spaced like a dot-matrix sign.",
    rows: spell(lampGlyphs, "."),
    shape: "round",
  },
  "dither-outline": ditherOutline,
} as const;
