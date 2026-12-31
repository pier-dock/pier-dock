import { normalize } from "../../popovers/launcherSearch";
import { useEffect, useMemo, useState } from "react";
import { ArrowDown, ArrowUp, Folder, LayoutGrid, Minus, Pin, Search } from "lucide-react";
import { ipc, type AppEntry, type Config } from "../../lib/ipc";
import { keys, labels } from "../../lib/platform";
import { useAppIcon } from "../../hooks/useIcon";
import { iconKeyForEntry } from "../../dock/apps";
import { AppFolders } from "./AppFolders";
import { activeFolders, addDivider, appKey, folderKey, isDivider, isFolderKey, LAUNCHER_KEY, moveAmong, removeItem, resolveOrder, START_KEY } from "../../dock/order";
import { Section } from "../../ui/Card";
import { Checkbox } from "../../ui/Checkbox";
import { Kbd } from "../../ui/Kbd";
import { ListToolbar } from "../ListToolbar";
import type { TabProps } from "../shared";
import { useT } from "../../i18n";

const ICON_SIZE = 22;

function AppIconImg({ entry }: { entry: AppEntry }) {
  const src = useAppIcon(entry, iconKeyForEntry(entry), true);
  const style = { width: ICON_SIZE, height: ICON_SIZE };
  return src ? <img className="row-icon" style={style} src={src} alt="" /> : <span className="row-icon placeholder" style={style} />;
}

const glyphOf = (key: string) =>
  isFolderKey(key) ? <Folder size={13} /> : key === START_KEY ? <Search size={13} /> : key === LAUNCHER_KEY ? <LayoutGrid size={13} /> : <Minus size={13} />;

/** Itens da aba Apps: apps fixados, o botão de apps e os separadores (os widgets têm a aba deles). */
const isAppsItem = (config: Config) => {
  const ids = new Set(config.pinnedApps.map((p) => appKey(p.id)));
  for (const folder of activeFolders(config)) ids.add(folderKey(folder.id));
  return (key: string) => ids.has(key) || key === START_KEY || key === LAUNCHER_KEY || isDivider(key);
};

