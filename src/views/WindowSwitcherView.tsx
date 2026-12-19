import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type MouseEvent,
} from 'react';
import {
  AppWindow,
  CornerDownLeft,
  Monitor,
  RefreshCw,
  SearchX,
  X,
} from 'lucide-react';
import { IconRenderer } from '../components/IconRenderer';
import { SearchHeader } from '../components/SearchHeader';
import { matchesShortcut } from '../lib/keyboard';
import { executeActionCommand, searchCommand } from '../lib/tauri';
import { useLauncherStore } from '../store/useLauncherStore';
import type { ActionDescriptor, SearchResultItem } from '../types/ipc';

type SnapKey =
  | 'left'
  | 'right'
  | 'top'
  | 'bottom'
  | 'maximize'
  | 'center'
  | 'next_display';

interface SnapSpec {
  key: SnapKey;
  title: string;
  shortLabel: string;
  fallbackActionId: string;
  icon: string;
  matchPatterns: RegExp[];
  fullWidth?: boolean;
}

const SNAP_SPECS: SnapSpec[] = [
  {
    key: 'left',
    title: 'Left Half',
    shortLabel: 'Left Half',
    fallbackActionId: 'snap_left',
    icon: 'layout-panel-left',
    matchPatterns: [/left/i],
  },
  {
    key: 'right',
    title: 'Right Half',
    shortLabel: 'Right Half',
    fallbackActionId: 'snap_right',
    icon: 'layout-panel-left',
    matchPatterns: [/right/i],
  },
  {
    key: 'top',
    title: 'Top Half',
    shortLabel: 'Top Half',
    fallbackActionId: 'snap_top',
    icon: 'layout-panel-top',
    matchPatterns: [/top/i],
  },
  {
    key: 'bottom',
    title: 'Bottom Half',
    shortLabel: 'Bottom Half',
    fallbackActionId: 'snap_bottom',
    icon: 'layout-panel-top',
    matchPatterns: [/bottom/i],
  },
  {
    key: 'maximize',
    title: 'Maximize',
    shortLabel: 'Maximize',
    fallbackActionId: 'snap_maximize',
    icon: 'maximize-2',
    matchPatterns: [/maxim/i],
  },
  {
    key: 'center',
    title: 'Center 75%',
    shortLabel: 'Center 75%',
    fallbackActionId: 'snap_center',
    icon: 'square',
    matchPatterns: [/center/i],
  },
  {
    key: 'next_display',
    title: 'Move to Next Display',
    shortLabel: 'Move to Next Display',
    fallbackActionId: 'snap_next_display',
    icon: 'monitor',
    matchPatterns: [/next.*display/i, /next.*monitor/i, /display/i, /monitor/i],
    fullWidth: true,
  },
];

function SnapGlyph({ kind }: { kind: SnapKey }) {
  return (
    <svg
      width="18"
      height="14"
      viewBox="0 0 18 14"
      fill="none"
      aria-hidden="true"
      className="shrink-0"
    >
      <rect
        x="1"
        y="1"
        width="16"
        height="12"
        rx="2.5"
        stroke="currentColor"
        strokeOpacity="0.42"
        strokeWidth="1.2"
      />
      {kind === 'left' && (
        <rect x="2.5" y="2.5" width="6.5" height="9" rx="1.2" fill="currentColor" />
      )}
      {kind === 'right' && (
        <rect x="9" y="2.5" width="6.5" height="9" rx="1.2" fill="currentColor" />
      )}
      {kind === 'top' && (
        <rect x="2.5" y="2.5" width="13" height="4.2" rx="1.2" fill="currentColor" />
      )}
      {kind === 'bottom' && (
        <rect x="2.5" y="7.3" width="13" height="4.2" rx="1.2" fill="currentColor" />
      )}
      {kind === 'maximize' && (
        <rect x="2.5" y="2.5" width="13" height="9" rx="1.2" fill="currentColor" />
      )}
      {kind === 'center' && (
        <rect x="4" y="3.2" width="10" height="7.6" rx="1.2" fill="currentColor" />
      )}
      {kind === 'next_display' && (
        <>
          <path
            d="M5.5 7H12.5M10 4.5L12.5 7L10 9.5"
            stroke="currentColor"
            strokeWidth="1.5"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </>
      )}
    </svg>
  );
}

