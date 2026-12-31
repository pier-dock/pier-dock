import { useRef, useState } from "react";
import { useSortable } from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import { Menu } from "@tauri-apps/api/menu";
import { menuPoint } from "../lib/menuPoint";
import type { AppFolder } from "../lib/ipc";
import { useAppIcon } from "../hooks/useIcon";
import { useT } from "../i18n";
import { folderPanelSize } from "../popovers/sizes";
import { Tooltip } from "../ui/Tooltip";
import { togglePanel } from "../widgets/Tile";
import type { DockApp } from "./apps";
import { formatBadge } from "./badge";
import { useDockUpdate } from "./dockUpdate";
import { useDockHoverReset } from "./hoverReset";
import { Magnify } from "./Magnify";
import { dissolveFolder, folderKey } from "./order";

function Thumb({ app }: { app: DockApp }) {
  const src = useAppIcon(app, app.iconKey, true);
  return src ? <img src={src} alt="" draggable={false} /> : <span className="app-icon-fallback">{app.name[0]}</span>;
}

interface Props {
  folder: AppFolder;
  apps: DockApp[];
  foreground: string | number | null;
  merge?: "pending" | "ready";
}

/** Uma pasta na dock: miniaturas dos primeiros apps; o clique abre o painel com todos. */
export function AppFolderSlot({ folder, apps, foreground, merge }: Props) {
  const t = useT().folders;
  const update = useDockUpdate();
  const ref = useRef<HTMLButtonElement>(null);
  const [hover, setHover] = useState(false);
  const claimHover = useDockHoverReset(() => setHover(false));
  const { listeners, setNodeRef, transform, transition, isDragging } = useSortable({ id: folderKey(folder.id) });
  const name = folder.name.trim() || t.defaultName;
  const windows = apps.flatMap((app) => app.windows);
  const badge = apps.reduce((sum, app) => sum + app.badge, 0);
  const active = windows.some((w) => w.id === foreground);
  const members = apps.map((app) => app.name).join(", ");

  const open = () => ref.current && togglePanel(folderKey(folder.id), ref.current, folderPanelSize(apps.length));
  const onContextMenu = async (e: React.MouseEvent) => {
    const at = menuPoint(e);
    e.preventDefault();
    e.stopPropagation();
    const menu = await Menu.new({
      items: [
        { id: "open", text: t.open, action: open },
        { id: "ungroup", text: t.ungroup, action: () => update((c) => dissolveFolder(c, folder.id)) },
      ],
    });
    await menu.popup(at);
  };

  return (
    <div
      ref={setNodeRef}
      className={`dock-item ${isDragging ? "dragging" : ""} ${merge ? `merge-${merge}` : ""}`}
      style={{ transform: CSS.Translate.toString(transform), transition }}
      onMouseEnter={() => {
        setHover(true);
        claimHover();
      }}
      onMouseLeave={() => setHover(false)}
    >
      {hover && !isDragging && <Tooltip label={name} />}
      <button
        ref={ref}
        type="button"
        className={`app-button ${hover && !isDragging ? "hovered" : ""}`}
        data-widget
        aria-haspopup="dialog"
        /* Sem nome próprio, o rótulo não repete "Pasta" ("Pasta Pasta: …"). */
        aria-label={folder.name.trim() ? t.label(name, members) : `${t.defaultName}: ${members}`}
        onClick={open}
        onContextMenu={onContextMenu}
        {...listeners}
      >
        <Magnify>
          <span className="app-icon">
            <span className="app-folder" aria-hidden>
              {apps.slice(0, 4).map((app) => (
                <Thumb key={app.key} app={app} />
              ))}
            </span>
            {badge > 0 && <span className="app-badge">{formatBadge(badge)}</span>}
          </span>
        </Magnify>
        <span className="indicators" aria-hidden>
          <span className={`indicator ${active ? "active" : windows.length ? "on" : ""}`} />
        </span>
      </button>
    </div>
  );
}
