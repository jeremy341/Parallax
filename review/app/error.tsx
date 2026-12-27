"use client";

import { Button, EmptyState } from "@/components/ui";

// In production Next hides the server's sentence here, so this stays general.
export default function Failed({ reset }: { reset: () => void }) {
  return (
    <main className="py-24">
      <EmptyState title="Something went wrong">The server may be busy or away. Nothing was changed.</EmptyState>
      <p className="text-center"><Button onClick={reset}>Try again</Button></p>
    </main>
  );
}
