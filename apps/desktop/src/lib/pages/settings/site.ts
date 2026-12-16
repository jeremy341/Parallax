import { openExternal } from '$lib/ipc';
import { WEBSITE } from '$lib/data/extra';
import { toast } from '$lib/ui';

/**
 * Open a page of the Parallax website in the system browser (the Rust side allow-lists parallax.dino.icu).
 * Resolves to whether the browser was asked to open it, so callers only say "opened" when that is true.
 */
export async function openWebsite(path: string): Promise<boolean> {
  try {
    await openExternal(`${WEBSITE}${path}`);
    return true;
  } catch (reason) {
    toast.error('Could not open the link', reason instanceof Error ? reason.message : undefined);
    return false;
  }
}
