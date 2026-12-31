/**
 * Os atalhos dos apps da dock no frontend: gravar, mostrar e saber qual vale para cada app.
 * O formato (`Ctrl+Alt+Shift+Super+<KeyboardEvent.code>`) e a regra dos padrões são os do Rust
 * (`src-tauri/src/shortcuts/`).
 */
import type { Os } from "./platform.ts";

const NAMED: Record<string, string> = {
  Minus: "-", Equal: "=", BracketLeft: "[", BracketRight: "]", Semicolon: ";", Quote: "'", Backquote: "`",
  Backslash: "\\", Comma: ",", Period: ".", Slash: "/", IntlBackslash: "<",
  Tab: "Tab", Backspace: "⌫", Enter: "Enter", Space: "Space", Insert: "Ins", Delete: "Del", Home: "Home", End: "End",
  ArrowLeft: "←", ArrowUp: "↑", ArrowRight: "→", ArrowDown: "↓", PageUp: "PgUp", PageDown: "PgDn",
  NumpadSubtract: "Num-", NumpadAdd: "Num+", NumpadDecimal: "Num.", NumpadEnter: "NumEnter", NumpadMultiply: "Num*", NumpadDivide: "Num/",
};

const range = (from: number, to: number) => Array.from({ length: to - from + 1 }, (_, i) => from + i);

/** Teclas aceitas (`KeyboardEvent.code`) e como aparecem nos chips. */
export const KEY_LABELS: ReadonlyMap<string, string> = new Map([
  ...[..."ABCDEFGHIJKLMNOPQRSTUVWXYZ"].map((c) => [`Key${c}`, c] as const),
  ...range(0, 9).flatMap((n) => [[`Digit${n}`, `${n}`], [`Numpad${n}`, `Num${n}`]] as const),
  ...range(1, 24).map((n) => [`F${n}`, `F${n}`] as const),
  ...Object.entries(NAMED),
]);

const MODIFIERS = ["Ctrl", "Alt", "Shift", "Super"] as const;
const MODIFIER_LABELS: Record<Os, Record<(typeof MODIFIERS)[number], string>> = {
  windows: { Ctrl: "Ctrl", Alt: "Alt", Shift: "Shift", Super: "Win" },
  linux: { Ctrl: "Ctrl", Alt: "Alt", Shift: "Shift", Super: "Super" },
  macos: { Ctrl: "⌃", Alt: "⌥", Shift: "⇧", Super: "⌘" },
};

/** A combinação como chips para o `Kbd`: `⌃ ⌥ 1` no macOS, `Ctrl Alt 1` nos outros. */
export function formatShortcut(accel: string, os: Os): string {
  const parts = accel.split("+");
  const code = parts.pop()!;
  return [...parts.map((m) => MODIFIER_LABELS[os][m as (typeof MODIFIERS)[number]] ?? m), KEY_LABELS.get(code) ?? code].join(" ");
}

/** Os modificadores que bastam para um atalho, por extenso. */
export const requiredModifiers = (os: Os) => (["Ctrl", "Alt", "Super"] as const).map((m) => MODIFIER_LABELS[os][m]);

export type Recorded =
  | { kind: "ok"; accel: string }
  /** Só modificadores até agora. */
  | { kind: "pending" }
  | { kind: "needs-modifier" }
  | { kind: "unsupported" };

export interface KeyPress {
  code: string;
  key: string;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
}

export const isSuperKey = (e: Pick<KeyPress, "code" | "key">) => /^(Meta|OS)(Left|Right)?$/.test(e.code) || /^(Meta|Super|OS)$/.test(e.key);

/** `superHeld`: o WebKitGTK não marca `metaKey` para o Super, então quem grava acompanha a tecla. */
export function recordShortcut(e: KeyPress, superHeld = false): Recorded {
  if (isSuperKey(e) || /^(Control|Alt|Shift)(Left|Right)$/.test(e.code) || /^(Control|Alt|AltGraph|Shift)$/.test(e.key)) return { kind: "pending" };
  if (!KEY_LABELS.has(e.code)) return { kind: "unsupported" };
  const held = [e.ctrlKey, e.altKey, e.shiftKey, e.metaKey || superHeld];
  const mods = MODIFIERS.filter((_, i) => held[i]);
  if (!mods.some((m) => m !== "Shift") && !/^F\d+$/.test(e.code)) return { kind: "needs-modifier" };
  return { kind: "ok", accel: [...mods, e.code].join("+") };
}

export const positionShortcut = (n: number) => `Ctrl+Alt+Digit${n}`;

/**
 * O atalho de cada ação (`app:<id>` ou `position:<n>`) com estes apps fixados: o personalizado, ou o
 * `Ctrl+Alt+<posição>` até a nona, que um personalizado pode tomar. Vazio no mapa = sem atalho.
 * `reserved`: as combinações do lançador, que vêm antes de todas.
 */
export function shortcutBindings(pinned: { id: string }[], custom: Record<string, string>, reserved: string[] = []): Map<string, string> {
  const bindings = new Map<string, string>();
  const taken = new Set<string>(reserved.filter(Boolean));
  const has = (id: string) => Object.prototype.hasOwnProperty.call(custom, id);
  for (const { id } of pinned) {
    const accel = has(id) ? custom[id] : "";
    if (accel && !taken.has(accel)) {
      taken.add(accel);
      bindings.set(`app:${id}`, accel);
    }
  }
  for (let n = 1; n <= 9; n++) {
    const app = pinned[n - 1];
    const accel = positionShortcut(n);
    if ((app && has(app.id)) || taken.has(accel)) continue;
    bindings.set(app ? `app:${app.id}` : `position:${n}`, accel);
  }
  return bindings;
}

/** O app da dock que uma ação pede: o fixado (`app:<id>`) ou o que está na posição. */
export function appForAction<T extends { key: string; pinned?: unknown }>(apps: T[], action: string): T | undefined {
  const position = /^position:([1-9])$/.exec(action);
  return position ? apps[Number(position[1]) - 1] : apps.find((a) => a.pinned && a.key === action);
}

interface Named {
  id: string;
  name: string;
}

/** O outro app fixado (em qualquer perfil) que já usa a combinação. */
export function shortcutOwner<T extends Named>(apps: T[], custom: Record<string, string>, id: string, accel: string): T | undefined {
  return apps.find((a) => a.id !== id && custom[a.id] === accel);
}

/** O mapa com o atalho gravado; quem não está mais fixado em lugar nenhum solta a combinação. */
export function assignShortcut(apps: Named[], custom: Record<string, string>, id: string, accel: string): Record<string, string> {
  const pinned = new Set(apps.map((a) => a.id));
  const kept = Object.entries(custom).filter(([other, value]) => !accel || value !== accel || pinned.has(other));
  return { ...Object.fromEntries(kept), [id]: accel };
}

export function restoreShortcut(custom: Record<string, string>, id: string): Record<string, string> {
  return Object.fromEntries(Object.entries(custom).filter(([other]) => other !== id));
}
