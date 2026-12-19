import { useEffect, useRef } from 'react';
import { AlertTriangle } from 'lucide-react';
import { useLauncherStore } from '../store/useLauncherStore';

export function ConfirmDialog() {
  const dialogRef = useRef<HTMLDialogElement>(null);
  const cancelBtnRef = useRef<HTMLButtonElement>(null);

  const confirmState = useLauncherStore((s) => s.confirmState);
  const closeConfirm = useLauncherStore((s) => s.closeConfirm);
  const confirmPendingAction = useLauncherStore((s) => s.confirmPendingAction);

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;

    if (confirmState) {
      if (!dialog.open) {
        dialog.showModal();
      }
      requestAnimationFrame(() => {
        cancelBtnRef.current?.focus();
      });
    } else if (dialog.open) {
      dialog.close();
    }
  }, [confirmState]);

  const handleClose = () => {
    if (useLauncherStore.getState().confirmState !== null) {
      closeConfirm();
    }
  };

  return (
    <dialog
      ref={dialogRef}
      closedby="any"
      onClose={handleClose}
      aria-labelledby="hydra-confirm-title"
      aria-describedby="hydra-confirm-desc"
      className="hydra-confirm-dialog"
    >
      {confirmState && (
        <div className="flex flex-col">
          <div className="flex items-start gap-3.5 px-5 pt-5 pb-4">
            <div
              className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl"
              style={{
                background: confirmState.destructive === false
                  ? 'var(--accent-soft)'
                  : 'var(--danger-soft)',
                border: confirmState.destructive === false
                  ? '1px solid var(--accent-border)'
                  : '1px solid var(--danger-border)',
                color: confirmState.destructive === false
                  ? 'var(--accent)'
                  : 'var(--danger)',
              }}
            >
              <AlertTriangle size={19} strokeWidth={2} />
            </div>

            <div className="min-w-0 flex-1">
              <h2
                id="hydra-confirm-title"
                className="m-0 text-[14.5px] font-semibold leading-snug"
                style={{ color: 'var(--text-primary)' }}
              >
                {confirmState.title}
              </h2>
              <p
                id="hydra-confirm-desc"
                className="mt-1.5 mb-0 text-[12.5px] leading-relaxed"
                style={{ color: 'var(--text-secondary)' }}
              >
                {confirmState.message}
              </p>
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
              ref={cancelBtnRef}
              type="button"
              autoFocus
              onClick={closeConfirm}
              className="h-8 rounded-lg px-3.5 text-[12.5px] font-medium transition-colors"
              style={{
                background: 'var(--surface-input-pill)',
                border: '1px solid var(--border-subtle)',
                color: 'var(--text-primary)',
              }}
            >
              Cancel
            </button>

            <button
              type="button"
              onClick={() => void confirmPendingAction()}
              className="h-8 rounded-lg px-3.5 text-[12.5px] font-semibold text-white transition-opacity hover:opacity-92"
              style={{
                background: confirmState.destructive === false
                  ? 'var(--accent)'
                  : 'var(--danger-strong)',
              }}
            >
              {confirmState.confirmLabel ?? 'Confirm'}
            </button>
          </div>
        </div>
      )}
    </dialog>
  );
}
