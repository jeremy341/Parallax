/** Toast queue. Mount `<Toast />` once (the root layout does) and call `toast.show(...)` from anywhere. */

export type ToastTone = 'info' | 'ok' | 'warn' | 'danger';

export type ToastItem = {
  id: number;
  tone: ToastTone;
  title: string;
  message?: string;
  action?: { label: string; onclick: () => void };
};

let nextId = 1;

class ToastStore {
  items = $state<ToastItem[]>([]);

  show(t: Omit<ToastItem, 'id' | 'tone'> & { tone?: ToastTone; duration?: number }): number {
    const id = nextId++;
    const { duration, tone = 'info', ...rest } = t;
    // Errors stay until dismissed; everything else leaves by itself, slower when there is something to press.
    const ms = duration ?? (tone === 'danger' ? 0 : rest.action ? 10_000 : 5000);
    this.items = [...this.items.slice(-3), { id, tone, ...rest }];
    if (ms > 0) setTimeout(() => this.dismiss(id), ms);
    return id;
  }

  ok(title: string, message?: string) {
    return this.show({ tone: 'ok', title, message });
  }

  error(title: string, message?: string) {
    return this.show({ tone: 'danger', title, message });
  }

  dismiss(id: number) {
    this.items = this.items.filter((i) => i.id !== id);
  }
}

export const toast = new ToastStore();
