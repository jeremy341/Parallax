"use client";

import type { You } from "@/lib/types";
import { CommandPalette } from "./CommandPalette";
import { useRail } from "./rail";

export function Search({ slug, you }: { slug: string; you: You }) {
  return <CommandPalette slug={slug} you={you} onToggleRail={useRail().toggle} />;
}
