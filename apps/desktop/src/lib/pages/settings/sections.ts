import type { IconName } from '$lib/ui';

/** The Settings tabs, in order. */
export type SectionId = 'app' | 'account' | 'privacy' | 'tools' | 'data';

export const SECTIONS: readonly { id: SectionId; label: string; hint: string; icon: IconName }[] = [
  { id: 'app', label: 'App', hint: 'Appearance, startup, about', icon: 'settings' },
  { id: 'account', label: 'Account', hint: 'Sign-in and profile', icon: 'key' },
  { id: 'privacy', label: 'Privacy', hint: 'What is recorded', icon: 'shield' },
  { id: 'tools', label: 'Tools', hint: 'Editors and agent apps', icon: 'plug' },
  { id: 'data', label: 'Data', hint: 'Replay, export, delete', icon: 'rows' }
];

/** Older `?tab=` values, for sections that now share a tab. */
export const MOVED: Record<string, SectionId> = { about: 'app', tracking: 'data' };

/** DOM id of one card: `settings-<id>`. */
export const domId = (id: string): string => `settings-${id}`;
