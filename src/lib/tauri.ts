import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type {
  ActionOutcome,
  AppSettings,
  ClipboardActionKind,
  ClipboardEntry,
  ClipboardFilter,
  ExecuteActionRequest,
  FilePreview,
  IndexStats,
  Quicklink,
  ReindexTarget,
  SearchRequest,
  SearchResponse,
  SearchScope,
  ToastEventPayload,
} from '../types/ipc';

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

const DEFAULT_SETTINGS: AppSettings = {
  hotkey: 'Alt+Space',
  clipboardHotkey: 'Alt+Shift+V',
  theme: 'system',
  backdrop: 'acrylic',
  launchAtStartup: false,
  indexedFolders: [],
  ignorePatterns: ['node_modules', '.git', 'target', 'dist', 'build', '.venv'],
  clipboardEnabled: true,
  clipboardMaxItems: 500,
  clipboardExcludedApps: ['1Password', 'Bitwarden', 'KeePassXC', 'KeePass'],
  themePreset: 'default',
  themeEffects: true,
  customAccent: '#ff6ba9',
  customBgImage: null,
  customBgOpacity: 0.42,
  customBgBlur: 2,
  customBgPosition: 'right',
  customEffect: 'sakura',
};

function mergeSettingsDefaults(partial: Partial<AppSettings>): AppSettings {
  return {
    ...DEFAULT_SETTINGS,
    ...partial,
  };
}

const DEFAULT_INDEX_STATS: IndexStats = {
  appCount: 0,
  fileCount: 0,
  isIndexing: false,
  lastIndexedAt: null,
};

function createBrowserFallbackSearch(request: SearchRequest): SearchResponse {
  const q = request.query.trim().toLowerCase();
  const builtIns: SearchResponse['items'] = [
    {
      id: 'hydra:view:files',
      providerId: 'hydra',
      title: 'Search Files',
      subtitle: 'Browse indexed documents, code, and media',
      category: 'Hydra',
      score: 100,
      matchIndices: [],
      icon: { kind: 'lucide', value: 'folder-search' },
      accessoryTag: 'f',
      pinned: false,
      actions: [
        { id: 'open', title: 'Open View', shortcut: 'Enter', icon: 'arrow-right' },
      ],
    },
    {
      id: 'hydra:view:clipboard',
      providerId: 'hydra',
      title: 'Clipboard History',
      subtitle: 'Search, preview, and paste recent clips',
      category: 'Hydra',
      score: 95,
      matchIndices: [],
      icon: { kind: 'lucide', value: 'clipboard-list' },
      accessoryTag: 'cb',
      pinned: false,
      actions: [
        { id: 'open', title: 'Open View', shortcut: 'Alt+Shift+V', icon: 'arrow-right' },
      ],
    },
    {
      id: 'hydra:view:windows',
      providerId: 'hydra',
      title: 'Window Switcher',
      subtitle: 'Switch focus or snap windows to halves and thirds',
      category: 'Hydra',
      score: 90,
      matchIndices: [],
      icon: { kind: 'lucide', value: 'app-window' },
      accessoryTag: 'w',
      pinned: false,
      actions: [
        { id: 'open', title: 'Open View', shortcut: 'Enter', icon: 'arrow-right' },
      ],
    },
    {
      id: 'hydra:view:processes',
      providerId: 'hydra',
      title: 'Process & Port Manager',
      subtitle: 'Inspect running tasks and terminate listening TCP ports',
      category: 'Hydra',
      score: 85,
      matchIndices: [],
      icon: { kind: 'lucide', value: 'cpu' },
      accessoryTag: 'kill',
      pinned: false,
      actions: [
        { id: 'open', title: 'Open View', shortcut: 'Enter', icon: 'arrow-right' },
      ],
    },
    {
      id: 'hydra:view:settings',
      providerId: 'hydra',
      title: 'Hydra Settings',
      subtitle: 'Configure hotkeys, theme, indexed folders, and quicklinks',
      category: 'Hydra',
      score: 80,
      matchIndices: [],
      icon: { kind: 'lucide', value: 'settings' },
      accessoryText: 'Ctrl+,',
      pinned: false,
      actions: [
        { id: 'open', title: 'Open View', shortcut: 'Ctrl+,', icon: 'arrow-right' },
      ],
    },
  ];

  const items = q
    ? builtIns.filter(
        (item) =>
          item.title.toLowerCase().includes(q) ||
          (item.subtitle?.toLowerCase().includes(q) ?? false),
      )
    : builtIns;

  return {
    query: request.query,
    scope: request.scope,
    items,
    calculator: null,
    elapsedMs: 1,
  };
}

export async function searchCommand(
  request: SearchRequest,
): Promise<SearchResponse> {
  if (!isTauriRuntime()) {
    return createBrowserFallbackSearch(request);
  }
  return invoke<SearchResponse>('search', { request });
}

export async function executeActionCommand(
  request: ExecuteActionRequest,
): Promise<ActionOutcome> {
  if (!isTauriRuntime()) {
    if (request.itemId.startsWith('hydra:view:')) {
      const scope = request.itemId.replace('hydra:view:', '') as SearchScope;
      return { kind: 'navigate', scope };
    }
    return { kind: 'toast', message: `Executed ${request.actionId}` };
  }
  return invoke<ActionOutcome>('execute_action', { request });
}

