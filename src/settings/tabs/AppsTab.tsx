import { normalize } from "../../popovers/launcherSearch";
import { Fragment, useEffect, useMemo, useState } from "react";
import { ArrowDown, ArrowUp, Folder, LayoutGrid, Minus, Pin, Search } from "lucide-react";
import { ipc, type AppEntry, type Config } from "../../lib/ipc";
import { labels, os } from "../../lib/platform";
import { assignShortcut, formatShortcut, positionShortcut, requiredModifiers, restoreShortcut, shortcutBindings, shortcutOwner, type Recorded } from "../../lib/shortcuts";
import { isInactive, useKRunner, useShortcutStatus } from "../../hooks/useShortcutStatus";
import { useConfig } from "../../store/config";
import { ShortcutRecorder } from "./ShortcutRecorder";
import { useAppIcon } from "../../hooks/useIcon";
import { iconKeyForEntry } from "../../dock/apps";
import { AppFolders } from "./AppFolders";
import { activeFolders, addDivider, appKey, folderKey, isDivider, isFolderKey, LAUNCHER_KEY, moveAmong, removeItem, resolveOrder, START_KEY } from "../../dock/order";
import { Row, Section } from "../../ui/Card";
import { Checkbox } from "../../ui/Checkbox";
import { Switch } from "../../ui/Switch";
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

