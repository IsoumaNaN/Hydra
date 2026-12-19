import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type MouseEvent,
} from 'react';
import {
  Activity,
  Cpu,
  Network,
  Pause,
  Play,
  RefreshCw,
  SearchX,
  Skull,
} from 'lucide-react';
import { IconRenderer } from '../components/IconRenderer';
import { SearchHeader } from '../components/SearchHeader';
import { matchesShortcut } from '../lib/keyboard';
import { executeActionCommand, searchCommand } from '../lib/tauri';
import { useLauncherStore } from '../store/useLauncherStore';
import type { ActionDescriptor, SearchResultItem } from '../types/ipc';

type ProcessFilter = 'all' | 'memory' | 'ports';

interface ParsedProcessMeta {
  pid: string | null;
  memoryMb: number | null;
  memoryLabel: string | null;
  cpuPct: number | null;
  cpuLabel: string | null;
  portLabel: string | null;
  isPort: boolean;
}

const FILTER_TABS: Array<{ id: ProcessFilter; label: string }> = [
  { id: 'all', label: 'All' },
  { id: 'memory', label: 'High Memory' },
  { id: 'ports', label: 'Listening Ports' },
];

const AUTO_REFRESH_MS = 3000;

function extractPid(item: SearchResultItem): string | null {
  for (const action of item.actions) {
    if (action.payload && typeof action.payload === 'object' && 'pid' in action.payload) {
      const val = (action.payload as { pid?: unknown }).pid;
      if (typeof val === 'number' || typeof val === 'string') {
        const str = String(val).trim();
        if (/^\d+$/.test(str)) return str;
      }
    }
  }

  const idMatch = item.id.match(/(?:proc|pid|process)[:_-](\d+)/i);
  if (idMatch) return idMatch[1];

  const haystacks = [item.accessoryTag, item.accessoryText, item.subtitle, item.title];
  for (const h of haystacks) {
    if (!h) continue;
    const m = h.match(/\bPID\s*[:#]?\s*(\d+)\b/i);
    if (m) return m[1];
  }
  return null;
}

function parseMemoryMb(text: string): { mb: number; label: string } | null {
  const m = text.match(/(\d+(?:\.\d+)?)\s*(GB|GiB|MB|MiB|KB|KiB)\b/i);
  if (!m) return null;
  const num = Number.parseFloat(m[1]);
  if (Number.isNaN(num)) return null;
  const unit = m[2].toUpperCase();
  let mb = num;
  if (unit === 'GB' || unit === 'GIB') {
    mb = num * 1024;
  } else if (unit === 'KB' || unit === 'KIB') {
    mb = num / 1024;
  }
  const normalizedUnit = unit.replace('I', '');
  const formattedNum = num >= 100 ? Math.round(num).toString() : num.toFixed(1).replace(/\.0$/, '');
  return { mb, label: `${formattedNum} ${normalizedUnit}` };
}

function parseCpuPct(text: string): { pct: number; label: string } | null {
  const m = text.match(/(\d+(?:\.\d+)?)\s*%/);
  if (!m) return null;
  const num = Number.parseFloat(m[1]);
  if (Number.isNaN(num)) return null;
  return { pct: num, label: `${num.toFixed(num >= 10 ? 0 : 1)}% CPU` };
}

function parsePortLabel(item: SearchResultItem): string | null {
  const sources = [item.accessoryTag, item.accessoryText, item.title, item.subtitle];
  for (const src of sources) {
    if (!src) continue;
    const tcpMatch = src.match(/:?(\d{1,5})\s*(TCP|UDP)/i);
    if (tcpMatch) {
      return `:${tcpMatch[1]} ${tcpMatch[2].toUpperCase()}`;
    }
    const protoFirst = src.match(/(TCP|UDP)\s*:?\s*(\d{1,5})\b/i);
    if (protoFirst) {
      return `:${protoFirst[2]} ${protoFirst[1].toUpperCase()}`;
    }
    const hostPort = src.match(
      /(?:\d{1,3}(?:\.\d{1,3}){3}|\[::[^\]]*\]|localhost|\*):(\d{1,5})\b/i,
    );
    if (hostPort) {
      return `:${hostPort[1]} TCP`;
    }
    const colonPort = src.match(/(?:^|\s):(\d{1,5})\b/);
    if (colonPort) {
      return `:${colonPort[1]} TCP`;
    }
    const portWord = src.match(/\bport\s*:?\s*(\d{1,5})\b/i);
    if (portWord) {
      return `:${portWord[1]} TCP`;
    }
  }
  return null;
}

function isPortEntry(item: SearchResultItem, portLabel: string | null): boolean {
  if (portLabel) return true;
  const cat = item.category.toLowerCase();
  if (cat.includes('port') || cat.includes('tcp') || cat.includes('network')) {
    return true;
  }
  if (/^port[:_-]/i.test(item.id)) {
    return true;
  }
  return false;
}

function parseProcessMeta(item: SearchResultItem): ParsedProcessMeta {
  const combined = [item.accessoryText, item.accessoryTag, item.subtitle]
    .filter(Boolean)
    .join(' · ');
  const pid = extractPid(item);
  const mem = parseMemoryMb(combined);
  const cpu = parseCpuPct(combined);
  const portLabel = parsePortLabel(item);
  const isPort = isPortEntry(item, portLabel);

  return {
    pid,
    memoryMb: mem?.mb ?? null,
    memoryLabel: mem?.label ?? null,
    cpuPct: cpu?.pct ?? null,
    cpuLabel: cpu?.label ?? null,
    portLabel,
    isPort,
  };
}

function HighlightedText({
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

export function ProcessManagerView() {
  const initialStoreQuery = useLauncherStore((s) => s.query);
  const [query, setQuery] = useState(initialStoreQuery);
  const [filter, setFilter] = useState<ProcessFilter>('all');
  const [rawItems, setRawItems] = useState<SearchResultItem[]>([]);
  const [portQueryIds, setPortQueryIds] = useState<Set<string>>(() => new Set());
  const [selectedIndex, setSelectedIndex] = useState(0);
  const [isLoading, setIsLoading] = useState(true);
  const [isRefreshing, setIsRefreshing] = useState(false);
  const [autoRefresh, setAutoRefresh] = useState(true);
  const [lastUpdated, setLastUpdated] = useState<number | null>(null);

  const fetchSeqRef = useRef(0);
  const rowRefs = useRef<Map<number, HTMLDivElement>>(new Map());

  const showToast = useLauncherStore((s) => s.showToast);
  const openConfirm = useLauncherStore((s) => s.openConfirm);
  const handleActionOutcome = useLauncherStore((s) => s.handleActionOutcome);
  const setActionsOpen = useLauncherStore((s) => s.setActionsOpen);
  const setViewActions = useLauncherStore((s) => s.setViewActions);
  const popScope = useLauncherStore((s) => s.popScope);

  const fetchItems = useCallback(
    async (
      currentQuery: string,
      currentFilter: ProcessFilter,
      silent = false,
    ) => {
      const mySeq = ++fetchSeqRef.current;
      if (silent) {
        setIsRefreshing(true);
      } else {
        setIsLoading(true);
      }

      try {
        const trimmed = currentQuery.trim();
        const isExplicitPortQuery = /^port(?:\s|$)/i.test(trimmed);
        const isNumericPortQuery = /^:?\d{2,5}$/.test(trimmed);

        let merged: SearchResultItem[] = [];
        const matchedPortIds = new Set<string>();

        if (currentFilter === 'ports') {
          const portQueryArg = trimmed.replace(/^port\s*/i, '').replace(/^:/, '');
          const portPrefixed = portQueryArg ? `port ${portQueryArg}` : 'port';
          const portResp = await searchCommand({
            query: portPrefixed,
            scope: 'processes',
            limit: 80,
          });
          if (mySeq !== fetchSeqRef.current) return;

          merged = portResp.items;
          for (const item of merged) {
            matchedPortIds.add(item.id);
          }
        } else {
          const procResp = await searchCommand({
            query: trimmed,
            scope: 'processes',
            limit: 80,
          });
          if (mySeq !== fetchSeqRef.current) return;
          merged = [...procResp.items];

          if (isExplicitPortQuery) {
            for (const item of merged) {
              matchedPortIds.add(item.id);
            }
          } else if (isNumericPortQuery) {
            const portArg = trimmed.replace(/^:/, '');
            const portResp = await searchCommand({
              query: `port ${portArg}`,
              scope: 'processes',
              limit: 40,
            });
            if (mySeq !== fetchSeqRef.current) return;

            const seen = new Set(merged.map((i) => i.id));
            for (const item of portResp.items) {
              matchedPortIds.add(item.id);
              if (!seen.has(item.id)) {
                seen.add(item.id);
                merged.unshift(item);
              }
            }
          }
        }

        setRawItems(merged);
        setPortQueryIds(matchedPortIds);
        setLastUpdated(Date.now());
      } catch (err) {
        if (mySeq !== fetchSeqRef.current) return;
        if (!silent) {
          const msg = err instanceof Error ? err.message : String(err);
          showToast(`Failed to load processes: ${msg}`, 'error');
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

  // Initial & reactive fetch when query or filter changes
  useEffect(() => {
    const timer = setTimeout(
      () => {
        void fetchItems(query, filter, rawItems.length > 0);
      },
      query.trim() ? 45 : 0,
    );
    return () => clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [query, filter, fetchItems]);

  // Live auto-refresh every 3s while active and no modal/popover is open
  useEffect(() => {
    if (!autoRefresh) return;
    const interval = setInterval(() => {
      const state = useLauncherStore.getState();
      if (
        state.currentScope !== 'processes' ||
        state.actionsOpen ||
        state.confirmState !== null
      ) {
        return;
      }
      void fetchItems(query, filter, true);
    }, AUTO_REFRESH_MS);

    return () => clearInterval(interval);
  }, [autoRefresh, query, filter, fetchItems]);

  // Apply filter mode and derive display metadata
  const displayedEntries = useMemo(() => {
    const enriched = rawItems.map((item) => {
      const meta = parseProcessMeta(item);
      if (portQueryIds.has(item.id) && !meta.isPort) {
        return { item, meta: { ...meta, isPort: true } };
      }
      return { item, meta };
    });

    if (filter === 'ports') {
      return enriched.filter((entry) => entry.meta.isPort);
    }

    if (filter === 'memory') {
      const nonPorts = enriched.filter((entry) => !entry.meta.isPort);
      const pool = nonPorts.length > 0 ? nonPorts : enriched;
      return [...pool].sort((a, b) => {
        const memA = a.meta.memoryMb ?? -1;
        const memB = b.meta.memoryMb ?? -1;
        if (memB !== memA) return memB - memA;
        return b.item.score - a.item.score;
      });
    }

    return enriched;
  }, [rawItems, filter, portQueryIds]);

  // Clamp selection cleanly when displayed entries shrink
  useEffect(() => {
    setSelectedIndex((prev) => {
      if (displayedEntries.length === 0) return 0;
      return Math.min(prev, displayedEntries.length - 1);
    });
  }, [displayedEntries.length]);

  // Reset selection to top when query or filter changes
  useEffect(() => {
    setSelectedIndex(0);
  }, [query, filter]);

  // Smooth auto-scroll selected row into view
  useEffect(() => {
    const el = rowRefs.current.get(selectedIndex);
    el?.scrollIntoView({ block: 'nearest' });
  }, [selectedIndex, displayedEntries.length]);

  const selectedEntry = displayedEntries[selectedIndex];

  const runItemAction = useCallback(
    async (item: SearchResultItem, action?: ActionDescriptor) => {
      const chosen = action ?? item.actions[0];
      if (!chosen) return;

      setActionsOpen(false);

      const request = {
        providerId: item.providerId,
        itemId: item.id,
        actionId: chosen.id,
        payload: chosen.payload,
      };

      const executeConfirmed = async (alreadyConfirmed: boolean) => {
        try {
          const outcome = await executeActionCommand(request);
          if (outcome.kind === 'refresh') {
            if (outcome.message) {
              showToast(outcome.message, 'success');
            }
            await fetchItems(query, filter, true);
            return;
          }
          if (outcome.kind === 'confirm' && !alreadyConfirmed) {
            openConfirm({
              title: outcome.confirmTitle ?? chosen.title,
              message:
                outcome.confirmMessage ??
                `Are you sure you want to run "${chosen.title}" on "${item.title}"?`,
              confirmLabel: chosen.title,
              destructive: chosen.destructive ?? true,
              onConfirm: async () => {
                const nextReq = outcome.confirmAction ?? request;
                const res = await executeActionCommand(nextReq);
                if (res.kind === 'refresh' || res.kind === 'toast') {
                  if (res.message) showToast(res.message, 'success');
                  await fetchItems(query, filter, true);
                } else {
                  await handleActionOutcome(res, true);
                }
              },
            });
            return;
          }
          await handleActionOutcome(outcome, alreadyConfirmed);
          if (outcome.kind === 'toast') {
            await fetchItems(query, filter, true);
          }
        } catch (err) {
          const msg = err instanceof Error ? err.message : String(err);
          showToast(msg || 'Process action failed', 'error');
        }
      };

      if (chosen.requiresConfirm) {
        openConfirm({
          title: chosen.title,
          message: `Are you sure you want to run "${chosen.title}" on "${item.title}"?`,
          confirmLabel: chosen.title,
          destructive: chosen.destructive ?? true,
          onConfirm: () => executeConfirmed(true),
        });
        return;
      }

      await executeConfirmed(false);
    },
    [
      fetchItems,
      filter,
      handleActionOutcome,
      openConfirm,
      query,
      setActionsOpen,
      showToast,
    ],
  );

  // Sync active item actions into shared FooterBar & ActionsPopover (Ctrl+K)
  useEffect(() => {
    if (!selectedEntry || selectedEntry.item.actions.length === 0) {
      setViewActions(null, null);
      return;
    }

    const activeItem = selectedEntry.item;
    setViewActions(activeItem.actions, (action) =>
      runItemAction(activeItem, action),
    );
  }, [selectedEntry, setViewActions, runItemAction]);

  // Clear view actions on unmount
  useEffect(() => {
    return () => {
      useLauncherStore.getState().setViewActions(null, null);
    };
  }, []);

  // View-scoped keyboard navigation & shortcuts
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

      // Ctrl+R refreshes immediately
      if (e.ctrlKey && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'r') {
        e.preventDefault();
        e.stopPropagation();
        void fetchItems(query, filter, true);
        showToast('Refreshed processes & ports', 'info');
        return;
      }

      // Ctrl+Shift+Enter opens ActionsPopover
      if (e.ctrlKey && e.shiftKey && !e.altKey && e.key === 'Enter') {
        e.preventDefault();
        e.stopPropagation();
        if (selectedEntry && selectedEntry.item.actions.length > 0) {
          setActionsOpen(true);
        }
        return;
      }

      if (
        e.key === 'ArrowDown' ||
        (e.ctrlKey && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'n')
      ) {
        e.preventDefault();
        if (displayedEntries.length > 0) {
          setSelectedIndex((idx) => (idx + 1) % displayedEntries.length);
        }
        return;
      }

      const isCtrlP =
        e.ctrlKey && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'p';
      const ctrlPClaimed =
        isCtrlP &&
        Boolean(
          selectedEntry?.item.actions.some((a) => matchesShortcut(e, a.shortcut)),
        );

      if (e.key === 'ArrowUp' || (isCtrlP && !ctrlPClaimed)) {
        e.preventDefault();
        if (displayedEntries.length > 0) {
          setSelectedIndex(
            (idx) => (idx - 1 + displayedEntries.length) % displayedEntries.length,
          );
        }
        return;
      }

      if (e.key === 'Enter' && !e.altKey && !e.shiftKey) {
        if (!selectedEntry) return;
        e.preventDefault();
        const action = e.ctrlKey
          ? selectedEntry.item.actions.find((a) =>
              matchesShortcut(e, a.shortcut),
            ) ??
            selectedEntry.item.actions[1] ??
            selectedEntry.item.actions[0]
          : selectedEntry.item.actions[0];
        if (action) {
          void runItemAction(selectedEntry.item, action);
        }
        return;
      }

      // Item-declared keyboard shortcuts
      if (selectedEntry) {
        for (const action of selectedEntry.item.actions) {
          if (
            action.shortcut &&
            action.shortcut.toLowerCase() !== 'enter' &&
            matchesShortcut(e, action.shortcut)
          ) {
            e.preventDefault();
            e.stopPropagation();
            void runItemAction(selectedEntry.item, action);
            return;
          }
        }
      }
    };

    window.addEventListener('keydown', onKeyDown, true);
    return () => window.removeEventListener('keydown', onKeyDown, true);
  }, [
    displayedEntries.length,
    fetchItems,
    filter,
    query,
    runItemAction,
    selectedEntry,
    setActionsOpen,
    showToast,
  ]);

  const portCount = useMemo(
    () => rawItems.filter((item) => parseProcessMeta(item).isPort).length,
    [rawItems],
  );

  const handleRowContextMenu = (
    index: number,
    e: MouseEvent<HTMLDivElement>,
  ) => {
    e.preventDefault();
    setSelectedIndex(index);
    setActionsOpen(true);
  };

  const rightSlot = (
    <div className="flex items-center gap-1.5">
      <div
        role="tablist"
        aria-label="Process filter"
        className="flex items-center rounded-[7px] p-0.5"
        style={{
          background: 'var(--surface-input-pill)',
          border: '1px solid var(--border-subtle)',
        }}
      >
        {FILTER_TABS.map((tab) => {
          const active = filter === tab.id;
          return (
            <button
              key={tab.id}
              type="button"
              role="tab"
              aria-selected={active}
              onClick={() => setFilter(tab.id)}
              className="rounded-[5px] px-2 py-0.5 text-[11px] font-medium transition-colors"
              style={{
                background: active ? 'var(--accent-soft)' : 'transparent',
                color: active ? 'var(--accent-strong)' : 'var(--text-secondary)',
                border: active
                  ? '1px solid var(--accent-border)'
                  : '1px solid transparent',
              }}
            >
              {tab.label}
            </button>
          );
        })}
      </div>

      <button
        type="button"
        onClick={() => {
          void fetchItems(query, filter, true);
        }}
        title="Refresh now (Ctrl+R)"
        aria-label="Refresh processes"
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
        scope="processes"
        value={query}
        onChange={setQuery}
        loading={isLoading || isRefreshing}
        onBack={() => popScope()}
        rightSlot={rightSlot}
      />

      {/* Compact status & live-refresh telemetry bar */}
      <div
        className="flex shrink-0 items-center justify-between px-4 py-1.5 text-[11px]"
        style={{
          borderBottom: '1px solid var(--border-subtle)',
          background: 'var(--surface-card)',
          color: 'var(--text-muted)',
        }}
      >
        <div className="flex items-center gap-3 tabular-nums">
          <span className="inline-flex items-center gap-1.5 font-medium" style={{ color: 'var(--text-secondary)' }}>
            {filter === 'ports' ? (
              <Network size={12} strokeWidth={2} style={{ color: 'var(--accent)' }} />
            ) : (
              <Cpu size={12} strokeWidth={2} style={{ color: 'var(--accent)' }} />
            )}
            {displayedEntries.length}{' '}
            {filter === 'ports'
              ? displayedEntries.length === 1
                ? 'listening port'
                : 'listening ports'
              : displayedEntries.length === 1
                ? 'process'
                : 'processes'}
          </span>

          {filter !== 'ports' && portCount > 0 && (
            <span className="inline-flex items-center gap-1">
              <Network size={11} strokeWidth={2} />
              {portCount} ports
            </span>
          )}

          {lastUpdated && (
            <span className="opacity-80">
              Updated {new Date(lastUpdated).toLocaleTimeString([], { hour12: false })}
            </span>
          )}
        </div>

        <button
          type="button"
          onClick={() => setAutoRefresh((v) => !v)}
          title={autoRefresh ? 'Pause 3s auto-refresh' : 'Resume 3s auto-refresh'}
          className="inline-flex items-center gap-1.5 rounded-full px-2 py-0.5 text-[10.5px] font-medium transition-colors"
          style={{
            background: autoRefresh ? 'var(--success-soft)' : 'var(--surface-input-pill)',
            color: autoRefresh ? 'var(--success)' : 'var(--text-muted)',
          }}
        >
          {autoRefresh ? (
            <>
              <span
                className="h-1.5 w-1.5 rounded-full"
                style={{ background: 'var(--success)' }}
              />
              <span>Live · 3s</span>
              <Pause size={10} strokeWidth={2.2} />
            </>
          ) : (
            <>
              <Play size={10} strokeWidth={2.2} />
              <span>Paused</span>
            </>
          )}
        </button>
      </div>

      {/* High-density process & port list */}
      <div className="hydra-scroll flex min-h-0 flex-1 flex-col py-1.5">
        {isLoading && displayedEntries.length === 0 ? (
          <div className="flex flex-1 flex-col items-center justify-center gap-2.5 py-12">
            <Activity
              size={22}
              strokeWidth={1.8}
              className="hydra-spin"
              style={{ color: 'var(--accent)' }}
            />
            <span className="text-[12.5px]" style={{ color: 'var(--text-secondary)' }}>
              Scanning active processes and TCP ports...
            </span>
          </div>
        ) : displayedEntries.length === 0 ? (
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
                ? `No matches for "${query.trim()}"`
                : filter === 'ports'
                  ? 'No listening TCP ports found'
                  : 'No active processes reported'}
            </div>
            <div className="max-w-[360px] text-[12px]" style={{ color: 'var(--text-muted)' }}>
              {filter === 'ports'
                ? 'Start a local server (e.g. port 3000 or 8080) or switch to All Processes.'
                : 'Search by executable name, PID, or port number, or press Ctrl+R to refresh.'}
            </div>
          </div>
        ) : (
          <div role="listbox" aria-label="Processes and listening ports" className="flex flex-col">
            {displayedEntries.map(({ item, meta }, index) => {
              const selected = index === selectedIndex;
              const prevCategory =
                index > 0 ? displayedEntries[index - 1].item.category : null;
              const showCategory = item.category && item.category !== prevCategory;

              const highMem = meta.memoryMb !== null && meta.memoryMb >= 500;
              const criticalMem = meta.memoryMb !== null && meta.memoryMb >= 1536;
              const highCpu = meta.cpuPct !== null && meta.cpuPct >= 25;

              return (
                <div key={`${item.providerId}:${item.id}:${index}`}>
                  {showCategory && (
                    <div
                      className="px-4 pt-2 pb-1 text-[10.5px] font-semibold uppercase tracking-[0.07em]"
                      style={{ color: 'var(--text-muted)' }}
                    >
                      {item.category}
                    </div>
                  )}

                  <div
                    ref={(el) => {
                      if (el) rowRefs.current.set(index, el);
                      else rowRefs.current.delete(index);
                    }}
                    role="option"
                    aria-selected={selected}
                    data-selected={selected ? 'true' : 'false'}
                    onClick={() => setSelectedIndex(index)}
                    onDoubleClick={() => void runItemAction(item, item.actions[0])}
                    onContextMenu={(e) => handleRowContextMenu(index, e)}
                    className="hydra-result-row group mx-2 flex items-center gap-2.5 rounded-[8px] px-2.5 py-1.5 cursor-pointer"
                  >
                    <IconRenderer icon={item.icon} size={24} />

                    <div className="flex min-w-0 flex-1 items-center gap-2">
                      <span
                        className="truncate text-[13px] font-medium tracking-[-0.005em]"
                        style={{ color: 'var(--text-primary)' }}
                      >
                        <HighlightedText
                          text={item.title}
                          matchIndices={item.matchIndices}
                        />
                      </span>

                      {meta.pid && (
                        <span
                          className="shrink-0 rounded px-1.5 py-0.5 text-[10.5px] font-medium tabular-nums"
                          style={{
                            fontFamily: 'var(--font-mono)',
                            background: 'var(--surface-input-pill)',
                            color: 'var(--text-secondary)',
                          }}
                        >
                          PID {meta.pid}
                        </span>
                      )}

                      {item.subtitle && (
                        <span
                          className="min-w-0 flex-1 truncate text-[11.5px]"
                          style={{ color: 'var(--text-muted)' }}
                          title={item.subtitle}
                        >
                          {item.subtitle}
                        </span>
                      )}
                    </div>

                    {/* Right-aligned telemetry & quick kill affordance */}
                    <div className="flex shrink-0 items-center gap-1.5 tabular-nums">
                      {meta.portLabel && (
                        <span
                          className="inline-flex items-center rounded-[5px] px-1.5 py-0.5 text-[10.5px] font-semibold"
                          style={{
                            fontFamily: 'var(--font-mono)',
                            background: 'var(--accent-soft)',
                            border: '1px solid var(--accent-border)',
                            color: 'var(--accent-strong)',
                          }}
                        >
                          {meta.portLabel}
                        </span>
                      )}

                      {meta.memoryLabel && (
                        <span
                          className="rounded-[5px] px-1.5 py-0.5 text-[11px] font-medium"
                          style={{
                            fontFamily: 'var(--font-mono)',
                            background: criticalMem
                              ? 'var(--danger-soft)'
                              : highMem
                                ? 'rgba(245, 158, 11, 0.14)'
                                : 'var(--surface-input-pill)',
                            color: criticalMem
                              ? 'var(--danger)'
                              : highMem
                                ? 'var(--warning)'
                                : 'var(--text-secondary)',
                          }}
                        >
                          {meta.memoryLabel}
                        </span>
                      )}

                      {meta.cpuLabel && (
                        <span
                          className="rounded-[5px] px-1.5 py-0.5 text-[11px] font-medium"
                          style={{
                            fontFamily: 'var(--font-mono)',
                            background: highCpu
                              ? 'rgba(245, 158, 11, 0.14)'
                              : 'transparent',
                            color: highCpu ? 'var(--warning)' : 'var(--text-muted)',
                          }}
                        >
                          {meta.cpuLabel}
                        </span>
                      )}

                      {!meta.memoryLabel &&
                        !meta.cpuLabel &&
                        !meta.portLabel &&
                        item.accessoryText && (
                          <span
                            className="max-w-[130px] truncate text-[11.5px]"
                            style={{ color: 'var(--text-muted)' }}
                          >
                            {item.accessoryText}
                          </span>
                        )}

                      {!meta.portLabel &&
                        item.accessoryTag &&
                        !item.accessoryTag.toLowerCase().includes('pid') && (
                          <span
                            className="inline-flex items-center rounded-[5px] px-1.5 py-0.5 text-[10.5px] font-medium"
                            style={{
                              background: 'var(--surface-input-pill)',
                              color: 'var(--text-secondary)',
                            }}
                          >
                            {item.accessoryTag}
                          </span>
                        )}

                      {selected && item.actions.length > 0 && (
                        <button
                          type="button"
                          onClick={(e) => {
                            e.stopPropagation();
                            void runItemAction(item, item.actions[0]);
                          }}
                          title={`${item.actions[0].title} (Enter)`}
                          className="ml-0.5 flex h-6 items-center gap-1 rounded-md px-1.5 text-[11px] font-medium transition-colors"
                          style={{
                            background: item.actions[0].destructive
                              ? 'var(--danger-soft)'
                              : 'var(--accent-soft)',
                            border: item.actions[0].destructive
                              ? '1px solid var(--danger-border)'
                              : '1px solid var(--accent-border)',
                            color: item.actions[0].destructive
                              ? 'var(--danger)'
                              : 'var(--accent-strong)',
                          }}
                        >
                          {item.actions[0].destructive && (
                            <Skull size={11} strokeWidth={2.1} />
                          )}
                          <span>{item.actions[0].title.split(' ')[0]}</span>
                        </button>
                      )}
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}

export default ProcessManagerView;
