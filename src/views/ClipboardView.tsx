import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  ClipboardList,
  Copy,
  FileText,
  Image as ImageIcon,
  ImageOff,
  Loader2,
  Palette,
  Pin,
  PinOff,
  Trash2,
} from 'lucide-react';
import { SearchHeader } from '../components/SearchHeader';
import { formatRelativeTime } from '../lib/keyboard';
import {
  clipboardActionCommand,
  getClipboardItemsCommand,
} from '../lib/tauri';
import { useLauncherStore } from '../store/useLauncherStore';
import type {
  ActionDescriptor,
  ClipboardActionKind,
  ClipboardEntry,
  ClipboardFilter,
} from '../types/ipc';

const CLIPBOARD_FILTERS: Array<{ id: ClipboardFilter; label: string }> = [
  { id: 'all', label: 'All' },
  { id: 'text', label: 'Text' },
  { id: 'image', label: 'Images' },
  { id: 'pinned', label: 'Pinned' },
];

interface ParsedColorInfo {
  cssValue: string;
  hex?: string;
  rgb?: string;
  hsl?: string;
  isLight: boolean;
}

function rgbToHsl(r: number, g: number, b: number): [number, number, number] {
  const rn = r / 255;
  const gn = g / 255;
  const bn = b / 255;
  const max = Math.max(rn, gn, bn);
  const min = Math.min(rn, gn, bn);
  const l = (max + min) / 2;
  let h = 0;
  let s = 0;

  if (max !== min) {
    const d = max - min;
    s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
    switch (max) {
      case rn:
        h = (gn - bn) / d + (gn < bn ? 6 : 0);
        break;
      case gn:
        h = (bn - rn) / d + 2;
        break;
      case bn:
        h = (rn - gn) / d + 4;
        break;
    }
    h *= 60;
  }

  return [Math.round(h), Math.round(s * 100), Math.round(l * 100)];
}

