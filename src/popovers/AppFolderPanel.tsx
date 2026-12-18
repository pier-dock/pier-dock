import { useEffect, useMemo } from "react";
import { X } from "lucide-react";
import { ipc, type AppEntry } from "../lib/ipc";
import { useAppIcon } from "../hooks/useIcon";
import { useWindows } from "../hooks/useWindows";
import { useConfig } from "../store/config";
import { useT } from "../i18n";
import { buildDockApps, type DockApp } from "../dock/apps";
import { removeFromFolder, renameFolder } from "../dock/appFolders";
import { activeFolders, folderIdOf } from "../dock/order";
import { profileOfFolder, profileView, scopedUpdate } from "../dock/profiles";

function FolderApp({ app, onRemove }: { app: DockApp; onRemove: () => void }) {
  const t = useT();
  const src = useAppIcon(app.pinned as AppEntry, app.iconKey);
  const open = () => {
    const done = app.windows.length ? ipc.toggleAppWindows(app.windows.map((w) => w.id)) : ipc.launchApp(app.launchTarget);
    void Promise.resolve(done)
      .then(() => ipc.closePanel())
      .catch(console.error);
  };
  return (
    <li className="folder-item">
      <button className="folder-app" onClick={open}>
        {src ? <img src={src} alt="" draggable={false} /> : <span className="app-icon-fallback">{app.name[0]}</span>}
        <span className="folder-app-name">{app.name}</span>
        <span className={`indicator ${app.windows.length ? "on" : ""}`} aria-hidden />
      </button>
      <button className="folder-remove" aria-label={t.folders.remove(app.name)} title={t.folders.remove(app.name)} onClick={onRemove}>
        <X size={11} />
      </button>
    </li>
  );
}

/** Painel de uma pasta de apps: o nome, editável, e a grade dos apps. */
export function AppFolderPanel({ kind }: { kind: string }) {
  const shared = useConfig((s) => s.config);
  const storeUpdate = useConfig((s) => s.update);
  const snapshot = useWindows();
  const t = useT();
  const id = folderIdOf(kind);
  const profileId = shared ? profileOfFolder(shared, id) : "";
  const config = useMemo(() => shared && profileView(shared, profileId), [shared, profileId]);
  const update = scopedUpdate(storeUpdate, profileId);
  const folder = config ? activeFolders(config).find((f) => f.id === id) : undefined;

  // A pasta desfeita (ou de outra versão da config) não tem o que mostrar.
  useEffect(() => {
    if (config && !folder) void ipc.closePanel().catch(console.error);
  }, [config, folder]);

  if (!config || !folder) return null;
  const apps = buildDockApps(config.pinnedApps, snapshot.windows, false);
  const members = folder.members.flatMap((member) => apps.find((app) => app.pinned?.id === member) ?? []);

  return (
    <section className="popover popover-folder" aria-label={folder.name || t.folders.defaultName} data-glass>
      <header className="folder-header">
        <input
          className="folder-name"
          aria-label={t.folders.nameLabel}
          placeholder={t.folders.defaultName}
          maxLength={32}
          value={folder.name}
          onChange={(e) => update((c) => renameFolder(c, id, e.target.value))}
          onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
        />
        <button className="group-panel-close" aria-label={t.widgets.close} onClick={() => void ipc.closePanel().catch(console.error)}>
          <X size={16} />
        </button>
      </header>
      <ul className="folder-grid">
        {members.map((app) => (
          <FolderApp key={app.key} app={app} onRemove={() => update((c) => removeFromFolder(c, id, app.pinned!.id) ?? {})} />
        ))}
      </ul>
    </section>
  );
}
