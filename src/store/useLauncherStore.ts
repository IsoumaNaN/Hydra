import { create } from 'zustand';
import {
  executeActionCommand,
  getIndexStatsCommand,
  getSettingsCommand,
  hideWindowCommand,
  searchCommand,
} from '../lib/tauri';
import type {
  ActionDescriptor,
  ActionOutcome,
  AppSettings,
  CalculatorResult,
  ExecuteActionRequest,
  IndexStats,
  SearchResultItem,
  SearchScope,
} from '../types/ipc';

export type ToastTone = 'info' | 'success' | 'warning' | 'error';

export interface ToastState {
  id: number;
  message: string;
  tone: ToastTone;
}

export interface ConfirmDialogState {
  title: string;
  message: string;
  confirmLabel?: string;
  destructive?: boolean;
  action?: ExecuteActionRequest;
  onConfirm?: () => void | Promise<void>;
}

export interface LauncherState {
  // Navigation stack
  scopeStack: SearchScope[];
  currentScope: SearchScope;

  // Query & search results
  query: string;
  items: SearchResultItem[];
  calculator: CalculatorResult | null;
  elapsedMs: number;
  isLoading: boolean;
  selectedIndex: number;

  // Overlays & HUD
  actionsOpen: boolean;
  confirmState: ConfirmDialogState | null;
  toast: ToastState | null;

  // Optional view-level actions override for Wave 2 split-pane views
  viewActions: ActionDescriptor[] | null;
  viewActionHandler: ((action: ActionDescriptor) => void | Promise<void>) | null;

  // Global app metadata
  settings: AppSettings;
  indexStats: IndexStats;
  focusCounter: number;
  refreshCounter: number;

  // Actions
  setQuery: (query: string) => void;
  setSelectedIndex: (index: number) => void;
  moveSelection: (delta: number) => void;
  pushScope: (scope: SearchScope, initialQuery?: string) => void;
  navigateScope: (scope: SearchScope, initialQuery?: string) => void;
  popScope: () => boolean;
  runSearch: (overrideQuery?: string, overrideScope?: SearchScope) => Promise<void>;

  executeItemAction: (
    item: SearchResultItem,
    action?: ActionDescriptor,
  ) => Promise<void>;
  executePrimarySelection: () => Promise<void>;
  executeSecondarySelection: () => Promise<void>;
  copyCalculatorAnswer: () => Promise<void>;
  handleActionOutcome: (
    outcome: ActionOutcome,
    alreadyConfirmed?: boolean,
  ) => Promise<void>;

  setActionsOpen: (open: boolean) => void;
  toggleActions: () => void;
  setViewActions: (
    actions: ActionDescriptor[] | null,
    handler?: ((action: ActionDescriptor) => void | Promise<void>) | null,
  ) => void;

  openConfirm: (state: ConfirmDialogState) => void;
  closeConfirm: () => void;
  confirmPendingAction: () => Promise<void>;

  showToast: (message: string, tone?: ToastTone) => void;
  dismissToast: () => void;

  loadInitialData: () => Promise<void>;
  setSettings: (settings: AppSettings) => void;
  setIndexStats: (stats: IndexStats) => void;