export function AppsTab({ config, update, platform }: TabProps) {
  const [installed, setInstalled] = useState<AppEntry[] | null>(null);
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<"all" | "pinned" | "installed">("all");
  const [expanded, setExpanded] = useState<string | null>(null);
  const { apps: t, common, dock, settings, general } = useT();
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
  // Atalhos: os deste perfil, como ficam com ele ativo; o estado é o do sistema, do perfil ativo.
  const status = useShortcutStatus();
  const activePinned = useConfig((s) => s.config!.pinnedApps);
  const [recording, setRecording] = useState<string | null>(null);
  const [message, setMessage] = useState<{ id: string; text: string } | null>(null);
  const [extensionUpdated, setExtensionUpdated] = useState(false);
  const supported = platform?.shortcuts !== false;
  const everyPinned = [...config.pinnedApps, ...config.dockProfiles.flatMap((p) => p.pinnedApps)];
  const krunner = useKRunner(status);
  const reserved = [config.launcherShortcut, ...(config.replaceKrunner ? krunner.keys : [])].filter(Boolean);
  const bindings = shortcutBindings(config.pinnedApps, config.appShortcuts, reserved);
  const chips = (accel: string) => formatShortcut(accel, os);
  const shortcutOf = (app: AppEntry) => {
    const accel = bindings.get(appKey(app.id));
    return accel ? chips(accel) : null;
  };
  const inactive = (app: AppEntry) => bindings.has(appKey(app.id)) && activePinned.some((p) => p.id === app.id) && isInactive(status, appKey(app.id));
  const needsExtension = Object.values(status).includes("needs-extension");

  const stopRecording = () => {
    setRecording(null);
    setMessage(null);
  };
  /** A combinação gravada, ou `null` com o motivo de não valer na linha `id`. */
  const accepted = (id: string, recorded: Exclude<Recorded, { kind: "pending" }>): string | null => {
    if (recorded.kind === "ok") return recorded.accel;
    setMessage({ id, text: recorded.kind === "unsupported" ? t.unsupportedKey : t.needsModifier(requiredModifiers(os).join(", ")) });
    return null;
  };
  const conflict = (id: string, accel: string, name: string) => setMessage({ id, text: t.shortcutConflict(chips(accel), name) });
  const record = (app: AppEntry, result: Exclude<Recorded, { kind: "pending" }>) => {
    const accel = accepted(app.id, result);
    if (!accel) return;
    if (reserved.includes(accel)) return conflict(app.id, accel, t.launcher);
    const owner = shortcutOwner(everyPinned, config.appShortcuts, app.id, accel);
    if (owner) return conflict(app.id, accel, owner.name);
    update({ appShortcuts: assignShortcut(everyPinned, config.appShortcuts, app.id, accel) });
    stopRecording();
  };
  const recordLauncher = (result: Exclude<Recorded, { kind: "pending" }>) => {
    const accel = accepted(LAUNCHER_KEY, result);
    if (!accel) return;
    const owner = everyPinned.find((a) => config.appShortcuts[a.id] === accel);
    if (owner) return conflict(LAUNCHER_KEY, accel, owner.name);
    update({ launcherShortcut: accel });
    stopRecording();
  };

  const recorder = (app: AppEntry, key: string) =>
    supported && (
      <ShortcutRecorder
        name={app.name}
        shortcut={shortcutOf(app)}
        inactive={inactive(app)}
        recording={recording === app.id}
        onStart={() => {
          setExpanded(key);
          setMessage(null);
          setRecording(app.id);
        }}
        onCancel={stopRecording}
        onRecord={(recorded) => record(app, recorded)}
      />
    );

  /** A linha abaixo do app aberto: o que o atalho faz, o que deu errado e as ações. */
  const shortcutDetail = (app: AppEntry) => {
    const wanted = config.appShortcuts[app.id] ?? "";
    const custom = config.appShortcuts[app.id];
    const position = config.pinnedApps.findIndex((p) => p.id === app.id) + 1;
    // O padrão da posição que outro app tomou.
    const taker =
      custom === undefined && position <= 9 && !bindings.has(appKey(app.id))
        ? shortcutOwner(config.pinnedApps, config.appShortcuts, app.id, positionShortcut(position))
        : undefined;
    // A combinação que o app teria e que está com o lançador.
    const lost = !bindings.has(appKey(app.id)) && [wanted || (custom === undefined && position <= 9 ? positionShortcut(position) : "")].find((a) => reserved.includes(a));
    let hint = bindings.has(appKey(app.id))
      ? t.shortcutHint
      : lost
        ? t.shortcutTakenBy(chips(lost), t.launcher)
        : taker
          ? t.shortcutTakenBy(chips(positionShortcut(position)), taker.name)
          : t.noShortcut;
    if (inactive(app)) hint = status[appKey(app.id)] === "needs-extension" ? t.shortcutsNeedExtension : t.shortcutRefused;
    if (recording === app.id) hint = t.recordingHint;
    return (
      <>
        <span aria-live="polite">{message?.id === app.id ? message.text : hint}</span>
        <span className="shortcut-actions">
          <button
            className="btn-text"
            disabled={custom === ""}
            onClick={() => {
              stopRecording();
              update({ appShortcuts: assignShortcut(everyPinned, config.appShortcuts, app.id, "") });
            }}
          >
            {t.clearShortcut}
          </button>
          <button
            className="btn-text"
            disabled={custom === undefined}
            onClick={() => {
              stopRecording();
              update({ appShortcuts: restoreShortcut(config.appShortcuts, app.id) });
            }}
          >
            {t.restoreShortcut}
          </button>
        </span>
      </>
    );
  };

  const launcherRecorder = supported && (
    <ShortcutRecorder
      name={t.launcher}
      shortcut={config.launcherShortcut ? chips(config.launcherShortcut) : null}
      inactive={!!config.launcherShortcut && isInactive(status, "launcher")}
      recording={recording === LAUNCHER_KEY}
      onStart={() => {
        setExpanded(LAUNCHER_KEY);
        setMessage(null);
        setRecording(LAUNCHER_KEY);
      }}
      onCancel={stopRecording}
      onRecord={recordLauncher}
    />
  );
  const launcherDetail = () => {
    let hint = config.launcherShortcut ? t.launcherShortcutHint : t.noShortcut;
    if (config.launcherShortcut && isInactive(status, "launcher")) hint = status.launcher === "needs-extension" ? t.shortcutsNeedExtension : t.shortcutRefused;
    if (recording === LAUNCHER_KEY) hint = t.recordingHint;
    return (
      <>
        <span aria-live="polite">{message?.id === LAUNCHER_KEY ? message.text : hint}</span>
        <span className="shortcut-actions">
          <button
            className="btn-text"
            disabled={!config.launcherShortcut}
            onClick={() => {
              stopRecording();
              update({ launcherShortcut: "" });
            }}
          >
            {t.clearShortcut}
          </button>
        </span>
      </>
    );
  };
  const krunnerRow = supported && krunner.available && (
    <Row
      label={t.replaceKrunner}
      description={
        config.replaceKrunner && krunner.failed
          ? t.krunnerFailed
          : config.replaceKrunner && krunner.keys.length
            ? t.krunnerTaken(krunner.keys.map(chips).join(", "))
            : t.replaceKrunnerHint
      }
    >
      <Switch checked={config.replaceKrunner} onChange={(replaceKrunner) => update({ replaceKrunner })} label={t.replaceKrunner} />
    </Row>
  );

  const q = normalize(query);
  const pinnedIds = useMemo(() => new Set(config.pinnedApps.map((p) => p.id)), [config.pinnedApps]);
  const visibleItems = items.filter((k) => !q || normalize(nameOf(k)).includes(q));
  const results = useMemo(
    () => (installed ?? []).filter((a) => !pinnedIds.has(a.id) && (!q || normalize(a.name).includes(q))).slice(0, 80),
    [installed, q, pinnedIds],
  );

  const firstApp = visibleItems.find((k) => appsByKey.has(k));
  const move = (key: string, delta: -1 | 1) => {
    const patch = moveAmong(config, key, delta, among);
    if (patch) update(patch);
  };
  const remove = (key: string) => update(removeItem(config, key));
  const pin = (app: AppEntry) => update({ pinnedApps: [...config.pinnedApps, app] });

  const showPinned = filter !== "installed";
  const showInstalled = filter !== "pinned";
  // Fora da dock, o lançador continua tendo a linha dele, para o atalho.
  const launcherApart = !items.includes(LAUNCHER_KEY) && (!q || normalize(t.launcher).includes(q));
  const pinnedRows = visibleItems.length > 0 || launcherApart;
  const empty = !!q && !(showPinned && pinnedRows) && !(showInstalled && results.length) && installed !== null;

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

      {showPinned && (!q || pinnedRows) && (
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
            const folder = foldersByKey.get(key);
            const name = nameOf(key);
            const position = items.indexOf(key) + 1;
            const open = key === expanded;
            return (
              <div key={key} className="table-item" data-open={open || undefined} data-guide={key === LAUNCHER_KEY ? "launcher-row" : undefined}>
                <div className="table-row apps-grid">
                  <button className="table-name" aria-expanded={open} onClick={() => setExpanded(open ? null : key)}>
                    {app ? <AppIconImg entry={app} /> : <span className="row-icon glyph">{glyphOf(key)}</span>}
                    <span className="table-text">{name}</span>
                  </button>
                  <span data-guide={supported && key === firstApp ? "shortcut-cell" : undefined}>{app ? recorder(app, key) : key === LAUNCHER_KEY && launcherRecorder}</span>
                  <Checkbox checked label={t.inDock(name)} onChange={() => remove(key)} />
                </div>
                {open &&
                  folder?.members.map((id) => {
                    const member = config.pinnedApps.find((p) => p.id === id);
                    return (
                      member && (
                        <Fragment key={id}>
                          <div className="table-row apps-grid">
                            <span className="table-name">
                              <AppIconImg entry={member} />
                              <span className="table-text">{member.name}</span>
                            </span>
                            <span>{recorder(member, key)}</span>
                          </div>
                          {supported && (
                            <div className="table-detail">
                              <span className="table-detail-text">{shortcutDetail(member)}</span>
                            </div>
                          )}
                        </Fragment>
                      )
                    );
                  })}
                {open && (
                  <div className="table-detail">
                    {app && (
                      <span className="table-detail-text">
                        <span className="detail-path">{app.target}</span>
                        {supported && shortcutDetail(app)}
                      </span>
                    )}
                    {key === LAUNCHER_KEY && supported && <span className="table-detail-text">{launcherDetail()}</span>}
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
                {key === LAUNCHER_KEY && krunnerRow}
              </div>
            );
          })}
          {launcherApart && (
            <div className="table-item" data-open={expanded === LAUNCHER_KEY || undefined} data-guide="launcher-row">
              <div className="table-row apps-grid">
                <button className="table-name" aria-expanded={expanded === LAUNCHER_KEY} onClick={() => setExpanded(expanded === LAUNCHER_KEY ? null : LAUNCHER_KEY)}>
                  <span className="row-icon glyph">{glyphOf(LAUNCHER_KEY)}</span>
                  <span className="table-text">{t.launcher}</span>
                </button>
                <span>{launcherRecorder}</span>
                <Checkbox checked={false} label={t.inDock(t.launcher)} onChange={() => update({ showLauncher: true })} />
              </div>
              {expanded === LAUNCHER_KEY && supported && (
                <div className="table-detail">
                  <span className="table-detail-text">{launcherDetail()}</span>
                </div>
              )}
              {krunnerRow}
            </div>
          )}
          {needsExtension && (
            <div className="section-foot" role="status">
              <p className="field-hint">{extensionUpdated ? general.extensionUpdated : t.shortcutsNeedExtension}</p>
              {!extensionUpdated && (
                <button
                  className="btn-text"
                  onClick={() => void ipc.platformSetup("install-extension").then(() => setExtensionUpdated(true)).catch(console.error)}
                >
                  {general.updateExtension}
                </button>
              )}
            </div>
          )}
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
