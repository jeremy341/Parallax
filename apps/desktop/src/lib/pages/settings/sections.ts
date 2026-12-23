/** The Settings tabs, in order. */
export type SectionId = 'app' | 'account' | 'privacy' | 'tools' | 'data';

export const SECTIONS: readonly { id: SectionId; label: string }[] = [
  { id: 'app', label: 'App' },
  { id: 'account', label: 'Account' },
  { id: 'privacy', label: 'Privacy' },
  { id: 'tools', label: 'Tools' },
  { id: 'data', label: 'Data' }
];

/** Older `?tab=` values, for sections that now share a tab. */
export const MOVED: Record<string, SectionId> = { about: 'app', tracking: 'data' };

/** DOM id of one card: `settings-<id>`. */
export const domId = (id: string): string => `settings-${id}`;