  requestInputFocus: () => void;
  handleWindowOpened: (scope?: SearchScope) => void;
  hideLauncher: () => Promise<void>;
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

const DEFAULT_INDEX_STATS: IndexStats = {
  appCount: 0,
  fileCount: 0,
  isIndexing: false,
  lastIndexedAt: null,
};

let searchSeq = 0;
let toastSeq = 0;
let toastTimer: ReturnType<typeof setTimeout> | null = null;

function applyThemeAttributes(settings: AppSettings) {
  if (typeof document === 'undefined') return;
  const root = document.documentElement;
  root.setAttribute('data-theme', settings.theme);
  root.setAttribute('data-backdrop', settings.backdrop);
  root.setAttribute('data-theme-preset', settings.themePreset || 'default');
  root.setAttribute(
    'data-has-bg-image',
    settings.customBgImage ? 'true' : 'false',
  );
  root.style.setProperty('--custom-accent', settings.customAccent || '#ff6ba9');
}

function isCtrlEnterShortcut(shortcut?: string): boolean {
  if (!shortcut) return false;
  const normalized = shortcut.toLowerCase().replace(/\s+/g, '');
  return normalized === 'ctrl+enter' || normalized === 'control+enter';
}

function hasStandaloneCalculator(
  calculator: CalculatorResult | null,
  items: SearchResultItem[],
): boolean {
  return Boolean(calculator) && items[0]?.providerId !== 'calculator';
}

export const useLauncherStore = create<LauncherState>((set, get) => ({
  scopeStack: ['root'],
  currentScope: 'root',

  query: '',
  items: [],
  calculator: null,
  elapsedMs: 0,
  isLoading: false,
  selectedIndex: 0,

  actionsOpen: false,
  confirmState: null,
  toast: null,

  viewActions: null,
  viewActionHandler: null,

  settings: DEFAULT_SETTINGS,
  indexStats: DEFAULT_INDEX_STATS,
  focusCounter: 0,
  refreshCounter: 0,

  setQuery: (query) => {
    set({ query, actionsOpen: false });
    const scope = get().currentScope;
    if (scope === 'root') {
      void get().runSearch(query, scope);
    }
  },

  setSelectedIndex: (index) => {
    const { items, calculator } = get();
    const minIndex = hasStandaloneCalculator(calculator, items) ? -1 : 0;
    if (items.length === 0) {
      set({ selectedIndex: calculator ? -1 : 0 });
      return;
    }
    const clamped = Math.max(minIndex, Math.min(index, items.length - 1));
    set({ selectedIndex: clamped });
  },

  moveSelection: (delta) => {
    const { items, calculator, selectedIndex } = get();
    const standaloneCalc = hasStandaloneCalculator(calculator, items);
    const minIndex = standaloneCalc ? -1 : 0;
    const maxIndex = items.length - 1;

    if (maxIndex < minIndex) {
      set({ selectedIndex: 0 });
      return;
    }

    const span = maxIndex - minIndex + 1;
    const currentOffset = selectedIndex - minIndex;
    const nextOffset = ((currentOffset + delta) % span + span) % span;
    set({ selectedIndex: minIndex + nextOffset });
  },

  pushScope: (scope, initialQuery = '') => {
    const { scopeStack } = get();
    const current = scopeStack[scopeStack.length - 1];
    const nextStack =
      current === scope
        ? scopeStack
        : scope === 'root'
          ? (['root'] as SearchScope[])
          : [...scopeStack, scope];

    set({
      scopeStack: nextStack,
      currentScope: nextStack[nextStack.length - 1],
      query: initialQuery,
      selectedIndex: 0,
      actionsOpen: false,
      viewActions: null,
      viewActionHandler: null,
      calculator: scope === 'root' ? get().calculator : null,
      focusCounter: get().focusCounter + 1,
    });

    if (scope === 'root') {
      void get().runSearch(initialQuery, 'root');
    }
  },

  navigateScope: (scope, initialQuery = '') => {
    const nextStack: SearchScope[] =
      scope === 'root' ? ['root'] : ['root', scope];

    set({
      scopeStack: nextStack,
      currentScope: scope,
      query: initialQuery,
      selectedIndex: 0,
      actionsOpen: false,
      viewActions: null,
      viewActionHandler: null,
      calculator: null,
      focusCounter: get().focusCounter + 1,
    });

    if (scope === 'root') {
      void get().runSearch(initialQuery, 'root');
    }
  },

  popScope: () => {
    const { scopeStack } = get();
    if (scopeStack.length <= 1) {
      return false;
    }
    const nextStack = scopeStack.slice(0, -1);
    const nextScope = nextStack[nextStack.length - 1];
    set({
      scopeStack: nextStack,
      currentScope: nextScope,
      query: '',
      selectedIndex: 0,
      actionsOpen: false,
      viewActions: null,
      viewActionHandler: null,
      calculator: null,
      focusCounter: get().focusCounter + 1,
    });

    if (nextScope === 'root') {
      void get().runSearch('', 'root');
    }
    return true;
  },

  runSearch: async (overrideQuery, overrideScope) => {
    const state = get();
    const query = overrideQuery ?? state.query;
    const scope = overrideScope ?? state.currentScope;
    const mySeq = ++searchSeq;

    set({ isLoading: true });
    try {
      const response = await searchCommand({ query, scope, limit: 50 });
      if (mySeq !== searchSeq) {
        return;
      }
      const calc = response.calculator ?? null;
      let orderedItems = response.items;
      if (calc) {
        const calcIdx = orderedItems.findIndex(
          (item) => item.providerId === 'calculator',
        );
        if (calcIdx > 0) {
          orderedItems = [
            orderedItems[calcIdx],
            ...orderedItems.slice(0, calcIdx),
            ...orderedItems.slice(calcIdx + 1),
          ];
        }
      }
      const defaultIndex = hasStandaloneCalculator(calc, orderedItems) ? -1 : 0;
      set({
        items: orderedItems,
        calculator: calc,
        elapsedMs: response.elapsedMs,
        isLoading: false,
        selectedIndex: defaultIndex,
      });
    } catch (err) {
      if (mySeq !== searchSeq) {
        return;
      }
      set({ isLoading: false });
      const msg = err instanceof Error ? err.message : String(err);
      get().showToast(`Search failed: ${msg}`, 'error');
    }
  },

  copyCalculatorAnswer: async () => {
    const { calculator, items } = get();
    if (!calculator) return;

    const calcItem = items.find((item) => item.providerId === 'calculator');
    if (calcItem) {
      await get().executeItemAction(calcItem, calcItem.actions[0]);
      return;
    }

    try {
      if (navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(calculator.answer);
      }
      get().showToast(`Copied "${calculator.answer}" to clipboard`, 'success');
    } catch {
      try {
        const outcome = await executeActionCommand({
          providerId: 'calculator',
          itemId: 'calculator:result',
          actionId: 'copy',
          payload: { text: calculator.answer },
        });
        await get().handleActionOutcome(outcome);
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        get().showToast(`Failed to copy: ${msg}`, 'error');
      }
    }
  },

  executeItemAction: async (item, action) => {
    const chosen = action ?? item.actions[0];
    if (!chosen) return;

    set({ actionsOpen: false });

    const request: ExecuteActionRequest = {
      providerId: item.providerId,
      itemId: item.id,
      actionId: chosen.id,
      payload: chosen.payload,
    };

    if (chosen.requiresConfirm) {
      get().openConfirm({
        title: chosen.title,
        message: `Are you sure you want to run "${chosen.title}" on "${item.title}"?`,
        confirmLabel: chosen.title,
        destructive: chosen.destructive ?? true,
        action: request,
      });
      return;
    }

    try {
      const outcome = await executeActionCommand(request);
      await get().handleActionOutcome(outcome, false);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      get().showToast(msg || 'Action failed', 'error');
    }
  },

  executePrimarySelection: async () => {
    const { items, calculator, selectedIndex, viewActions, viewActionHandler } = get();
    if (viewActions && viewActions.length > 0 && viewActionHandler) {
      await viewActionHandler(viewActions[0]);
      return;
    }
    if (selectedIndex === -1 && calculator) {
      await get().copyCalculatorAnswer();
      return;
    }
    const item = items[selectedIndex];
    if (!item) {
      if (calculator) {
        await get().copyCalculatorAnswer();
      }
      return;
    }
    await get().executeItemAction(item, item.actions[0]);
  },

  executeSecondarySelection: async () => {
    const { items, selectedIndex, viewActions, viewActionHandler } = get();
    if (viewActions && viewActions.length > 0 && viewActionHandler) {
      const explicit = viewActions.find((a) => isCtrlEnterShortcut(a.shortcut));
      const chosen = explicit ?? viewActions[1];
      if (chosen) {
        await viewActionHandler(chosen);
      }
      return;
    }
    const item = items[selectedIndex];
    if (!item || item.actions.length === 0) return;
    const explicit = item.actions.find((a) => isCtrlEnterShortcut(a.shortcut));
    const secondary = explicit ?? item.actions[1] ?? item.actions[0];
    if (secondary) {
      await get().executeItemAction(item, secondary);
    }
  },

  handleActionOutcome: async (outcome, alreadyConfirmed = false) => {
    switch (outcome.kind) {
      case 'hide': {
        if (outcome.message) {
          get().showToast(outcome.message, 'success');
        }
        await hideWindowCommand();
        break;
      }
      case 'toast': {
        get().showToast(outcome.message ?? 'Done', 'success');
        break;
      }
      case 'navigate': {
        if (outcome.scope) {
          get().pushScope(outcome.scope);
        }
        break;
      }
      case 'refresh': {
        if (outcome.message) {
          get().showToast(outcome.message, 'info');
        }
        set((s) => ({ refreshCounter: s.refreshCounter + 1 }));
        if (get().currentScope === 'root') {
          await get().runSearch();
        }
        break;
      }
      case 'confirm': {
        if (alreadyConfirmed && outcome.confirmAction) {
          const confirmedOutcome = await executeActionCommand(outcome.confirmAction);
          await get().handleActionOutcome(confirmedOutcome, true);
          return;
        }
        get().openConfirm({
          title: outcome.confirmTitle ?? 'Confirm Action',
          message: outcome.confirmMessage ?? 'Are you sure you want to proceed?',
          confirmLabel: 'Confirm',
          destructive: true,
          action: outcome.confirmAction,
        });
        break;
      }
      case 'noop':
      default:
        break;
    }
  },

  setActionsOpen: (open) => {
    set({ actionsOpen: open });
    if (!open) {
      get().requestInputFocus();
    }
  },

  toggleActions: () => {
    const next = !get().actionsOpen;
    set({ actionsOpen: next });
    if (!next) {
      get().requestInputFocus();
    }
  },

  setViewActions: (actions, handler = null) => {
    set({
      viewActions: actions,
      viewActionHandler: handler,
    });
  },

  openConfirm: (confirmState) => {
    set({ confirmState, actionsOpen: false });
  },

  closeConfirm: () => {
    set({ confirmState: null });
    get().requestInputFocus();
  },

  confirmPendingAction: async () => {
    const pending = get().confirmState;
    set({ confirmState: null });
    if (!pending) return;

    try {
      if (pending.onConfirm) {
        await pending.onConfirm();
      } else if (pending.action) {
        const outcome = await executeActionCommand(pending.action);
        await get().handleActionOutcome(outcome, true);
      }
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      get().showToast(msg || 'Action failed', 'error');
    } finally {
      get().requestInputFocus();
    }
  },

  showToast: (message, tone = 'info') => {
    if (toastTimer) {
      clearTimeout(toastTimer);
    }
    const id = ++toastSeq;
    set({ toast: { id, message, tone } });
    toastTimer = setTimeout(() => {
      if (get().toast?.id === id) {
        set({ toast: null });
      }
    }, 2000);
  },

  dismissToast: () => {
    if (toastTimer) {
      clearTimeout(toastTimer);
      toastTimer = null;
    }
    set({ toast: null });
  },

  loadInitialData: async () => {
    try {
      const [settings, stats] = await Promise.all([
        getSettingsCommand(),
        getIndexStatsCommand(),
      ]);
      applyThemeAttributes(settings);
      set({ settings, indexStats: stats });
    } catch {
      // Safe fallback to defaults if backend is still booting
      applyThemeAttributes(get().settings);
    }
  },

  setSettings: (settings) => {
    applyThemeAttributes(settings);
    set({ settings });
  },

  setIndexStats: (indexStats) => {
    set({ indexStats });
  },

  requestInputFocus: () => {
    set((s) => ({ focusCounter: s.focusCounter + 1 }));
  },

  handleWindowOpened: (scope) => {
    const targetScope: SearchScope = scope ?? 'root';
    const nextStack: SearchScope[] =
      targetScope === 'root' ? ['root'] : ['root', targetScope];

    set({
      scopeStack: nextStack,
      currentScope: targetScope,
      query: '',
      selectedIndex: 0,
      actionsOpen: false,
      confirmState: null,
      viewActions: null,
      viewActionHandler: null,
      calculator: null,
      focusCounter: get().focusCounter + 1,
    });

    if (targetScope === 'root') {
      void get().runSearch('', 'root');
    }
  },

  hideLauncher: async () => {
    set({ actionsOpen: false, confirmState: null });
    await hideWindowCommand();
  },
}));
