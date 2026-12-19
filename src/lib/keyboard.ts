import type { SearchScope } from '../types/ipc';

export interface ScopeMeta {
  scope: SearchScope;
  label: string;
  placeholder: string;
  icon: string;
  prefixHint?: string;
}

export const SCOPE_META: Record<SearchScope, ScopeMeta> = {
  root: {
    scope: 'root',
    label: 'Hydra',
    placeholder: 'Search apps, files, commands, math...',
    icon: 'search',
  },
  files: {
    scope: 'files',
    label: 'Files',
    placeholder: 'Search indexed files and folders...',
    icon: 'folder-search',
    prefixHint: 'f',
  },
  clipboard: {
    scope: 'clipboard',
    label: 'Clipboard',
    placeholder: 'Search clipboard history...',
    icon: 'clipboard-list',
    prefixHint: 'cb',
  },
  windows: {
    scope: 'windows',
    label: 'Windows',
    placeholder: 'Switch or snap open windows...',
    icon: 'app-window',
    prefixHint: 'w',
  },
  processes: {
    scope: 'processes',
    label: 'Processes & Ports',
    placeholder: 'Search running processes or port numbers...',
    icon: 'cpu',
    prefixHint: 'proc',
  },
  settings: {
    scope: 'settings',
    label: 'Settings',
    placeholder: 'Filter settings...',
    icon: 'settings',
  },
};

const KEY_DISPLAY_MAP: Record<string, string> = {
  ctrl: 'Ctrl',
  control: 'Ctrl',
  alt: 'Alt',
  shift: '⇧',
  meta: 'Win',
  win: 'Win',
  super: 'Win',
  enter: '↵',
  return: '↵',
  esc: 'Esc',
  escape: 'Esc',
  tab: 'Tab',
  space: 'Space',
  backspace: '⌫',
  del: 'Del',
  delete: 'Del',
  arrowup: '↑',
  up: '↑',
  arrowdown: '↓',
  down: '↓',
  arrowleft: '←',
  left: '←',
  arrowright: '→',
  right: '→',
};

/**
 * Parses a shortcut string like "Ctrl+Shift+C" or "Enter" into display keycap tokens.
 */
export function formatShortcutKeys(shortcut?: string): string[] {
  if (!shortcut) return [];
  return shortcut
    .split('+')
    .map((part) => part.trim())
    .filter(Boolean)
    .map((part) => {
      const lower = part.toLowerCase();
      if (KEY_DISPLAY_MAP[lower]) {
        return KEY_DISPLAY_MAP[lower];
      }
      return part.length === 1 ? part.toUpperCase() : part;
    });
}

function normalizeEventKey(key: string): string {
  const lower = key.toLowerCase();
  if (lower === ' ') return 'space';
  if (lower === 'escape') return 'esc';
  if (lower === 'delete') return 'del';
  if (lower === 'return') return 'enter';
  if (lower === 'arrowup') return 'up';
  if (lower === 'arrowdown') return 'down';
  if (lower === 'arrowleft') return 'left';
  if (lower === 'arrowright') return 'right';
  return lower;
}

/**
 * Tests whether a DOM KeyboardEvent matches an ActionDescriptor shortcut string.
 */
export function matchesShortcut(
  event: KeyboardEvent,
  shortcut?: string,
): boolean {
  if (!shortcut) return false;
  const parts = shortcut
    .split('+')
    .map((p) => p.trim().toLowerCase())
    .filter(Boolean);

  if (parts.length === 0) return false;

  let wantCtrl = false;
  let wantAlt = false;
  let wantShift = false;
  let wantMeta = false;
  let targetKey = '';

  for (const part of parts) {
    if (part === 'ctrl' || part === 'control') {
      wantCtrl = true;
    } else if (part === 'alt') {
      wantAlt = true;
    } else if (part === 'shift') {
      wantShift = true;
    } else if (part === 'meta' || part === 'win' || part === 'super') {
      wantMeta = true;
    } else {
      targetKey = normalizeEventKey(part);
    }
  }

  if (!targetKey) return false;

  const actualKey = normalizeEventKey(event.key);
  return (
    event.ctrlKey === wantCtrl &&
    event.altKey === wantAlt &&
    event.shiftKey === wantShift &&
    event.metaKey === wantMeta &&
    actualKey === targetKey
  );
}

/**
 * Formats a compact relative timestamp for clipboard / file metadata.
 */
export function formatRelativeTime(timestampSecondsOrMs: number): string {
  const ms =
    timestampSecondsOrMs < 1_000_000_000_000
      ? timestampSecondsOrMs * 1000
      : timestampSecondsOrMs;
  const diffSec = Math.max(0, Math.floor((Date.now() - ms) / 1000));

  if (diffSec < 10) return 'Just now';
  if (diffSec < 60) return `${diffSec}s ago`;
  const diffMin = Math.floor(diffSec / 60);
  if (diffMin < 60) return `${diffMin}m ago`;
  const diffHr = Math.floor(diffMin / 60);
  if (diffHr < 24) return `${diffHr}h ago`;
  const diffDays = Math.floor(diffHr / 24);
  if (diffDays < 30) return `${diffDays}d ago`;
  return new Date(ms).toLocaleDateString();
}
