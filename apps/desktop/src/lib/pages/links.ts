import { openExternal } from '$lib/ipc';
import { WEBSITE } from '$lib/data/extra';
import { toast } from '$lib/ui';

/** Open a page of the Parallax website in the system browser. Shows the real reason when the app refuses or fails. */
export async function openSite(path: string): Promise<void> {
  try {
    await openExternal(`${WEBSITE}${path}`);
  } catch (reason) {
    toast.error('Could not open the link', reason instanceof Error ? reason.message : undefined);
  }
}
