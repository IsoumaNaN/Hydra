import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type FormEvent,
  type KeyboardEvent as ReactKeyboardEvent,
} from 'react';
import {
  Check,
  ClipboardList,
  FolderOpen,
  FolderPlus,
  FolderSearch,
  Globe,
  Image as ImageIcon,
  Keyboard,
  Loader2,
  Monitor,
  Moon,
  Palette,
  Pencil,
  Plus,
  RefreshCw,
  Shield,
  Sliders,
  Sparkles,
  Sun,
  Trash2,
  X,
} from 'lucide-react';
import { LucideIconByName } from '../components/IconRenderer';
import { SearchHeader } from '../components/SearchHeader';
import { formatRelativeTime, formatShortcutKeys } from '../lib/keyboard';
import {
  clipboardActionCommand,
  deleteQuicklinkCommand,
  getIndexStatsCommand,
  getQuicklinksCommand,
  getSettingsCommand,
  pickFolderCommand,
  pickImageCommand,
  triggerReindexCommand,
  updateSettingsCommand,
  upsertQuicklinkCommand,
} from '../lib/tauri';
import {
  ACCENT_SWATCHES,
  buildLocalImageUrl,
  EFFECT_OPTIONS,
  getThemePresetMeta,
  THEME_PRESETS,
} from '../lib/themes';
import { useLauncherStore } from '../store/useLauncherStore';
import type {
  AppSettings,
  BackdropMode,
  CustomBgPosition,
  Quicklink,
  ThemeEffectId,
  ThemeMode,
  ThemePresetId,
} from '../types/ipc';

type SettingsTab = 'general' | 'themes' | 'files' | 'clipboard' | 'quicklinks';

const SIDEBAR_TABS: Array<{
  id: SettingsTab;
  label: string;
  icon: typeof Sliders;
}> = [
  { id: 'general', label: 'General', icon: Sliders },
  { id: 'themes', label: 'Themes', icon: Palette },
  { id: 'files', label: 'File Search', icon: FolderSearch },
  { id: 'clipboard', label: 'Clipboard', icon: ClipboardList },
  { id: 'quicklinks', label: 'Quicklinks', icon: Globe },
];

const BG_POSITION_OPTIONS: Array<{ id: CustomBgPosition; label: string }> = [
  { id: 'right', label: 'Right' },
  { id: 'center', label: 'Center' },
  { id: 'top', label: 'Top' },
  { id: 'left', label: 'Left' },
];

const QUICKLINK_ICONS = [
  'globe',
  'search',
  'link',
  'code',
  'book-open',
  'package',
  'terminal',
  'sparkles',
  'database',
  'mail',
];

const MODIFIER_KEYS = new Set([
  'Control',
  'Alt',
  'Shift',
  'Meta',
  'OS',
  'AltGraph',
]);

function normalizeTauriShortcutKey(e: KeyboardEvent): string | null {
  if (MODIFIER_KEYS.has(e.key)) return null;

  if (e.code === 'Space' || e.key === ' ') return 'Space';
  if (e.code.startsWith('Key') && e.code.length === 4) {
    return e.code.slice(3).toUpperCase();
  }
  if (e.code.startsWith('Digit') && e.code.length === 6) {
    return e.code.slice(5);
  }
  if (/^F([1-9]|1[0-2])$/.test(e.key)) {
    return e.key.toUpperCase();
  }

  const map: Record<string, string> = {
    Comma: ',',
    Period: '.',
    Slash: '/',
    Backslash: '\\',
    Semicolon: ';',
    Quote: "'",
    BracketLeft: '[',
    BracketRight: ']',
    Minus: '-',
    Equal: '=',
    Backquote: '`',
    Tab: 'Tab',
    Enter: 'Enter',
    Backspace: 'Backspace',
    Delete: 'Delete',
    Home: 'Home',
    End: 'End',
    PageUp: 'PageUp',
    PageDown: 'PageDown',
    ArrowUp: 'Up',
    ArrowDown: 'Down',
    ArrowLeft: 'Left',
    ArrowRight: 'Right',
  };

  if (map[e.code]) return map[e.code];
  if (e.key.length === 1 && /^[a-z0-9]$/i.test(e.key)) {
    return e.key.toUpperCase();
  }
  return null;
}

function buildShortcutString(e: KeyboardEvent): string | null {
  const mainKey = normalizeTauriShortcutKey(e);
  if (!mainKey) return null;

  const parts: string[] = [];
  if (e.ctrlKey) parts.push('Ctrl');
  if (e.altKey) parts.push('Alt');
  if (e.shiftKey) parts.push('Shift');
  if (e.metaKey) parts.push('Super');

  // Global shortcuts require at least one modifier (or function key)
  if (parts.length === 0 && !/^F\d+$/.test(mainKey)) {
    return null;
  }

  parts.push(mainKey);
  return parts.join('+');
}

interface ToggleSwitchProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
  ariaLabel: string;
}

function ToggleSwitch({ checked, onChange, ariaLabel }: ToggleSwitchProps) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={ariaLabel}
      onClick={() => onChange(!checked)}
      className="relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition-colors"
      style={{
        background: checked ? 'var(--accent)' : 'var(--surface-input-pill)',
        border: checked
          ? '1px solid var(--accent-border)'
          : '1px solid var(--border-subtle)',
      }}
    >
      <span
        className="inline-block h-3.5 w-3.5 rounded-full bg-white shadow-xs transition-transform"
        style={{
          transform: checked ? 'translateX(17px)' : 'translateX(2px)',
        }}
      />
    </button>
  );
}

interface HotkeyRecorderProps {
  value: string;
  recording: boolean;
  onStartRecording: () => void;
  onCancelRecording: () => void;
  onChange: (shortcut: string) => void;
}

function HotkeyRecorder({
  value,
  recording,
  onStartRecording,
  onCancelRecording,
  onChange,
}: HotkeyRecorderProps) {
  useEffect(() => {
    if (!recording) return;

    const handleCapture = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      e.stopImmediatePropagation();

      if (e.key === 'Escape') {
        onCancelRecording();
        return;
      }

      const shortcut = buildShortcutString(e);
      if (shortcut) {
        onChange(shortcut);
      }
    };

    window.addEventListener('keydown', handleCapture, true);
    return () => window.removeEventListener('keydown', handleCapture, true);
  }, [recording, onCancelRecording, onChange]);

  const keys = formatShortcutKeys(value);

  return (
    <button
      type="button"
      onClick={() => (recording ? onCancelRecording() : onStartRecording())}
      className="flex h-8 min-w-[144px] items-center justify-center gap-1.5 rounded-lg px-2.5 text-[12px] font-medium transition-all"
      style={{
        background: recording ? 'var(--accent-soft)' : 'var(--surface-card)',
        border: recording
          ? '1px solid var(--accent)'
          : '1px solid var(--border-subtle)',
        color: recording ? 'var(--accent-strong)' : 'var(--text-primary)',
      }}
      title={
        recording
          ? 'Press desired key combo (Esc to cancel)'
          : 'Click to record a new shortcut'
      }
    >
      {recording ? (
        <span className="flex items-center gap-1.5 text-[11.5px]">
          <Keyboard size={13} strokeWidth={2} />
          <span>Press keys...</span>
        </span>
      ) : keys.length > 0 ? (
        <span className="flex items-center gap-1">
          {keys.map((k, idx) => (
            <kbd key={idx} className="hydra-kbd">
              {k}
            </kbd>
          ))}
        </span>
      ) : (
        <span style={{ color: 'var(--text-muted)' }}>Record shortcut</span>
      )}
    </button>
  );
}

interface QuicklinkFormState {
  id: string;
  name: string;
  keyword: string;
  urlTemplate: string;
  icon: string;
  builtIn: boolean;
}

const EMPTY_QUICKLINK: QuicklinkFormState = {
  id: '',
  name: '',
  keyword: '',
  urlTemplate: '',
  icon: 'globe',
  builtIn: false,
};

