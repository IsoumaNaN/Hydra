import { SearchHeader } from '../components/SearchHeader';
import { LucideIconByName } from '../components/IconRenderer';
import { SCOPE_META } from '../lib/keyboard';
import { useLauncherStore } from '../store/useLauncherStore';
import type { SearchScope } from '../types/ipc';

export interface ScopePlaceholderProps {
  scope: Exclude<SearchScope, 'root'>;
  description: string;
  hint?: string;
}

export function ScopePlaceholder({
  scope,
  description,
  hint = 'Press Esc or Backspace to return to Root Search.',
}: ScopePlaceholderProps) {
  const meta = SCOPE_META[scope];
  const popScope = useLauncherStore((s) => s.popScope);

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <SearchHeader scope={scope} />

      <div className="flex min-h-0 flex-1 flex-col items-center justify-center gap-3 px-8 text-center">
        <div
          className="flex h-12 w-12 items-center justify-center rounded-2xl"
          style={{
            background: 'var(--accent-soft)',
            border: '1px solid var(--accent-border)',
            color: 'var(--accent)',
          }}
        >
          <LucideIconByName name={meta.icon} size={22} strokeWidth={1.85} />
        </div>

        <div className="space-y-1">
          <h2
            className="m-0 text-[15px] font-semibold"
            style={{ color: 'var(--text-primary)' }}
          >
            {meta.label}
          </h2>
          <p
            className="m-0 max-w-[380px] text-[12.5px]"
            style={{ color: 'var(--text-secondary)' }}
          >
            {description}
          </p>
        </div>

        <p
          className="m-0 text-[11.5px]"
          style={{ color: 'var(--text-muted)' }}
        >
          {hint}
        </p>

        <button
          type="button"
          onClick={() => popScope()}
          className="mt-1 h-8 rounded-lg px-3.5 text-[12px] font-medium transition-colors"
          style={{
            background: 'var(--surface-input-pill)',
            border: '1px solid var(--border-subtle)',
            color: 'var(--text-primary)',
          }}
        >
          Back to Search
        </button>
      </div>
    </div>
  );
}
