import { ArrowRight, Calculator, Copy } from 'lucide-react';
import type { CalculatorResult } from '../types/ipc';

export interface CalculatorCardProps {
  result: CalculatorResult;
  selected?: boolean;
  onActivate: () => void;
  onSelect?: () => void;
}

export function CalculatorCard({
  result,
  selected = false,
  onActivate,
  onSelect,
}: CalculatorCardProps) {
  return (
    <div className="px-2.5 pt-2.5 pb-1">
      <div
        role="button"
        tabIndex={-1}
        onClick={onActivate}
        onMouseEnter={onSelect}
        className="group relative grid grid-cols-[minmax(0,1fr)_auto_minmax(0,1.25fr)] items-center gap-3 rounded-[10px] px-4 py-3.5 transition-colors cursor-pointer"
        style={{
          background: selected ? 'var(--surface-selected)' : 'var(--surface-card)',
          border: selected
            ? '1px solid var(--surface-selected-ring)'
            : '1px solid var(--border-subtle)',
        }}
      >
        {/* Left: Input expression */}
        <div className="flex min-w-0 flex-col gap-1">
          <div className="flex items-center gap-1.5">
            <span
              className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10px] font-semibold uppercase tracking-[0.06em]"
              style={{
                background: 'var(--accent-soft)',
                color: 'var(--accent-strong)',
              }}
            >
              <Calculator size={10} strokeWidth={2.2} />
              {result.formatLabel || 'Calculator'}
            </span>
          </div>

          <div
            className="truncate text-[14px] font-medium"
            style={{
              fontFamily: 'var(--font-mono)',
              color: 'var(--text-secondary)',
            }}
            title={result.expression}
          >
            {result.expression}
          </div>
        </div>

        {/* Center: Arrow */}
        <div
          className="flex h-7 w-7 shrink-0 items-center justify-center rounded-full"
          style={{
            background: 'var(--surface-input-pill)',
            color: 'var(--text-muted)',
          }}
        >
          <ArrowRight size={14} strokeWidth={2} />
        </div>

        {/* Right: Evaluated answer + optional swatch + copy badge */}
        <div className="flex min-w-0 items-center justify-between gap-3">
          <div className="flex min-w-0 items-center gap-2.5">
            {result.colorHex && (
              <span
                className="h-8 w-8 shrink-0 rounded-lg shadow-xs"
                style={{
                  backgroundColor: result.colorHex,
                  border: '1px solid var(--border-popover)',
                }}
                title={result.colorHex}
              />
            )}
            <div className="min-w-0">
              <div
                className="truncate text-[21px] font-semibold leading-tight tracking-[-0.02em] tabular-nums"
                style={{ color: 'var(--text-primary)' }}
                title={result.answer}
              >
                {result.answer}
              </div>
              {result.secondary && (
                <div
                  className="mt-0.5 truncate text-[11.5px]"
                  style={{
                    fontFamily: 'var(--font-mono)',
                    color: 'var(--text-secondary)',
                  }}
                  title={result.secondary}
                >
                  {result.secondary}
                </div>
              )}
            </div>
          </div>

          <div
            className="flex shrink-0 items-center gap-1 rounded-md px-2 py-1 text-[11px] font-medium transition-opacity"
            style={{
              background: 'var(--kbd-bg)',
              border: '1px solid var(--kbd-border)',
              color: 'var(--text-secondary)',
              opacity: selected ? 1 : 0.72,
            }}
          >
            <Copy size={11} strokeWidth={2} />
            <span>Copy</span>
          </div>
        </div>
      </div>
    </div>
  );
}