export function SettingsView() {
  const settings = useLauncherStore((s) => s.settings);
  const setSettings = useLauncherStore((s) => s.setSettings);
  const indexStats = useLauncherStore((s) => s.indexStats);
  const setIndexStats = useLauncherStore((s) => s.setIndexStats);
  const showToast = useLauncherStore((s) => s.showToast);
  const openConfirm = useLauncherStore((s) => s.openConfirm);
  const setViewActions = useLauncherStore((s) => s.setViewActions);

  const [activeTab, setActiveTab] = useState<SettingsTab>('general');
  const [saving, setSaving] = useState(false);
  const [savedIndicator, setSavedIndicator] = useState(false);
  const [recordingField, setRecordingField] = useState<
    'hotkey' | 'clipboardHotkey' | null
  >(null);

  // File Search inputs
  const [newIgnorePattern, setNewIgnorePattern] = useState('');
  const [reindexing, setReindexing] = useState(false);

  // Clipboard inputs
  const [maxItemsInput, setMaxItemsInput] = useState(
    String(settings.clipboardMaxItems),
  );
  const [newExcludedApp, setNewExcludedApp] = useState('');

  // Quicklinks state + native <dialog> modal
  const [quicklinks, setQuicklinks] = useState<Quicklink[]>([]);
  const [loadingQuicklinks, setLoadingQuicklinks] = useState(false);
  const [quicklinkFilter, setQuicklinkFilter] = useState('');
  const [editingLink, setEditingLink] = useState<QuicklinkFormState | null>(null);
  const [savingLink, setSavingLink] = useState(false);
  const quicklinkDialogRef = useRef<HTMLDialogElement>(null);
  const customStudioRef = useRef<HTMLElement>(null);
  const savedTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const debouncedSaveRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const pendingDebouncedSettingsRef = useRef<AppSettings | null>(null);

  // Sync maxItemsInput when settings load
  useEffect(() => {
    setMaxItemsInput(String(settings.clipboardMaxItems));
  }, [settings.clipboardMaxItems]);

  // Clear footer view actions while in Settings
  useEffect(() => {
    setViewActions(null, null);
    return () => {
      useLauncherStore.getState().setViewActions(null, null);
    };
  }, [setViewActions]);

  // Load fresh settings, index stats, and quicklinks on mount
  const loadQuicklinks = useCallback(async () => {
    setLoadingQuicklinks(true);
    try {
      const list = await getQuicklinksCommand();
      setQuicklinks(list);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      showToast(`Failed to load quicklinks: ${msg}`, 'error');
    } finally {
      setLoadingQuicklinks(false);
    }
  }, [showToast]);

  useEffect(() => {
    void getSettingsCommand()
      .then((fresh) => setSettings(fresh))
      .catch(() => {});
    void getIndexStatsCommand()
      .then((stats) => setIndexStats(stats))
      .catch(() => {});
    void loadQuicklinks();
  }, [setSettings, setIndexStats, loadQuicklinks]);

  // Sync native <dialog> open/close for Quicklink editor
  useEffect(() => {
    const dialog = quicklinkDialogRef.current;
    if (!dialog) return;

    if (editingLink) {
      if (!dialog.open) {
        dialog.showModal();
      }
    } else if (dialog.open) {
      dialog.close();
    }
  }, [editingLink]);

  // Prevent global Escape from closing SettingsView while Quicklink <dialog> is open
  useEffect(() => {
    if (!editingLink) return;
    const onCaptureKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.stopPropagation();
        setEditingLink(null);
      }
    };
    window.addEventListener('keydown', onCaptureKey, true);
    return () => window.removeEventListener('keydown', onCaptureKey, true);
  }, [editingLink]);

  // Cleanup timers & flush any pending debounced settings save on unmount
  useEffect(() => {
    return () => {
      if (savedTimerRef.current) clearTimeout(savedTimerRef.current);
      if (debouncedSaveRef.current) {
        clearTimeout(debouncedSaveRef.current);
        debouncedSaveRef.current = null;
      }
      const pending = pendingDebouncedSettingsRef.current;
      if (pending) {
        pendingDebouncedSettingsRef.current = null;
        void updateSettingsCommand(pending);
      }
    };
  }, []);

  const flashSaved = () => {
    setSavedIndicator(true);
    if (savedTimerRef.current) clearTimeout(savedTimerRef.current);
    savedTimerRef.current = setTimeout(() => setSavedIndicator(false), 1600);
  };

  const persistSettings = useCallback(
    async (next: AppSettings, toastMessage?: string) => {
      if (debouncedSaveRef.current) {
        clearTimeout(debouncedSaveRef.current);
        debouncedSaveRef.current = null;
      }
      pendingDebouncedSettingsRef.current = null;

      const prev = useLauncherStore.getState().settings;
      setSettings(next);
      setSaving(true);
      try {
        const persisted = await updateSettingsCommand(next);
        setSettings(persisted);
        flashSaved();
        if (toastMessage) {
          showToast(toastMessage, 'success');
        }
      } catch (err) {
        setSettings(prev);
        const msg = err instanceof Error ? err.message : String(err);
        showToast(msg || 'Failed to save settings', 'error');
      } finally {
        setSaving(false);
      }
    },
    [setSettings, showToast],
  );

  // Handlers: General
  const handleHotkeyChange = (
    field: 'hotkey' | 'clipboardHotkey',
    value: string,
  ) => {
    setRecordingField(null);
    if (settings[field] === value) return;
    void persistSettings(
      { ...settings, [field]: value },
      `Updated shortcut to ${value}`,
    );
  };

  const handleThemeChange = (theme: ThemeMode) => {
    if (settings.theme === theme) return;
    void persistSettings({ ...settings, theme });
  };

  const handleBackdropChange = (backdrop: BackdropMode) => {
    if (settings.backdrop === backdrop) return;
    void persistSettings({ ...settings, backdrop });
  };

  // Smooth live preview + debounced save for range sliders and color input
  const scheduleLiveSettingsUpdate = useCallback(
    (next: AppSettings) => {
      setSettings(next);
      pendingDebouncedSettingsRef.current = next;
      if (debouncedSaveRef.current) {
        clearTimeout(debouncedSaveRef.current);
      }
      debouncedSaveRef.current = setTimeout(() => {
        debouncedSaveRef.current = null;
        const toSave = pendingDebouncedSettingsRef.current ?? next;
        pendingDebouncedSettingsRef.current = null;
        void persistSettings(toSave);
      }, 180);
    },
    [setSettings, persistSettings],
  );

  const handleSelectThemePreset = (presetId: ThemePresetId) => {
    if (settings.themePreset === presetId) return;
    const meta = getThemePresetMeta(presetId);
    void persistSettings(
      { ...settings, themePreset: presetId },
      `Theme: ${meta.name}`,
    );
  };

  const handleOpenCustomStudio = () => {
    if (settings.themePreset !== 'custom') {
      void persistSettings(
        { ...settings, themePreset: 'custom' },
        'Theme: Custom Studio',
      );
    }
    requestAnimationFrame(() => {
      customStudioRef.current?.scrollIntoView({
        behavior: 'smooth',
        block: 'start',
      });
    });
  };

  const handlePickBackgroundImage = async () => {
    try {
      const picked = await pickImageCommand();
      if (!picked) return;
      await persistSettings(
        {
          ...settings,
          themePreset: 'custom',
          customBgImage: picked,
        },
        'Updated custom background image',
      );
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      showToast(`Could not pick image: ${msg}`, 'error');
    }
  };

  const handleRemoveBackgroundImage = () => {
    if (!settings.customBgImage) return;
    void persistSettings(
      { ...settings, customBgImage: null },
      'Removed background image',
    );
  };

  const handleCustomEffectChange = (customEffect: ThemeEffectId) => {
    void persistSettings({
      ...settings,
      customEffect,
      themeEffects: customEffect === 'none' ? settings.themeEffects : true,
    });
  };

  // Handlers: File Search
  const handleReindex = async () => {
    setReindexing(true);
    try {
      await triggerReindexCommand('all');
      showToast('Reindexing apps & files...', 'info');
      const stats = await getIndexStatsCommand();
      setIndexStats(stats);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      showToast(`Reindex failed: ${msg}`, 'error');
    } finally {
      setReindexing(false);
    }
  };

  const handleAddFolder = async () => {
    try {
      const picked = await pickFolderCommand();
      if (!picked) return;
      const exists = settings.indexedFolders.some(
        (f) => f.toLowerCase() === picked.toLowerCase(),
      );
      if (exists) {
        showToast('Folder is already indexed', 'info');
        return;
      }
      await persistSettings(
        {
          ...settings,
          indexedFolders: [...settings.indexedFolders, picked],
        },
        'Added indexed folder',
      );
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      showToast(`Could not pick folder: ${msg}`, 'error');
    }
  };

  const handleRemoveFolder = (folder: string) => {
    void persistSettings(
      {
        ...settings,
        indexedFolders: settings.indexedFolders.filter((f) => f !== folder),
      },
      'Removed indexed folder',
    );
  };

  const handleAddIgnorePattern = () => {
    const trimmed = newIgnorePattern.trim();
    if (!trimmed) return;
    if (settings.ignorePatterns.includes(trimmed)) {
      setNewIgnorePattern('');
      return;
    }
    setNewIgnorePattern('');
    void persistSettings({
      ...settings,
      ignorePatterns: [...settings.ignorePatterns, trimmed],
    });
  };

  const handleRemoveIgnorePattern = (pattern: string) => {
    void persistSettings({
      ...settings,
      ignorePatterns: settings.ignorePatterns.filter((p) => p !== pattern),
    });
  };

  // Handlers: Clipboard
  const handleCommitMaxItems = () => {
    const parsed = Math.round(Number(maxItemsInput));
    if (!Number.isFinite(parsed)) {
      setMaxItemsInput(String(settings.clipboardMaxItems));
      return;
    }
    const clamped = Math.max(50, Math.min(2000, parsed));
    setMaxItemsInput(String(clamped));
    if (clamped !== settings.clipboardMaxItems) {
      void persistSettings(
        { ...settings, clipboardMaxItems: clamped },
        `Clipboard limit set to ${clamped} items`,
      );
    }
  };

  const handleAddExcludedApp = () => {
    const trimmed = newExcludedApp.trim();
    if (!trimmed) return;
    if (
      settings.clipboardExcludedApps.some(
        (a) => a.toLowerCase() === trimmed.toLowerCase(),
      )
    ) {
      setNewExcludedApp('');
      return;
    }
    setNewExcludedApp('');
    void persistSettings({
      ...settings,
      clipboardExcludedApps: [...settings.clipboardExcludedApps, trimmed],
    });
  };

  const handleRemoveExcludedApp = (appName: string) => {
    void persistSettings({
      ...settings,
      clipboardExcludedApps: settings.clipboardExcludedApps.filter(
        (a) => a !== appName,
      ),
    });
  };

  const handleClearClipboardHistory = () => {
    openConfirm({
      title: 'Clear Clipboard History',
      message:
        'Delete all unpinned clipboard entries? Pinned entries will remain saved.',
      confirmLabel: 'Clear History',
      destructive: true,
      onConfirm: async () => {
        await clipboardActionCommand(0, 'clear_unpinned');
        showToast('Cleared unpinned clipboard history', 'success');
      },
    });
  };

  // Handlers: Quicklinks
  const handleSaveQuicklink = async (e: FormEvent) => {
    e.preventDefault();
    if (!editingLink) return;
    const name = editingLink.name.trim();
    const keyword = editingLink.keyword.trim().toLowerCase();
    const urlTemplate = editingLink.urlTemplate.trim();

    if (!name || !keyword || !urlTemplate) {
      showToast('Name, keyword, and URL template are required', 'warning');
      return;
    }

    setSavingLink(true);
    try {
      await upsertQuicklinkCommand({
        id: editingLink.id,
        name,
        keyword,
        urlTemplate,
        icon: editingLink.icon || 'globe',
        builtIn: editingLink.builtIn,
      });
      setEditingLink(null);
      await loadQuicklinks();
      showToast(`Saved quicklink "${name}"`, 'success');
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      showToast(msg || 'Failed to save quicklink', 'error');
    } finally {
      setSavingLink(false);
    }
  };

  const handleDeleteQuicklink = (link: Quicklink) => {
    openConfirm({
      title: `Delete "${link.name}"`,
      message: `Remove the quicklink "${link.keyword}"? You can recreate it later at any time.`,
      confirmLabel: 'Delete',
      destructive: true,
      onConfirm: async () => {
        await deleteQuicklinkCommand(link.id);
        await loadQuicklinks();
        showToast(`Deleted quicklink "${link.name}"`, 'success');
      },
    });
  };

  const visibleQuicklinks = quicklinkFilter.trim()
    ? quicklinks.filter((q) => {
        const needle = quicklinkFilter.trim().toLowerCase();
        return (
          q.name.toLowerCase().includes(needle) ||
          q.keyword.toLowerCase().includes(needle) ||
          q.urlTemplate.toLowerCase().includes(needle)
        );
      })
    : quicklinks;

  const headerRightSlot = (
    <div className="flex items-center gap-1.5 text-[11px] font-medium">
      {saving ? (
        <span
          className="inline-flex items-center gap-1 rounded-md px-2 py-0.5"
          style={{
            background: 'var(--surface-input-pill)',
            color: 'var(--text-secondary)',
          }}
        >
          <Loader2 size={11} className="hydra-spin" />
          <span>Saving...</span>
        </span>
      ) : savedIndicator ? (
        <span
          className="inline-flex items-center gap-1 rounded-md px-2 py-0.5"
          style={{
            background: 'var(--success-soft)',
            color: 'var(--success)',
          }}
        >
          <Check size={11} strokeWidth={2.4} />
          <span>Saved</span>
        </span>
      ) : null}
    </div>
  );

  const handlePatternKeyDown = (e: ReactKeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      handleAddIgnorePattern();
    }
  };

  const handleExcludedAppKeyDown = (e: ReactKeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      handleAddExcludedApp();
    }
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <SearchHeader
        scope="settings"
        value={activeTab === 'quicklinks' ? quicklinkFilter : ''}
        onChange={(v) => {
          if (activeTab !== 'quicklinks' && v.trim()) {
            setActiveTab('quicklinks');
          }
          setQuicklinkFilter(v);
        }}
        placeholder={
          activeTab === 'quicklinks'
            ? 'Filter quicklinks by name, keyword, or URL...'
            : 'Hydra Settings — Esc to return'
        }
        rightSlot={headerRightSlot}
      />

      <div className="grid min-h-0 flex-1 grid-cols-[164px_minmax(0,1fr)]">
        {/* Left Navigation Sidebar */}
        <nav
          aria-label="Settings sections"
          className="flex flex-col gap-1 p-2.5"
          style={{ borderRight: '1px solid var(--border-subtle)' }}
        >
          {SIDEBAR_TABS.map((tab) => {
            const Icon = tab.icon;
            const active = activeTab === tab.id;
            return (
              <button
                key={tab.id}
                type="button"
                onClick={() => {
                  setActiveTab(tab.id);
                  setRecordingField(null);
                }}
                className="flex h-8.5 w-full items-center gap-2.5 rounded-[8px] px-2.5 text-left text-[12.5px] font-medium transition-colors"
                style={{
                  background: active ? 'var(--surface-selected)' : 'transparent',
                  color: active ? 'var(--text-primary)' : 'var(--text-secondary)',
                  boxShadow: active
                    ? 'inset 0 0 0 1px var(--surface-selected-ring)'
                    : 'none',
                }}
              >
                <Icon
                  size={15}
                  strokeWidth={1.9}
                  style={{ color: active ? 'var(--accent)' : 'var(--text-muted)' }}
                />
                <span>{tab.label}</span>
              </button>
            );
          })}
        </nav>

        {/* Right Scrollable Settings Content */}
        <div className="hydra-scroll min-h-0 flex-1 px-5 py-4">
          {activeTab === 'general' && (
            <div className="flex flex-col gap-4">
              {/* Hotkeys Section */}
              <section className="flex flex-col gap-2.5">
                <h3
                  className="m-0 text-[11px] font-semibold uppercase tracking-[0.07em]"
                  style={{ color: 'var(--text-muted)' }}
                >
                  Global Shortcuts
                </h3>

                <div
                  className="flex flex-col divide-y rounded-[10px]"
                  style={{
                    background: 'var(--surface-card)',
                    border: '1px solid var(--border-subtle)',
                  }}
                >
                  <div className="flex items-center justify-between gap-3 px-3.5 py-2.5">
                    <div className="min-w-0">
                      <div className="text-[13px] font-medium">
                        Hydra Launcher Hotkey
                      </div>
                      <div
                        className="mt-0.5 flex items-center gap-1.5 text-[11.5px]"
                        style={{ color: 'var(--text-muted)' }}
                      >
                        <span>Toggle Hydra from anywhere</span>
                        <span>·</span>
                        <button
                          type="button"
                          onClick={() => handleHotkeyChange('hotkey', 'Alt+Space')}
                          className="border-0 bg-transparent p-0 text-[11px] underline opacity-80 hover:opacity-100"
                          style={{ color: 'var(--accent)' }}
                        >
                          Alt+Space
                        </button>
                        <button
                          type="button"
                          onClick={() => handleHotkeyChange('hotkey', 'Ctrl+Space')}
                          className="border-0 bg-transparent p-0 text-[11px] underline opacity-80 hover:opacity-100"
                          style={{ color: 'var(--accent)' }}
                        >
                          Ctrl+Space
                        </button>
                      </div>
                    </div>

                    <HotkeyRecorder
                      value={settings.hotkey}
                      recording={recordingField === 'hotkey'}
                      onStartRecording={() => setRecordingField('hotkey')}
                      onCancelRecording={() => setRecordingField(null)}
                      onChange={(sc) => handleHotkeyChange('hotkey', sc)}
                    />
                  </div>

                  <div
                    className="flex items-center justify-between gap-3 px-3.5 py-2.5"
                    style={{ borderColor: 'var(--border-subtle)' }}
                  >
                    <div className="min-w-0">
                      <div className="text-[13px] font-medium">
                        Clipboard History Hotkey
                      </div>
                      <div
                        className="mt-0.5 text-[11.5px]"
                        style={{ color: 'var(--text-muted)' }}
                      >
                        Open directly into Clipboard History
                      </div>
                    </div>

                    <HotkeyRecorder
                      value={settings.clipboardHotkey}
                      recording={recordingField === 'clipboardHotkey'}
                      onStartRecording={() => setRecordingField('clipboardHotkey')}
                      onCancelRecording={() => setRecordingField(null)}
                      onChange={(sc) => handleHotkeyChange('clipboardHotkey', sc)}
                    />
                  </div>
                </div>
              </section>

              {/* System & Startup */}
              <section className="flex flex-col gap-2.5">
                <h3
                  className="m-0 text-[11px] font-semibold uppercase tracking-[0.07em]"
                  style={{ color: 'var(--text-muted)' }}
                >
                  System
                </h3>

                <div
                  className="flex items-center justify-between gap-3 rounded-[10px] px-3.5 py-2.5"
                  style={{
                    background: 'var(--surface-card)',
                    border: '1px solid var(--border-subtle)',
                  }}
                >
                  <div>
                    <div className="text-[13px] font-medium">
                      Launch at Windows Startup
                    </div>
                    <div
                      className="mt-0.5 text-[11.5px]"
                      style={{ color: 'var(--text-muted)' }}
                    >
                      Start Hydra silently in the system tray when you sign in
                    </div>
                  </div>
                  <ToggleSwitch
                    checked={settings.launchAtStartup}
                    ariaLabel="Launch at Windows Startup"
                    onChange={(launchAtStartup) =>
                      void persistSettings({ ...settings, launchAtStartup })
                    }
                  />
                </div>
              </section>

              {/* Appearance */}
              <section className="flex flex-col gap-2.5">
                <div className="flex items-center justify-between">
                  <h3
                    className="m-0 text-[11px] font-semibold uppercase tracking-[0.07em]"
                    style={{ color: 'var(--text-muted)' }}
                  >
                    Appearance
                  </h3>
                  <button
                    type="button"
                    onClick={() => setActiveTab('themes')}
                    className="inline-flex items-center gap-1 border-0 bg-transparent p-0 text-[11.5px] font-medium hover:underline"
                    style={{ color: 'var(--accent-strong)' }}
                  >
                    <Sparkles size={11} />
                    <span>
                      Preset: {getThemePresetMeta(settings.themePreset).name} →
                    </span>
                  </button>
                </div>

                <div
                  className="flex flex-col gap-3 rounded-[10px] p-3.5"
                  style={{
                    background: 'var(--surface-card)',
                    border: '1px solid var(--border-subtle)',
                  }}
                >
                  <div className="flex items-center justify-between gap-3">
                    <div>
                      <div className="text-[13px] font-medium">Theme</div>
                      <div
                        className="mt-0.5 text-[11.5px]"
                        style={{ color: 'var(--text-muted)' }}
                      >
                        Follow Windows or lock light/dark palette
                      </div>
                    </div>

                    <div
                      className="flex items-center gap-0.5 rounded-lg p-0.5"
                      style={{
                        background: 'var(--surface-input-pill)',
                        border: '1px solid var(--border-subtle)',
                      }}
                    >
                      {(
                        [
                          { id: 'system', label: 'System', icon: Monitor },
                          { id: 'dark', label: 'Dark', icon: Moon },
                          { id: 'light', label: 'Light', icon: Sun },
                        ] as const
                      ).map((opt) => {
                        const Icon = opt.icon;
                        const active = settings.theme === opt.id;
                        return (
                          <button
                            key={opt.id}
                            type="button"
                            onClick={() => handleThemeChange(opt.id)}
                            className="flex items-center gap-1.5 rounded-md px-2.5 py-1 text-[11.5px] font-medium transition-colors"
                            style={{
                              background: active
                                ? 'var(--accent-soft)'
                                : 'transparent',
                              color: active
                                ? 'var(--accent-strong)'
                                : 'var(--text-secondary)',
                              boxShadow: active
                                ? 'inset 0 0 0 1px var(--accent-border)'
                                : 'none',
                            }}
                          >
                            <Icon size={12} strokeWidth={2} />
                            <span>{opt.label}</span>
                          </button>
                        );
                      })}
                    </div>
                  </div>

                  <div
                    className="flex items-center justify-between gap-3 pt-3"
                    style={{ borderTop: '1px solid var(--border-subtle)' }}
                  >
                    <div>
                      <div className="text-[13px] font-medium">
                        Window Backdrop
                      </div>
                      <div
                        className="mt-0.5 text-[11.5px]"
                        style={{ color: 'var(--text-muted)' }}
                      >
                        Windows 11 DWM vibrancy material
                      </div>
                    </div>

                    <div
                      className="flex items-center gap-0.5 rounded-lg p-0.5"
                      style={{
                        background: 'var(--surface-input-pill)',
                        border: '1px solid var(--border-subtle)',
                      }}
                    >
                      {(
                        [
                          { id: 'acrylic', label: 'Acrylic' },
                          { id: 'mica', label: 'Mica' },
                          { id: 'solid', label: 'Solid' },
                        ] as const
                      ).map((opt) => {
                        const active = settings.backdrop === opt.id;
                        return (
                          <button
                            key={opt.id}
                            type="button"
                            onClick={() => handleBackdropChange(opt.id)}
                            className="rounded-md px-2.5 py-1 text-[11.5px] font-medium transition-colors"
                            style={{
                              background: active
                                ? 'var(--accent-soft)'
                                : 'transparent',
                              color: active
                                ? 'var(--accent-strong)'
                                : 'var(--text-secondary)',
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
                  </div>
                </div>
              </section>
            </div>
          )}

          {activeTab === 'themes' && (() => {
            const activeMeta = getThemePresetMeta(settings.themePreset);
            const customBgUrl = buildLocalImageUrl(settings.customBgImage);
            const customBgFilename = settings.customBgImage
              ? settings.customBgImage.split(/[\\/]/).pop() ?? settings.customBgImage
              : null;
            const supportsLightMode =
              !activeMeta.forceDark &&
              !(
                settings.themePreset === 'custom' &&
                Boolean(settings.customBgImage)
              );

            return (
              <div className="flex flex-col gap-4 pb-2">
                {/* Visual Theme Preset Gallery */}
                <section className="flex flex-col gap-2.5">
                  <div className="flex items-center justify-between gap-2">
                    <div>
                      <h3
                        className="m-0 text-[11px] font-semibold uppercase tracking-[0.07em]"
                        style={{ color: 'var(--text-muted)' }}
                      >
                        Theme Presets
                      </h3>
                      <p
                        className="mt-0.5 mb-0 text-[11.5px]"
                        style={{ color: 'var(--text-muted)' }}
                      >
                        Switch live or type{' '}
                        <code style={{ fontFamily: 'var(--font-mono)' }}>
                          theme
                        </code>{' '}
                        in Root Search
                      </p>
                    </div>

                    {settings.themePreset !== 'custom' && (
                      <button
                        type="button"
                        onClick={handleOpenCustomStudio}
                        className="flex h-7.5 shrink-0 items-center gap-1.5 rounded-lg px-2.5 text-[11.5px] font-medium transition-colors"
                        style={{
                          background: 'var(--accent-soft)',
                          border: '1px solid var(--accent-border)',
                          color: 'var(--accent-strong)',
                        }}
                      >
                        <Palette size={12} />
                        <span>Customize Your Own</span>
                      </button>
                    )}
                  </div>

                  <div className="grid grid-cols-3 gap-2.5">
                    {THEME_PRESETS.map((preset) => {
                      const active = settings.themePreset === preset.id;
                      const cardAccent =
                        preset.id === 'custom'
                          ? settings.customAccent
                          : preset.accent;

                      return (
                        <button
                          key={preset.id}
                          type="button"
                          onClick={() => handleSelectThemePreset(preset.id)}
                          aria-pressed={active}
                          className="group relative flex flex-col overflow-hidden rounded-[10px] text-left transition-all"
                          style={{
                            background: 'var(--surface-card)',
                            border: active
                              ? `1.5px solid ${cardAccent}`
                              : '1px solid var(--border-subtle)',
                            boxShadow: active
                              ? `0 0 0 2px color-mix(in srgb, ${cardAccent} 18%, transparent)`
                              : 'none',
                          }}
                        >
                          {/* Miniature Raycast-style preview banner */}
                          <div
                            className="relative h-[56px] w-full overflow-hidden"
                            style={{ background: preset.previewBg }}
                          >
                            {preset.previewImage ? (
                              <>
                                <img
                                  src={preset.previewImage}
                                  alt=""
                                  aria-hidden="true"
                                  draggable={false}
                                  className="absolute inset-0 h-full w-full object-cover object-right transition-transform duration-300 group-hover:scale-[1.03]"
                                />
                                <div
                                  aria-hidden="true"
                                  className="absolute inset-0"
                                  style={{
                                    background:
                                      'linear-gradient(90deg, rgba(13, 15, 22, 0.84) 0%, rgba(13, 15, 22, 0.42) 52%, rgba(13, 15, 22, 0.08) 100%)',
                                  }}
                                />
                              </>
                            ) : (
                              <div
                                aria-hidden="true"
                                className="absolute -top-4 -right-4 h-16 w-16 rounded-full blur-lg opacity-30"
                                style={{
                                  background: `radial-gradient(circle, ${cardAccent} 0%, transparent 72%)`,
                                }}
                              />
                            )}

                            {/* Minimalist launcher UI skeleton on left half */}
                            <div className="absolute inset-y-2 left-2.5 flex w-[56%] flex-col justify-end gap-1">
                              <div
                                className="h-[4px] w-3/5 rounded-full"
                                style={{
                                  background: 'rgba(255, 255, 255, 0.30)',
                                }}
                              />
                              <div
                                className="flex h-[11px] w-full items-center gap-1 rounded-[3px] px-1"
                                style={{
                                  background: `color-mix(in srgb, ${cardAccent} 22%, rgba(14, 16, 22, 0.45))`,
                                  border: `1px solid color-mix(in srgb, ${cardAccent} 40%, transparent)`,
                                }}
                              >
                                <span
                                  className="h-1.5 w-1.5 shrink-0 rounded-[2px]"
                                  style={{ background: cardAccent }}
                                />
                                <span
                                  className="h-[3px] w-2/3 rounded-full"
                                  style={{
                                    background: 'rgba(255, 255, 255, 0.62)',
                                  }}
                                />
                              </div>
                              <div
                                className="h-[4px] w-4/5 rounded-full"
                                style={{
                                  background: 'rgba(255, 255, 255, 0.14)',
                                }}
                              />
                            </div>

                            {/* Active checkmark indicator */}
                            {active && (
                              <span
                                className="absolute top-1.5 left-1.5 flex h-4 w-4 items-center justify-center rounded-full shadow-xs"
                                style={{
                                  background: cardAccent,
                                  color: '#111318',
                                }}
                              >
                                <Check size={10} strokeWidth={3} />
                              </span>
                            )}

                            {/* Subtle accent dot indicator on minimal cards */}
                            {!preset.previewImage && (
                              <span
                                aria-hidden="true"
                                className="absolute top-2 right-2 h-2 w-2 rounded-full"
                                style={{
                                  background: cardAccent,
                                  boxShadow: `0 0 0 2px color-mix(in srgb, ${cardAccent} 22%, transparent)`,
                                }}
                              />
                            )}
                          </div>

                          {/* Title & subtitle */}
                          <div className="flex flex-col px-2.5 py-2">
                            <span
                              className="truncate text-[12px] font-semibold leading-tight"
                              style={{ color: 'var(--text-primary)' }}
                            >
                              {preset.name}
                            </span>
                            <span
                              className="mt-0.5 truncate text-[10.5px] leading-tight"
                              style={{ color: 'var(--text-muted)' }}
                            >
                              {preset.subtitle}
                            </span>
                          </div>
                        </button>
                      );
                    })}
                  </div>
                </section>

                {/* Ambient Effects & Material Controls */}
                <section className="flex flex-col gap-2">
                  <h3
                    className="m-0 text-[11px] font-semibold uppercase tracking-[0.07em]"
                    style={{ color: 'var(--text-muted)' }}
                  >
                    Effects & Glass Material
                  </h3>

                  <div
                    className="flex flex-col divide-y rounded-[10px]"
                    style={{
                      background: 'var(--surface-card)',
                      border: '1px solid var(--border-subtle)',
                    }}
                  >
                    <div className="flex items-center justify-between gap-3 px-3.5 py-2.5">
                      <div>
                        <div className="text-[12.5px] font-medium">
                          Animated Ambient Effects
                        </div>
                        <div
                          className="mt-0.5 text-[11px]"
                          style={{ color: 'var(--text-muted)' }}
                        >
                          Falling snow, sakura petals, Tết sparkles, and subtle
                          scene sway (pauses when hidden)
                        </div>
                      </div>
                      <ToggleSwitch
                        checked={settings.themeEffects}
                        ariaLabel="Animated Ambient Effects"
                        onChange={(themeEffects) =>
                          void persistSettings({ ...settings, themeEffects })
                        }
                      />
                    </div>

                    <div
                      className="flex items-center justify-between gap-3 px-3.5 py-2.5"
                      style={{ borderColor: 'var(--border-subtle)' }}
                    >
                      <div>
                        <div className="text-[12.5px] font-medium">
                          Window Backdrop
                        </div>
                        <div
                          className="mt-0.5 text-[11px]"
                          style={{ color: 'var(--text-muted)' }}
                        >
                          Native Windows 11 blur translucency
                        </div>
                      </div>

                      <div
                        className="flex items-center gap-0.5 rounded-lg p-0.5"
                        style={{
                          background: 'var(--surface-input-pill)',
                          border: '1px solid var(--border-subtle)',
                        }}
                      >
                        {(
                          [
                            { id: 'acrylic', label: 'Acrylic' },
                            { id: 'mica', label: 'Mica' },
                            { id: 'solid', label: 'Solid' },
                          ] as const
                        ).map((opt) => {
                          const active = settings.backdrop === opt.id;
                          return (
                            <button
                              key={opt.id}
                              type="button"
                              onClick={() => handleBackdropChange(opt.id)}
                              className="rounded-md px-2.5 py-1 text-[11px] font-medium transition-colors"
                              style={{
                                background: active
                                  ? 'var(--accent-soft)'
                                  : 'transparent',
                                color: active
                                  ? 'var(--accent-strong)'
                                  : 'var(--text-secondary)',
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
                    </div>

                    {supportsLightMode && (
                      <div
                        className="flex items-center justify-between gap-3 px-3.5 py-2.5"
                        style={{ borderColor: 'var(--border-subtle)' }}
                      >
                        <div>
                          <div className="text-[12.5px] font-medium">
                            Color Mode
                          </div>
                          <div
                            className="mt-0.5 text-[11px]"
                            style={{ color: 'var(--text-muted)' }}
                          >
                            Applies to Default Glass and image-free Custom
                            Studio
                          </div>
                        </div>

                        <div
                          className="flex items-center gap-0.5 rounded-lg p-0.5"
                          style={{
                            background: 'var(--surface-input-pill)',
                            border: '1px solid var(--border-subtle)',
                          }}
                        >
                          {(
                            [
                              { id: 'system', label: 'System', icon: Monitor },
                              { id: 'dark', label: 'Dark', icon: Moon },
                              { id: 'light', label: 'Light', icon: Sun },
                            ] as const
                          ).map((opt) => {
                            const Icon = opt.icon;
                            const active = settings.theme === opt.id;
                            return (
                              <button
                                key={opt.id}
                                type="button"
                                onClick={() => handleThemeChange(opt.id)}
                                className="flex items-center gap-1 rounded-md px-2 py-1 text-[11px] font-medium transition-colors"
                                style={{
                                  background: active
                                    ? 'var(--accent-soft)'
                                    : 'transparent',
                                  color: active
                                    ? 'var(--accent-strong)'
                                    : 'var(--text-secondary)',
                                  boxShadow: active
                                    ? 'inset 0 0 0 1px var(--accent-border)'
                                    : 'none',
                                }}
                              >
                                <Icon size={11} strokeWidth={2} />
                                <span>{opt.label}</span>
                              </button>
                            );
                          })}
                        </div>
                      </div>
                    )}
                  </div>
                </section>

                {/* Custom Theme Studio (visible when themePreset === 'custom') */}
                {settings.themePreset === 'custom' && (
                  <section
                    ref={customStudioRef}
                    className="flex flex-col gap-2.5"
                  >
                    <div className="flex items-center gap-1.5">
                      <Sparkles
                        size={12}
                        style={{ color: 'var(--accent-strong)' }}
                      />
                      <h3
                        className="m-0 text-[11px] font-semibold uppercase tracking-[0.07em]"
                        style={{ color: 'var(--accent-strong)' }}
                      >
                        Custom Theme Studio
                      </h3>
                    </div>

                    <div
                      className="flex flex-col gap-3.5 rounded-[10px] p-3.5"
                      style={{
                        background: 'var(--surface-card)',
                        border: '1px solid var(--accent-border)',
                      }}
                    >
                      {/* Background Image / Waifu GIF Picker */}
                      <div className="flex items-center justify-between gap-3">
                        <div className="flex min-w-0 items-center gap-3">
                          <div
                            className="flex h-13 w-19 shrink-0 items-center justify-center overflow-hidden rounded-lg"
                            style={{
                              background: 'var(--surface-input-pill)',
                              border: '1px solid var(--border-subtle)',
                            }}
                          >
                            {customBgUrl ? (
                              <img
                                src={customBgUrl}
                                alt="Custom theme background preview"
                                draggable={false}
                                className="h-full w-full object-cover"
                                style={{
                                  objectPosition: settings.customBgPosition,
                                }}
                              />
                            ) : (
                              <ImageIcon
                                size={18}
                                style={{ color: 'var(--text-muted)' }}
                              />
                            )}
                          </div>

                          <div className="min-w-0">
                            <div className="text-[12.5px] font-medium">
                              Background Image / GIF
                            </div>
                            <div
                              className="mt-0.5 truncate text-[11px]"
                              style={{
                                color: 'var(--text-muted)',
                                fontFamily: customBgFilename
                                  ? 'var(--font-mono)'
                                  : 'inherit',
                              }}
                              title={settings.customBgImage ?? undefined}
                            >
                              {customBgFilename ??
                                'PNG, JPG, WebP, or animated GIF wallpaper'}
                            </div>
                          </div>
                        </div>

                        <div className="flex shrink-0 items-center gap-1.5">
                          <button
                            type="button"
                            onClick={() => void handlePickBackgroundImage()}
                            className="flex h-7.5 items-center gap-1.5 rounded-lg px-2.5 text-[11.5px] font-medium"
                            style={{
                              background: 'var(--accent-soft)',
                              border: '1px solid var(--accent-border)',
                              color: 'var(--accent-strong)',
                            }}
                          >
                            <ImageIcon size={12} />
                            <span>Choose Image / GIF...</span>
                          </button>

                          {settings.customBgImage && (
                            <button
                              type="button"
                              onClick={handleRemoveBackgroundImage}
                              title="Remove custom image"
                              className="flex h-7.5 items-center gap-1 rounded-lg px-2 text-[11.5px] font-medium transition-colors hover:bg-[var(--danger-soft)]"
                              style={{
                                background: 'var(--surface-input-pill)',
                                border: '1px solid var(--border-subtle)',
                                color: 'var(--danger)',
                              }}
                            >
                              <Trash2 size={12} />
                              <span>Remove</span>
                            </button>
                          )}
                        </div>
                      </div>

                      {/* Accent Color Picker + Swatches */}
                      <div
                        className="flex flex-col gap-2 pt-3"
                        style={{ borderTop: '1px solid var(--border-subtle)' }}
                      >
                        <div className="flex items-center justify-between">
                          <span className="text-[12.5px] font-medium">
                            Accent Color
                          </span>

                          <label className="flex items-center gap-2 cursor-pointer">
                            <span
                              className="text-[11px] uppercase tabular-nums"
                              style={{
                                fontFamily: 'var(--font-mono)',
                                color: 'var(--text-secondary)',
                              }}
                            >
                              {settings.customAccent}
                            </span>
                            <input
                              type="color"
                              value={settings.customAccent}
                              onChange={(e) =>
                                scheduleLiveSettingsUpdate({
                                  ...settings,
                                  customAccent: e.target.value,
                                })
                              }
                              aria-label="Pick custom accent color"
                              className="h-6 w-8 cursor-pointer rounded border-0 bg-transparent p-0"
                            />
                          </label>
                        </div>

                        <div className="flex flex-wrap items-center gap-2">
                          {ACCENT_SWATCHES.map((swatch) => {
                            const selected =
                              settings.customAccent.toLowerCase() ===
                              swatch.hex.toLowerCase();
                            return (
                              <button
                                key={swatch.hex}
                                type="button"
                                title={`${swatch.name} (${swatch.hex})`}
                                aria-label={swatch.name}
                                onClick={() =>
                                  void persistSettings({
                                    ...settings,
                                    customAccent: swatch.hex,
                                  })
                                }
                                className="flex h-6.5 w-6.5 items-center justify-center rounded-full transition-transform hover:scale-110"
                                style={{
                                  backgroundColor: swatch.hex,
                                  border: selected
                                    ? '2px solid #ffffff'
                                    : '1px solid rgba(255,255,255,0.28)',
                                  boxShadow: selected
                                    ? `0 0 0 2px ${swatch.hex}`
                                    : 'none',
                                }}
                              >
                                {selected && (
                                  <Check
                                    size={12}
                                    strokeWidth={3}
                                    color="#111318"
                                  />
                                )}
                              </button>
                            );
                          })}
                        </div>
                      </div>

                      {/* Opacity, Blur & Image Position Controls */}
                      <div
                        className="grid grid-cols-2 gap-3 pt-3"
                        style={{ borderTop: '1px solid var(--border-subtle)' }}
                      >
                        <label className="flex flex-col gap-1.5">
                          <div className="flex items-center justify-between text-[11.5px]">
                            <span className="font-medium">
                              Background Opacity
                            </span>
                            <span
                              className="tabular-nums"
                              style={{ color: 'var(--text-secondary)' }}
                            >
                              {Math.round(settings.customBgOpacity * 100)}%
                            </span>
                          </div>
                          <input
                            type="range"
                            min={0}
                            max={100}
                            step={1}
                            value={Math.round(settings.customBgOpacity * 100)}
                            onChange={(e) =>
                              scheduleLiveSettingsUpdate({
                                ...settings,
                                customBgOpacity: Number(e.target.value) / 100,
                              })
                            }
                            className="w-full accent-[var(--accent)]"
                          />
                        </label>

                        <label className="flex flex-col gap-1.5">
                          <div className="flex items-center justify-between text-[11.5px]">
                            <span className="font-medium">Background Blur</span>
                            <span
                              className="tabular-nums"
                              style={{ color: 'var(--text-secondary)' }}
                            >
                              {settings.customBgBlur}px
                            </span>
                          </div>
                          <input
                            type="range"
                            min={0}
                            max={24}
                            step={1}
                            value={settings.customBgBlur}
                            onChange={(e) =>
                              scheduleLiveSettingsUpdate({
                                ...settings,
                                customBgBlur: Number(e.target.value),
                              })
                            }
                            className="w-full accent-[var(--accent)]"
                          />
                        </label>
                      </div>

                      {/* Image Position Pills */}
                      <div className="flex items-center justify-between gap-3">
                        <span className="text-[12px] font-medium">
                          Image Framing
                        </span>
                        <div
                          className="flex items-center gap-0.5 rounded-lg p-0.5"
                          style={{
                            background: 'var(--surface-input-pill)',
                            border: '1px solid var(--border-subtle)',
                          }}
                        >
                          {BG_POSITION_OPTIONS.map((pos) => {
                            const active = settings.customBgPosition === pos.id;
                            return (
                              <button
                                key={pos.id}
                                type="button"
                                onClick={() =>
                                  void persistSettings({
                                    ...settings,
                                    customBgPosition: pos.id,
                                  })
                                }
                                className="rounded-md px-2.5 py-0.5 text-[11px] font-medium transition-colors"
                                style={{
                                  background: active
                                    ? 'var(--accent-soft)'
                                    : 'transparent',
                                  color: active
                                    ? 'var(--accent-strong)'
                                    : 'var(--text-secondary)',
                                  boxShadow: active
                                    ? 'inset 0 0 0 1px var(--accent-border)'
                                    : 'none',
                                }}
                              >
                                {pos.label}
                              </button>
                            );
                          })}
                        </div>
                      </div>

                      {/* Particle Effect Overlay */}
                      <div
                        className="flex flex-col gap-2 pt-3"
                        style={{ borderTop: '1px solid var(--border-subtle)' }}
                      >
                        <span className="text-[12px] font-medium">
                          Particle Effect Overlay
                        </span>
                        <div className="grid grid-cols-3 gap-1.5">
                          {EFFECT_OPTIONS.map((eff) => {
                            const active = settings.customEffect === eff.id;
                            return (
                              <button
                                key={eff.id}
                                type="button"
                                title={eff.description}
                                onClick={() => handleCustomEffectChange(eff.id)}
                                className="flex flex-col rounded-lg px-2.5 py-1.5 text-left transition-colors"
                                style={{
                                  background: active
                                    ? 'var(--accent-soft)'
                                    : 'var(--surface-input-pill)',
                                  border: active
                                    ? '1px solid var(--accent-border)'
                                    : '1px solid var(--border-subtle)',
                                  color: active
                                    ? 'var(--accent-strong)'
                                    : 'var(--text-primary)',
                                }}
                              >
                                <span className="truncate text-[11.5px] font-medium">
                                  {eff.label}
                                </span>
                              </button>
                            );
                          })}
                        </div>
                      </div>
                    </div>
                  </section>
                )}
              </div>
            );
          })()}

          {activeTab === 'files' && (
            <div className="flex flex-col gap-4">
              {/* Live Index Stats */}
              <section
                className="flex items-center justify-between gap-3 rounded-[10px] px-3.5 py-3"
                style={{
                  background: 'var(--surface-card)',
                  border: '1px solid var(--border-subtle)',
                }}
              >
                <div className="flex flex-col gap-1">
                  <div className="flex items-center gap-2 text-[13px] font-semibold">
                    <span>Search Index</span>
                    {indexStats.isIndexing && (
                      <span
                        className="inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[10.5px] font-medium"
                        style={{
                          background: 'var(--accent-soft)',
                          color: 'var(--accent-strong)',
                        }}
                      >
                        <Loader2 size={10} className="hydra-spin" />
                        Indexing
                      </span>
                    )}
                  </div>
                  <div
                    className="flex flex-wrap items-center gap-x-2.5 gap-y-0.5 text-[11.5px] tabular-nums"
                    style={{ color: 'var(--text-secondary)' }}
                  >
                    <span>{indexStats.appCount.toLocaleString()} apps</span>
                    <span>·</span>
                    <span>{indexStats.fileCount.toLocaleString()} files</span>
                    {indexStats.lastIndexedAt && (
                      <>
                        <span>·</span>
                        <span style={{ color: 'var(--text-muted)' }}>
                          Updated {formatRelativeTime(indexStats.lastIndexedAt)}
                        </span>
                      </>
                    )}
                  </div>
                </div>

                <button
                  type="button"
                  disabled={reindexing || indexStats.isIndexing}
                  onClick={() => void handleReindex()}
                  className="flex h-8 shrink-0 items-center gap-1.5 rounded-lg px-3 text-[12px] font-medium transition-colors disabled:opacity-55"
                  style={{
                    background: 'var(--accent-soft)',
                    border: '1px solid var(--accent-border)',
                    color: 'var(--accent-strong)',
                  }}
                >
                  <RefreshCw
                    size={13}
                    className={
                      reindexing || indexStats.isIndexing ? 'hydra-spin' : ''
                    }
                  />
                  <span>Reindex Now</span>
                </button>
              </section>

              {/* Indexed Folders */}
              <section className="flex flex-col gap-2">
                <div className="flex items-center justify-between">
                  <h3
                    className="m-0 text-[11px] font-semibold uppercase tracking-[0.07em]"
                    style={{ color: 'var(--text-muted)' }}
                  >
                    Indexed Folders ({settings.indexedFolders.length})
                  </h3>
                  <button
                    type="button"
                    onClick={() => void handleAddFolder()}
                    className="flex h-7 items-center gap-1.5 rounded-md px-2.5 text-[11.5px] font-medium transition-colors"
                    style={{
                      background: 'var(--surface-input-pill)',
                      border: '1px solid var(--border-subtle)',
                      color: 'var(--text-primary)',
                    }}
                  >
                    <FolderPlus size={13} />
                    <span>Add Folder</span>
                  </button>
                </div>

                <div
                  className="flex flex-col divide-y rounded-[10px]"
                  style={{
                    background: 'var(--surface-card)',
                    border: '1px solid var(--border-subtle)',
                  }}
                >
                  {settings.indexedFolders.length === 0 ? (
                    <div
                      className="px-3.5 py-4 text-center text-[12px]"
                      style={{ color: 'var(--text-muted)' }}
                    >
                      No folders configured yet. Click &ldquo;Add Folder&rdquo; to
                      begin indexing.
                    </div>
                  ) : (
                    settings.indexedFolders.map((folder) => (
                      <div
                        key={folder}
                        className="flex items-center justify-between gap-2 px-3 py-2"
                        style={{ borderColor: 'var(--border-subtle)' }}
                      >
                        <div className="flex min-w-0 items-center gap-2">
                          <FolderOpen
                            size={14}
                            className="shrink-0"
                            style={{ color: 'var(--accent)' }}
                          />
                          <span
                            className="truncate text-[12px]"
                            style={{
                              fontFamily: 'var(--font-mono)',
                              color: 'var(--text-primary)',
                            }}
                            title={folder}
                          >
                            {folder}
                          </span>
                        </div>

                        <button
                          type="button"
                          onClick={() => handleRemoveFolder(folder)}
                          title="Remove folder"
                          className="flex h-6 w-6 shrink-0 items-center justify-center rounded-md transition-colors hover:bg-[var(--danger-soft)]"
                          style={{ color: 'var(--text-muted)' }}
                        >
                          <Trash2 size={13} />
                        </button>
                      </div>
                    ))
                  )}
                </div>
              </section>

              {/* Ignore Patterns */}
              <section className="flex flex-col gap-2">
                <h3
                  className="m-0 text-[11px] font-semibold uppercase tracking-[0.07em]"
                  style={{ color: 'var(--text-muted)' }}
                >
                  Ignore Patterns
                </h3>

                <div
                  className="flex flex-col gap-2.5 rounded-[10px] p-3"
                  style={{
                    background: 'var(--surface-card)',
                    border: '1px solid var(--border-subtle)',
                  }}
                >
                  <div className="flex flex-wrap gap-1.5">
                    {settings.ignorePatterns.map((pattern) => (
                      <span
                        key={pattern}
                        className="inline-flex items-center gap-1 rounded-md px-2 py-0.5 text-[11.5px]"
                        style={{
                          fontFamily: 'var(--font-mono)',
                          background: 'var(--surface-input-pill)',
                          border: '1px solid var(--border-subtle)',
                          color: 'var(--text-primary)',
                        }}
                      >
                        <span>{pattern}</span>
                        <button
                          type="button"
                          onClick={() => handleRemoveIgnorePattern(pattern)}
                          aria-label={`Remove pattern ${pattern}`}
                          className="flex h-3.5 w-3.5 items-center justify-center rounded border-0 bg-transparent p-0 opacity-70 hover:opacity-100"
                        >
                          <X size={11} />
                        </button>
                      </span>
                    ))}
                  </div>

                  <div className="flex items-center gap-2">
                    <input
                      type="text"
                      value={newIgnorePattern}
                      onChange={(e) => setNewIgnorePattern(e.target.value)}
                      onKeyDown={handlePatternKeyDown}
                      placeholder="Add pattern (e.g. .next, vendor, *.tmp)"
                      className="h-8 min-w-0 flex-1 rounded-lg px-2.5 text-[12px] outline-none placeholder:text-[color:var(--text-placeholder)]"
                      style={{
                        fontFamily: 'var(--font-mono)',
                        background: 'var(--surface-input-pill)',
                        border: '1px solid var(--border-subtle)',
                      }}
                    />
                    <button
                      type="button"
                      onClick={handleAddIgnorePattern}
                      disabled={!newIgnorePattern.trim()}
                      className="flex h-8 items-center gap-1 rounded-lg px-3 text-[12px] font-medium disabled:opacity-45"
                      style={{
                        background: 'var(--accent-soft)',
                        border: '1px solid var(--accent-border)',
                        color: 'var(--accent-strong)',
                      }}
                    >
                      <Plus size={13} />
                      <span>Add</span>
                    </button>
                  </div>
                </div>
              </section>
            </div>
          )}

          {activeTab === 'clipboard' && (
            <div className="flex flex-col gap-4">
              {/* General Clipboard Options */}
              <section
                className="flex flex-col divide-y rounded-[10px]"
                style={{
                  background: 'var(--surface-card)',
                  border: '1px solid var(--border-subtle)',
                }}
              >
                <div className="flex items-center justify-between gap-3 px-3.5 py-2.5">
                  <div>
                    <div className="text-[13px] font-medium">
                      Enable Clipboard History
                    </div>
                    <div
                      className="mt-0.5 text-[11.5px]"
                      style={{ color: 'var(--text-muted)' }}
                    >
                      Automatically record copied text, colors, and screenshots
                    </div>
                  </div>
                  <ToggleSwitch
                    checked={settings.clipboardEnabled}
                    ariaLabel="Enable Clipboard History"
                    onChange={(clipboardEnabled) =>
                      void persistSettings({ ...settings, clipboardEnabled })
                    }
                  />
                </div>

                <div
                  className="flex items-center justify-between gap-3 px-3.5 py-2.5"
                  style={{ borderColor: 'var(--border-subtle)' }}
                >
                  <div>
                    <div className="text-[13px] font-medium">
                      Maximum Unpinned Items
                    </div>
                    <div
                      className="mt-0.5 text-[11.5px]"
                      style={{ color: 'var(--text-muted)' }}
                    >
                      Keep between 50 and 2,000 recent entries (pinned items are
                      never evicted)
                    </div>
                  </div>

                  <input
                    type="number"
                    min={50}
                    max={2000}
                    step={50}
                    value={maxItemsInput}
                    onChange={(e) => setMaxItemsInput(e.target.value)}
                    onBlur={handleCommitMaxItems}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter') {
                        e.preventDefault();
                        handleCommitMaxItems();
                      }
                    }}
                    className="h-8 w-24 rounded-lg px-2.5 text-right text-[12.5px] font-medium tabular-nums outline-none"
                    style={{
                      background: 'var(--surface-input-pill)',
                      border: '1px solid var(--border-subtle)',
                    }}
                  />
                </div>
              </section>

              {/* Excluded Apps */}
              <section className="flex flex-col gap-2">
                <div className="flex items-center gap-1.5">
                  <Shield size={12} style={{ color: 'var(--text-muted)' }} />
                  <h3
                    className="m-0 text-[11px] font-semibold uppercase tracking-[0.07em]"
                    style={{ color: 'var(--text-muted)' }}
                  >
                    Excluded Applications (Privacy)
                  </h3>
                </div>

                <div
                  className="flex flex-col gap-2.5 rounded-[10px] p-3"
                  style={{
                    background: 'var(--surface-card)',
                    border: '1px solid var(--border-subtle)',
                  }}
                >
                  <p
                    className="m-0 text-[11.5px]"
                    style={{ color: 'var(--text-muted)' }}
                  >
                    Copies originating from these apps will never be stored in
                    clipboard history.
                  </p>

                  <div className="flex flex-wrap gap-1.5">
                    {settings.clipboardExcludedApps.map((appName) => (
                      <span
                        key={appName}
                        className="inline-flex items-center gap-1 rounded-md px-2 py-0.5 text-[11.5px] font-medium"
                        style={{
                          background: 'var(--surface-input-pill)',
                          border: '1px solid var(--border-subtle)',
                          color: 'var(--text-primary)',
                        }}
                      >
                        <span>{appName}</span>
                        <button
                          type="button"
                          onClick={() => handleRemoveExcludedApp(appName)}
                          aria-label={`Remove ${appName}`}
                          className="flex h-3.5 w-3.5 items-center justify-center rounded border-0 bg-transparent p-0 opacity-70 hover:opacity-100"
                        >
                          <X size={11} />
                        </button>
                      </span>
                    ))}
                  </div>

                  <div className="flex items-center gap-2">
                    <input
                      type="text"
                      value={newExcludedApp}
                      onChange={(e) => setNewExcludedApp(e.target.value)}
                      onKeyDown={handleExcludedAppKeyDown}
                      placeholder="Add process or app name (e.g. KeePassXC)"
                      className="h-8 min-w-0 flex-1 rounded-lg px-2.5 text-[12px] outline-none placeholder:text-[color:var(--text-placeholder)]"
                      style={{
                        background: 'var(--surface-input-pill)',
                        border: '1px solid var(--border-subtle)',
                      }}
                    />
                    <button
                      type="button"
                      onClick={handleAddExcludedApp}
                      disabled={!newExcludedApp.trim()}
                      className="flex h-8 items-center gap-1 rounded-lg px-3 text-[12px] font-medium disabled:opacity-45"
                      style={{
                        background: 'var(--accent-soft)',
                        border: '1px solid var(--accent-border)',
                        color: 'var(--accent-strong)',
                      }}
                    >
                      <Plus size={13} />
                      <span>Add</span>
                    </button>
                  </div>
                </div>
              </section>

              {/* Danger Zone */}
              <section
                className="flex items-center justify-between gap-3 rounded-[10px] px-3.5 py-3"
                style={{
                  background: 'var(--danger-soft)',
                  border: '1px solid var(--danger-border)',
                }}
              >
                <div>
                  <div
                    className="text-[13px] font-semibold"
                    style={{ color: 'var(--danger)' }}
                  >
                    Clear Unpinned History
                  </div>
                  <div
                    className="mt-0.5 text-[11.5px]"
                    style={{ color: 'var(--text-secondary)' }}
                  >
                    Permanently remove all unpinned clipboard items and cached
                    images
                  </div>
                </div>
                <button
                  type="button"
                  onClick={handleClearClipboardHistory}
                  className="flex h-8 shrink-0 items-center gap-1.5 rounded-lg px-3 text-[12px] font-semibold text-white transition-opacity hover:opacity-90"
                  style={{ background: 'var(--danger-strong)' }}
                >
                  <Trash2 size={13} />
                  <span>Clear History</span>
                </button>
              </section>
            </div>
          )}

          {activeTab === 'quicklinks' && (
            <div className="flex flex-col gap-3">
              <div className="flex items-center justify-between">
                <div>
                  <h3
                    className="m-0 text-[11px] font-semibold uppercase tracking-[0.07em]"
                    style={{ color: 'var(--text-muted)' }}
                  >
                    Quicklinks & Bangs ({visibleQuicklinks.length})
                  </h3>
                  <p
                    className="mt-0.5 mb-0 text-[11.5px]"
                    style={{ color: 'var(--text-muted)' }}
                  >
                    Type a keyword followed by a query in Root Search (e.g.{' '}
                    <code style={{ fontFamily: 'var(--font-mono)' }}>
                      gh tauri
                    </code>
                    )
                  </p>
                </div>

                <button
                  type="button"
                  onClick={() => setEditingLink({ ...EMPTY_QUICKLINK })}
                  className="flex h-8 shrink-0 items-center gap-1.5 rounded-lg px-3 text-[12px] font-medium"
                  style={{
                    background: 'var(--accent-soft)',
                    border: '1px solid var(--accent-border)',
                    color: 'var(--accent-strong)',
                  }}
                >
                  <Plus size={13} />
                  <span>New Quicklink</span>
                </button>
              </div>

              <div
                className="flex flex-col divide-y rounded-[10px]"
                style={{
                  background: 'var(--surface-card)',
                  border: '1px solid var(--border-subtle)',
                }}
              >
                {loadingQuicklinks ? (
                  <div
                    className="flex items-center justify-center gap-2 py-8 text-[12px]"
                    style={{ color: 'var(--text-muted)' }}
                  >
                    <Loader2 size={14} className="hydra-spin" />
                    <span>Loading quicklinks...</span>
                  </div>
                ) : visibleQuicklinks.length === 0 ? (
                  <div
                    className="py-8 text-center text-[12px]"
                    style={{ color: 'var(--text-muted)' }}
                  >
                    {quicklinkFilter.trim()
                      ? `No quicklinks matching "${quicklinkFilter.trim()}"`
                      : 'No quicklinks configured yet.'}
                  </div>
                ) : (
                  visibleQuicklinks.map((link) => (
                    <div
                      key={link.id}
                      className="flex items-center justify-between gap-2.5 px-3 py-2"
                      style={{ borderColor: 'var(--border-subtle)' }}
                    >
                      <div className="flex min-w-0 items-center gap-2.5">
                        <div
                          className="flex h-7 w-7 shrink-0 items-center justify-center rounded-[7px]"
                          style={{
                            background: 'var(--icon-well-bg)',
                            color: 'var(--accent)',
                          }}
                        >
                          <LucideIconByName
                            name={link.icon ?? 'globe'}
                            size={14}
                          />
                        </div>

                        <div className="min-w-0">
                          <div className="flex items-center gap-1.5">
                            <span className="truncate text-[12.5px] font-medium">
                              {link.name}
                            </span>
                            <span
                              className="rounded px-1.5 py-0.5 text-[10.5px] font-semibold"
                              style={{
                                fontFamily: 'var(--font-mono)',
                                background: 'var(--accent-soft)',
                                color: 'var(--accent-strong)',
                              }}
                            >
                              {link.keyword}
                            </span>
                            {link.builtIn && (
                              <span
                                className="rounded px-1.5 py-0.5 text-[10px]"
                                style={{
                                  background: 'var(--surface-input-pill)',
                                  color: 'var(--text-muted)',
                                }}
                              >
                                Built-in
                              </span>
                            )}
                          </div>

                          <div
                            className="mt-0.5 truncate text-[11px]"
                            style={{
                              fontFamily: 'var(--font-mono)',
                              color: 'var(--text-muted)',
                            }}
                            title={link.urlTemplate}
                          >
                            {link.urlTemplate}
                          </div>
                        </div>
                      </div>

                      <div className="flex shrink-0 items-center gap-1">
                        <button
                          type="button"
                          onClick={() =>
                            setEditingLink({
                              id: link.id,
                              name: link.name,
                              keyword: link.keyword,
                              urlTemplate: link.urlTemplate,
                              icon: link.icon ?? 'globe',
                              builtIn: link.builtIn,
                            })
                          }
                          title="Edit quicklink"
                          className="flex h-6 w-6 items-center justify-center rounded-md transition-colors hover:bg-[var(--surface-hover)]"
                          style={{ color: 'var(--text-secondary)' }}
                        >
                          <Pencil size={12} />
                        </button>

                        {!link.builtIn && (
                          <button
                            type="button"
                            onClick={() => handleDeleteQuicklink(link)}
                            title="Delete quicklink"
                            className="flex h-6 w-6 items-center justify-center rounded-md transition-colors hover:bg-[var(--danger-soft)]"
                            style={{ color: 'var(--danger)' }}
                          >
                            <Trash2 size={12} />
                          </button>
                        )}
                      </div>
                    </div>
                  ))
                )}
              </div>
            </div>
          )}
        </div>
      </div>

      {/* Native <dialog> Modal for Add / Edit Quicklink */}
      <dialog
        ref={quicklinkDialogRef}
        closedby="any"
        onClose={() => {
          if (editingLink !== null) {
            setEditingLink(null);
          }
        }}
        aria-labelledby="hydra-ql-dialog-title"
        className="hydra-confirm-dialog"
      >
        {editingLink && (
          <form onSubmit={(e) => void handleSaveQuicklink(e)}>
            <div className="px-5 pt-4 pb-3">
              <h2
                id="hydra-ql-dialog-title"
                className="m-0 text-[14.5px] font-semibold"
                style={{ color: 'var(--text-primary)' }}
              >
                {editingLink.id ? 'Edit Quicklink' : 'New Quicklink'}
              </h2>

              <div className="mt-3.5 flex flex-col gap-3">
                <div className="grid grid-cols-[1fr_110px] gap-2.5">
                  <label className="flex flex-col gap-1 text-[11.5px] font-medium">
                    <span style={{ color: 'var(--text-secondary)' }}>Name</span>
                    <input
                      type="text"
                      required
                      autoFocus
                      value={editingLink.name}
                      onChange={(e) =>
                        setEditingLink({ ...editingLink, name: e.target.value })
                      }
                      placeholder="GitHub Issues"
                      className="h-8 rounded-lg px-2.5 text-[12.5px] outline-none"
                      style={{
                        background: 'var(--surface-input-pill)',
                        border: '1px solid var(--border-subtle)',
                      }}
                    />
                  </label>

                  <label className="flex flex-col gap-1 text-[11.5px] font-medium">
                    <span style={{ color: 'var(--text-secondary)' }}>
                      Keyword
                    </span>
                    <input
                      type="text"
                      required
                      value={editingLink.keyword}
                      onChange={(e) =>
                        setEditingLink({
                          ...editingLink,
                          keyword: e.target.value.replace(/\s+/g, ''),
                        })
                      }
                      placeholder="ghi"
                      className="h-8 rounded-lg px-2.5 text-[12.5px] outline-none"
                      style={{
                        fontFamily: 'var(--font-mono)',
                        background: 'var(--surface-input-pill)',
                        border: '1px solid var(--border-subtle)',
                      }}
                    />
                  </label>
                </div>

                <label className="flex flex-col gap-1 text-[11.5px] font-medium">
                  <span style={{ color: 'var(--text-secondary)' }}>
                    URL Template
                  </span>
                  <input
                    type="text"
                    required
                    value={editingLink.urlTemplate}
                    onChange={(e) =>
                      setEditingLink({
                        ...editingLink,
                        urlTemplate: e.target.value,
                      })
                    }
                    placeholder="https://github.com/search?q={query}"
                    className="h-8 rounded-lg px-2.5 text-[12px] outline-none"
                    style={{
                      fontFamily: 'var(--font-mono)',
                      background: 'var(--surface-input-pill)',
                      border: '1px solid var(--border-subtle)',
                    }}
                  />
                  <span
                    className="text-[11px] font-normal"
                    style={{ color: 'var(--text-muted)' }}
                  >
                    Use{' '}
                    <code style={{ fontFamily: 'var(--font-mono)' }}>
                      {'{query}'}
                    </code>{' '}
                    where your search term should be inserted.
                  </span>
                </label>

                <div className="flex flex-col gap-1.5">
                  <span
                    className="text-[11.5px] font-medium"
                    style={{ color: 'var(--text-secondary)' }}
                  >
                    Icon
                  </span>
                  <div className="flex flex-wrap gap-1.5">
                    {QUICKLINK_ICONS.map((iconName) => {
                      const active = editingLink.icon === iconName;
                      return (
                        <button
                          key={iconName}
                          type="button"
                          onClick={() =>
                            setEditingLink({ ...editingLink, icon: iconName })
                          }
                          title={iconName}
                          className="flex h-7 w-7 items-center justify-center rounded-md transition-colors"
                          style={{
                            background: active
                              ? 'var(--accent-soft)'
                              : 'var(--surface-input-pill)',
                            border: active
                              ? '1px solid var(--accent-border)'
                              : '1px solid transparent',
                            color: active
                              ? 'var(--accent-strong)'
                              : 'var(--text-secondary)',
                          }}
                        >
                          <LucideIconByName name={iconName} size={14} />
                        </button>
                      );
                    })}
                  </div>
                </div>
              </div>
            </div>

            <div
              className="flex items-center justify-end gap-2 px-5 py-3"
              style={{
                background: 'var(--footer-bg)',
                borderTop: '1px solid var(--border-subtle)',
              }}
            >
              <button
                type="button"
                onClick={() => setEditingLink(null)}
                className="h-8 rounded-lg px-3.5 text-[12.5px] font-medium"
                style={{
                  background: 'var(--surface-input-pill)',
                  border: '1px solid var(--border-subtle)',
                  color: 'var(--text-primary)',
                }}
              >
                Cancel
              </button>
              <button
                type="submit"
                disabled={savingLink}
                className="h-8 rounded-lg px-3.5 text-[12.5px] font-semibold text-white disabled:opacity-50"
                style={{ background: 'var(--accent)' }}
              >
                {savingLink ? 'Saving...' : 'Save Quicklink'}
              </button>
            </div>
          </form>
        )}
      </dialog>
    </div>
  );
}

export default SettingsView;
