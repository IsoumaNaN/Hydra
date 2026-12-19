import { memo, useMemo, type MouseEvent } from 'react';
import { Pin } from 'lucide-react';
import type { SearchResultItem } from '../types/ipc';
import { IconRenderer } from './IconRenderer';

export interface ResultRowProps {
  item: SearchResultItem;
  selected: boolean;
  onActivate: (item: SearchResultItem) => void;
  onContextMenu?: (item: SearchResultItem, e: MouseEvent<HTMLDivElement>) => void;
  rowRef?: (el: HTMLDivElement | null) => void;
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
    const indexSet = new Set(matchIndices);
    const chars = Array.from(text);
    const result: Array<{ text: string; matched: boolean }> = [];

    let buffer = '';
    let currentMatched = indexSet.has(0);

    for (let i = 0; i < chars.length; i++) {
      const isMatched = indexSet.has(i);
      if (isMatched === currentMatched) {
        buffer += chars[i];
      } else {
        if (buffer) {
          result.push({ text: buffer, matched: currentMatched });
        }
        buffer = chars[i];
        currentMatched = isMatched;
      }
    }
    if (buffer) {
      result.push({ text: buffer, matched: currentMatched });
    }
    return result;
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

export const ResultRow = memo(function ResultRow({
  item,
  selected,
  onActivate,
  onContextMenu,
  rowRef,
}: ResultRowProps) {
  return (
    <div
      ref={rowRef}
      role="option"
      aria-selected={selected}
      data-selected={selected ? 'true' : 'false'}
      onClick={() => onActivate(item)}
      onContextMenu={(e) => {
        if (onContextMenu) {
          e.preventDefault();
          onContextMenu(item, e);
        }
      }}
      className="hydra-result-row group mx-2 flex items-center gap-2.5 rounded-[8px] px-2.5 py-1.5 cursor-pointer"
    >
      <IconRenderer icon={item.icon} size={26} />

      <div className="flex min-w-0 flex-1 items-baseline gap-2">
        <span
          className="truncate text-[13.5px] font-medium tracking-[-0.005em]"
          style={{ color: 'var(--text-primary)' }}
        >
          <HighlightedTitle text={item.title} matchIndices={item.matchIndices} />
        </span>

        {item.subtitle && (
          <span
            className="min-w-0 truncate text-[12px]"
            style={{ color: 'var(--text-secondary)' }}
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
            <Pin size={12} strokeWidth={2.1} />
          </span>
        )}

        {item.accessoryText && (
          <span
            className="max-w-[140px] truncate text-[11.5px] tabular-nums"
            style={{ color: 'var(--text-muted)' }}
          >
            {item.accessoryText}
          </span>
        )}

        {item.accessoryTag && (
          <span
            className="inline-flex items-center rounded-[5px] px-1.5 py-0.5 text-[10.5px] font-medium"
            style={{
              background: selected
                ? 'var(--accent-soft)'
                : 'var(--surface-input-pill)',
              color: selected ? 'var(--accent-strong)' : 'var(--text-secondary)',
              border: selected
                ? '1px solid var(--accent-border)'
                : '1px solid transparent',
            }}
          >
            {item.accessoryTag}
          </span>
        )}
      </div>
    </div>
  );
});