function parseColorInfo(raw?: string): ParsedColorInfo {
  const trimmed = (raw ?? '').trim();
  let r: number | null = null;
  let g: number | null = null;
  let b: number | null = null;

  const hexMatch = /^#([0-9a-f]{3}|[0-9a-f]{6}|[0-9a-f]{8})$/i.exec(trimmed);
  if (hexMatch) {
    const digits = hexMatch[1];
    if (digits.length === 3) {
      r = parseInt(digits[0] + digits[0], 16);
      g = parseInt(digits[1] + digits[1], 16);
      b = parseInt(digits[2] + digits[2], 16);
    } else {
      r = parseInt(digits.slice(0, 2), 16);
      g = parseInt(digits.slice(2, 4), 16);
      b = parseInt(digits.slice(4, 6), 16);
    }
  } else {
    const rgbMatch =
      /^rgba?\(\s*(\d{1,3})\s*,\s*(\d{1,3})\s*,\s*(\d{1,3})/i.exec(trimmed);
    if (rgbMatch) {
      r = Math.min(255, Number(rgbMatch[1]));
      g = Math.min(255, Number(rgbMatch[2]));
      b = Math.min(255, Number(rgbMatch[3]));
    }
  }

  if (r !== null && g !== null && b !== null) {
    const toHex = (n: number) => n.toString(16).padStart(2, '0').toUpperCase();
    const hex = `#${toHex(r)}${toHex(g)}${toHex(b)}`;
    const [h, s, l] = rgbToHsl(r, g, b);
    const luminance = (0.299 * r + 0.587 * g + 0.114 * b) / 255;
    return {
      cssValue: trimmed || hex,
      hex,
      rgb: `rgb(${r}, ${g}, ${b})`,
      hsl: `hsl(${h}, ${s}%, ${l}%)`,
      isLight: luminance > 0.62,
    };
  }

  return {
    cssValue: trimmed || '#6366f1',
    isLight: false,
  };
}

function formatAbsoluteTime(timestampSecondsOrMs: number): string {
  if (!timestampSecondsOrMs) return '—';
  const ms =
    timestampSecondsOrMs < 1_000_000_000_000
      ? timestampSecondsOrMs * 1000
      : timestampSecondsOrMs;
  const dt = new Date(ms);
  return `${dt.toLocaleDateString()} ${dt.toLocaleTimeString([], {
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
  })}`;
}

function firstLinePreview(entry: ClipboardEntry): string {
  if (entry.contentType === 'image') {
    return 'Image clip';
  }
  const text = (entry.textContent ?? '').trim();
  if (!text) return '(Empty)';
  const first = text.split(/\r?\n/)[0].trim();
  return first || '(Whitespace)';
}

function ThumbnailBox({ src }: { src?: string }) {
  const [broken, setBroken] = useState(false);

  useEffect(() => {
    setBroken(false);
  }, [src]);

  if (!src || broken) {
    return (
      <div
        className="flex h-7 w-7 shrink-0 items-center justify-center rounded-[7px]"
        style={{
          background: 'var(--icon-well-bg)',
          color: 'var(--accent)',
        }}
      >
        <ImageIcon size={15} strokeWidth={1.85} />
      </div>
    );
  }

  return (
    <div
      className="h-7 w-7 shrink-0 overflow-hidden rounded-[7px]"
      style={{
        border: '1px solid var(--border-subtle)',
        background: 'var(--icon-well-bg)',
      }}
    >
      <img
        src={src}
        alt=""
        width={28}
        height={28}
        loading="lazy"
        decoding="async"
        draggable={false}
        onError={() => setBroken(true)}
        className="h-full w-full object-cover"
      />
    </div>
  );
}

export function ClipboardView() {
  const [query, setQuery] = useState('');
  const [filter, setFilter] = useState<ClipboardFilter>('all');
  const [entries, setEntries] = useState<ClipboardEntry[]>([]);
  const [isLoading, setIsLoading] = useState(false);
  const [selectedIndex, setSelectedIndex] = useState(0);
  const [previewImgBroken, setPreviewImgBroken] = useState(false);

  const fetchSeqRef = useRef(0);
  const prevQueryFilterRef = useRef<{
    query: string;
    filter: ClipboardFilter;
  } | null>(null);
  const rowRefs = useRef<Map<number, HTMLDivElement>>(new Map());

  const focusCounter = useLauncherStore((s) => s.focusCounter);
  const setViewActions = useLauncherStore((s) => s.setViewActions);
  const setActionsOpen = useLauncherStore((s) => s.setActionsOpen);
  const handleActionOutcome = useLauncherStore((s) => s.handleActionOutcome);
  const openConfirm = useLauncherStore((s) => s.openConfirm);
  const showToast = useLauncherStore((s) => s.showToast);

  const fetchEntries = useCallback(
    async (preserveSelection = false) => {
      const seq = ++fetchSeqRef.current;
      setIsLoading(true);
      try {
        const list = await getClipboardItemsCommand({
          query,
          filter,
          limit: 150,
        });
        if (seq !== fetchSeqRef.current) return;
        setEntries(list);
        setSelectedIndex((prev) => {
          if (!preserveSelection) return 0;
          if (list.length === 0) return 0;
          return Math.min(prev, list.length - 1);
        });
      } catch (err) {
        if (seq !== fetchSeqRef.current) return;
        const msg = err instanceof Error ? err.message : String(err);
        showToast(`Failed to load clipboard: ${msg}`, 'error');
      } finally {
        if (seq === fetchSeqRef.current) {
          setIsLoading(false);
        }
      }
    },
    [query, filter, showToast],
  );

  useEffect(() => {
    const prev = prevQueryFilterRef.current;
    const criteriaChanged =
      prev === null || prev.query !== query || prev.filter !== filter;
    prevQueryFilterRef.current = { query, filter };
    void fetchEntries(!criteriaChanged);
  }, [fetchEntries, query, filter, focusCounter]);

  const selectedEntry = entries[selectedIndex] ?? null;

  useEffect(() => {
    setPreviewImgBroken(false);
  }, [selectedEntry?.id, selectedEntry?.imageUrl]);

  useEffect(() => {
    const el = rowRefs.current.get(selectedIndex);
    el?.scrollIntoView({ block: 'nearest' });
  }, [selectedIndex, entries.length]);

  const performClipboardAction = useCallback(
    async (entry: ClipboardEntry | null, actionId: string) => {
      if (actionId === 'clear_unpinned') {
        openConfirm({
          title: 'Clear Clipboard History',
          message:
            'Remove all unpinned clipboard items from history? Pinned items will be kept.',
          confirmLabel: 'Clear History',
          destructive: true,
          onConfirm: async () => {
            const outcome = await clipboardActionCommand(0, 'clear_unpinned');
            await handleActionOutcome(outcome, true);
            await fetchEntries(false);
          },
        });
        return;
      }

      if (!entry) return;

      try {
        const outcome = await clipboardActionCommand(
          entry.id,
          actionId as ClipboardActionKind,
        );
        await handleActionOutcome(outcome);
        if (
          actionId === 'pin' ||
          actionId === 'delete' ||
          outcome.kind === 'refresh'
        ) {
          await fetchEntries(true);
        }
      } catch (err) {
        if (actionId === 'copy' && entry.textContent && navigator.clipboard?.writeText) {
          try {
            await navigator.clipboard.writeText(entry.textContent);
            showToast('Copied to clipboard', 'success');
            return;
          } catch {
            // Fall through to error toast
          }
        }
        const msg = err instanceof Error ? err.message : String(err);
        showToast(msg || 'Clipboard action failed', 'error');
      }
    },
    [openConfirm, handleActionOutcome, fetchEntries, showToast],
  );

  // Wire selected item actions into FooterBar + ActionsPopover (Ctrl+K)
  const actions = useMemo<ActionDescriptor[]>(() => {
    if (!selectedEntry) {
      return [
        {
          id: 'clear_unpinned',
          title: 'Clear Unpinned History',
          icon: 'trash-2',
          destructive: true,
        },
      ];
    }
    return [
      {
        id: 'paste',
        title: 'Paste to Active App',
        shortcut: 'Enter',
        icon: 'clipboard',
      },
      {
        id: 'copy',
        title: 'Copy Only',
        shortcut: 'Ctrl+Enter',
        icon: 'copy',
      },
      {
        id: 'pin',
        title: selectedEntry.pinned ? 'Unpin Entry' : 'Pin Entry',
        shortcut: 'Ctrl+P',
        icon: selectedEntry.pinned ? 'pin-off' : 'pin',
      },
      {
        id: 'delete',
        title: 'Delete Entry',
        shortcut: 'Del',
        icon: 'trash-2',
        destructive: true,
      },
      {
        id: 'clear_unpinned',
        title: 'Clear Unpinned History',
        icon: 'trash-2',
        destructive: true,
      },
    ];
  }, [selectedEntry]);

  useEffect(() => {
    setViewActions(actions, async (action) => {
      await performClipboardAction(selectedEntry, action.id);
    });
  }, [actions, selectedEntry, setViewActions, performClipboardAction]);

  useEffect(() => {
    return () => {
      useLauncherStore.getState().setViewActions(null, null);
    };
  }, []);

  // Keyboard shortcuts
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const store = useLauncherStore.getState();
      if (store.confirmState !== null || store.actionsOpen) return;

      if (
        e.key === 'ArrowDown' ||
        (e.ctrlKey && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'n')
      ) {
        e.preventDefault();
        if (entries.length > 0) {
          setSelectedIndex((idx) => (idx + 1) % entries.length);
        }
        return;
      }

      if (e.key === 'ArrowUp') {
        e.preventDefault();
        if (entries.length > 0) {
          setSelectedIndex((idx) => (idx - 1 + entries.length) % entries.length);
        }
        return;
      }

      if (e.key === 'Enter' && selectedEntry) {
        if (e.ctrlKey && !e.altKey && !e.shiftKey) {
          e.preventDefault();
          void performClipboardAction(selectedEntry, 'copy');
          return;
        }
        if (!e.ctrlKey && !e.altKey && !e.shiftKey) {
          e.preventDefault();
          void performClipboardAction(selectedEntry, 'paste');
          return;
        }
      }

      if (
        e.ctrlKey &&
        !e.altKey &&
        !e.shiftKey &&
        e.key.toLowerCase() === 'p' &&
        selectedEntry
      ) {
        e.preventDefault();
        void performClipboardAction(selectedEntry, 'pin');
        return;
      }

      if (e.key === 'Delete' && selectedEntry) {
        const active = document.activeElement;
        const editingMidQuery =
          active instanceof HTMLInputElement &&
          active.value.length > 0 &&
          (active.selectionStart ?? active.value.length) < active.value.length;
        if (!editingMidQuery || e.ctrlKey) {
          e.preventDefault();
          void performClipboardAction(selectedEntry, 'delete');
        }
      }
    };

    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [entries, selectedEntry, performClipboardAction]);

  const filterPills = (
    <div
      role="tablist"
      aria-label="Filter clipboard history"
      className="flex items-center gap-0.5 rounded-lg p-0.5"
      style={{
        background: 'var(--surface-input-pill)',
        border: '1px solid var(--border-subtle)',
      }}
    >
      {CLIPBOARD_FILTERS.map((opt) => {
        const active = filter === opt.id;
        return (
          <button
            key={opt.id}
            type="button"
            role="tab"
            aria-selected={active}
            onClick={() => {
              setFilter(opt.id);
              setSelectedIndex(0);
            }}
            className="rounded-md px-2 py-0.5 text-[11px] font-medium transition-colors"
            style={{
              background: active ? 'var(--accent-soft)' : 'transparent',
              color: active ? 'var(--accent-strong)' : 'var(--text-secondary)',
              boxShadow: active
                ? 'inset 0 0 0 1px var(--accent-border)'
                : 'none',
            }}
          >
            {opt.label}
          </button>
        );
      })}
    </div>
  );

  const selectedTextMetrics = useMemo(() => {
    if (!selectedEntry?.textContent) return null;
    const text = selectedEntry.textContent;
    const chars = selectedEntry.charCount ?? text.length;
    const lines = text.split(/\r?\n/).length;
    return { chars, lines };
  }, [selectedEntry]);

  const colorInfo = useMemo(
    () =>
      selectedEntry?.contentType === 'color'
        ? parseColorInfo(selectedEntry.textContent)
        : null,
    [selectedEntry],
  );

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <SearchHeader
        scope="clipboard"
        value={query}
        onChange={setQuery}
        loading={isLoading}
        rightSlot={filterPills}
      />

      <div className="grid min-h-0 flex-1 grid-cols-[48%_52%]">
        {/* Left Pane: Clipboard History List */}
        <div
          className="hydra-scroll flex min-h-0 flex-col py-1.5"
          style={{ borderRight: '1px solid var(--border-subtle)' }}
        >
          {entries.length === 0 ? (
            <div className="flex flex-1 flex-col items-center justify-center gap-2 px-5 text-center">
              <div
                className="flex h-10 w-10 items-center justify-center rounded-xl"
                style={{
                  background: 'var(--surface-card)',
                  border: '1px solid var(--border-subtle)',
                  color: 'var(--text-muted)',
                }}
              >
                {isLoading ? (
                  <Loader2 size={18} className="hydra-spin" />
                ) : (
                  <ClipboardList size={18} strokeWidth={1.8} />
                )}
              </div>
              <div
                className="text-[13px] font-medium"
                style={{ color: 'var(--text-primary)' }}
              >
                {isLoading
                  ? 'Loading clipboard history...'
                  : query.trim()
                    ? `No clips match "${query.trim()}"`
                    : filter === 'pinned'
                      ? 'No pinned clips yet'
                      : 'Clipboard history is empty'}
              </div>
              <div
                className="max-w-[250px] text-[11.5px]"
                style={{ color: 'var(--text-muted)' }}
              >
                {filter === 'pinned'
                  ? 'Press Ctrl+P on any clip to keep it pinned at the top.'
                  : 'Copy text, colors, or screenshots anywhere in Windows to see them here.'}
              </div>
            </div>
          ) : (
            <div role="listbox" aria-label="Clipboard entries" className="flex flex-col gap-0.5">
              {entries.map((entry, idx) => {
                const isSelected = idx === selectedIndex;
                return (
                  <div
                    key={entry.id}
                    ref={(el) => {
                      if (el) rowRefs.current.set(idx, el);
                      else rowRefs.current.delete(idx);
                    }}
                    role="option"
                    aria-selected={isSelected}
                    data-selected={isSelected ? 'true' : 'false'}
                    onClick={() => setSelectedIndex(idx)}
                    onDoubleClick={() => {
                      setSelectedIndex(idx);
                      void performClipboardAction(entry, 'paste');
                    }}
                    onContextMenu={(e) => {
                      e.preventDefault();
                      setSelectedIndex(idx);
                      setActionsOpen(true);
                    }}
                    className="hydra-result-row mx-2 flex items-center gap-2.5 rounded-[8px] px-2 py-1.5 cursor-pointer"
                  >
                    {entry.contentType === 'color' ? (
                      <div
                        className="h-7 w-7 shrink-0 rounded-[7px]"
                        style={{
                          backgroundColor: entry.textContent ?? '#6366f1',
                          border: '1px solid var(--border-popover)',
                        }}
                      />
                    ) : entry.contentType === 'image' ? (
                      <ThumbnailBox src={entry.imageUrl} />
                    ) : (
                      <div
                        className="flex h-7 w-7 shrink-0 items-center justify-center rounded-[7px]"
                        style={{
                          background: 'var(--icon-well-bg)',
                          color: isSelected ? 'var(--accent)' : 'var(--text-secondary)',
                        }}
                      >
                        <FileText size={15} strokeWidth={1.85} />
                      </div>
                    )}

                    <div className="flex min-w-0 flex-1 flex-col">
                      <span
                        className="truncate text-[13px] font-medium leading-tight"
                        style={{
                          color: 'var(--text-primary)',
                          fontFamily:
                            entry.contentType === 'color'
                              ? 'var(--font-mono)'
                              : 'inherit',
                        }}
                      >
                        {firstLinePreview(entry)}
                      </span>
                      <span
                        className="mt-0.5 flex items-center gap-1 truncate text-[11px] leading-tight"
                        style={{ color: 'var(--text-muted)' }}
                      >
                        <span className="truncate">
                          {entry.sourceApp || 'Clipboard'}
                        </span>
                        <span aria-hidden="true">·</span>
                        <span className="shrink-0 tabular-nums">
                          {formatRelativeTime(entry.createdAt)}
                        </span>
                      </span>
                    </div>

                    {entry.pinned && (
                      <span
                        title="Pinned"
                        className="shrink-0"
                        style={{ color: 'var(--accent)' }}
                      >
                        <Pin size={12} strokeWidth={2.2} />
                      </span>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </div>

        {/* Right Pane: Full Preview + Metadata */}
        <div className="flex min-h-0 flex-col">
          {!selectedEntry ? (
            <div
              className="flex flex-1 flex-col items-center justify-center gap-2 px-6 text-center"
              style={{ color: 'var(--text-muted)' }}
            >
              <ClipboardList size={24} strokeWidth={1.6} className="opacity-60" />
              <span className="text-[12.5px]">Select an entry to preview</span>
            </div>
          ) : (
            <>
              {/* Quick toolbar */}
              <div
                className="flex shrink-0 items-center justify-between px-3 py-2"
                style={{ borderBottom: '1px solid var(--border-subtle)' }}
              >
                <div className="flex items-center gap-1.5">
                  <span
                    className="inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 text-[10.5px] font-semibold uppercase tracking-[0.05em]"
                    style={{
                      background: 'var(--accent-soft)',
                      color: 'var(--accent-strong)',
                    }}
                  >
                    {selectedEntry.contentType === 'color' ? (
                      <Palette size={11} />
                    ) : selectedEntry.contentType === 'image' ? (
                      <ImageIcon size={11} />
                    ) : (
                      <FileText size={11} />
                    )}
                    <span>{selectedEntry.contentType}</span>
                  </span>

                  {selectedTextMetrics && selectedEntry.contentType === 'text' && (
                    <span
                      className="text-[11px] tabular-nums"
                      style={{ color: 'var(--text-muted)' }}
                    >
                      {selectedTextMetrics.chars.toLocaleString()} chars ·{' '}
                      {selectedTextMetrics.lines}{' '}
                      {selectedTextMetrics.lines === 1 ? 'line' : 'lines'}
                    </span>
                  )}
                </div>

                <div className="flex items-center gap-1">
                  <button
                    type="button"
                    onClick={() => void performClipboardAction(selectedEntry, 'pin')}
                    title={selectedEntry.pinned ? 'Unpin (Ctrl+P)' : 'Pin (Ctrl+P)'}
                    className="flex h-6 w-6 items-center justify-center rounded-md transition-colors hover:bg-[var(--surface-hover)]"
                    style={{
                      color: selectedEntry.pinned
                        ? 'var(--accent)'
                        : 'var(--text-secondary)',
                    }}
                  >
                    {selectedEntry.pinned ? <PinOff size={13} /> : <Pin size={13} />}
                  </button>
                  <button
                    type="button"
                    onClick={() => void performClipboardAction(selectedEntry, 'copy')}
                    title="Copy Only (Ctrl+Enter)"
                    className="flex h-6 w-6 items-center justify-center rounded-md transition-colors hover:bg-[var(--surface-hover)]"
                    style={{ color: 'var(--text-secondary)' }}
                  >
                    <Copy size={13} />
                  </button>
                  <button
                    type="button"
                    onClick={() =>
                      void performClipboardAction(selectedEntry, 'delete')
                    }
                    title="Delete (Del)"
                    className="flex h-6 w-6 items-center justify-center rounded-md transition-colors hover:bg-[var(--danger-soft)]"
                    style={{ color: 'var(--danger)' }}
                  >
                    <Trash2 size={13} />
                  </button>
                </div>
              </div>

              {/* Preview body */}
              <div className="flex min-h-0 flex-1 flex-col overflow-hidden p-3 pb-2">
                {selectedEntry.contentType === 'color' && colorInfo ? (
                  <div className="flex flex-1 flex-col gap-3">
                    <div
                      className="flex flex-1 flex-col items-center justify-center rounded-xl p-4 shadow-xs"
                      style={{
                        backgroundColor: colorInfo.cssValue,
                        border: '1px solid var(--border-popover)',
                        color: colorInfo.isLight ? '#111827' : '#f8fafc',
                      }}
                    >
                      <span
                        className="text-[20px] font-semibold tracking-tight"
                        style={{ fontFamily: 'var(--font-mono)' }}
                      >
                        {colorInfo.hex ?? colorInfo.cssValue}
                      </span>
                      <span className="mt-1 text-[11.5px] opacity-80">
                        {selectedEntry.textContent}
                      </span>
                    </div>

                    <div
                      className="grid grid-cols-2 gap-2 rounded-lg p-2.5 text-[11.5px]"
                      style={{
                        background: 'var(--surface-card)',
                        border: '1px solid var(--border-subtle)',
                        fontFamily: 'var(--font-mono)',
                      }}
                    >
                      {colorInfo.rgb && (
                        <div className="min-w-0">
                          <div
                            className="text-[10px] uppercase"
                            style={{
                              fontFamily: 'var(--font-sans)',
                              color: 'var(--text-muted)',
                            }}
                          >
                            RGB
                          </div>
                          <div className="truncate">{colorInfo.rgb}</div>
                        </div>
                      )}
                      {colorInfo.hsl && (
                        <div className="min-w-0">
                          <div
                            className="text-[10px] uppercase"
                            style={{
                              fontFamily: 'var(--font-sans)',
                              color: 'var(--text-muted)',
                            }}
                          >
                            HSL
                          </div>
                          <div className="truncate">{colorInfo.hsl}</div>
                        </div>
                      )}
                    </div>
                  </div>
                ) : selectedEntry.contentType === 'image' ? (
                  <div
                    className="relative flex min-h-0 flex-1 items-center justify-center overflow-hidden rounded-[9px] p-3"
                    style={{
                      border: '1px solid var(--border-subtle)',
                      backgroundImage:
                        'linear-gradient(45deg, rgba(128,128,128,0.12) 25%, transparent 25%), linear-gradient(-45deg, rgba(128,128,128,0.12) 25%, transparent 25%), linear-gradient(45deg, transparent 75%, rgba(128,128,128,0.12) 75%), linear-gradient(-45deg, transparent 75%, rgba(128,128,128,0.12) 75%)',
                      backgroundSize: '14px 14px',
                      backgroundPosition: '0 0, 0 7px, 7px -7px, -7px 0',
                      backgroundColor: 'var(--surface-card)',
                    }}
                  >
                    {selectedEntry.imageUrl && !previewImgBroken ? (
                      <img
                        src={selectedEntry.imageUrl}
                        alt="Clipboard image preview"
                        draggable={false}
                        onError={() => setPreviewImgBroken(true)}
                        className="max-h-full max-w-full rounded object-contain shadow-xs"
                      />
                    ) : (
                      <div
                        className="flex flex-col items-center gap-1.5 text-[12px]"
                        style={{ color: 'var(--text-muted)' }}
                      >
                        <ImageOff size={22} strokeWidth={1.7} />
                        <span>Image preview unavailable</span>
                      </div>
                    )}
                  </div>
                ) : (
                  <div
                    className="hydra-scroll min-h-0 flex-1 rounded-[9px] p-3 text-[12.5px] leading-relaxed whitespace-pre-wrap break-words"
                    style={{
                      background: 'var(--surface-card)',
                      border: '1px solid var(--border-subtle)',
                      color: 'var(--text-primary)',
                      fontFamily:
                        (selectedEntry.textContent ?? '').includes('\n')
                          ? 'var(--font-mono)'
                          : 'var(--font-sans)',
                      userSelect: 'text',
                    }}
                  >
                    {selectedEntry.textContent || '(Empty text entry)'}
                  </div>
                )}
              </div>

              {/* Bottom Metadata */}
              <div
                className="shrink-0 px-3 pt-2 pb-2.5 text-[11.5px]"
                style={{ borderTop: '1px solid var(--border-subtle)' }}
              >
                <div className="grid grid-cols-[72px_minmax(0,1fr)] gap-y-1">
                  <span style={{ color: 'var(--text-muted)' }}>Source</span>
                  <span
                    className="truncate font-medium"
                    style={{ color: 'var(--text-primary)' }}
                  >
                    {selectedEntry.sourceApp || 'Unknown application'}
                  </span>

                  <span style={{ color: 'var(--text-muted)' }}>Copied</span>
                  <span
                    className="truncate tabular-nums"
                    style={{ color: 'var(--text-secondary)' }}
                  >
                    {formatRelativeTime(selectedEntry.createdAt)} ·{' '}
                    {formatAbsoluteTime(selectedEntry.createdAt)}
                  </span>

                  <span style={{ color: 'var(--text-muted)' }}>Type</span>
                  <span
                    className="truncate capitalize"
                    style={{ color: 'var(--text-secondary)' }}
                  >
                    {selectedEntry.contentType}
                    {selectedEntry.pinned ? ' · Pinned' : ''}
                  </span>
                </div>
              </div>
            </>
          )}
        </div>
      </div>
    </div>
  );
}

export default ClipboardView;
