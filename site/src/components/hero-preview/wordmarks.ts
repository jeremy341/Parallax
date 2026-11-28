import { asciiWordmarks } from "./ascii-art";
import { pixelWordmarks } from "./pixel-art";

export const heroWordmarks = { ...asciiWordmarks, ...pixelWordmarks };
export type HeroWordmarkVariant = keyof typeof heroWordmarks;

export function isHeroWordmarkVariant(variant: string): variant is HeroWordmarkVariant {
  return Object.hasOwn(heroWordmarks, variant);
}

export const wordmarkGroups = [
  { name: "ASCII", variants: Object.keys(asciiWordmarks) as (keyof typeof asciiWordmarks)[] },
  { name: "Pixel lettering", variants: Object.keys(pixelWordmarks) as (keyof typeof pixelWordmarks)[] },
];