export function AppsTab({ config, update }: TabProps) {
  const [installed, setInstalled] = useState<AppEntry[] | null>(null);
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<"all" | "pinned" | "installed">("all");
  const [expanded, setExpanded] = useState<string | null>(null);
  const { apps: t, common, dock, settings } = useT();
  const filterLabel = settings.filter;
  const platformLabels = labels();
  useEffect(() => {
    ipc.listInstalledApps().then(setInstalled).catch(() => setInstalled([]));
  }, []);

  const appsByKey = new Map(config.pinnedApps.map((p) => [appKey(p.id), p]));
  const among = isAppsItem(config);
  const items = resolveOrder(config).filter(among);
  const foldersByKey = new Map(activeFolders(config).map((f) => [folderKey(f.id), f]));
  const folderName = useT().folders.defaultName;
  const nameOf = (key: string) =>
    appsByKey.get(key)?.name ??
    (isFolderKey(key) ? foldersByKey.get(key)?.name || folderName : undefined) ??
    (key === START_KEY ? t.startButton(platformLabels.startButton) : key === LAUNCHER_KEY ? t.launcher : t.divider);
  const shortcutOf = (key: string) => {
    const n = config.pinnedApps.findIndex((p) => appKey(p.id) === key) + 1;
    return n >= 1 && n <= 9 ? `${keys.appShortcut} ${n}` : null;
  };

  const q = normalize(query);
  const pinnedIds = useMemo(() => new Set(config.pinnedApps.map((p) => p.id)), [config.pinnedApps]);
  const visibleItems = items.filter((k) => !q || normalize(nameOf(k)).includes(q));
  const results = useMemo(
    () => (installed ?? []).filter((a) => !pinnedIds.has(a.id) && (!q || normalize(a.name).includes(q))).slice(0, 80),
    [installed, q, pinnedIds],
  );

  const move = (key: string, delta: -1 | 1) => {
    const patch = moveAmong(config, key, delta, among);
    if (patch) update(patch);
  };
  const remove = (key: string) => update(removeItem(config, key));
  const pin = (app: AppEntry) => update({ pinnedApps: [...config.pinnedApps, app] });

  const showPinned = filter !== "installed";
  const showInstalled = filter !== "pinned";
  const empty = !!q && !(showPinned && visibleItems.length) && !(showInstalled && results.length) && installed !== null;

  return (
    <>
      <ListToolbar
        label={t.search}
        placeholder={t.searchPlaceholder}
        query={query}
        onQuery={setQuery}
        filterLabel={filterLabel}
        filter={filter}
        onFilter={setFilter}
        filters={[
          { value: "all", label: t.filterAll },
          { value: "pinned", label: `${t.pinned} (${items.length})` },
          { value: "installed", label: t.installed },
        ]}
      />
      {empty && <p className="table-empty">{t.noResults(query.trim())}</p>}

      {showPinned && (!q || visibleItems.length > 0) && (
        <Section
          title={t.pinned}
          icon={Pin}
          aside={
            <button className="btn" onClick={() => update((c) => addDivider(c))}>
              {dock.addDivider}
            </button>
          }
        >
          <div className="table-head apps-grid" aria-hidden>
            <span>{t.name}</span>
            <span data-guide="shortcut-column">{t.shortcutColumn}</span>
          </div>
          {visibleItems.map((key) => {
            const app = appsByKey.get(key);
            const shortcut = shortcutOf(key);
            const name = nameOf(key);
            const position = items.indexOf(key) + 1;
            const open = key === expanded;
            return (
              <div key={key} className="table-item" data-open={open || undefined}>
                <div className="table-row apps-grid">
                  <button className="table-name" aria-expanded={open} onClick={() => setExpanded(open ? null : key)}>
                    {app ? <AppIconImg entry={app} /> : <span className="row-icon glyph">{glyphOf(key)}</span>}
                    <span className="table-text">{name}</span>
                  </button>
                  <span data-guide={shortcut ? "shortcut-column" : undefined}>{shortcut && <Kbd keys={shortcut} />}</span>
                  <Checkbox checked label={t.inDock(name)} onChange={() => remove(key)} />
                </div>
                {open && (
                  <div className="table-detail">
                    {app && (
                      <span className="table-detail-text">
                        <span className="detail-path">{app.target}</span>
                        <span>{shortcut ? t.shortcutHint : t.noShortcut}</span>
                      </span>
                    )}
                    <span className="stepper">
                      {common.positionOf(position, items.length)}
                      <button className="btn btn-icon" aria-label={common.moveUp} disabled={position <= 1} onClick={() => move(key, -1)}>
                        <ArrowUp size={14} />
                      </button>
                      <button className="btn btn-icon" aria-label={common.moveDown} disabled={position >= items.length} onClick={() => move(key, 1)}>
                        <ArrowDown size={14} />
                      </button>
                    </span>
                    <button className="btn btn-danger" onClick={() => remove(key)}>
                      {t.remove}
                    </button>
                  </div>
                )}
              </div>
            );
          })}
          <div className="section-foot">
            <p className="field-hint">{t.reorderHint(platformLabels.dropHint)}</p>
            {!config.showStartButton && (
              <button className="btn" onClick={() => update({ showStartButton: true })}>
                {t.showStartButton(platformLabels.startButton)}
              </button>
            )}
            {!config.showLauncher && (
              <button className="btn" data-guide="launcher-add" onClick={() => update({ showLauncher: true })}>
                {t.showLauncher}
              </button>
            )}
          </div>
        </Section>
      )}

      {showPinned && !q && <AppFolders config={config} update={update} />}

      {showInstalled && (!q || results.length > 0) && (
        <Section title={t.installed} icon={LayoutGrid}>
          {installed === null && (
            <div className="section-foot">
              <p className="field-hint">{t.loadingApps}</p>
            </div>
          )}
          {results.map((app, i) => (
            <div key={app.id} className="table-item">
              <div className="table-row apps-grid" data-guide={i === 0 ? "apps-pin" : undefined}>
                <span className="table-name">
                  <AppIconImg entry={app} />
                  <span className="table-text">{app.name}</span>
                </span>
                <span />
                <Checkbox checked={false} label={t.inDock(app.name)} onChange={() => pin(app)} />
              </div>
            </div>
          ))}
        </Section>
      )}
    </>
  );
}
