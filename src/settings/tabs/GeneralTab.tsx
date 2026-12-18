import { useCallback, useEffect, useState, type ReactNode } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { listen } from "@tauri-apps/api/event";
import { disable as disableAutostart, enable as enableAutostart, isEnabled as autostartEnabled } from "@tauri-apps/plugin-autostart";
import { Bug, Globe, Lightbulb, Sparkles } from "lucide-react";
import { ipc, type MonitorInfo, type Permission, type ReportKind, type UpdateInfo } from "../../lib/ipc";
import { labels, os } from "../../lib/platform";
import { Card, Row, SectionLabel } from "../../ui/Card";
import { Logo } from "../../ui/Logo";
import { Segmented } from "../../ui/Segmented";
import { Switch } from "../../ui/Switch";
import type { TabProps } from "../shared";
import { ReportDialog } from "../ReportDialog";
import { ConfirmDialog } from "../ConfirmDialog";
import { PermissionsDialog } from "../PermissionsDialog";
import { LanguageSelect } from "../../ui/LanguageSelect";
import { BrazilFlag, TurkeyFlag, UnitedStatesFlag } from "../../ui/flags";
import { locale, useT, type Dict, type LanguageSetting } from "../../i18n";

// Cada idioma aparece com o próprio nome, para ser achado mesmo com a interface em outro.
const LANGUAGES: { value: LanguageSetting; label: string; icon: ReactNode }[] = [
  { value: "pt", label: "Português", icon: <BrazilFlag /> },
  { value: "en", label: "English", icon: <UnitedStatesFlag /> },
  { value: "tr", label: "Türkçe", icon: <TurkeyFlag /> },
];

type UpdateStatus =
  | { kind: "checking" }
  | { kind: "latest" }
  | { kind: "available"; version: string }
  | { kind: "installing"; version: string }
  | { kind: "error"; message: string };

function updateText(status: UpdateStatus, t: Dict["general"]) {
  switch (status.kind) {
    case "checking":
      return t.checking;
    case "latest":
      return t.latest;
    case "available":
      return t.available(status.version);
    case "installing":
      return t.installing(status.version);
    case "error":
      return status.message;
  }
}

/** "Gravação de Tela: pendente · 3 concedidas": as que faltam primeiro, as concedidas só contadas. */
function permissionSummary(permissions: Permission[], t: Dict["permissions"]) {
  const pending = permissions.filter((p) => p.status === "denied" || p.status === "not-determined");
  if (!pending.length) return t.allGranted;
  const granted = permissions.filter((p) => p.status === "granted").length;
  const parts = pending.map((p) => t.summary(t.names[p.id], t.status[p.status].toLocaleLowerCase(locale())));
  if (granted) parts.push(t.grantedCount(granted));
  return parts.join(" · ");
}

