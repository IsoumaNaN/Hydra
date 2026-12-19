import { Loader2 } from 'lucide-react';
import { formatShortcutKeys } from '../lib/keyboard';
import { useLauncherStore } from '../store/useLauncherStore';

function HydraMark() {
  return (
    <svg
      width="15"
      height="15"
      viewBox="0 0 24 24"
      fill="none"
      aria-hidden="true"
      className="shrink-0"
    >
      <defs>
        <linearGradient id="hydra-mark-grad" x1="2" y1="2" x2="22" y2="22" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#818cf8" />
          <stop offset="100%" stopColor="#22d3ee" />
        </linearGradient>
      </defs>
      <rect x="2" y="2" width="20" height="20" rx="6" fill="url(#hydra-mark-grad)" fillOpacity="0.18" stroke="url(#hydra-mark-grad)" strokeWidth="1.6" />
      <path
        d="M8 7.5V16.5M16 7.5V16.5M8 12H16"
        stroke="url(#hydra-mark-grad)"
        strokeWidth="2.1"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function FooterBar() {
  const currentScope = useLauncherStore((s) => s.currentScope);
  const query = useLauncherStore((s) => s.query);
  const items = useLauncherStore((s) => s.items);
  const calculator = useLauncherStore((s) => s.calculator);
  const elapsedMs = useLauncherStore((s) => s.elapsedMs);
  const selectedIndex = useLauncherStore((s) => s.selectedIndex);
  const indexStats = useLauncherStore((s) => s.indexStats);
  const actionsOpen = useLauncherStore((s) => s.actionsOpen);
  const viewActions = useLauncherStore((s) => s.viewActions);
  const toggleActions = useLauncherStore((s) => s.toggleActions);
  const executePrimarySelection = useLauncherStore((s) => s.executePrimarySelection);

  const selectedItem = selectedIndex >= 0 ? items[selectedIndex] : undefined;

  let primaryLabel = 'Open';
  let primaryShortcut = 'Enter';
  let hasPrimaryAction = false;
  let totalActions = 0;

  if (viewActions && viewActions.length > 0) {
    primaryLabel = viewActions[0].title;
    primaryShortcut = 'Enter';
    hasPrimaryAction = true;
    totalActions = viewActions.length;
  } else if (selectedIndex === -1 && calculator) {
    primaryLabel = 'Copy Result';
    primaryShortcut = 'Enter';
    hasPrimaryAction = true;
    totalActions = calculator.secondary ? 3 : 2;
  } else if (selectedItem && selectedItem.actions.length > 0) {
    primaryLabel = selectedItem.actions[0].title;
    primaryShortcut = 'Enter';
    hasPrimaryAction = true;
    totalActions = selectedItem.actions.length;
  }

  const primaryKeys = formatShortcutKeys(primaryShortcut);

  const statusText = (() => {
    if (indexStats.isIndexing) {
      return 'Indexing apps & files...';
    }
    if (currentScope === 'root') {
      if (query.trim().length > 0) {
        const count = items.length + (calculator && items[0]?.providerId !== 'calculator' ? 1 : 0);
        const unit = count === 1 ? 'result' : 'results';
        return elapsedMs > 0 ? `${count} ${unit} · ${elapsedMs}ms` : `${count} ${unit}`;
      }
      if (indexStats.appCount > 0 || indexStats.fileCount > 0) {
        return `${indexStats.appCount} apps · ${indexStats.fileCount.toLocaleString()} files`;
      }
      return `${items.length} commands`;
    }
    return 'Hydra';
  })();

  return (
    <footer
      className="flex shrink-0 items-center justify-between px-3.5 text-[12px]"
      style={{
        height: 'var(--footer-height)',
        background: 'var(--footer-bg)',
        borderTop: '1px solid var(--border-subtle)',
      }}
    >
      {/* Left: Brand emblem + indexing/status metadata */}
      <div className="flex min-w-0 items-center gap-2">
        {indexStats.isIndexing ? (
          <Loader2
            size={14}
            strokeWidth={2.2}
            className="hydra-spin shrink-0"
            style={{ color: 'var(--accent)' }}
          />
        ) : (
          <HydraMark />
        )}
        <span
          className="truncate text-[11.5px] font-medium tabular-nums"
          style={{ color: 'var(--text-muted)' }}
        >
          {statusText}
        </span>
      </div>

      {/* Right: Primary action & Actions Popover anchor trigger */}
      <div className="flex shrink-0 items-center gap-1.5">
        {hasPrimaryAction && (
          <button
            type="button"
            onClick={() => void executePrimarySelection()}
            className="flex h-7 items-center gap-1.5 rounded-md px-2 text-[12px] font-medium transition-colors hover:bg-[var(--surface-hover)]"
            style={{ color: 'var(--text-primary)' }}
          >
            <span className="max-w-[160px] truncate">{primaryLabel}</span>
            <span className="flex items-center gap-0.5">
              {primaryKeys.map((key, idx) => (
                <kbd key={idx} className="hydra-kbd">
                  {key}
                </kbd>
              ))}
            </span>
          </button>
        )}

        {hasPrimaryAction && totalActions > 0 && (
          <span
            aria-hidden="true"
            className="mx-0.5 h-3.5 w-px"
            style={{ background: 'var(--border-subtle)' }}
          />
        )}

        <button
          type="button"
          onClick={toggleActions}
          disabled={totalActions === 0}
          aria-expanded={actionsOpen}
          aria-haspopup="menu"
          className="hydra-actions-trigger flex h-7 items-center gap-1.5 rounded-md px-2 text-[12px] font-medium transition-colors disabled:opacity-45 disabled:cursor-default"
          style={{
            color: actionsOpen ? 'var(--accent-strong)' : 'var(--text-secondary)',
            background: actionsOpen ? 'var(--accent-soft)' : 'transparent',
          }}
        >
          <span>Actions</span>
          <span className="flex items-center gap-0.5">
            <kbd className="hydra-kbd">Ctrl</kbd>
            <kbd className="hydra-kbd">K</kbd>
          </span>
        </button>
      </div>
    </footer>
  );
}
