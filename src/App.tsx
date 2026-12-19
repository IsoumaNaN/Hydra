import { useEffect } from 'react';
import { ActionsPopover } from './components/ActionsPopover';
import { ConfirmDialog } from './components/ConfirmDialog';
import { FooterBar } from './components/FooterBar';
import { ThemeBackdrop } from './components/ThemeBackdrop';
import { Toast } from './components/Toast';
import { matchesShortcut } from './lib/keyboard';
import { subscribeHydraEvents } from './lib/tauri';
import { useLauncherStore } from './store/useLauncherStore';
import { ClipboardView } from './views/ClipboardView';
import { FileSearchView } from './views/FileSearchView';
import { ProcessManagerView } from './views/ProcessManagerView';
import { RootSearchView } from './views/RootSearchView';
import { SettingsView } from './views/SettingsView';
import { WindowSwitcherView } from './views/WindowSwitcherView';

export function App() {
  const currentScope = useLauncherStore((s) => s.currentScope);
  const settings = useLauncherStore((s) => s.settings);

  // Boot: load settings/index stats & wire Tauri events
  useEffect(() => {
    const store = useLauncherStore.getState();
    void store.loadInitialData();
    void store.runSearch('', 'root');

    let disposed = false;
    let unlisten: (() => void) | null = null;

    void subscribeHydraEvents({
      onOpened: (scope) => {
        useLauncherStore.getState().handleWindowOpened(scope);
      },
      onNavigate: (scope, query) => {
        useLauncherStore.getState().navigateScope(scope, query ?? '');
      },
      onIndexUpdated: (stats) => {
        useLauncherStore.getState().setIndexStats(stats);
      },
      onToast: ({ message, tone }) => {
        useLauncherStore.getState().showToast(message, tone ?? 'info');
      },
      onSettingsUpdated: (updated) => {
        useLauncherStore.getState().setSettings(updated);
      },
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlisten = fn;
      }
    });

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  // Global keyboard controller
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const state = useLauncherStore.getState();

      // Native <dialog> owns keyboard events while open
      if (state.confirmState !== null) {
        return;
      }

      // If ActionsPopover is open, let it own arrows/Enter; handle fallback Esc/Ctrl+K
      if (state.actionsOpen) {
        if (e.key === 'Escape' || (e.ctrlKey && e.key.toLowerCase() === 'k')) {
          e.preventDefault();
          state.setActionsOpen(false);
        }
        return;
      }

      // Ctrl+, toggles Settings view
      if (e.ctrlKey && !e.altKey && !e.shiftKey && e.key === ',') {
        e.preventDefault();
        if (state.currentScope === 'settings') {
          state.popScope();
        } else {
          state.pushScope('settings');
        }
        return;
      }

      // Ctrl+K opens ActionsPopover
      if (e.ctrlKey && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        state.toggleActions();
        return;
      }

      // Escape cascade: close ActionsPopover -> pop sub-view -> clear query -> hide_window
      if (e.key === 'Escape' && !e.ctrlKey && !e.altKey && !e.shiftKey) {
        e.preventDefault();
        if (state.currentScope !== 'root') {
          state.popScope();
        } else if (state.query.length > 0) {
          state.setQuery('');
          state.requestInputFocus();
        } else {
          void state.hideLauncher();
        }
        return;
      }

      // Root Search keyboard navigation & actions
      if (state.currentScope !== 'root') {
        return;
      }

      const selectedItem =
        state.selectedIndex >= 0 ? state.items[state.selectedIndex] : undefined;

      if (
        e.key === 'ArrowDown' ||
        (e.ctrlKey && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'n')
      ) {
        e.preventDefault();
        state.moveSelection(1);
        return;
      }

      if (e.key === 'ArrowUp') {
        e.preventDefault();
        state.moveSelection(-1);
        return;
      }

      if (e.ctrlKey && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'p') {
        const claimedByItem = selectedItem?.actions.find((action) =>
          matchesShortcut(e, action.shortcut),
        );
        e.preventDefault();
        if (selectedItem && claimedByItem) {
          void state.executeItemAction(selectedItem, claimedByItem);
        } else {
          state.moveSelection(-1);
        }
        return;
      }

      if (e.key === 'Enter') {
        if (e.ctrlKey && !e.altKey && !e.shiftKey) {
          e.preventDefault();
          const claimedByItem = selectedItem?.actions.find((action) =>
            matchesShortcut(e, action.shortcut),
          );
          if (selectedItem && claimedByItem) {
            void state.executeItemAction(selectedItem, claimedByItem);
          } else {
            void state.executeSecondarySelection();
          }
          return;
        }
        if (!e.ctrlKey && !e.altKey && !e.shiftKey) {
          e.preventDefault();
          void state.executePrimarySelection();
          return;
        }
      }

      if (e.key === 'Tab' && !e.ctrlKey && !e.altKey && !e.shiftKey) {
        if (
          selectedItem &&
          (selectedItem.providerId === 'hydra' ||
            selectedItem.providerId === 'builtin')
        ) {
          e.preventDefault();
          void state.executePrimarySelection();
          return;
        }
      }

      // Match secondary item-level declared shortcuts (e.g. Ctrl+O, Ctrl+Shift+C, Ctrl+P)
      if (selectedItem && selectedItem.actions.length > 0) {
        for (const action of selectedItem.actions) {
          if (
            action.shortcut &&
            action.shortcut.toLowerCase() !== 'enter' &&
            matchesShortcut(e, action.shortcut)
          ) {
            e.preventDefault();
            void state.executeItemAction(selectedItem, action);
            return;
          }
        }
      }
    };

    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  const renderActiveView = () => {
    switch (currentScope) {
      case 'files':
        return <FileSearchView />;
      case 'clipboard':
        return <ClipboardView />;
      case 'windows':
        return <WindowSwitcherView />;
      case 'processes':
        return <ProcessManagerView />;
      case 'settings':
        return <SettingsView />;
      case 'root':
      default:
        return <RootSearchView />;
    }
  };

  return (
    <main className="hydra-shell">
      <ThemeBackdrop
        preset={settings.themePreset}
        effectsEnabled={settings.themeEffects}
        customBgImage={settings.customBgImage}
        customBgOpacity={settings.customBgOpacity}
        customBgBlur={settings.customBgBlur}
        customBgPosition={settings.customBgPosition}
        customEffect={settings.customEffect}
        customAccent={settings.customAccent}
      />
      <div className="hydra-shell-foreground">
        {renderActiveView()}
        <FooterBar />
        <ActionsPopover />
        <ConfirmDialog />
        <Toast />
      </div>
    </main>
  );
}

export default App;
