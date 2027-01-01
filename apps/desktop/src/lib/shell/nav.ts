import type { IconName } from '$lib/ui';

/** `note` is small muted text after the label (not a badge). */
export type NavItem = { id: string; label: string; href: string; icon: IconName; note?: string };

/** Order is fixed by CONTRACT.md. Routes live in src/routes/(app)/<id>. */
export const NAV: NavItem[] = [
  { id: 'today', label: 'Today', href: '/today', icon: 'today' },
  { id: 'week', label: 'Week', href: '/week', icon: 'calendar' },
  { id: 'day', label: 'Day', href: '/day', icon: 'clock' },
  { id: 'projects', label: 'Projects', href: '/projects', icon: 'projects' },
  { id: 'trends', label: 'Trends', href: '/trends', icon: 'trends' },
  { id: 'languages', label: 'Languages & Tools', href: '/languages', icon: 'languages' },
  { id: 'habits', label: 'Habits', href: '/habits', icon: 'habits' },
  { id: 'prompts', label: 'Prompts', href: '/prompts', icon: 'prompts' },
  { id: 'search', label: 'Search', href: '/search', icon: 'search' },
  { id: 'focus', label: 'Focus', href: '/focus', icon: 'timer' },
  { id: 'snapshots', label: 'Snapshots', href: '/snapshots', icon: 'camera' },
  { id: 'computers', label: 'Computers', href: '/computers', icon: 'computers' },
  { id: 'settings', label: 'Settings', href: '/settings', icon: 'settings' },
  { id: 'recording', label: 'Recording', href: '/recording', icon: 'recording' }
];

export const SIGN_IN_HREF = '/welcome?reauth=1';
export const WELCOME_DONE_KEY = 'parallax.welcome.done';
