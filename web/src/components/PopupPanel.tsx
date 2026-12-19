import * as React from 'react';
import { createPortal } from 'react-dom';
import { X } from 'lucide-react';
import { cn } from '../framework/primitives';

const MOBILE_QUERY = '(max-width: 639px)';

export function useIsMobile(): boolean {
  const [mobile, setMobile] = React.useState(
    () => typeof window !== 'undefined' && window.matchMedia(MOBILE_QUERY).matches
  );
  React.useEffect(() => {
    const mq = window.matchMedia(MOBILE_QUERY);
    const onChange = () => setMobile(mq.matches);
    onChange();
    mq.addEventListener('change', onChange);
    return () => mq.removeEventListener('change', onChange);
  }, []);
  return mobile;
}

interface PopupPanelProps {
  open: boolean;
  onClose: () => void;
  /** Wrapper that contains both the toggle button and (on desktop) the panel. */
  wrapperRef: React.RefObject<HTMLElement | null>;
  /** Positioning classes for the desktop dropdown (absolute, right-0, top-11 ...). */
  className?: string;
  /** Shown in the header of the mobile bottom sheet. */
  title: string;
  subtitle?: string;
  children: React.ReactNode;
}

/**
 * Desktop (>= 640px): a normal absolute dropdown under its button.
 * Mobile (< 640px): a bottom sheet rendered in a portal, so it can never
 * overflow the screen, with a close button and a tap-to-close backdrop.
 */
export function PopupPanel({
  open,
  onClose,
  wrapperRef,
  className,
  title,
  subtitle,
  children,
}: PopupPanelProps) {
  const isMobile = useIsMobile();

  React.useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    const onDown = (e: PointerEvent) => {
      // On mobile the backdrop handles closing (avoids ghost clicks).
      if (isMobile) return;
      if (wrapperRef.current?.contains(e.target as Node)) return;
      onClose();
    };
    window.addEventListener('keydown', onKey);
    window.addEventListener('pointerdown', onDown);
    return () => {
      window.removeEventListener('keydown', onKey);
      window.removeEventListener('pointerdown', onDown);
    };
  }, [open, isMobile, onClose, wrapperRef]);

  if (!open) return null;

  if (isMobile) {
    return createPortal(
      <div className="fixed inset-0 z-[70] flex flex-col justify-end">
        <div className="absolute inset-0 bg-black/40 backdrop-blur-[1px]" onClick={onClose} aria-hidden="true" />
        <div
          role="dialog"
          aria-label={title}
          className="relative flex max-h-[85dvh] flex-col overflow-hidden rounded-t-3xl border border-b-0 border-[var(--line-strong)] bg-[var(--panel)] pb-[env(safe-area-inset-bottom)] shadow-2xl"
        >
          <div className="mx-auto mt-2.5 h-1 w-10 shrink-0 rounded-full bg-[var(--line-strong)]" aria-hidden="true" />
          <div className="flex shrink-0 items-start justify-between gap-3 border-b border-[var(--line)] px-5 py-3">
            <div className="min-w-0">
              <div className="text-sm font-semibold text-[var(--text)]">{title}</div>
              {subtitle && (
                <div className="mt-0.5 text-[11px] leading-snug text-[var(--faint)]">{subtitle}</div>
              )}
            </div>
            <button
              type="button"
              aria-label="ปิด"
              onClick={onClose}
              className="grid size-9 shrink-0 place-items-center rounded-lg text-[var(--muted)] hover:bg-[var(--panel-subtle)] hover:text-[var(--text)]"
            >
              <X className="size-5" />
            </button>
          </div>
          <div className="flex min-h-0 flex-1 flex-col">{children}</div>
        </div>
      </div>,
      document.body
    );
  }

  return (
    <div
      role="dialog"
      aria-label={title}
      className={cn(
        'absolute z-40 w-80 overflow-hidden rounded-2xl border border-[var(--line-strong)] bg-[var(--panel)] shadow-2xl',
        className
      )}
    >
      {children}
    </div>
  );
}
