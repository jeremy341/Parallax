import { useState } from "react";
import { problem } from "./api";

/** One write at a time, with what went wrong kept for the screen. */
export function useAction() {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  async function run(action: () => Promise<unknown>): Promise<boolean> {
    if (busy) return false;
    setBusy(true);
    setError("");
    try {
      await action();
      return true;
    } catch (failed) {
      setError(problem(failed));
      return false;
    } finally {
      setBusy(false);
    }
  }
  return { busy, error, run };
}
