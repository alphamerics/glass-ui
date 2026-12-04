import { Check, ChevronLeft, ChevronRight } from "lucide-react";
import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";

/**
 * A flat, macOS-style menu panel built from plain React and Tailwind classes.
 * It does not use the native glass: the surface is a solid translucent dark
 * panel. The host decides where the panel lives (popover, window, ...).
 *
 * The consuming app must let Tailwind scan this file, for example with
 * `@source "../node_modules/glass-ui/src";` in its stylesheet.
 */
export type DropdownEntry =
  | {
      type: "item";
      id: string;
      label: string;
      icon?: ReactNode;
      /** Shows a leading checkmark. */
      checked?: boolean;
      disabled?: boolean;
      /** Opens these entries in place with a back header (shows a chevron). */
      submenu?: DropdownEntry[];
      /** Keeps the dropdown open after selecting, for toggles. */
      keepOpen?: boolean;
      onSelect?: () => void;
    }
  | { type: "separator" }
  | { type: "label"; label: string };

export interface DropdownProps {
  items: DropdownEntry[];
  width?: number;
  /** Called after an item without `keepOpen` is chosen, or on Escape. */
  onClose?: () => void;
  className?: string;
}

interface Level {
  title: string;
  items: DropdownEntry[];
}

export function Dropdown({ items, width = 260, onClose, className = "" }: DropdownProps) {
  const [stack, setStack] = useState<Level[]>([]);
  const rootRef = useRef<HTMLDivElement>(null);
  const level = stack[stack.length - 1];
  const entries = level ? level.items : items;
  const reserveCheck = entries.some((entry) => entry.type === "item" && entry.checked !== undefined);

  useEffect(() => {
    rootRef.current?.focus({ preventScroll: true });
  }, [stack.length]);

  function back() {
    setStack((current) => current.slice(0, -1));
  }

  function choose(entry: Extract<DropdownEntry, { type: "item" }>) {
    if (entry.disabled) {
      return;
    }
    if (entry.submenu) {
      setStack((current) => [...current, { title: entry.label, items: entry.submenu ?? [] }]);
      return;
    }
    entry.onSelect?.();
    if (!entry.keepOpen) {
      onClose?.();
    }
  }

  function handleKey(event: KeyboardEvent<HTMLDivElement>) {
    const buttons = Array.from(
      rootRef.current?.querySelectorAll<HTMLButtonElement>("button[role='menuitem']:not(:disabled)") ?? [],
    );
    const current = buttons.indexOf(document.activeElement as HTMLButtonElement);
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const step = event.key === "ArrowDown" ? 1 : -1;
      const next = current < 0 ? (step > 0 ? 0 : buttons.length - 1) : (current + step + buttons.length) % buttons.length;
      buttons[next]?.focus();
    } else if (event.key === "ArrowLeft" && stack.length > 0) {
      event.preventDefault();
      back();
    } else if (event.key === "Escape") {
      event.preventDefault();
      if (stack.length > 0) {
        back();
      } else {
        onClose?.();
      }
    }
  }

  return (
    <div
      ref={rootRef}
      role="menu"
      tabIndex={-1}
      onKeyDown={handleKey}
      style={{ width }}
      className={`select-none rounded-[10px] border border-white/15 bg-[#2b2b2d]/80 p-[5px] text-[13px] leading-[18px] text-white outline-none ${className}`}
    >
      {level && (
        <>
          <button
            type="button"
            role="menuitem"
            onClick={back}
            className="flex w-full cursor-default items-center gap-1 rounded-[5px] border-0 bg-transparent px-2 py-[3px] text-left font-semibold text-white outline-none hover:bg-[#0a64f0] focus:bg-[#0a64f0]"
          >
            <ChevronLeft size={14} strokeWidth={2.5} />
            <span className="truncate">{level.title}</span>
          </button>
          <Separator />
        </>
      )}
      {entries.map((entry, index) => {
        if (entry.type === "separator") {
          return <Separator key={`sep-${index}`} />;
        }
        if (entry.type === "label") {
          return (
            <div key={`label-${index}`} className="px-2 pb-[2px] pt-[3px] text-[11px] font-semibold text-white/50">
              {entry.label}
            </div>
          );
        }
        return (
          <button
            key={entry.id}
            type="button"
            role="menuitem"
            disabled={entry.disabled}
            onClick={() => choose(entry)}
            className="flex w-full cursor-default items-center gap-2 rounded-[5px] border-0 bg-transparent px-2 py-[3px] text-left text-white outline-none enabled:hover:bg-[#0a64f0] enabled:focus:bg-[#0a64f0] disabled:text-white/35"
          >
            {reserveCheck && (
              <span className="flex w-[14px] shrink-0 justify-center">
                {entry.checked && <Check size={13} strokeWidth={3} />}
              </span>
            )}
            {entry.icon && <span className="flex w-4 shrink-0 justify-center">{entry.icon}</span>}
            <span className="min-w-0 flex-1 truncate">{entry.label}</span>
            {entry.submenu && <ChevronRight size={14} strokeWidth={2.5} className="shrink-0 text-white/60" />}
          </button>
        );
      })}
    </div>
  );
}

function Separator() {
  return <div role="separator" className="mx-2 my-[5px] h-px bg-white/15" />;
}
