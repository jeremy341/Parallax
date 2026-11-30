import { EXTENSION_VERSION } from './version.js';

export const DEFAULT_UPDATE_URL = 'https://parallax.dino.icu/extension';
const NUMERIC_VERSION = /^\d+\.\d+\.\d+(?:\.\d+)?$/;

function versionParts(value) {
  if (typeof value !== 'string' || !NUMERIC_VERSION.test(value)) return null;
  const parts = value.split('.').map(Number);
  return parts.every((part) => Number.isSafeInteger(part)) ? parts : null;
}

function compareVersions(left, right) {
  const a = versionParts(left);
  const b = versionParts(right);
  if (!a || !b) return null;
  for (let i = 0; i < Math.max(a.length, b.length); i += 1) {
    const difference = (a[i] ?? 0) - (b[i] ?? 0);
    if (difference !== 0) return Math.sign(difference);
  }
  return 0;
}

function updateUrl(status) {
  const safeHttpsUrl = (candidate) => {
    if (typeof candidate !== 'string') return null;
    try {
      const parsed = new URL(candidate);
      return parsed.protocol === 'https:' && parsed.hostname && !parsed.username && !parsed.password ? parsed : null;
    } catch {
      return null;
    }
  }

  const direct = safeHttpsUrl(status?.extension_update_url);
  if (direct) return direct.pathname === '/' ? new URL('/extension', direct.origin).href : direct.href;
  const origin = safeHttpsUrl(status?.extension_update_origin);
  return origin ? new URL('/extension', origin.origin).href : DEFAULT_UPDATE_URL;
}

function updateState(status, currentVersion) {
  const current = versionParts(currentVersion);
  if (!current || !status || typeof status !== 'object') return 'unknown';

  const hasMinimum = Object.hasOwn(status, 'min_extension_version');
  const hasLatest = Object.hasOwn(status, 'latest_extension_version');
  if (!hasMinimum && !hasLatest) return 'unknown';

  const minimum = status.min_extension_version;
  const latest = status.latest_extension_version;
  if (minimum != null && !versionParts(minimum)) return 'unknown';
  if (minimum != null && compareVersions(currentVersion, minimum) < 0) return 'required';
  if (latest != null && !versionParts(latest)) return 'unknown';
  if (latest != null && compareVersions(currentVersion, latest) < 0) return 'available';
  return 'current';
}

export function getUpdateNotice(status, currentVersion = EXTENSION_VERSION) {
  const state = updateState(status, currentVersion);
  if (state === 'required') {
    return {
      kind: 'required',
      title: 'Update required',
      description: 'This extension is too old to report tracking reliably.',
      action: 'Update extension',
      url: updateUrl(status),
    };
  }
  if (state === 'available') {
    return {
      kind: 'available',
      title: 'Update available',
      description: 'A newer Parallax extension is ready.',
      action: 'Get update',
      url: updateUrl(status),
    };
  }
  return null;
}

export function toolbarBadgeText(status, currentVersion = EXTENSION_VERSION) {
  const state = updateState(status, currentVersion);
  if (state === 'required') return '!';
  if (state === 'current' || state === 'available') return '';
  return null;
}

export async function updateToolbarBadge(action, status, currentVersion = EXTENSION_VERSION) {
  const text = toolbarBadgeText(status, currentVersion);
  if (text === null || !action?.setBadgeText) return false;
  try {
    if (text === '!') await action.setBadgeBackgroundColor?.({ color: '#b42318' });
    await action.setBadgeText({ text });
    return true;
  } catch {
    return false;
  }
}
