import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  Copy,
  File,
  FileCode2,
  Folder,
  FolderOpen,
  ImageOff,
  Loader2,
  Pin,
  SearchX,
} from 'lucide-react';
import { IconRenderer } from '../components/IconRenderer';
import { SearchHeader } from '../components/SearchHeader';
import { formatRelativeTime, matchesShortcut } from '../lib/keyboard';
import { getFilePreviewCommand, searchCommand } from '../lib/tauri';
import { useLauncherStore } from '../store/useLauncherStore';
import type {
  ActionDescriptor,
  FilePreview,
  SearchResultItem,
} from '../types/ipc';

type FileCategoryFilter = 'all' | 'folders' | 'docs' | 'code' | 'images';

const FILTER_OPTIONS: Array<{ id: FileCategoryFilter; label: string }> = [
  { id: 'all', label: 'All' },
  { id: 'folders', label: 'Folders' },
  { id: 'docs', label: 'Docs' },
  { id: 'code', label: 'Code' },
  { id: 'images', label: 'Images' },
];

const DOC_EXTENSIONS = new Set([
  'pdf',
  'doc',
  'docx',
  'txt',
  'md',
  'markdown',
  'rtf',
  'odt',
  'xls',
  'xlsx',
  'csv',
  'ppt',
  'pptx',
  'epub',
  'tex',
  'log',
]);

const CODE_EXTENSIONS = new Set([
  'ts',
  'tsx',
  'js',
  'jsx',
  'mjs',
  'cjs',
  'rs',
  'py',
  'go',
  'java',
  'kt',
  'kts',
  'c',
  'h',
  'cpp',
  'hpp',
  'cc',
  'cs',
  'rb',
  'php',
  'swift',
  'sh',
  'bash',
  'zsh',
  'ps1',
  'bat',
  'cmd',
  'sql',
  'html',
  'htm',
  'css',
  'scss',
  'less',
  'json',
  'jsonc',
  'yaml',
  'yml',
  'toml',
  'xml',
  'ini',
  'env',
  'vue',
  'svelte',
  'zig',
  'lua',
  'dart',
  'lock',
  'gradle',
  'makefile',
  'dockerfile',
]);

const IMAGE_EXTENSIONS = new Set([
  'png',
  'jpg',
  'jpeg',
  'gif',
  'webp',
  'bmp',
  'svg',
  'ico',
  'avif',
  'tif',
  'tiff',
  'heic',
  'psd',
]);

function extractFilePath(item: SearchResultItem): string {
  for (const action of item.actions) {
    if (typeof action.payload === 'string' && action.payload.length > 0) {
      return action.payload;
    }
    if (
      action.payload &&
      typeof action.payload === 'object' &&
      'path' in action.payload &&
      typeof (action.payload as { path?: unknown }).path === 'string'
    ) {
      return (action.payload as { path: string }).path;
    }
  }

  const strippedId = item.id.startsWith('file:') ? item.id.slice(5) : item.id;
  if (/^[a-zA-Z]:[\\/]|^\\\\|^\//.test(strippedId)) {
    return strippedId;
  }

  if (item.subtitle) {
    const subLower = item.subtitle.toLowerCase();
    const titleLower = item.title.toLowerCase();
    if (subLower.endsWith(titleLower)) {
      return item.subtitle;
    }
    const sep = item.subtitle.includes('\\') ? '\\' : '/';
    return `${item.subtitle.replace(/[\\/]+$/, '')}${sep}${item.title}`;
  }

  return item.title;
}

function getFileExtension(name: string): string {
  const lower = name.toLowerCase();
  if (lower === 'dockerfile' || lower === 'makefile') {
    return lower;
  }
  const dotIdx = lower.lastIndexOf('.');
  if (dotIdx <= 0 || dotIdx === lower.length - 1) return '';
  return lower.slice(dotIdx + 1);
}

