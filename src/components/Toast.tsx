import { AlertCircle, AlertTriangle, CheckCircle2, Info } from 'lucide-react';
import { useLauncherStore } from '../store/useLauncherStore';

export function Toast() {
  const toast = useLauncherStore((s) => s.toast);
  const dismissToast = useLauncherStore((s) => s.dismissToast);

  if (!toast) return null;

  const Icon =
    toast.tone === 'success'
      ? CheckCircle2
      : toast.tone === 'warning'
        ? AlertTriangle
        : toast.tone === 'error'
          ? AlertCircle
          : Info;

  const iconColor =
    toast.tone === 'success'
      ? 'var(--success)'
      : toast.tone === 'warning'
        ? 'var(--warning)'
        : toast.tone === 'error'
          ? 'var(--danger)'
          : 'var(--accent)';

  return (
    <div
      key={toast.id}
      role="status"
      aria-live="polite"
      onClick={dismissToast}
      className="hydra-toast fixed bottom-[52px] left-1/2 z-50 flex max-w-[460px] items-center gap-2 rounded-full px-3.5 py-1.5 text-[12.5px] font-medium cursor-pointer"
      style={{
        transform: 'translateX(-50%)',
        background: 'var(--surface-elevated)',
        border: '1px solid var(--border-popover)',
        color: 'var(--text-primary)',
        boxShadow: 'var(--shadow-toast)',
        backdropFilter: 'blur(18px) saturate(1.4)',
      }}
    >
      <Icon size={14} strokeWidth={2.2} style={{ color: iconColor }} className="shrink-0" />
      <span className="truncate">{toast.message}</span>
    </div>
  );
}
