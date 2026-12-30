import { useState } from "react";
import { Folder } from "lucide-react";
import { createFolderFromApps } from "../../dock/appFolders";
import { activeFolders, dissolveFolder } from "../../dock/order";
import { useT } from "../../i18n";
import { Row, Section } from "../../ui/Card";
import { Checkbox } from "../../ui/Checkbox";
import type { TabProps } from "../shared";

/** As pastas de apps na aba Apps: desfazer as que existem e criar uma com os soltos. */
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
    <Section
      title={t.folders.section}
      icon={Folder}
      tone="blue"
      aside={
        picking === null &&
        free.length >= 2 && (
          <button className="btn" onClick={() => setPicking([])}>
            {t.folders.create}
          </button>
        )
      }
    >
      {folders.map((folder) => {
        const name = folder.name || t.folders.defaultName;
        return (
          <Row key={folder.id} label={name} description={folder.members.map((id) => nameOf.get(id)).join(", ")}>
            <button className="btn" aria-label={`${t.folders.ungroup}: ${name}`} onClick={() => update(dissolveFolder(config, folder.id))}>
              {t.folders.ungroup}
            </button>
          </Row>
        );
      })}
      {picking && (
        <>
          {free.map((app) => (
            <Row key={app.id} label={app.name}>
              <Checkbox checked={picking.includes(app.id)} label={app.name} onChange={() => toggle(app.id)} />
            </Row>
          ))}
          <Row label={t.folders.createHint}>
            <button className="btn" onClick={() => setPicking(null)}>
              {t.confirm.cancel}
            </button>
            <button className="btn btn-primary" disabled={picking.length < 2} onClick={create}>
              {t.folders.create}
            </button>
          </Row>
        </>
      )}
      <div className="section-foot">
        <p className="field-hint">{t.folders.dragHint}</p>
      </div>
    </Section>
  );
}