function isFolderItem(item: SearchResultItem): boolean {
  if (item.icon.kind === 'lucide' && item.icon.value.toLowerCase().includes('folder')) {
    return true;
  }
  const tag = item.accessoryTag?.toLowerCase() ?? '';
  if (tag === 'folder' || tag === 'dir' || tag === 'directory') {
    return true;
  }
  return item.category.toLowerCase().includes('folder');
}

function matchesCategoryFilter(
  item: SearchResultItem,
  filter: FileCategoryFilter,
): boolean {
  if (filter === 'all') return true;
  const folder = isFolderItem(item);
  if (filter === 'folders') return folder;
  if (folder) return false;

  const ext = getFileExtension(item.title);
  if (filter === 'docs') return DOC_EXTENSIONS.has(ext);
  if (filter === 'code') return CODE_EXTENSIONS.has(ext);
  if (filter === 'images') return IMAGE_EXTENSIONS.has(ext);
  return true;
}

function formatBytes(bytes: number): string {
  if (bytes === 0) return '0 B';
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  const i = Math.min(
    units.length - 1,
    Math.floor(Math.log(bytes) / Math.log(1024)),
  );
  const value = bytes / Math.pow(1024, i);
  return `${value >= 100 || i === 0 ? Math.round(value) : value.toFixed(1)} ${units[i]}`;
}

function formatAbsoluteTimestamp(unixSecondsOrMs: number): string {
  if (!unixSecondsOrMs) return '—';
  const ms =
    unixSecondsOrMs < 1_000_000_000_000
      ? unixSecondsOrMs * 1000
      : unixSecondsOrMs;
  const dt = new Date(ms);
  return `${dt.toLocaleDateString()} ${dt.toLocaleTimeString([], {
    hour: '2-digit',
    minute: '2-digit',
  })}`;
}

function HighlightedFilename({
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
    let matched = set.has(0);
    for (let i = 0; i < chars.length; i++) {
      const m = set.has(i);
      if (m === matched) {
        buf += chars[i];
      } else {
        if (buf) out.push({ text: buf, matched });
        buf = chars[i];
        matched = m;
      }
    }
    if (buf) out.push({ text: buf, matched });
    return out;
  }, [text, matchIndices]);

  if (segments.length === 1 && !segments[0].matched) {
    return <>{text}</>;
  }

  return (
    <>
      {segments.map((seg, i) =>
        seg.matched ? (
          <mark key={i} className="hydra-match">
            {seg.text}
          </mark>
        ) : (
          <span key={i}>{seg.text}</span>
        ),
      )}
    </>
  );
}

