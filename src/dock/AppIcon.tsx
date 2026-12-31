import { memo, useContext, useEffect, useRef, useState } from "react";
import { motion, useAnimationControls, useMotionValueEvent } from "framer-motion";
import { useSortable } from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import { Menu } from "@tauri-apps/api/menu";
import { menuPoint } from "../lib/menuPoint";
import { ipc, type DockPosition } from "../lib/ipc";
import { keys } from "../lib/platform";
import { useAppIcon } from "../hooks/useIcon";
import { useDockUpdate } from "./dockUpdate";
import { Tooltip } from "../ui/Tooltip";
import { useDockHoverReset } from "./hoverReset";
import { Magnify, MagnifyCtx } from "./Magnify";
import { formatBadge } from "./badge";
import { toPinned, type DockApp } from "./apps";
import { useT } from "../i18n";
import { unpinApp } from "./order";

/** Espera antes de abrir a faixa de prévias: passar o mouse para o lado não deve abrir nada. */
const PREVIEW_DELAY = 320;

/** O "pulo" ao abrir o app, para dentro da tela no eixo livre da barra. */
function bounceOffset(position: DockPosition) {
  switch (position) {
    case "top":
      return { y: [0, 14, 0, 6, 0] };
    case "left":
      return { x: [0, 14, 0, 6, 0] };
    case "right":
      return { x: [0, -14, 0, -6, 0] };
    default:
      return { y: [0, -14, 0, -6, 0] };
  }
}

interface Props {
  app: DockApp;
  active: boolean;
  sortable: boolean;
  /** Posição para o atalho Ctrl+Alt+N (⌃⌥N no macOS, 1 a 9), se o app tiver um. */
  shortcut?: number;
  /** Abre a faixa de prévias das janelas depois de um instante de hover. */
  onPreview?: (app: DockApp, anchor: { x: number; y: number }) => void;
  /** O cursor entrou ou saiu do ícone: a faixa aberta para este app fecha quando ele sai dos dois. */
  onHoverChange?: (app: DockApp, inside: boolean) => void;
  /** Outro app está sendo arrastado sobre este para criar uma pasta. */
  merge?: "pending" | "ready";
  /** Clicar abre alguma coisa: o tour só aponta para um assim. */
  openable?: boolean;
}

export const AppIcon = memo(function AppIcon({ app, active, sortable, shortcut, onPreview, onHoverChange, merge, openable }: Props) {
  const src = useAppIcon(app, app.iconKey);
  const bounce = useAnimationControls();
  const { mouse, position } = useContext(MagnifyCtx)!;
  const [hover, setHover] = useState(false);
  const previewTimer = useRef<number | null>(null);
  const cancelPreview = () => {
    if (previewTimer.current !== null) window.clearTimeout(previewTimer.current);
    previewTimer.current = null;
  };
  // Quando o Rust liga o click-through ou a dock se esconde, o WebView não recebe mouseleave; a
  // dock sinaliza a saída do cursor zerando o mouse.
  useMotionValueEvent(mouse, "change", (value) => {
    if (value !== Infinity) return;
    setHover(false);
    // Arrastar ou esconder a dock também cancela a espera da prévia.
    cancelPreview();
  });
  // O mouse zerado não basta: se o hover começou sem mousemove (a dock deslizou sob o cursor
  // parado), ele já era Infinity e não muda. A dock também avisa a saída de forma explícita.
  const claimHover = useDockHoverReset(() => {
    setHover(false);
    cancelPreview();
  });
  useEffect(() => cancelPreview, []);
  const update = useDockUpdate();
  const t = useT().dock;
  const { listeners, setNodeRef, transform, transition, isDragging } = useSortable({
    id: app.key,
    disabled: !sortable,
  });

  const launch = () => {
    bounce.start({ ...bounceOffset(position), transition: { duration: 0.7 } });
    ipc.launchApp(app.launchTarget).catch(console.error);
  };

  const onClick = (e: React.MouseEvent) => {
    if (e.shiftKey || app.windows.length === 0) launch();
    else ipc.toggleAppWindows(app.windows.map((w) => w.id));
  };

  const onContextMenu = async (e: React.MouseEvent) => {
    const at = menuPoint(e);
    e.preventDefault();
    e.stopPropagation();
    const windowItems = app.windows.slice(0, 10).map((w) => ({
      id: `win-${w.id}`,
      text: w.title.length > 60 ? `${w.title.slice(0, 57)}…` : w.title,
      action: () => ipc.activateWindow(w.id),
    }));
    const pinItem = app.pinned
      ? {
          id: "unpin",
          text: t.unpin,
          action: () => update((c) => unpinApp(c, app.pinned!.id)),
        }
      : { id: "pin", text: t.pin, action: () => update((c) => ({ pinnedApps: [...c.pinnedApps, toPinned(app)] })) };
    const menu = await Menu.new({
      items: [
        ...windowItems,
        ...(windowItems.length ? [{ item: "Separator" as const }] : []),
        { id: "new", text: app.windows.length ? t.newWindow : t.open(app.name), action: launch },
        pinItem,
        ...(app.windows.length
          ? [
              {
                id: "close",
                text: app.windows.length > 1 ? t.closeWindows(app.windows.length) : t.closeWindow,
                action: () => ipc.closeWindows(app.windows.map((w) => w.id)),
              },
            ]
          : []),
      ],
    });
    await menu.popup(at);
  };

  const windows = app.windows.length;
  const baseState = active ? t.focused : windows > 1 ? t.windows(windows) : windows ? t.running : "";
  const state = app.badge ? [baseState, t.notifications(app.badge)].filter(Boolean).join(", ") : baseState;

  const onMouseEnter = (e: React.MouseEvent<HTMLDivElement>) => {
    setHover(true);
    claimHover();
    onHoverChange?.(app, true);
    if (!onPreview || app.windows.length < 2 || isDragging) return;
    const el = e.currentTarget;
    previewTimer.current = window.setTimeout(() => {
      previewTimer.current = null;
      const rect = el.getBoundingClientRect();
      onPreview(app, { x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 });
    }, PREVIEW_DELAY);
  };

  const onMouseLeave = () => {
    setHover(false);
    cancelPreview();
    onHoverChange?.(app, false);
  };

  return (
    <div
      ref={setNodeRef}
      className={`dock-item ${isDragging ? "dragging" : ""} ${merge ? `merge-${merge}` : ""}`}
      data-guide-app={app.pinned?.id}
      style={{ transform: CSS.Translate.toString(transform), transition }}
      onMouseEnter={onMouseEnter}
      onMouseLeave={onMouseLeave}
    >
      {hover && !isDragging && <Tooltip label={app.name} keys={shortcut ? `${keys.appShortcut} ${shortcut}` : undefined} />}
      <button
        data-guide={openable ? "dock-app" : undefined}
        className={`app-button ${hover && !isDragging ? "hovered" : ""}`}
        aria-label={state ? `${app.name} (${state})` : app.name}
        onClick={onClick}
        onContextMenu={onContextMenu}
        {...listeners}
      >
        <Magnify>
          <motion.span className="app-icon" animate={bounce}>
            {src ? <img src={src} alt="" draggable={false} /> : <span className="app-icon-fallback">{app.name[0]}</span>}
            {app.badge > 0 && <span className="app-badge">{formatBadge(app.badge)}</span>}
          </motion.span>
        </Magnify>
        <span className="indicators" aria-hidden>
          <span className={`indicator ${active ? "active" : windows ? "on" : ""}`} />
          {windows > 1 && <span className="indicator on" />}
        </span>
      </button>
    </div>
  );
});
