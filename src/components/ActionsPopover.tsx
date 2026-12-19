import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from 'react';
import { Search } from 'lucide-react';
import { formatShortcutKeys } from '../lib/keyboard';
import { useLauncherStore } from '../store/useLauncherStore';
import type { ActionDescriptor } from '../types/ipc';
import { LucideIconByName } from './IconRenderer';

interface PopoverActionEntry {
  action: ActionDescriptor;
  run: () => Promise<void> | void;
}

export function ActionsPopover() {
  const popoverRef = useRef<HTMLDivElement>(null);
  const filterInputRef = useRef<HTMLInputElement>(null);
  const optionRefs = useRef<Map<number, HTMLButtonElement>>(new Map());

  const [filterText, setFilterText] = useState('');
  const [activeIdx, setActiveIdx] = useState(0);

  const actionsOpen = useLauncherStore((s) => s.actionsOpen);
  const setActionsOpen = useLauncherStore((s) => s.setActionsOpen);
  const items = useLauncherStore((s) => s.items);
  const calculator = useLauncherStore((s) => s.calculator);
  const selectedIndex = useLauncherStore((s) => s.selectedIndex);
  const viewActions = useLauncherStore((s) => s.viewActions);
  const viewActionHandler = useLauncherStore((s) => s.viewActionHandler);
  const executeItemAction = useLauncherStore((s) => s.executeItemAction);
  const copyCalculatorAnswer = useLauncherStore((s) => s.copyCalculatorAnswer);
  const showToast = useLauncherStore((s) => s.showToast);

  const entries = useMemo<PopoverActionEntry[]>(() => {
    if (viewActions && viewActions.length > 0 && viewActionHandler) {
      return viewActions.map((action) => ({
        action,
        run: () => viewActionHandler(action),
      }));
    }

    if (selectedIndex === -1 && calculator) {
      const calcEntries: PopoverActionEntry[] = [
        {
          action: {
            id: 'copy-answer',
            title: 'Copy Result',
            shortcut: 'Enter',
            icon: 'copy',
          },
          run: () => copyCalculatorAnswer(),
        },
      ];
      if (calculator.secondary) {
        const secondaryVal = calculator.secondary;
        calcEntries.push({
          action: {
            id: 'copy-secondary',
            title: 'Copy Alternate Format',
            shortcut: 'Ctrl+Enter',
            icon: 'clipboard',
          },
          run: async () => {
            try {
              await navigator.clipboard.writeText(secondaryVal);
              showToast(`Copied "${secondaryVal}"`, 'success');
            } catch {
              showToast('Clipboard write unavailable', 'error');
            }
          },
        });
      }
      calcEntries.push({
        action: {
          id: 'copy-expression',
          title: 'Copy Expression',
          icon: 'calculator',
        },
        run: async () => {
          try {
            await navigator.clipboard.writeText(
              `${calculator.expression} = ${calculator.answer}`,
            );
            showToast('Copied expression & result', 'success');
          } catch {
            showToast('Clipboard write unavailable', 'error');
          }
        },
      });
      return calcEntries;
    }

    const item = selectedIndex >= 0 ? items[selectedIndex] : undefined;
    if (!item) return [];

    return item.actions.map((action) => ({
      action,
      run: () => executeItemAction(item, action),
    }));
  }, [
    viewActions,
    viewActionHandler,
    selectedIndex,
    calculator,
    items,
    copyCalculatorAnswer,
    executeItemAction,
    showToast,
  ]);

  const filtered = useMemo(() => {
    const q = filterText.trim().toLowerCase();
    if (!q) return entries;
    return entries.filter((entry) =>
      entry.action.title.toLowerCase().includes(q),
    );
  }, [entries, filterText]);

  // Sync store state with native Popover API
  useEffect(() => {
    const el = popoverRef.current;
    if (!el) return;

    const isOpen = el.matches(':popover-open');
    if (actionsOpen && entries.length > 0) {
      setFilterText('');
      setActiveIdx(0);
      if (!isOpen) {
        try {
          el.showPopover();
        } catch {
          // Ignore if already open or detached
        }
      }
      requestAnimationFrame(() => {
        filterInputRef.current?.focus();
      });
    } else if (!actionsOpen && isOpen) {
      try {
        el.hidePopover();
      } catch {
        // Ignore if already closed
      }
    }
  }, [actionsOpen, entries.length]);

  // Listen to native Popover light-dismiss toggle events
  useEffect(() => {
    const el = popoverRef.current;
    if (!el) return;

    const handleToggle = (event: Event) => {
      const toggleEvent = event as ToggleEvent;
      if (toggleEvent.newState === 'closed') {
        if (useLauncherStore.getState().actionsOpen) {
          setActionsOpen(false);
        }
      }
    };

    el.addEventListener('toggle', handleToggle);
    return () => el.removeEventListener('toggle', handleToggle);
  }, [setActionsOpen]);

  // Clamp activeIdx when filter changes
  useEffect(() => {
    if (activeIdx >= filtered.length) {
      setActiveIdx(Math.max(0, filtered.length - 1));
    }
  }, [filtered.length, activeIdx]);

  // Scroll selected action into view
  useEffect(() => {
    const el = optionRefs.current.get(activeIdx);
    el?.scrollIntoView({ block: 'nearest' });
  }, [activeIdx]);

  const triggerEntry = (entry?: PopoverActionEntry) => {
    if (!entry) return;
    setActionsOpen(false);
    void entry.run();
  };

  const handleKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      setActionsOpen(false);
      return;
    }

    if (e.ctrlKey && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      e.stopPropagation();
      setActionsOpen(false);
      return;
    }

    if (e.key === 'ArrowDown' || (e.ctrlKey && e.key.toLowerCase() === 'n')) {
      e.preventDefault();
      e.stopPropagation();
      if (filtered.length > 0) {
        setActiveIdx((idx) => (idx + 1) % filtered.length);
      }
      return;
    }

    if (e.key === 'ArrowUp' || (e.ctrlKey && e.key.toLowerCase() === 'p')) {
      e.preventDefault();
      e.stopPropagation();
      if (filtered.length > 0) {
        setActiveIdx((idx) => (idx - 1 + filtered.length) % filtered.length);
      }
      return;
    }

    if (e.key === 'Enter') {
      e.preventDefault();
      e.stopPropagation();
      triggerEntry(filtered[activeIdx]);
    }
  };

  return (
    <div
      ref={popoverRef}
      popover="auto"
      onKeyDown={handleKeyDown}
      aria-label="Actions menu"
      className="hydra-actions-popover"
    >
      {/* Actions list */}
      <div
        role="menu"
        className="hydra-scroll flex max-h-[246px] flex-col gap-0.5 p-1.5"
      >
        {filtered.length === 0 ? (
          <div
            className="px-2.5 py-5 text-center text-[12px]"
            style={{ color: 'var(--text-muted)' }}
          >
            No matching actions
          </div>
        ) : (
          filtered.map((entry, idx) => {
            const isSelected = idx === activeIdx;
            const isDestructive = Boolean(entry.action.destructive);
            const keys = formatShortcutKeys(entry.action.shortcut);

            return (
              <button
                key={`${entry.action.id}-${idx}`}
                ref={(el) => {
                  if (el) optionRefs.current.set(idx, el);
                  else optionRefs.current.delete(idx);
                }}
                type="button"
                role="menuitem"
                onMouseEnter={() => setActiveIdx(idx)}
                onClick={() => triggerEntry(entry)}
                className="flex w-full items-center justify-between gap-2 rounded-[7px] px-2.5 py-1.5 text-left text-[12.5px] font-medium transition-colors"
                style={{
                  background: isSelected
                    ? isDestructive
                      ? 'var(--danger-soft)'
                      : 'var(--surface-selected)'
                    : 'transparent',
                  color: isDestructive
                    ? 'var(--danger)'
                    : isSelected
                      ? 'var(--text-primary)'
                      : 'var(--text-secondary)',
                }}
              >
                <span className="flex min-w-0 items-center gap-2">
                  <LucideIconByName
                    name={entry.action.icon ?? (isDestructive ? 'alert-triangle' : 'play')}
                    size={14}
                    strokeWidth={1.9}
                    className="shrink-0 opacity-85"
                  />
                  <span className="truncate">{entry.action.title}</span>
                </span>

                {keys.length > 0 && (
                  <span className="flex shrink-0 items-center gap-0.5">
                    {keys.map((k, kIdx) => (
                      <kbd key={kIdx} className="hydra-kbd">
                        {k}
                      </kbd>
                    ))}
                  </span>
                )}
              </button>
            );
          })
        )}
      </div>

      {/* Bottom filter input (Raycast ergonomics) */}
      <div
        className="flex items-center gap-2 px-2.5 py-2"
        style={{
          borderTop: '1px solid var(--border-subtle)',
          background: 'var(--footer-bg)',
        }}
      >
        <Search size={13} strokeWidth={2} style={{ color: 'var(--text-muted)' }} />
        <input
          ref={filterInputRef}
          type="text"
          value={filterText}
          onChange={(e) => {
            setFilterText(e.target.value);
            setActiveIdx(0);
          }}
          placeholder="Search actions..."
          spellCheck={false}
          autoComplete="off"
          className="min-w-0 flex-1 border-0 bg-transparent text-[12px] outline-none placeholder:text-[color:var(--text-placeholder)]"
          style={{ color: 'var(--text-primary)' }}
        />
      </div>
    </div>
  );
}
