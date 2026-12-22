/** The Settings sections, in the order of the left list. DOM ids are `settings-<id>`. */
export type SectionId = 'app' | 'account' | 'privacy' | 'tools' | 'tracking' | 'data' | 'about';

export const SECTIONS: readonly { id: SectionId; label: string }[] = [
  { id: 'app', label: 'App' },
  { id: 'account', label: 'Account' },
  { id: 'privacy', label: 'Privacy' },
  { id: 'tools', label: 'Tools' },
  { id: 'tracking', label: 'Tracking comparison' },
  { id: 'data', label: 'Data' },
  { id: 'about', label: 'About' }
];

export const domId = (id: SectionId): string => `settings-${id}`;