export function GeneralTab({ config, update, platform }: TabProps) {
  const [autostart, setAutostart] = useState<boolean | null>(null);
  const [version, setVersion] = useState("");
  const [updateStatus, setUpdateStatus] = useState<UpdateStatus>({ kind: "checking" });
  const [report, setReport] = useState<ReportKind | null>(null);
  const [transfer, setTransfer] = useState<string | null>(null);
  const [confirmReset, setConfirmReset] = useState(false);
  const [permissions, setPermissions] = useState<Permission[]>([]);
  const [reviewing, setReviewing] = useState(false);
  const [monitors, setMonitors] = useState<MonitorInfo[]>([]);
  const [extensionUpdated, setExtensionUpdated] = useState(false);
  const { general: t, report: reportT, permissions: permissionsT } = useT();
  const platformLabels = labels();

  const checkUpdate = () => {
    setUpdateStatus({ kind: "checking" });
    ipc
      .checkUpdate()
      .then((info) => setUpdateStatus(info ? { kind: "available", version: info.version } : { kind: "latest" }))
      .catch(() => setUpdateStatus({ kind: "error", message: t.checkFailed }));
  };

  const installUpdate = (version: string) => {
    setUpdateStatus({ kind: "installing", version });
    ipc.installUpdate().catch(() => setUpdateStatus({ kind: "error", message: t.updateFailed }));
  };

  useEffect(() => {
    autostartEnabled().then(setAutostart).catch(() => setAutostart(false));
    getVersion().then(setVersion).catch(() => {});
    checkUpdate();
    const unlisten = listen<UpdateInfo>("update-available", (e) =>
      setUpdateStatus((s) => (s.kind === "installing" ? s : { kind: "available", version: e.payload.version })),
    );
    return () => {
      unlisten.then((f) => f());
    };
    // Uma checagem ao abrir a aba; as próximas vêm do botão ou do evento.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const refreshSystem = useCallback(() => {
    ipc.permissions().then(setPermissions).catch(console.error);
    ipc.listMonitors().then(setMonitors).catch(console.error);
  }, []);
  useEffect(() => {
    refreshSystem();
    window.addEventListener("focus", refreshSystem);
    return () => window.removeEventListener("focus", refreshSystem);
  }, [refreshSystem]);

  const fixedMonitor = config.dockMonitor !== "primary" && config.dockMonitor !== "cursor" && config.dockMonitor !== "all";
  const chosenMissing = fixedMonitor && !monitors.some((m) => m.id === config.dockMonitor);
  const monitorOptions = [
    { value: "primary", label: t.primaryMonitor },
    ...monitors.filter((m) => !m.primary).map((m) => ({ value: m.id, label: m.id })),
    ...(platform?.followCursor || config.dockMonitor === "cursor" ? [{ value: "cursor", label: t.followCursor }] : []),
    ...(monitors.length > 1 || config.dockMonitor === "all" ? [{ value: "all", label: t.allMonitors }] : []),
    ...(chosenMissing ? [{ value: config.dockMonitor, label: t.disconnected(config.dockMonitor) }] : []),
  ];
  const updateExtension = () =>
    ipc
      .platformSetup("install-extension")
      .then(() => setExtensionUpdated(true))
      .catch(console.error);
  const oldExtension = platform && !platform.reserveAnyMonitor && config.dockMonitor !== "primary";
  const oldFullscreen = platform && !platform.fullscreenPerMonitor && config.dockMonitor === "all";
  const oldGlass = platform?.glassNeedsExtension === true;
  const extensionHint = oldGlass ? t.gnomeGlass : oldExtension ? t.gnomeReserve : t.gnomeFullscreen;
  const monitorHint = chosenMissing ? (
    t.monitorFallback
  ) : extensionUpdated ? (
    t.extensionUpdated
  ) : oldExtension || oldFullscreen || oldGlass ? (
    <>
      {extensionHint}{" "}
      <button className="btn-text" onClick={updateExtension}>
        {t.updateExtension}
      </button>
    </>
  ) : undefined;

  const transferConfig = (run: () => Promise<boolean>, done: string) => {
    setTransfer(null);
    run()
      .then((changed) => changed && setTransfer(done))
      .catch((e) => {
        console.error(e);
        setTransfer(t.transferFailed);
      });
  };

  const toggleAutostart = async (on: boolean) => {
    await (on ? enableAutostart() : disableAutostart());
    setAutostart(await autostartEnabled());
  };

  return (
    <div className="column">
      <div className="field">
        <SectionLabel>{t.behavior}</SectionLabel>
        <Card>
          <Row label={t.language}>
            <LanguageSelect
              label={t.language}
              value={config.language}
              onChange={(language) => update({ language })}
              options={[{ value: "system", label: t.languageSystem, icon: <Globe size={16} aria-hidden /> }, ...LANGUAGES]}
            />
          </Row>
          <Row label={platformLabels.autostart}>
            <Switch checked={!!autostart} disabled={autostart === null} label={platformLabels.autostart} onChange={toggleAutostart} />
          </Row>
          <Row label={t.autoUpdate} description={t.autoUpdateHint}>
            <Switch checked={config.autoUpdate} label={t.autoUpdate} onChange={(autoUpdate) => update({ autoUpdate })} />
          </Row>
          {(monitors.length > 1 || config.dockMonitor !== "primary") && (
            <Row label={t.dockMonitor} description={monitorHint}>
              <Segmented label={t.dockMonitor} value={config.dockMonitor} onChange={(dockMonitor) => update({ dockMonitor })} options={monitorOptions} />
            </Row>
          )}
          {platform?.hideNative && (
            <Row label={t.replaceBar} description={platformLabels.nativeBar}>
              <Switch checked={config.hideTaskbar} label={t.replaceBar} onChange={(hideTaskbar) => update({ hideTaskbar })} />
            </Row>
          )}
        </Card>
      </div>

      {platform && (os === "linux" || permissions.length > 0) && (
        <div className="field">
          <SectionLabel>{t.system}</SectionLabel>
          <Card>
            {os === "linux" && <Row label={t.openWindows} description={t.permission[platform.windowList]} />}
            {permissions.length > 0 && (
              <Row label={permissionsT.row} description={permissionSummary(permissions, permissionsT)}>
                <button className="btn" onClick={() => setReviewing(true)}>
                  {permissionsT.review}
                </button>
              </Row>
            )}
          </Card>
        </div>
      )}
      {reviewing && <PermissionsDialog permissions={permissions} refresh={refreshSystem} onClose={() => setReviewing(false)} />}

      <div className="field">
        <SectionLabel>{t.settingsFile}</SectionLabel>
        <Card>
          <Row label={t.transfer} description={transfer ?? t.transferHint}>
            <button className="btn" onClick={() => transferConfig(ipc.importConfig, t.imported)}>
              {t.importConfig}
            </button>
            <button className="btn" onClick={() => transferConfig(ipc.exportConfig, t.exported)}>
              {t.exportConfig}
            </button>
          </Row>
        </Card>
      </div>

      <div className="version-card">
        <span className="version-logo">
          <Logo size={30} />
        </span>
        <div className="account-text">
          <span className="version-name">Pier {version}</span>
          <span className="account-sub">{updateText(updateStatus, t)}</span>
        </div>
        {updateStatus.kind === "available" ? (
          <button className="btn btn-primary" onClick={() => installUpdate(updateStatus.version)}>
            {t.installRestart}
          </button>
        ) : (
          <button className="btn" disabled={updateStatus.kind === "checking" || updateStatus.kind === "installing"} onClick={checkUpdate}>
            {t.checkUpdates}
          </button>
        )}
      </div>

      <div className="report-actions">
        <button className="btn" onClick={() => setReport("bug")}>
          <Bug size={14} />
          {reportT.reportProblem}
        </button>
        <button className="btn-text" onClick={() => setReport("feature")}>
          <Lightbulb size={14} />
          {reportT.suggestFeature}
        </button>
        <button className="btn-text" onClick={() => ipc.openWhatsNew().catch(console.error)}>
          <Sparkles size={14} />
          {t.whatsNew}
        </button>
      </div>
      {report && <ReportDialog kind={report} onClose={() => setReport(null)} />}

      <div className="reset-actions">
        <button className="btn btn-danger" onClick={() => setConfirmReset(true)}>
          {t.resetAll}
        </button>
      </div>
      {confirmReset && (
        <ConfirmDialog
          title={t.resetTitle}
          description={t.resetDescription}
          confirmLabel={t.reset}
          onConfirm={() => ipc.resetConfig().catch(console.error)}
          onClose={() => setConfirmReset(false)}
        />
      )}

      <p className="field-hint">{t.restoreHint[os]}</p>
    </div>
  );
}
