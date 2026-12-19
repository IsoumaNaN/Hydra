import { useEffect, useRef, type KeyboardEvent, type ReactNode } from 'react';
import { ArrowLeft, Loader2, Search, X } from 'lucide-react';
import { SCOPE_META } from '../lib/keyboard';
import { useLauncherStore } from '../store/useLauncherStore';
import type { SearchScope } from '../types/ipc';
import { LucideIconByName } from './IconRenderer';

export interface SearchHeaderProps {
  scope?: SearchScope;
  value?: string;
  onChange?: (value: string) => void;
  placeholder?: string;
  loading?: boolean;
  showBack?: boolean;
  onBack?: () => void;
  rightSlot?: ReactNode;
  inputDisabled?: boolean;
}

export function SearchHeader({
  scope: scopeProp,
  value: valueProp,
  onChange: onChangeProp,
  placeholder: placeholderProp,
  loading: loadingProp,
  showBack: showBackProp,
  onBack: onBackProp,
  rightSlot,
  inputDisabled = false,
}: SearchHeaderProps) {
  const inputRef = useRef<HTMLInputElement>(null);

  const storeScope = useLauncherStore((s) => s.currentScope);
  const scopeStackLength = useLauncherStore((s) => s.scopeStack.length);
  const storeQuery = useLauncherStore((s) => s.query);
  const storeSetQuery = useLauncherStore((s) => s.setQuery);
  const storeLoading = useLauncherStore((s) => s.isLoading);
  const popScope = useLauncherStore((s) => s.popScope);
  const focusCounter = useLauncherStore((s) => s.focusCounter);
  const actionsOpen = useLauncherStore((s) => s.actionsOpen);
  const confirmOpen = useLauncherStore((s) => s.confirmState !== null);

  const scope = scopeProp ?? storeScope;
  const value = valueProp ?? storeQuery;
  const onChange = onChangeProp ?? storeSetQuery;
  const loading = loadingProp ?? storeLoading;
  const canGoBack = showBackProp ?? (scope !== 'root' || scopeStackLength > 1);
  const handleBack = onBackProp ?? (() => {
    popScope();
  });

  const meta = SCOPE_META[scope];
  const placeholder = placeholderProp ?? meta.placeholder;

  useEffect(() => {
    if (actionsOpen || confirmOpen || inputDisabled) return;
    const raf = requestAnimationFrame(() => {
      inputRef.current?.focus();
    });
    return () => cancelAnimationFrame(raf);
  }, [focusCounter, scope, actionsOpen, confirmOpen, inputDisabled]);

  const handleKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'Backspace' && value === '' && canGoBack) {
      e.preventDefault();
      handleBack();
    }
  };

  return (
    <header
      className="flex shrink-0 items-center gap-2.5 px-4"
      style={{
        height: 'var(--header-height)',
        borderBottom: '1px solid var(--border-subtle)',
      }}
    >
      {canGoBack ? (
        <div className="flex shrink-0 items-center gap-1.5">
          <button
            type="button"
            onClick={handleBack}
            title="Back (Esc)"
            aria-label="Go back"
            className="flex h-7 w-7 items-center justify-center rounded-md transition-colors"
            style={{
              background: 'var(--surface-input-pill)',
              color: 'var(--text-secondary)',
            }}
          >
            <ArrowLeft size={14} strokeWidth={2} />
          </button>

          <span
            className="inline-flex h-6 items-center gap-1.5 rounded-md px-2 text-[11.5px] font-medium"
            style={{
              background: 'var(--accent-soft)',
              color: 'var(--accent-strong)',
              border: '1px solid var(--accent-border)',
            }}
          >
            <LucideIconByName name={meta.icon} size={12} strokeWidth={2} />
            <span>{meta.label}</span>
          </span>
        </div>
      ) : (
        <div
          className="flex h-6 w-6 shrink-0 items-center justify-center"
          style={{ color: loading && value ? 'var(--accent)' : 'var(--text-muted)' }}
        >
          {loading && value ? (
            <Loader2 size={17} strokeWidth={2} className="hydra-spin" />
          ) : (
            <Search size={17} strokeWidth={2} />
          )}
        </div>
      )}

      <input
        ref={inputRef}
        type="text"
        value={value}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={handleKeyDown}
        placeholder={placeholder}
        disabled={inputDisabled}
        autoFocus={!inputDisabled}
        spellCheck={false}
        autoComplete="off"
        autoCorrect="off"
        autoCapitalize="off"
        aria-label={meta.label}
        className="min-w-0 flex-1 border-0 bg-transparent text-[15.5px] font-normal tracking-[-0.01em] outline-none placeholder:text-[color:var(--text-placeholder)]"
        style={{ color: 'var(--text-primary)' }}
      />

      {rightSlot && (
        <div className="flex shrink-0 items-center gap-1.5">{rightSlot}</div>
      )}

      {value.length > 0 && !inputDisabled && (
        <button
          type="button"
          onClick={() => {
            onChange('');
            inputRef.current?.focus();
          }}
          title="Clear query"
          aria-label="Clear search query"
          className="flex h-6 w-6 shrink-0 items-center justify-center rounded-md transition-colors hover:opacity-100"
          style={{
            background: 'var(--surface-input-pill)',
            color: 'var(--text-secondary)',
          }}
        >
          <X size={13} strokeWidth={2} />
        </button>
      )}
    </header>
  );
}
