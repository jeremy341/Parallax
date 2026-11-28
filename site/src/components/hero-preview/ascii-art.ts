import { spell } from "./spell";

const hashGlyphs = {
  P: ["#### ", "##  #", "##  #", "#### ", "##   ", "##   ", "##   "],
  A: [" ### ", "## ##", "## ##", "#####", "## ##", "## ##", "## ##"],
  R: ["#### ", "##  #", "##  #", "#### ", "## # ", "##  #", "##  #"],
  L: ["##   ", "##   ", "##   ", "##   ", "##   ", "##   ", "#####"],
  X: ["## ##", "## ##", " ### ", "  #  ", " ### ", "## ##", "## ##"],
};

const wireGlyphs = {
  P: [" ____  ", "|  _ \\ ", "| |_) |", "|  __/ ", "| |    ", "|_|    "],
  A: ["   _   ", "  / \\  ", " / _ \\ ", "/ ___ \\", "| | | |", "|_| |_|"],
  R: [" ____  ", "|  _ \\ ", "| |_) |", "|  _ < ", "| | \\ \\", "|_| \\_\\"],
  L: [" _     ", "| |    ", "| |    ", "| |    ", "| |___ ", "|_____|"],
  X: ["__   __", "\\ \\ / /", " \\ V / ", " / ^ \\ ", "/ / \\ \\", "\\_\\ /_/"],
};

const stencilGlyphs = {
  P: ["###.", "#..#", "###.", "#...", "#...", "#..."],
  A: [".##.", "#..#", "####", "#..#", "#..#", "#..#"],
  R: ["###.", "#..#", "###.", "#.#.", "#..#", "#..#"],
  L: ["#...", "#...", "#...", "#...", "#...", "####"],
  X: ["#..#", "#..#", ".##.", ".##.", "#..#", "#..#"],
};

const signalGlyphs = {
  P: [".###.", "#...#", "#...#", "####.", "#....", "#....", "#....", "#...."],
  A: ["..#..", ".#.#.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
  R: [".###.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#", "#...#"],
  L: ["#....", "#....", "#....", "#....", "#....", "#....", "#....", ".####"],
  X: ["#...#", "#...#", ".#.#.", "..#..", "..#..", ".#.#.", "#...#", "#...#"],
};

const signalTexture = ["=", ":", "+", "=", ":", "+", ":", "="];

export const asciiWordmarks = {
  "terminal-hash": {
    name: "Terminal Hash",
    description: "Heavy lettering built from hash marks.",
    rows: spell(hashGlyphs, " "),
  },
  "ascii-wire": {
    name: "Wire Outline",
    description: "Open lettering drawn with slashes, pipes, and underscores.",
    rows: spell(wireGlyphs, " "),
  },
  "ascii-brackets": {
    name: "Bracket Stencil",
    description: "A compact stencil built from square brackets.",
    rows: spell(stencilGlyphs, ".").map((row) => [...row].map((mark) => mark === "#" ? "[]" : "  ").join("")),
  },
  "ascii-signal": {
    name: "Signal Lines",
    description: "Tall lettering with alternating bands of punctuation.",
    rows: spell(signalGlyphs, "..").map((row, index) => row.replaceAll(".", " ").replaceAll("#", signalTexture[index])),
  },
} as const;
