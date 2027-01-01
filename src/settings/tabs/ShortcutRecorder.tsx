import { useEffect, useRef } from "react";
import { ipc } from "../../lib/ipc";
import { isSuperKey, recordShortcut, type Recorded } from "../../lib/shortcuts";
import { Kbd } from "../../ui/Kbd";
import { useT } from "../../i18n";

interface Props {
  name: string;
  /** Os chips do atalho atual, ou `null` sem atalho. */
  shortcut: string | null;
  inactive: boolean;
  recording: boolean;
  onStart: () => void;
  onCancel: () => void;
  onRecord: (recorded: Exclude<Recorded, { kind: "pending" }>) => void;
}

/** A célula do atalho: um botão que, gravando, pega a próxima combinação. Esc cancela. */
export function ShortcutRecorder({ name, shortcut, inactive, recording, onStart, onCancel, onRecord }: Props) {
  const t = useT().apps;
  const handlers = useRef({ onCancel, onRecord });
  handlers.current = { onCancel, onRecord };

  useEffect(() => {
    if (!recording) return;
    // Os atalhos do próprio Pier são soltos: não disparam e chegam aqui.
    void ipc.suspendShortcuts(true).catch(console.error);
    let superHeld = false;
    const down = (e: KeyboardEvent) => {
      const bare = !e.ctrlKey && !e.altKey && !e.metaKey && !superHeld;
      // Tab sozinho continua andando pela tela.
      if (e.code === "Tab" && bare) return handlers.current.onCancel();
      e.preventDefault();
      e.stopPropagation();
      if (e.repeat) return;
      if (e.key === "Escape" && bare && !e.shiftKey) return handlers.current.onCancel();
      if (isSuperKey(e)) superHeld = true;
      const recorded = recordShortcut(e, superHeld);
      if (recorded.kind !== "pending") handlers.current.onRecord(recorded);
    };
    const up = (e: KeyboardEvent) => {
      if (isSuperKey(e)) superHeld = false;
    };
    const leave = () => handlers.current.onCancel();
    window.addEventListener("keydown", down, true);
    window.addEventListener("keyup", up, true);
    window.addEventListener("blur", leave);
    return () => {
      window.removeEventListener("keydown", down, true);
      window.removeEventListener("keyup", up, true);
      window.removeEventListener("blur", leave);
      void ipc.suspendShortcuts(false).catch(console.error);
    };
  }, [recording]);

  const current = shortcut ?? t.noShortcutValue;
  return (
    <button
      className="shortcut-cell"
      aria-label={recording ? t.recordingShortcut(name) : t.changeShortcut(name, inactive ? `${current} (${t.inactive})` : current)}
      aria-pressed={recording}
      onClick={(e) => {
        // O WebKit não foca botões no clique, e é a perda do foco que cancela.
        e.currentTarget.focus();
        if (recording) onCancel();
        else onStart();
      }}
      onBlur={() => recording && onCancel()}
    >
      {recording ? (
        <span className="table-value">{t.pressKeys}</span>
      ) : (
        <>
          {shortcut ? <Kbd keys={shortcut} /> : <span className="table-value">{t.noShortcutValue}</span>}
          {inactive && <span className="table-value">{t.inactive}</span>}
        </>
      )}
    </button>
  );
}
