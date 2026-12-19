import { Fragment, useEffect, useRef, type MouseEvent } from 'react';
import { SearchX } from 'lucide-react';
import type { SearchResultItem } from '../types/ipc';
import { ResultRow } from './ResultRow';

export interface ResultListProps {
  items: SearchResultItem[];
  selectedIndex: number;
  query: string;
  isLoading?: boolean;
  hasCalculator?: boolean;
  hiddenIndex?: number;
  onActivateItem: (item: SearchResultItem, index: number) => void;
  onContextMenuItem?: (
    item: SearchResultItem,
    index: number,
    e: MouseEvent<HTMLDivElement>,
  ) => void;
  emptyTitle?: string;
  emptyHint?: string;
}

export function ResultList({
  items,
  selectedIndex,
  query,
  isLoading = false,
  hasCalculator = false,
  hiddenIndex,
  onActivateItem,
  onContextMenuItem,
  emptyTitle,
  emptyHint,
}: ResultListProps) {
  const rowRefs = useRef<Map<number, HTMLDivElement>>(new Map());

  useEffect(() => {
    if (selectedIndex < 0) return;
    const el = rowRefs.current.get(selectedIndex);
    if (el) {
      el.scrollIntoView({ block: 'nearest' });
    }
  }, [selectedIndex, items.length]);

  const visibleEntries = items
    .map((item, index) => ({ item, index }))
    .filter(({ index }) => index !== hiddenIndex);

  if (visibleEntries.length === 0) {
    if (hasCalculator || isLoading) {
      return null;
    }

    return (
      <div className="flex flex-1 flex-col items-center justify-center gap-2 px-6 py-12 text-center">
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
        <div
          className="text-[13.5px] font-medium"
          style={{ color: 'var(--text-primary)' }}
        >
          {emptyTitle ??
            (query.trim()
              ? `No results for "${query.trim()}"`
              : 'Start typing to search')}
        </div>
        <div
          className="max-w-[380px] text-[12px]"
          style={{ color: 'var(--text-muted)' }}
        >
          {emptyHint ??
            'Try launching an app, calculating math (250 * 1.08), or using prefixes like f, cb, w, port, or g.'}
        </div>
      </div>
    );
  }

  return (
    <div
      role="listbox"
      aria-label="Search results"
      className="flex flex-col pb-2"
    >
      {visibleEntries.map(({ item, index }, visiblePos) => {
        const prevCategory =
          visiblePos > 0 ? visibleEntries[visiblePos - 1].item.category : null;
        const showHeader = item.category && item.category !== prevCategory;

        return (
          <Fragment key={`${item.providerId}:${item.id}:${index}`}>
            {showHeader && (
              <div
                className="flex items-center justify-between px-4 pt-2.5 pb-1 text-[10.5px] font-semibold uppercase tracking-[0.07em]"
                style={{ color: 'var(--text-muted)' }}
              >
                <span>{item.category}</span>
              </div>
            )}
            <ResultRow
              item={item}
              selected={index === selectedIndex}
              rowRef={(el) => {
                if (el) {
                  rowRefs.current.set(index, el);
                } else {
                  rowRefs.current.delete(index);
                }
              }}
              onActivate={(activated) => onActivateItem(activated, index)}
              onContextMenu={
                onContextMenuItem
                  ? (ctxItem, e) => onContextMenuItem(ctxItem, index, e)
                  : undefined
              }
            />
          </Fragment>
        );
      })}
    </div>
  );
}