export async function hideWindowCommand(): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>('hide_window');
}

export async function getSettingsCommand(): Promise<AppSettings> {
  if (!isTauriRuntime()) return DEFAULT_SETTINGS;
  const result = await invoke<Partial<AppSettings>>('get_settings');
  return mergeSettingsDefaults(result);
}

export async function updateSettingsCommand(
  settings: AppSettings,
): Promise<AppSettings> {
  if (!isTauriRuntime()) return settings;
  const result = await invoke<Partial<AppSettings> | void>('update_settings', {
    settings,
  });
  return result ? mergeSettingsDefaults(result) : settings;
}

export async function getIndexStatsCommand(): Promise<IndexStats> {
  if (!isTauriRuntime()) return DEFAULT_INDEX_STATS;
  return invoke<IndexStats>('get_index_stats');
}

export async function triggerReindexCommand(
  target: ReindexTarget = 'all',
): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>('trigger_reindex', { target });
}

export async function getQuicklinksCommand(): Promise<Quicklink[]> {
  if (!isTauriRuntime()) return [];
  return invoke<Quicklink[]>('get_quicklinks');
}

export async function upsertQuicklinkCommand(
  link: Quicklink,
): Promise<Quicklink> {
  if (!isTauriRuntime()) return link;
  const result = await invoke<Quicklink | void>('upsert_quicklink', { link });
  return result ?? link;
}

export async function deleteQuicklinkCommand(id: string): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>('delete_quicklink', { id });
}

export async function getClipboardItemsCommand(params?: {
  query?: string;
  filter?: ClipboardFilter;
  limit?: number;
}): Promise<ClipboardEntry[]> {
  if (!isTauriRuntime()) return [];
  return invoke<ClipboardEntry[]>('get_clipboard_items', {
    query: params?.query ?? '',
    filter: params?.filter ?? 'all',
    limit: params?.limit ?? 100,
  });
}

export async function clipboardActionCommand(
  id: number,
  action: ClipboardActionKind,
): Promise<ActionOutcome> {
  if (!isTauriRuntime()) {
    return { kind: 'toast', message: `Clipboard ${action}` };
  }
  return invoke<ActionOutcome>('clipboard_action', { id, action });
}

export async function getFilePreviewCommand(
  path: string,
): Promise<FilePreview> {
  if (!isTauriRuntime()) {
    return {
      path,
      name: path.split(/[\\/]/).pop() ?? path,
      isDir: false,
      sizeBytes: 0,
      modifiedAt: Math.floor(Date.now() / 1000),
      previewKind: 'binary',
    };
  }
  return invoke<FilePreview>('get_file_preview', { path });
}

export async function pickFolderCommand(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  return invoke<string | null>('pick_folder');
}

export async function pickImageCommand(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  return invoke<string | null>('pick_image');
}

export const pickImage = pickImageCommand;

export async function onSettingsUpdated(
  callback: (settings: AppSettings) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<Partial<AppSettings>>('hydra:settings-updated', (event) => {
    if (event.payload) {
      callback(mergeSettingsDefaults(event.payload));
    }
  });
}

export interface HydraEventHandlers {
  onOpened?: (scope?: SearchScope) => void;
  onNavigate?: (scope: SearchScope, query?: string) => void;
  onIndexUpdated?: (stats: IndexStats) => void;
  onToast?: (payload: ToastEventPayload) => void;
  onSettingsUpdated?: (settings: AppSettings) => void;
}

function extractScope(payload: unknown): SearchScope | undefined {
  if (typeof payload === 'string') {
    return payload as SearchScope;
  }
  if (payload && typeof payload === 'object' && 'scope' in payload) {
    const maybeScope = (payload as { scope?: unknown }).scope;
    if (typeof maybeScope === 'string') {
      return maybeScope as SearchScope;
    }
  }
  return undefined;
}

export async function subscribeHydraEvents(
  handlers: HydraEventHandlers,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }

  const unlisteners = await Promise.all([
    listen<unknown>('hydra:opened', (event) => {
      handlers.onOpened?.(extractScope(event.payload));
    }),
    listen<unknown>('hydra:navigate', (event) => {
      const scope = extractScope(event.payload);
      if (scope) {
        const query =
          event.payload &&
          typeof event.payload === 'object' &&
          'query' in event.payload &&
          typeof (event.payload as { query?: unknown }).query === 'string'
            ? (event.payload as { query: string }).query
            : undefined;
        handlers.onNavigate?.(scope, query);
      }
    }),
    listen<IndexStats>('hydra:index-updated', (event) => {
      if (event.payload) {
        handlers.onIndexUpdated?.(event.payload);
      }
    }),
    listen<string | ToastEventPayload>('hydra:toast', (event) => {
      const payload = event.payload;
      if (typeof payload === 'string') {
        handlers.onToast?.({ message: payload, tone: 'info' });
      } else if (payload && typeof payload.message === 'string') {
        handlers.onToast?.(payload);
      }
    }),
    listen<Partial<AppSettings>>('hydra:settings-updated', (event) => {
      if (event.payload) {
        handlers.onSettingsUpdated?.(mergeSettingsDefaults(event.payload));
      }
    }),
  ]);

  return () => {
    for (const unlisten of unlisteners) {
      unlisten();
    }
  };
}
