import { useState } from "react";
import { Plus, Trash2 } from "lucide-react";
import { createFolderFromApps } from "../../dock/appFolders";
import { activeFolders, dissolveFolder } from "../../dock/order";
import { useT } from "../../i18n";
import { SectionLabel } from "../../ui/Card";
import type { TabProps } from "../shared";

/** As pastas de apps na lista da aba Apps: desfazer as que existem e criar uma com os soltos. */
export function AppFolders({ config, update }: Pick<TabProps, "config" | "update">) {
  const t = useT();
  const [picking, setPicking] = useState<string[] | null>(null);
  const folders = activeFolders(config);
  const grouped = new Set(folders.flatMap((f) => f.members));
  const free = config.pinnedApps.filter((p) => !grouped.has(p.id));
  const nameOf = new Map(config.pinnedApps.map((p) => [p.id, p.name]));
  if (!folders.length && free.length < 2) return null;

  const toggle = (id: string) => setPicking((ids) => (ids?.includes(id) ? ids.filter((i) => i !== id) : [...(ids ?? []), id]));
  const create = () => {
    const patch = createFolderFromApps(config, picking ?? []);
    if (patch) update(patch);
    setPicking(null);
  };

  return (
    <>
      <SectionLabel aside={folders.length}>{t.folders.section}</SectionLabel>
      {folders.map((folder) => {
        const name = folder.name || t.folders.defaultName;
        return (
          <div key={folder.id} className="list-item static">
            <span className="list-item-name">
              {name} <span className="muted">· {folder.members.map((id) => nameOf.get(id)).join(", ")}</span>
            </span>
            <button
              className="icon-button"
              aria-label={`${t.folders.ungroup}: ${name}`}
              title={t.folders.ungroup}
              onClick={() => update(dissolveFolder(config, folder.id))}
            >
              <Trash2 size={15} />
            </button>
          </div>
        );
      })}
      {picking === null ? (
        free.length >= 2 && (
          <button className="btn-text" onClick={() => setPicking([])}>
            <Plus size={14} aria-hidden /> {t.folders.create}
          </button>
        )
      ) : (
        <>
          <p className="list-hint">{t.folders.createHint}</p>
          {free.map((app) => (
            <label key={app.id} className="list-item static">
              <input type="checkbox" checked={picking.includes(app.id)} onChange={() => toggle(app.id)} />
              <span className="list-item-name">{app.name}</span>
            </label>
          ))}
          <button className="btn-text" disabled={picking.length < 2} onClick={create}>
            {t.folders.create}
          </button>
          <button className="btn-text" onClick={() => setPicking(null)}>
            {t.confirm.cancel}
          </button>
        </>
      )}
      <p className="list-hint">{t.folders.dragHint}</p>
    </>
  );
}
