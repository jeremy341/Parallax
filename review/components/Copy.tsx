"use client";

import { useState } from "react";
import { Button } from "./ui";

export function CopyButton({ value, label = "Copy" }: { value: string; label?: string }) {
  const [said, setSaid] = useState("");
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(value);
      setSaid("Copied");
    } catch {
      setSaid("Select it and copy");
    }
  };
  return (
    <>
      <Button small variant="outline" onClick={copy}>{label}</Button>
      <span role="status" className="hc-muted text-sm">{said}</span>
    </>
  );
}

/** A secret the server shows once. It lives in the page's memory only: never in the address or in storage. */
export function Once({ title, value, onDone }: { title: string; value: string; onDone: () => void }) {
  return (
    <div className="rv-once" role="group" aria-label={title}>
      <p><strong>{title}</strong> Copy it now. It is not shown again.</p>
      <code className="rv-code">{value}</code>
      <div className="rv-actions">
        <CopyButton value={value} />
        <Button small variant="ghost" onClick={onDone}>I have it</Button>
      </div>
    </div>
  );
}
