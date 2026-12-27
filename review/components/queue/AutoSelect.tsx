"use client";

import type { ComponentProps } from "react";

/** A select that sends its form when the choice changes. */
export function AutoSelect(props: ComponentProps<"select">) {
  return <select {...props} className="hc-select" onChange={(e) => e.currentTarget.form?.requestSubmit()} />;
}
