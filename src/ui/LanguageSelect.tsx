import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { Check, ChevronDown } from "lucide-react";

export interface LanguageOption<T extends string> {
  value: T;
  label: string;
  icon: ReactNode;
}

/** Lista suspensa com um ícone (a bandeira) em cada opção; o `<select>` nativo não desenha imagens. */
export function LanguageSelect<T extends string>({
  options,
  value,
  onChange,
  label,
}: {
  options: LanguageOption<T>[];
  value: T;
  onChange: (value: T) => void;
  label: string;
}) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLSpanElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const selected = options.find((o) => o.value === value) ?? options[0];

  useEffect(() => {
    if (!open) return;
    list.current?.querySelector<HTMLElement>('[aria-selected="true"]')?.focus();
    const onPointerDown = (e: PointerEvent) => {
      if (!root.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("pointerdown", onPointerDown);
    return () => document.removeEventListener("pointerdown", onPointerDown);
  }, [open]);

  const close = () => {
    setOpen(false);
    trigger.current?.focus();
  };

  const choose = (next: T) => {
    close();
    if (next !== value) onChange(next);
  };

  const onKeyDown = (e: KeyboardEvent<HTMLUListElement>) => {
    const items = [...(list.current?.querySelectorAll<HTMLElement>('[role="option"]') ?? [])];
    const index = items.indexOf(document.activeElement as HTMLElement);
    const move: Record<string, number> = { ArrowDown: index + 1, ArrowUp: index - 1, Home: 0, End: items.length - 1 };
    if (e.key in move) items[(move[e.key] + items.length) % items.length]?.focus();
    else if (e.key === "Enter" || e.key === " ") choose(options[index]?.value ?? value);
    else if (e.key === "Escape") close();
    else if (e.key === "Tab") return setOpen(false);
    else return;
    e.preventDefault();
    e.stopPropagation();
  };

  return (
    <span className="language-select" ref={root}>
      <button
        ref={trigger}
        type="button"
        className="language-trigger"
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-label={`${label}: ${selected.label}`}
        onClick={() => setOpen((v) => !v)}
      >
        {selected.icon}
        <span>{selected.label}</span>
        <ChevronDown size={14} aria-hidden />
      </button>
      {open && (
        <ul ref={list} className="language-list" role="listbox" aria-label={label} onKeyDown={onKeyDown}>
          {options.map((o) => (
            <li key={o.value} role="option" tabIndex={-1} aria-selected={o.value === value} onClick={() => choose(o.value)}>
              {o.icon}
              <span>{o.label}</span>
              {o.value === value && <Check size={14} aria-hidden />}
            </li>
          ))}
        </ul>
      )}
    </span>
  );
}