function HighlightedTitle({
  text,
  matchIndices,
}: {
  text: string;
  matchIndices: number[];
}) {
  const segments = useMemo(() => {
    if (!matchIndices || matchIndices.length === 0) {
      return [{ text, matched: false }];
    }
    const set = new Set(matchIndices);
    const chars = Array.from(text);
    const out: Array<{ text: string; matched: boolean }> = [];
    let buf = '';
    let cur = set.has(0);

    for (let i = 0; i < chars.length; i++) {
      const m = set.has(i);
      if (m === cur) {
        buf += chars[i];
      } else {
        if (buf) out.push({ text: buf, matched: cur });
        buf = chars[i];
        cur = m;
      }
    }
    if (buf) out.push({ text: buf, matched: cur });
    return out;
  }, [text, matchIndices]);

  if (segments.length === 1 && !segments[0].matched) {
    return <>{text}</>;
  }

  return (
    <>
      {segments.map((seg, idx) =>
        seg.matched ? (
          <mark key={idx} className="hydra-match">
            {seg.text}
          </mark>
        ) : (
          <span key={idx}>{seg.text}</span>
        ),
      )}
    </>
  );
}

function isStandaloneSnapCommand(item: SearchResultItem): boolean {
  const idLower = item.id.toLowerCase();
  const catLower = item.category.toLowerCase();
  return (
    idLower.startsWith('snap:') ||
    idLower.startsWith('window:snap:') ||
    idLower.startsWith('win:snap:') ||
    catLower.includes('management') ||
    catLower.includes('snap')
  );
}

function extractWindowStatus(item: SearchResultItem): {
  label: string | null;
  tone: 'active' | 'minimized' | 'neutral';
} {
  const raw = (item.accessoryTag ?? item.accessoryText ?? '').trim();
  if (!raw) return { label: null, tone: 'neutral' };
  const lower = raw.toLowerCase();
  if (lower.includes('active') || lower.includes('focus') || lower.includes('current')) {
    return { label: raw, tone: 'active' };
  }
  if (lower.includes('min')) {
    return { label: raw, tone: 'minimized' };
  }
  return { label: raw, tone: 'neutral' };
}

function extractPayloadRecord(item: SearchResultItem): Record<string, unknown> {
  for (const action of item.actions) {
    if (action.payload && typeof action.payload === 'object' && !Array.isArray(action.payload)) {
      return { ...(action.payload as Record<string, unknown>) };
    }
  }
  const hwndMatch = item.id.match(/(?:win|hwnd|window)[:_-](-?\d+)/i);
  if (hwndMatch) {
    const parsed = Number.parseInt(hwndMatch[1], 10);
    if (!Number.isNaN(parsed)) {
      return { hwnd: parsed };
    }
  }
  return {};
}

function matchActionByPatterns(
  actions: ActionDescriptor[],
  patterns: RegExp[],
): ActionDescriptor | undefined {
  return actions.find((act) =>
    patterns.some((rx) => rx.test(act.id) || rx.test(act.title)),
  );
}

