import * as React from 'react';
import { ShieldAlert } from 'lucide-react';

export type TerminalMode = 'ask' | 'readonly' | 'auto';

export interface PendingApproval {
  id: string;
  command: string;
  reason: string;
}

type StorageBridge = { hasStorageAccess?: () => boolean; requestStorageAccess?: () => void };

/** มีเฉพาะในแอป Android (MainActivity.FloatingBridge) */
function storageBridge(): StorageBridge | null {
  const b = (window as unknown as { RyzexNative?: StorageBridge }).RyzexNative;
  return b && typeof b.hasStorageAccess === 'function' ? b : null;
}

interface Props {
  pending: PendingApproval | null;
  onApprove: (p: PendingApproval) => void;
  onDismiss: (p: PendingApproval) => void;
  /** ข้อความล่าสุดเพิ่งเจอ permission denied */
  permissionHint: boolean;
}

/** แถบเล็กเหนือช่องพิมพ์: โผล่เฉพาะตอนมีเรื่องให้ตัดสินใจ ปกติไม่แสดงอะไร */
export function TerminalSafetyBar({ pending, onApprove, onDismiss, permissionHint }: Props) {
  const bridge = storageBridge();
  const [granted, setGranted] = React.useState<boolean>(() => (bridge ? Boolean(bridge.hasStorageAccess?.()) : true));

  // กลับมาจากหน้าตั้งค่าของเครื่อง → เช็กสิทธิ์ใหม่
  React.useEffect(() => {
    if (!bridge) return;
    const recheck = () => setGranted(Boolean(bridge.hasStorageAccess?.()));
    window.addEventListener('focus', recheck);
    document.addEventListener('visibilitychange', recheck);
    return () => {
      window.removeEventListener('focus', recheck);
      document.removeEventListener('visibilitychange', recheck);
    };
  }, [bridge]);

  const showPermission = Boolean(bridge) && !granted && permissionHint && !pending;
  if (!pending && !showPermission) return null;

  return (
    <div className="mb-2">
      {pending && (
        <div className="flex items-center gap-2 rounded-xl border border-amber-500/50 bg-amber-500/10 px-3 py-2">
          <ShieldAlert className="size-4 shrink-0 text-amber-300" />
          <p className="min-w-0 flex-1 truncate text-[12px] text-amber-200" title={`$ ${pending.command}\n${pending.reason}`}>
            {pending.reason}
          </p>
          <button
            type="button"
            onClick={() => onApprove(pending)}
            className="h-8 shrink-0 rounded-lg bg-amber-500 px-3 text-[12px] font-semibold text-zinc-950 hover:bg-amber-400"
          >
            รัน
          </button>
          <button
            type="button"
            onClick={() => onDismiss(pending)}
            className="h-8 shrink-0 rounded-lg border border-[var(--line-strong)] px-3 text-[12px] text-[var(--muted)] hover:text-[var(--text)]"
          >
            ไม่รัน
          </button>
        </div>
      )}
      {showPermission && (
        <div className="flex items-center gap-2 rounded-xl border border-sky-500/40 bg-sky-500/10 px-3 py-2">
          <p className="min-w-0 flex-1 text-[12px] text-[var(--muted)]">ต้องอนุญาตไฟล์ก่อนเปิด /sdcard</p>
          <button
            type="button"
            onClick={() => bridge?.requestStorageAccess?.()}
            className="h-8 shrink-0 rounded-lg bg-sky-500 px-3 text-[12px] font-semibold text-white hover:bg-sky-400"
          >
            อนุญาต
          </button>
        </div>
      )}
    </div>
  );
}
