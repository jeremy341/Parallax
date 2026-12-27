/** Proof requests, for the sidebar, the notice and the Recording page. Looked up at start, every 15 minutes while the
 *  app window is there, and when the Recording page opens. */
import { goto } from '$app/navigation';
import { onProofSending, proofList, proofSend, proofSet, proofWithdraw } from '$lib/ipc';
import { askedWords, dayWords } from '$lib/proof/words';
import type { Checks, ProofRequest, Sending } from '$lib/proof/types';
import { toast } from '$lib/ui/toasts.svelte';

const EVERY_MS = 15 * 60_000;
/** Requests the user was told about, and those they left unsent on purpose. Kept on this computer. */
const TOLD = 'parallax.proof.told';
const ASIDE = 'parallax.proof.aside';

const read = (key: string): number[] => {
  try {
    const list: unknown = JSON.parse(localStorage.getItem(key) ?? '[]');
    return Array.isArray(list) ? list.filter((v) => typeof v === 'number') : [];
  } catch {
    return [];
  }
};
const remember = (key: string, ids: number[]) => localStorage.setItem(key, JSON.stringify(ids.slice(-100)));
const message = (e: unknown) => (e instanceof Error ? e.message : 'The app could not complete that.');

class ProofStore {
  checks = $state.raw<Checks | null>(null);
  error = $state<string | null>(null);
  sending = $state.raw<Sending | null>(null);
  busy = $state(false);
  aside = $state.raw<number[]>([]);
  /** Counts cuts and covers made in this window, so that what would be sent is looked at again. */
  edits = $state(0);

  open = $derived(this.checks?.requests.filter((r) => r.status === 'open' && !this.aside.includes(r.id)) ?? []);

  connect(): () => void {
    this.aside = read(ASIDE);
    const listening = onProofSending((s) => {
      this.sending = s;
      if (!s.done) return;
      if (!s.error) toast.ok('Pictures sent');
      void this.refresh();
    });
    void this.refresh();
    const timer = setInterval(() => void this.refresh(), EVERY_MS);
    return () => {
      clearInterval(timer);
      void listening.then((stop) => stop());
    };
  }

  refresh = async () => {
    try {
      this.accept(await proofList());
    } catch (e) {
      this.error = message(e);
    }
  };

  set = (on: boolean) => this.run('Could not change picture checks', () => proofSet(on));
  withdraw = (id: number) => this.run('Could not take the pictures back', () => proofWithdraw(id));

  /** After a cut or a cover, pictures put on the server by a send that did not finish may show what is now private. */
  edited = async () => {
    this.edits++;
    for (const r of this.checks?.requests ?? []) {
      const going = this.sending?.id === r.id && !this.sending.done;
      const partly = r.pictures > 0 || (this.sending?.id === r.id && this.sending.sent > 0);
      if (r.status === 'open' && !going && partly) await this.withdraw(r.id);
    }
  };

  async send(id: number, version: string) {
    try {
      this.sending = await proofSend(id, version);
    } catch (e) {
      toast.error('Nothing was sent', message(e));
    }
  }

  setAside(id: number) {
    this.aside = [...this.aside.filter((known) => known !== id), id];
    remember(ASIDE, this.aside);
  }

  private accept(checks: Checks) {
    this.checks = checks;
    this.sending = checks.sending;
    this.error = null;
    this.tell(checks.requests);
  }

  /** One notice for each new request. */
  private tell(requests: ProofRequest[]) {
    const told = read(TOLD);
    const fresh = requests.filter((r) => r.status === 'open' && !told.includes(r.id));
    if (!fresh.length) return;
    remember(TOLD, [...told, ...fresh.map((r) => r.id)]);
    // On the Recording page the list already shows them.
    if (location.pathname === '/recording') return;
    for (const r of fresh) {
      toast.show({ title: 'Pictures were asked for', message: `${askedWords(r)}. You can send them until ${dayWords(r.due_ms)}.`, action: { label: 'Look', onclick: () => void goto('/recording') } });
    }
  }

  private async run(failed: string, action: () => Promise<Checks>) {
    this.busy = true;
    try {
      this.accept(await action());
    } catch (e) {
      toast.error(failed, message(e));
    } finally {
      this.busy = false;
    }
  }
}

export const proof = new ProofStore();