export function FileSearchView() {
  const [query, setQuery] = useState('');
  const [filter, setFilter] = useState<FileCategoryFilter>('all');
  const [rawItems, setRawItems] = useState<SearchResultItem[]>([]);
  const [isSearching, setIsSearching] = useState(false);
  const [selectedIndex, setSelectedIndex] = useState(0);

  const [preview, setPreview] = useState<FilePreview | null>(null);
  const [previewLoading, setPreviewLoading] = useState(false);
  const [previewError, setPreviewError] = useState<string | null>(null);
  const [imageBroken, setImageBroken] = useState(false);

  const searchSeqRef = useRef(0);
  const previewSeqRef = useRef(0);
  const prevQueryRef = useRef<string | null>(null);
  const rowRefs = useRef<Map<number, HTMLDivElement>>(new Map());

  const executeItemAction = useLauncherStore((s) => s.executeItemAction);
  const setViewActions = useLauncherStore((s) => s.setViewActions);
  const setActionsOpen = useLauncherStore((s) => s.setActionsOpen);
  const showToast = useLauncherStore((s) => s.showToast);
  const refreshCounter = useLauncherStore((s) => s.refreshCounter);

  const fetchFiles = useCallback(
    async (preserveSelection: boolean) => {
      const seq = ++searchSeqRef.current;
      setIsSearching(true);
      try {
        const res = await searchCommand({ query, scope: 'files', limit: 100 });
        if (seq !== searchSeqRef.current) return;
        setRawItems(res.items);
        if (!preserveSelection) {
          setSelectedIndex(0);
        }
      } catch (err) {
        if (seq !== searchSeqRef.current) return;
        const msg = err instanceof Error ? err.message : String(err);
        showToast(`File search failed: ${msg}`, 'error');
      } finally {
        if (seq === searchSeqRef.current) {
          setIsSearching(false);
        }
      }
    },
    [query, showToast],
  );

  // Fetch files on query change (reset selection) or refresh outcome (preserve selection)
  useEffect(() => {
    const queryChanged = prevQueryRef.current !== query;
    prevQueryRef.current = query;
    void fetchFiles(!queryChanged);
  }, [fetchFiles, query, refreshCounter]);

  const filteredItems = useMemo(
    () => rawItems.filter((item) => matchesCategoryFilter(item, filter)),
    [rawItems, filter],
  );

  // Clamp selection when filter narrows list
  useEffect(() => {
    if (filteredItems.length === 0) {
      setSelectedIndex(0);
    } else if (selectedIndex >= filteredItems.length) {
      setSelectedIndex(filteredItems.length - 1);
    }
  }, [filteredItems.length, selectedIndex]);

  const selectedItem = filteredItems[selectedIndex] ?? null;
  const selectedPath = useMemo(
    () => (selectedItem ? extractFilePath(selectedItem) : null),
    [selectedItem],
  );

  // Scroll selected item into view
  useEffect(() => {
    const el = rowRefs.current.get(selectedIndex);
    el?.scrollIntoView({ block: 'nearest' });
  }, [selectedIndex, filteredItems.length]);

  // Debounced live file preview (~80ms) with stale request cancellation
  useEffect(() => {
    if (!selectedPath) {
      setPreview(null);
      setPreviewError(null);
      setPreviewLoading(false);
      return;
    }

    const seq = ++previewSeqRef.current;
    setPreviewLoading(true);
    setPreviewError(null);
    setImageBroken(false);

    const timer = setTimeout(() => {
      void getFilePreviewCommand(selectedPath)
        .then((data) => {
          if (seq !== previewSeqRef.current) return;
          setPreview(data);
          setPreviewLoading(false);
        })
        .catch((err) => {
          if (seq !== previewSeqRef.current) return;
          setPreview(null);
          setPreviewError(err instanceof Error ? err.message : String(err));
          setPreviewLoading(false);
        });
    }, 80);

    return () => {
      clearTimeout(timer);
    };
  }, [selectedPath]);

  const runAction = useCallback(
    async (item: SearchResultItem, action?: ActionDescriptor) => {
      await executeItemAction(item, action ?? item.actions[0]);
    },
    [executeItemAction],
  );

  // Register selected file's actions with FooterBar + ActionsPopover (Ctrl+K)
  useEffect(() => {
    if (!selectedItem || selectedItem.actions.length === 0) {
      setViewActions(null, null);
      return;
    }
    setViewActions(selectedItem.actions, async (action) => {
      await runAction(selectedItem, action);
    });
  }, [selectedItem, setViewActions, runAction]);

  // Cleanup view actions on unmount
  useEffect(() => {
    return () => {
      useLauncherStore.getState().setViewActions(null, null);
    };
  }, []);

  // Keyboard navigation
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const store = useLauncherStore.getState();
      if (store.confirmState !== null || store.actionsOpen) return;

      if (
        e.key === 'ArrowDown' ||
        (e.ctrlKey && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'n')
      ) {
        e.preventDefault();
        if (filteredItems.length > 0) {
          setSelectedIndex((idx) => (idx + 1) % filteredItems.length);
        }
        return;
      }

      if (e.key === 'ArrowUp') {
        e.preventDefault();
        if (filteredItems.length > 0) {
          setSelectedIndex(
            (idx) => (idx - 1 + filteredItems.length) % filteredItems.length,
          );
        }
        return;
      }

      if (e.ctrlKey && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'p') {
        const claimed = selectedItem?.actions.find((action) =>
          matchesShortcut(e, action.shortcut),
        );
        e.preventDefault();
        if (selectedItem && claimed) {
          void runAction(selectedItem, claimed);
        } else if (filteredItems.length > 0) {
          setSelectedIndex(
            (idx) => (idx - 1 + filteredItems.length) % filteredItems.length,
          );
        }
        return;
      }

      if (e.key === 'Enter' && selectedItem) {
        if (e.ctrlKey && !e.altKey && !e.shiftKey) {
          e.preventDefault();
          const claimed = selectedItem.actions.find((action) =>
            matchesShortcut(e, action.shortcut),
          );
          void runAction(
            selectedItem,
            claimed ?? selectedItem.actions[1] ?? selectedItem.actions[0],
          );
          return;
        }
        if (!e.ctrlKey && !e.altKey && !e.shiftKey) {
          e.preventDefault();
          void runAction(selectedItem, selectedItem.actions[0]);
          return;
        }
      }

      if (selectedItem && selectedItem.actions.length > 0) {
        for (const action of selectedItem.actions) {
          if (
            action.shortcut &&
            action.shortcut.toLowerCase() !== 'enter' &&
            matchesShortcut(e, action.shortcut)
          ) {
            e.preventDefault();
            void runAction(selectedItem, action);
            return;
          }
        }
      }
    };

    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [filteredItems, selectedItem, runAction]);

  const handleCopyPath = async (pathToCopy: string) => {
    try {
      await navigator.clipboard.writeText(pathToCopy);
      showToast('Copied full path to clipboard', 'success');
    } catch {
      showToast('Unable to copy path', 'error');
    }
  };

  const filterPills = (
    <div
      role="tablist"
      aria-label="Filter files by type"
      className="flex items-center gap-0.5 rounded-lg p-0.5"
      style={{
        background: 'var(--surface-input-pill)',
        border: '1px solid var(--border-subtle)',
      }}
    >
      {FILTER_OPTIONS.map((opt) => {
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

  const previewLines = useMemo(() => {
    if (!preview?.textSnippet) return [];
    return preview.textSnippet.replace(/\r\n/g, '\n').split('\n');
  }, [preview?.textSnippet]);

  const fileTypeLabel = useMemo(() => {
    if (!preview) return '—';
    if (preview.isDir) return 'Folder';
    if (preview.extension) {
      return `${preview.extension.toUpperCase()} File`;
    }
    return 'File';
  }, [preview]);

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <SearchHeader
        scope="files"
        value={query}
        onChange={setQuery}
        loading={isSearching}
        rightSlot={filterPills}
      />

      <div className="grid min-h-0 flex-1 grid-cols-[52%_48%]">
        {/* Left Pane: File Results List */}
        <div
          className="hydra-scroll flex min-h-0 flex-col py-1.5"
          style={{ borderRight: '1px solid var(--border-subtle)' }}
        >
          {filteredItems.length === 0 ? (
            <div className="flex flex-1 flex-col items-center justify-center gap-2 px-5 text-center">
              <div
                className="flex h-10 w-10 items-center justify-center rounded-xl"
                style={{
                  background: 'var(--surface-card)',
                  border: '1px solid var(--border-subtle)',
                  color: 'var(--text-muted)',
                }}
              >
                {isSearching ? (
                  <Loader2 size={18} className="hydra-spin" />
                ) : (
                  <SearchX size={18} strokeWidth={1.8} />
                )}
              </div>
              <div
                className="text-[13px] font-medium"
                style={{ color: 'var(--text-primary)' }}
              >
                {isSearching
                  ? 'Searching files...'
                  : query.trim()
                    ? `No ${filter === 'all' ? 'files' : filter} match "${query.trim()}"`
                    : 'No indexed files found'}
              </div>
              <div
                className="max-w-[260px] text-[11.5px]"
                style={{ color: 'var(--text-muted)' }}
              >
                {query.trim()
                  ? 'Try broadening your search or switching to the All filter.'
                  : 'Add folders or trigger a reindex in Hydra Settings (Ctrl+,).'}
              </div>
            </div>
          ) : (
            <div role="listbox" aria-label="File results" className="flex flex-col gap-0.5">
              {filteredItems.map((item, idx) => {
                const isSelected = idx === selectedIndex;
                const ext = isFolderItem(item)
                  ? 'DIR'
                  : getFileExtension(item.title).toUpperCase();

                return (
                  <div
                    key={`${item.id}-${idx}`}
                    ref={(el) => {
                      if (el) rowRefs.current.set(idx, el);
                      else rowRefs.current.delete(idx);
                    }}
                    role="option"
                    aria-selected={isSelected}
                    data-selected={isSelected ? 'true' : 'false'}
                    onClick={() => {
                      setSelectedIndex(idx);
                    }}
                    onDoubleClick={() => {
                      setSelectedIndex(idx);
                      void runAction(item, item.actions[0]);
                    }}
                    onContextMenu={(e) => {
                      e.preventDefault();
                      setSelectedIndex(idx);
                      setActionsOpen(true);
                    }}
                    className="hydra-result-row mx-2 flex items-center gap-2.5 rounded-[8px] px-2 py-1.5 cursor-pointer"
                  >
                    <IconRenderer icon={item.icon} size={24} />

                    <div className="flex min-w-0 flex-1 flex-col">
                      <span
                        className="truncate text-[13px] font-medium leading-tight"
                        style={{ color: 'var(--text-primary)' }}
                      >
                        <HighlightedFilename
                          text={item.title}
                          matchIndices={item.matchIndices}
                        />
                      </span>
                      {item.subtitle && (
                        <span
                          className="mt-0.5 truncate text-[11px] leading-tight"
                          style={{ color: 'var(--text-muted)' }}
                          title={item.subtitle}
                        >
                          {item.subtitle}
                        </span>
                      )}
                    </div>

                    <div className="flex shrink-0 items-center gap-1.5">
                      {item.pinned && (
                        <span
                          title="Pinned"
                          className="flex items-center"
                          style={{ color: 'var(--accent)' }}
                        >
                          <Pin size={12} strokeWidth={2.2} />
                        </span>
                      )}

                      {ext && (
                        <span
                          className="shrink-0 rounded px-1.5 py-0.5 text-[10px] font-semibold tracking-wide"
                          style={{
                            background: isSelected
                              ? 'var(--accent-soft)'
                              : 'var(--surface-input-pill)',
                            color: isSelected
                              ? 'var(--accent-strong)'
                              : 'var(--text-muted)',
                          }}
                        >
                          {ext}
                        </span>
                      )}
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        {/* Right Pane: Live Preview + Metadata */}
        <div className="flex min-h-0 flex-col">
          {!selectedItem ? (
            <div
              className="flex flex-1 flex-col items-center justify-center gap-2 px-6 text-center"
              style={{ color: 'var(--text-muted)' }}
            >
              <File size={24} strokeWidth={1.6} className="opacity-60" />
              <span className="text-[12.5px]">Select a file to preview</span>
            </div>
          ) : (
            <>
              {/* Preview content body */}
              <div className="flex min-h-0 flex-1 flex-col overflow-hidden p-3 pb-2">
                {previewLoading ? (
                  <div
                    className="flex flex-1 items-center justify-center gap-2 text-[12px]"
                    style={{ color: 'var(--text-muted)' }}
                  >
                    <Loader2 size={15} className="hydra-spin" />
                    <span>Loading preview...</span>
                  </div>
                ) : previewError ? (
                  <div
                    className="flex flex-1 flex-col items-center justify-center gap-2 rounded-lg p-4 text-center"
                    style={{
                      background: 'var(--surface-card)',
                      border: '1px solid var(--border-subtle)',
                    }}
                  >
                    <File
                      size={22}
                      strokeWidth={1.7}
                      style={{ color: 'var(--text-muted)' }}
                    />
                    <span
                      className="text-[12px] font-medium"
                      style={{ color: 'var(--text-secondary)' }}
                    >
                      Preview unavailable
                    </span>
                    <span
                      className="max-w-[260px] text-[11px]"
                      style={{ color: 'var(--text-muted)' }}
                    >
                      {previewError}
                    </span>
                  </div>
                ) : preview?.previewKind === 'text' ? (
                  <div
                    className="flex min-h-0 flex-1 flex-col overflow-hidden rounded-[9px]"
                    style={{
                      background: 'var(--surface-card)',
                      border: '1px solid var(--border-subtle)',
                    }}
                  >
                    <div
                      className="flex shrink-0 items-center justify-between px-2.5 py-1.5 text-[10.5px] font-medium"
                      style={{
                        borderBottom: '1px solid var(--border-subtle)',
                        color: 'var(--text-muted)',
                      }}
                    >
                      <span className="flex items-center gap-1.5">
                        <FileCode2 size={12} strokeWidth={2} />
                        <span>{preview.name}</span>
                      </span>
                      {preview.sizeBytes > 8192 && (
                        <span
                          className="rounded px-1.5 py-0.5 text-[10px]"
                          style={{
                            background: 'var(--accent-soft)',
                            color: 'var(--accent-strong)',
                          }}
                        >
                          First 8 KB
                        </span>
                      )}
                    </div>

                    <div
                      className="hydra-scroll min-h-0 flex-1 overflow-x-auto p-2 text-[11.5px] leading-[1.55]"
                      style={{
                        fontFamily: 'var(--font-mono)',
                        color: 'var(--text-primary)',
                        userSelect: 'text',
                      }}
                    >
                      {previewLines.length === 0 ? (
                        <span style={{ color: 'var(--text-muted)' }}>
                          (Empty file)
                        </span>
                      ) : (
                        previewLines.map((line, i) => (
                          <div key={i} className="flex gap-2.5">
                            <span
                              className="w-6 shrink-0 select-none text-right tabular-nums"
                              style={{ color: 'var(--text-muted)', opacity: 0.65 }}
                            >
                              {i + 1}
                            </span>
                            <span className="whitespace-pre-wrap break-all">
                              {line || ' '}
                            </span>
                          </div>
                        ))
                      )}
                    </div>
                  </div>
                ) : preview?.previewKind === 'image' ? (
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
                    {preview.imageUrl && !imageBroken ? (
                      <img
                        src={preview.imageUrl}
                        alt={preview.name}
                        draggable={false}
                        onError={() => setImageBroken(true)}
                        className="max-h-full max-w-full rounded object-contain shadow-xs"
                      />
                    ) : (
                      <div
                        className="flex flex-col items-center gap-1.5 text-[12px]"
                        style={{ color: 'var(--text-muted)' }}
                      >
                        <ImageOff size={22} strokeWidth={1.7} />
                        <span>Could not render image</span>
                      </div>
                    )}
                  </div>
                ) : preview?.previewKind === 'directory' ? (
                  <div
                    className="flex min-h-0 flex-1 flex-col items-center justify-center gap-2.5 rounded-[9px] p-5 text-center"
                    style={{
                      background: 'var(--surface-card)',
                      border: '1px solid var(--border-subtle)',
                    }}
                  >
                    <div
                      className="flex h-12 w-12 items-center justify-center rounded-2xl"
                      style={{
                        background: 'var(--accent-soft)',
                        border: '1px solid var(--accent-border)',
                        color: 'var(--accent)',
                      }}
                    >
                      <FolderOpen size={24} strokeWidth={1.8} />
                    </div>
                    <div
                      className="max-w-full truncate text-[13.5px] font-semibold"
                      style={{ color: 'var(--text-primary)' }}
                    >
                      {preview.name}
                    </div>
                    <div
                      className="rounded-full px-2.5 py-0.5 text-[11.5px] font-medium tabular-nums"
                      style={{
                        background: 'var(--surface-input-pill)',
                        color: 'var(--text-secondary)',
                      }}
                    >
                      {preview.childCount !== undefined
                        ? `${preview.childCount}${preview.childCount >= 1000 ? '+' : ''} items`
                        : 'Directory'}
                    </div>
                  </div>
                ) : (
                  <div
                    className="flex min-h-0 flex-1 flex-col items-center justify-center gap-2 rounded-[9px] p-5 text-center"
                    style={{
                      background: 'var(--surface-card)',
                      border: '1px solid var(--border-subtle)',
                    }}
                  >
                    <div
                      className="flex h-11 w-11 items-center justify-center rounded-2xl"
                      style={{
                        background: 'var(--surface-input-pill)',
                        color: 'var(--text-secondary)',
                      }}
                    >
                      {selectedItem && isFolderItem(selectedItem) ? (
                        <Folder size={22} strokeWidth={1.8} />
                      ) : (
                        <File size={22} strokeWidth={1.8} />
                      )}
                    </div>
                    <div
                      className="max-w-full truncate text-[13px] font-semibold"
                      style={{ color: 'var(--text-primary)' }}
                    >
                      {preview?.name ?? selectedItem.title}
                    </div>
                    <div
                      className="text-[11.5px]"
                      style={{ color: 'var(--text-muted)' }}
                    >
                      Binary file — press Enter to open with default app
                    </div>
                  </div>
                )}
              </div>

              {/* Bottom Metadata Table */}
              <div
                className="shrink-0 px-3 pt-2 pb-2.5 text-[11.5px]"
                style={{ borderTop: '1px solid var(--border-subtle)' }}
              >
                <div className="grid grid-cols-[68px_minmax(0,1fr)] gap-y-1">
                  <span style={{ color: 'var(--text-muted)' }}>Type</span>
                  <span
                    className="truncate font-medium"
                    style={{ color: 'var(--text-primary)' }}
                  >
                    {fileTypeLabel}
                  </span>

                  <span style={{ color: 'var(--text-muted)' }}>Size</span>
                  <span
                    className="truncate tabular-nums"
                    style={{ color: 'var(--text-secondary)' }}
                  >
                    {preview
                      ? preview.isDir
                        ? preview.childCount !== undefined
                          ? `${preview.childCount} items`
                          : '—'
                        : formatBytes(preview.sizeBytes)
                      : '—'}
                  </span>

                  <span style={{ color: 'var(--text-muted)' }}>Modified</span>
                  <span
                    className="truncate tabular-nums"
                    style={{ color: 'var(--text-secondary)' }}
                    title={
                      preview ? formatAbsoluteTimestamp(preview.modifiedAt) : undefined
                    }
                  >
                    {preview && preview.modifiedAt > 0
                      ? `${formatRelativeTime(preview.modifiedAt)} · ${formatAbsoluteTimestamp(preview.modifiedAt)}`
                      : '—'}
                  </span>

                  <span style={{ color: 'var(--text-muted)' }}>Path</span>
                  <button
                    type="button"
                    onClick={() => {
                      const path = preview?.path ?? selectedPath;
                      if (path) void handleCopyPath(path);
                    }}
                    title="Click to copy full path"
                    className="group flex min-w-0 items-center gap-1 border-0 bg-transparent p-0 text-left"
                    style={{
                      fontFamily: 'var(--font-mono)',
                      fontSize: '11px',
                      color: 'var(--text-secondary)',
                    }}
                  >
                    <span className="truncate group-hover:underline">
                      {preview?.path ?? selectedPath ?? '—'}
                    </span>
                    <Copy
                      size={11}
                      className="shrink-0 opacity-0 transition-opacity group-hover:opacity-80"
                    />
                  </button>
                </div>
              </div>
            </>
          )}
        </div>
      </div>
    </div>
  );
}

export default FileSearchView;
