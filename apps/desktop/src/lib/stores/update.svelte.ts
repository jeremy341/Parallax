/** The app's own update: what Rust reports, shown in Settings and, once one is waiting, in the sidebar. */
import { onAppUpdate, updateStatus, type AppUpdate } from '$lib/ipc';

class Updates {
  status = $state<AppUpdate | null>(null);
  #watching = false;

  /** Safe to call from every component that shows it. */
  watch() {
    if (this.#watching) return;
    this.#watching = true;
    let pushed = false;
    void onAppUpdate((next) => {
      pushed = true;
      this.status = next;
    });
    void updateStatus().then(
      // An event that arrived first is newer than this answer.
      (next) => {
        if (!pushed) this.status = next;
      },
      () => {}
    );
  }
}

export const updates = new Updates();