export function WindowSwitcherView() {
  const initialStoreQuery = useLauncherStore((s) => s.query);
  const [query, setQuery] = useState(initialStoreQuery);
  const [allItems, setAllItems] = useState<SearchResultItem[]>([]);
  const [selectedIndex, setSelectedIndex] = useState(0);
  const [isLoading, setIsLoading] = useState(true);
  const [isRefreshing, setIsRefreshing] = useState(false);

  const fetchSeqRef = useRef(0);
  const rowRefs = useRef<Map<number, HTMLDivElement>>(new Map());

  const showToast = useLauncherStore((s) => s.showToast);
  const openConfirm = useLauncherStore((s) => s.openConfirm);
  const handleActionOutcome = useLauncherStore((s) => s.handleActionOutcome);
  const setActionsOpen = useLauncherStore((s) => s.setActionsOpen);
  const setViewActions = useLauncherStore((s) => s.setViewActions);
  const popScope = useLauncherStore((s) => s.popScope);

  const fetchWindows = useCallback(
    async (currentQuery: string, silent = false) => {
      const mySeq = ++fetchSeqRef.current;
      if (silent) {
        setIsRefreshing(true);
      } else {
        setIsLoading(true);
      }

      try {
        const response = await searchCommand({
          query: currentQuery.trim(),
          scope: 'windows',
          limit: 60,
        });
        if (mySeq !== fetchSeqRef.current) return;
        setAllItems(response.items);
      } catch (err) {
        if (mySeq !== fetchSeqRef.current) return;
        if (!silent) {
          const msg = err instanceof Error ? err.message : String(err);
          showToast(`Failed to enumerate windows: ${msg}`, 'error');
        }
      } finally {
        if (mySeq === fetchSeqRef.current) {
          setIsLoading(false);
          setIsRefreshing(false);
        }
      }
    },
    [showToast],
  );

  useEffect(() => {
    const timer = setTimeout(
      () => {
        void fetchWindows(query, allItems.length > 0);
      },
      query.trim() ? 35 : 0,
    );
    return () => clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [query, fetchWindows]);

  const { displayedItems, standaloneSnaps } = useMemo(() => {
    const windowsOnly = allItems.filter((item) => !isStandaloneSnapCommand(item));
    const snapsOnly = allItems.filter((item) => isStandaloneSnapCommand(item));

    if (windowsOnly.length > 0 && query.trim() === '') {
      return { displayedItems: windowsOnly, standaloneSnaps: snapsOnly };
    }
    return { displayedItems: allItems, standaloneSnaps: snapsOnly };
  }, [allItems, query]);

  useEffect(() => {
    setSelectedIndex((prev) => {
      if (displayedItems.length === 0) return 0;
      return Math.min(prev, displayedItems.length - 1);
    });
  }, [displayedItems.length]);

  useEffect(() => {
    setSelectedIndex(0);
  }, [query]);

  useEffect(() => {
    const el = rowRefs.current.get(selectedIndex);
    el?.scrollIntoView({ block: 'nearest' });
  }, [selectedIndex, displayedItems.length]);

  const selectedItem = displayedItems[selectedIndex];

  const executeWindowAction = useCallback(
    async (
      item: SearchResultItem,
      action: ActionDescriptor,
      overrideTarget?: { providerId: string; itemId: string },
    ) => {
      setActionsOpen(false);

      const request = {
        providerId: overrideTarget?.providerId ?? item.providerId,
        itemId: overrideTarget?.itemId ?? item.id,
        actionId: action.id,
        payload: action.payload,
      };

      const runRequest = async (alreadyConfirmed: boolean) => {
        try {
          const outcome = await executeActionCommand(request);
          if (outcome.kind === 'refresh') {
            if (outcome.message) showToast(outcome.message, 'success');
            await fetchWindows(query, true);
            return;
          }
          if (outcome.kind === 'confirm' && !alreadyConfirmed) {
            openConfirm({
              title: outcome.confirmTitle ?? action.title,
              message:
                outcome.confirmMessage ??
                `Are you sure you want to run "${action.title}" on "${item.title}"?`,
              confirmLabel: action.title,
              destructive: action.destructive ?? true,
              onConfirm: async () => {
                const nextReq = outcome.confirmAction ?? request;
                const res = await executeActionCommand(nextReq);
                if (res.kind === 'refresh') {
                  if (res.message) showToast(res.message, 'success');
                  await fetchWindows(query, true);
                } else {
                  await handleActionOutcome(res, true);
                }
              },
            });
            return;
          }
          await handleActionOutcome(outcome, alreadyConfirmed);
          if (
            outcome.kind === 'toast' &&
            /close/i.test(`${action.id} ${action.title}`)
          ) {
            await fetchWindows(query, true);
          }
        } catch (err) {
          const msg = err instanceof Error ? err.message : String(err);
          showToast(msg || `Failed to run ${action.title}`, 'error');
        }
      };

      if (action.requiresConfirm) {
        openConfirm({
          title: action.title,
          message: `Are you sure you want to run "${action.title}" on "${item.title}"?`,
          confirmLabel: action.title,
          destructive: action.destructive ?? true,
          onConfirm: () => runRequest(true),
        });
        return;
      }

      await runRequest(false);
    },
    [
      fetchWindows,
      handleActionOutcome,
      openConfirm,
      query,
      setActionsOpen,
      showToast,
    ],
  );

  // Resolve primary focus action, close action, and all 7 snap actions for the selected window
  const resolvedControls = useMemo(() => {
    if (!selectedItem) {
      return {
        focusAction: null as ActionDescriptor | null,
        closeAction: null as ActionDescriptor | null,
        snapEntries: [] as Array<{
          spec: SnapSpec;
          action: ActionDescriptor;
          overrideTarget?: { providerId: string; itemId: string };
        }>,
        popoverActions: [] as Array<{
          action: ActionDescriptor;
          overrideTarget?: { providerId: string; itemId: string };
        }>,
      };
    }

    const focusAction =
      matchActionByPatterns(selectedItem.actions, [/focus/i, /switch/i, /activate/i]) ??
      selectedItem.actions[0] ?? {
        id: 'focus',
        title: 'Focus Window',
        shortcut: 'Enter',
        icon: 'app-window',
      };

    const existingClose = matchActionByPatterns(selectedItem.actions, [/close/i, /quit/i]);
    const closeAction: ActionDescriptor = existingClose
      ? {
          ...existingClose,
          shortcut: existingClose.shortcut ?? 'Ctrl+W',
          destructive: existingClose.destructive ?? true,
        }
      : {
          id: 'close_window',
          title: 'Close Window',
          shortcut: 'Ctrl+W',
          icon: 'x-circle',
          destructive: true,
          payload: extractPayloadRecord(selectedItem),
        };

    const basePayload = extractPayloadRecord(selectedItem);

    const snapEntries = SNAP_SPECS.map((spec) => {
      const matchedOnItem = matchActionByPatterns(
        selectedItem.actions,
        spec.matchPatterns,
      );
      if (matchedOnItem) {
        return { spec, action: matchedOnItem };
      }

      const matchedStandalone = standaloneSnaps.find((cmd) =>
        spec.matchPatterns.some((rx) => rx.test(cmd.id) || rx.test(cmd.title)),
      );
      if (matchedStandalone && matchedStandalone.actions[0]) {
        const baseCmdAction = matchedStandalone.actions[0];
        const mergedPayload =
          baseCmdAction.payload && typeof baseCmdAction.payload === 'object'
            ? { ...basePayload, ...(baseCmdAction.payload as Record<string, unknown>) }
            : Object.keys(basePayload).length > 0
              ? basePayload
              : baseCmdAction.payload;
        return {
          spec,
          action: {
            ...baseCmdAction,
            title: spec.title,
            icon: baseCmdAction.icon ?? spec.icon,
            payload: mergedPayload,
          },
          overrideTarget: {
            providerId: matchedStandalone.providerId,
            itemId: matchedStandalone.id,
          },
        };
      }

      return {
        spec,
        action: {
          id: spec.fallbackActionId,
          title: `Snap: ${spec.title}`,
          icon: spec.icon,
          payload: { ...basePayload, snap: spec.key },
        },
      };
    });

    // Build deduplicated combined actions list for FooterBar + ActionsPopover (Ctrl+K)
    const seenIds = new Set<string>();
    const popoverActions: Array<{
      action: ActionDescriptor;
      overrideTarget?: { providerId: string; itemId: string };
    }> = [];

    const pushUnique = (
      action: ActionDescriptor,
      overrideTarget?: { providerId: string; itemId: string },
    ) => {
      const key = `${overrideTarget?.itemId ?? selectedItem.id}:${action.id}`;
      if (seenIds.has(key)) return;
      seenIds.add(key);
      popoverActions.push({ action, overrideTarget });
    };

    pushUnique({ ...focusAction, shortcut: focusAction.shortcut ?? 'Enter' });

    for (const act of selectedItem.actions) {
      if (act.id === focusAction.id || act.id === closeAction.id) continue;
      pushUnique(act);
    }

    for (const snap of snapEntries) {
      pushUnique(snap.action, snap.overrideTarget);
    }

    pushUnique(closeAction);

    return { focusAction, closeAction, snapEntries, popoverActions };
  }, [selectedItem, standaloneSnaps]);

  // Register merged window + snap actions into shared FooterBar & ActionsPopover
  useEffect(() => {
    if (!selectedItem || resolvedControls.popoverActions.length === 0) {
      setViewActions(null, null);
      return;
    }

    const descriptors = resolvedControls.popoverActions.map((e) => e.action);
    const targetMap = new Map<
      ActionDescriptor,
      { providerId: string; itemId: string } | undefined
    >(resolvedControls.popoverActions.map((e) => [e.action, e.overrideTarget]));

    setViewActions(descriptors, (chosen) =>
      executeWindowAction(selectedItem, chosen, targetMap.get(chosen)),
    );
  }, [selectedItem, resolvedControls, setViewActions, executeWindowAction]);

  // Clean up shared view actions on unmount
  useEffect(() => {
    return () => {
      useLauncherStore.getState().setViewActions(null, null);
    };
  }, []);

  // Keyboard navigation & window shortcuts
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const state = useLauncherStore.getState();
      if (state.confirmState !== null || state.actionsOpen) {
        return;
      }

      // Esc clears query first before App.tsx pops view back to root
      if (e.key === 'Escape' && !e.ctrlKey && !e.altKey && !e.shiftKey) {
        if (query.length > 0) {
          e.preventDefault();
          e.stopPropagation();
          e.stopImmediatePropagation();
          setQuery('');
          state.requestInputFocus();
        }
        return;
      }

      // Ctrl+R refreshes window list
      if (e.ctrlKey && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'r') {
        e.preventDefault();
        e.stopPropagation();
        void fetchWindows(query, true);
        showToast('Refreshed open windows', 'info');
        return;
      }

      // Ctrl+W closes selected window
      if (e.ctrlKey && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'w') {
        if (!selectedItem || !resolvedControls.closeAction) return;
        e.preventDefault();
        e.stopPropagation();
        void executeWindowAction(selectedItem, resolvedControls.closeAction);
        return;
      }

      if (
        e.key === 'ArrowDown' ||
        (e.ctrlKey && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'n')
      ) {
        e.preventDefault();
        if (displayedItems.length > 0) {
          setSelectedIndex((idx) => (idx + 1) % displayedItems.length);
        }
        return;
      }

      const isCtrlP =
        e.ctrlKey && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'p';
      const ctrlPClaimed =
        isCtrlP &&
        resolvedControls.popoverActions.some((entry) =>
          matchesShortcut(e, entry.action.shortcut),
        );

      if (e.key === 'ArrowUp' || (isCtrlP && !ctrlPClaimed)) {
        e.preventDefault();
        if (displayedItems.length > 0) {
          setSelectedIndex(
            (idx) => (idx - 1 + displayedItems.length) % displayedItems.length,
          );
        }
        return;
      }

      if (e.key === 'Enter' && !e.altKey && !e.shiftKey) {
        if (!selectedItem) return;
        e.preventDefault();
        if (e.ctrlKey) {
          const secondary =
            resolvedControls.popoverActions.find((entry) =>
              matchesShortcut(e, entry.action.shortcut),
            ) ??
            resolvedControls.popoverActions[1] ??
            resolvedControls.popoverActions[0];
          if (secondary) {
            void executeWindowAction(
              selectedItem,
              secondary.action,
              secondary.overrideTarget,
            );
          }
        } else if (resolvedControls.focusAction) {
          void executeWindowAction(selectedItem, resolvedControls.focusAction);
        }
        return;
      }

      // Match declared item action shortcuts
      if (selectedItem) {
        for (const entry of resolvedControls.popoverActions) {
          if (
            entry.action.shortcut &&
            entry.action.shortcut.toLowerCase() !== 'enter' &&
            matchesShortcut(e, entry.action.shortcut)
          ) {
            e.preventDefault();
            e.stopPropagation();
            void executeWindowAction(
              selectedItem,
              entry.action,
              entry.overrideTarget,
            );
            return;
          }
        }
      }
    };

    window.addEventListener('keydown', onKeyDown, true);
    return () => window.removeEventListener('keydown', onKeyDown, true);
  }, [
    displayedItems.length,
    executeWindowAction,
    fetchWindows,
    query,
    resolvedControls,
    selectedItem,
    showToast,
  ]);

  const handleRowContextMenu = (
    index: number,
    e: MouseEvent<HTMLDivElement>,
  ) => {
    e.preventDefault();
    setSelectedIndex(index);
    setActionsOpen(true);
  };

  const selectedStatus = selectedItem
    ? extractWindowStatus(selectedItem)
    : { label: null, tone: 'neutral' as const };

  const rightSlot = (
    <div className="flex items-center gap-1.5">
      <span
        className="inline-flex h-6 items-center gap-1 rounded-md px-2 text-[11px] font-medium tabular-nums"
        style={{
          background: 'var(--surface-input-pill)',
          color: 'var(--text-secondary)',
        }}
      >
        <AppWindow size={11} strokeWidth={2} style={{ color: 'var(--accent)' }} />
        <span>{displayedItems.length} open</span>
      </span>

      <button
        type="button"
        onClick={() => void fetchWindows(query, true)}
        title="Refresh windows (Ctrl+R)"
        aria-label="Refresh open windows"
        className="flex h-6 w-6 items-center justify-center rounded-md transition-colors hover:bg-[var(--surface-hover)]"
        style={{
          background: 'var(--surface-input-pill)',
          border: '1px solid var(--border-subtle)',
          color: 'var(--text-secondary)',
        }}
      >
        <RefreshCw
          size={12}
          strokeWidth={2}
          className={isRefreshing || isLoading ? 'hydra-spin' : ''}
        />
      </button>
    </div>
  );

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <SearchHeader
        scope="windows"
        value={query}
        onChange={setQuery}
        loading={isLoading || isRefreshing}
        onBack={() => popScope()}
        rightSlot={rightSlot}
      />

      {isLoading && displayedItems.length === 0 ? (
        <div className="flex flex-1 flex-col items-center justify-center gap-2.5 py-12">
          <AppWindow
            size={22}
            strokeWidth={1.8}
            className="animate-pulse"
            style={{ color: 'var(--accent)' }}
          />
          <span className="text-[12.5px]" style={{ color: 'var(--text-secondary)' }}>
            Enumerating open desktop windows...
          </span>
        </div>
      ) : displayedItems.length === 0 ? (
        <div className="flex flex-1 flex-col items-center justify-center gap-2 px-8 py-12 text-center">
          <div
            className="flex h-11 w-11 items-center justify-center rounded-xl"
            style={{
              background: 'var(--surface-card)',
              border: '1px solid var(--border-subtle)',
              color: 'var(--text-muted)',
            }}
          >
            <SearchX size={20} strokeWidth={1.75} />
          </div>
          <div className="text-[13.5px] font-medium" style={{ color: 'var(--text-primary)' }}>
            {query.trim()
              ? `No open windows matching "${query.trim()}"`
              : 'No open desktop windows detected'}
          </div>
          <div className="max-w-[360px] text-[12px]" style={{ color: 'var(--text-muted)' }}>
            Open an application window or press Ctrl+R to rescan visible desktop windows.
          </div>
        </div>
      ) : (
        <div className="flex min-h-0 flex-1 overflow-hidden">
          {/* Left pane: Open windows list */}
          <div
            role="listbox"
            aria-label="Open windows"
            className="hydra-scroll flex w-[54%] shrink-0 flex-col py-1.5"
          >
            {displayedItems.map((item, index) => {
              const selected = index === selectedIndex;
              const status = extractWindowStatus(item);

              return (
                <div
                  key={`${item.providerId}:${item.id}:${index}`}
                  ref={(el) => {
                    if (el) rowRefs.current.set(index, el);
                    else rowRefs.current.delete(index);
                  }}
                  role="option"
                  aria-selected={selected}
                  data-selected={selected ? 'true' : 'false'}
                  onClick={() => setSelectedIndex(index)}
                  onDoubleClick={() => {
                    const primary = item.actions[0] ?? {
                      id: 'focus',
                      title: 'Focus Window',
                      shortcut: 'Enter',
                      icon: 'app-window',
                    };
                    void executeWindowAction(item, primary);
                  }}
                  onContextMenu={(e) => handleRowContextMenu(index, e)}
                  className="hydra-result-row mx-2 flex items-center gap-2.5 rounded-[8px] px-2.5 py-1.5 cursor-pointer"
                >
                  <IconRenderer icon={item.icon} size={26} />

                  <div className="flex min-w-0 flex-1 flex-col">
                    <span
                      className="truncate text-[13px] font-medium leading-tight tracking-[-0.005em]"
                      style={{ color: 'var(--text-primary)' }}
                    >
                      <HighlightedTitle
                        text={item.title}
                        matchIndices={item.matchIndices}
                      />
                    </span>

                    {item.subtitle && (
                      <span
                        className="mt-0.5 truncate text-[11.5px] leading-tight"
                        style={{ color: 'var(--text-secondary)' }}
                      >
                        {item.subtitle}
                      </span>
                    )}
                  </div>

                  {status.label && (
                    <span
                      className="inline-flex shrink-0 items-center gap-1 rounded-[5px] px-1.5 py-0.5 text-[10px] font-medium"
                      style={{
                        background:
                          status.tone === 'active'
                            ? 'var(--success-soft)'
                            : 'var(--surface-input-pill)',
                        color:
                          status.tone === 'active'
                            ? 'var(--success)'
                            : status.tone === 'minimized'
                              ? 'var(--text-muted)'
                              : 'var(--text-secondary)',
                      }}
                    >
                      {status.tone === 'active' && (
                        <span
                          className="h-1.5 w-1.5 rounded-full"
                          style={{ background: 'var(--success)' }}
                        />
                      )}
                      <span>{status.label}</span>
                    </span>
                  )}
                </div>
              );
            })}
          </div>

          {/* Right pane: Selected window inspector & Quick-Snap toolbar */}
          <aside
            className="hydra-scroll flex min-w-0 flex-1 flex-col justify-between p-3.5"
            style={{
              borderLeft: '1px solid var(--border-subtle)',
              background: 'var(--surface-card)',
            }}
          >
            {selectedItem ? (
              <div className="flex flex-col gap-3">
                {/* Window identity header */}
                <div
                  className="flex items-start gap-3 rounded-[10px] p-3"
                  style={{
                    background: 'var(--surface-hover)',
                    border: '1px solid var(--border-subtle)',
                  }}
                >
                  <IconRenderer icon={selectedItem.icon} size={34} />
                  <div className="min-w-0 flex-1">
                    <div
                      className="line-clamp-2 text-[13px] font-semibold leading-snug"
                      style={{ color: 'var(--text-primary)' }}
                      title={selectedItem.title}
                    >
                      {selectedItem.title}
                    </div>
                    <div className="mt-1 flex flex-wrap items-center gap-1.5">
                      {selectedItem.subtitle && (
                        <span
                          className="truncate text-[11.5px]"
                          style={{ color: 'var(--text-secondary)' }}
                        >
                          {selectedItem.subtitle}
                        </span>
                      )}
                      {selectedStatus.label && (
                        <span
                          className="rounded px-1.5 py-0.5 text-[10px] font-medium"
                          style={{
                            background:
                              selectedStatus.tone === 'active'
                                ? 'var(--success-soft)'
                                : 'var(--surface-input-pill)',
                            color:
                              selectedStatus.tone === 'active'
                                ? 'var(--success)'
                                : 'var(--text-muted)',
                          }}
                        >
                          {selectedStatus.label}
                        </span>
                      )}
                    </div>
                  </div>
                </div>

                {/* Focus & Close quick buttons */}
                <div className="grid grid-cols-[1fr_auto] gap-2">
                  <button
                    type="button"
                    onClick={() => {
                      if (resolvedControls.focusAction) {
                        void executeWindowAction(
                          selectedItem,
                          resolvedControls.focusAction,
                        );
                      }
                    }}
                    className="flex h-8 items-center justify-between rounded-[8px] px-3 text-[12px] font-semibold transition-opacity hover:opacity-92"
                    style={{
                      background: 'var(--accent-soft)',
                      border: '1px solid var(--accent-border)',
                      color: 'var(--accent-strong)',
                    }}
                  >
                    <span className="inline-flex items-center gap-1.5">
                      <CornerDownLeft size={13} strokeWidth={2.2} />
                      <span>{resolvedControls.focusAction?.title ?? 'Focus Window'}</span>
                    </span>
                    <kbd className="hydra-kbd">↵</kbd>
                  </button>

                  {resolvedControls.closeAction && (
                    <button
                      type="button"
                      onClick={() => {
                        if (resolvedControls.closeAction) {
                          void executeWindowAction(
                            selectedItem,
                            resolvedControls.closeAction,
                          );
                        }
                      }}
                      title="Close Window (Ctrl+W)"
                      className="flex h-8 items-center gap-1.5 rounded-[8px] px-2.5 text-[12px] font-medium transition-colors"
                      style={{
                        background: 'var(--danger-soft)',
                        border: '1px solid var(--danger-border)',
                        color: 'var(--danger)',
                      }}
                    >
                      <X size={13} strokeWidth={2.2} />
                      <span>Close</span>
                    </button>
                  )}
                </div>

                {/* Quick-Snap layout section */}
                <div className="flex flex-col gap-1.5">
                  <div
                    className="flex items-center justify-between px-0.5 text-[10.5px] font-semibold uppercase tracking-[0.07em]"
                    style={{ color: 'var(--text-muted)' }}
                  >
                    <span>Snap Window</span>
                    <span className="font-normal normal-case tracking-normal opacity-80">
                      Click or Ctrl+K
                    </span>
                  </div>

                  <div className="grid grid-cols-2 gap-1.5">
                    {resolvedControls.snapEntries.map(
                      ({ spec, action, overrideTarget }) => (
                        <button
                          key={spec.key}
                          type="button"
                          onClick={() =>
                            void executeWindowAction(
                              selectedItem,
                              action,
                              overrideTarget,
                            )
                          }
                          className={`flex h-8 items-center gap-2 rounded-[7px] px-2.5 text-[12px] font-medium transition-colors hover:bg-[var(--surface-selected)] ${
                            spec.fullWidth ? 'col-span-2 justify-center' : ''
                          }`}
                          style={{
                            background: 'var(--surface-input-pill)',
                            border: '1px solid var(--border-subtle)',
                            color: 'var(--text-primary)',
                          }}
                        >
                          <span style={{ color: 'var(--accent)' }}>
                            {spec.key === 'next_display' ? (
                              <Monitor size={14} strokeWidth={2} />
                            ) : (
                              <SnapGlyph kind={spec.key} />
                            )}
                          </span>
                          <span className="truncate">{spec.shortLabel}</span>
                        </button>
                      ),
                    )}
                  </div>
                </div>
              </div>
            ) : null}

            {/* Keyboard legend */}
            <div
              className="mt-3 flex items-center justify-between pt-2.5 text-[11px]"
              style={{
                borderTop: '1px solid var(--border-subtle)',
                color: 'var(--text-muted)',
              }}
            >
              <span className="inline-flex items-center gap-1">
                <kbd className="hydra-kbd">Ctrl</kbd>
                <kbd className="hydra-kbd">W</kbd>
                <span>Close</span>
              </span>
              <span className="inline-flex items-center gap-1">
                <kbd className="hydra-kbd">Ctrl</kbd>
                <kbd className="hydra-kbd">R</kbd>
                <span>Refresh</span>
              </span>
              <span className="inline-flex items-center gap-1">
                <kbd className="hydra-kbd">Esc</kbd>
                <span>Back</span>
              </span>
            </div>
          </aside>
        </div>
      )}
    </div>
  );
}

export default WindowSwitcherView;
