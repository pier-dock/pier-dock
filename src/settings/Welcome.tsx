import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { ipc, type Permission, type PlatformInfo } from "../lib/ipc";
import { keys, labels } from "../lib/platform";
import { useT } from "../i18n";
import { useConfig } from "../store/config";
import { Kbd } from "../ui/Kbd";
import { Logo } from "../ui/Logo";
import { Segmented } from "../ui/Segmented";
import { PermissionsDialog } from "./PermissionsDialog";
import { usePlatformSetup } from "./PlatformNotice";
import { TabIcon } from "./TabIcon";

const STEPS = ["dock", "settings", "system", "shortcuts"] as const;
export const SYSTEM_STEP = STEPS.indexOf("system");
const GUIDE_TABS = ["apps", "widgets", "appearance", "profiles"] as const;

interface SystemProps {
  platform: PlatformInfo;
  refresh: () => void;
}

function DockStep({ platform }: { platform: PlatformInfo | null }) {
  const t = useT();
  return (
    <>
      <p>{t.welcome.dockIntro}</p>
      <ul>
        <li>{t.welcome.dockClick}</li>
        <li>{t.welcome.dockRightClick}</li>
        <li>{t.apps.reorderHint(labels(platform?.desktop).dropHint)}</li>
        <li>{t.welcome.dockScroll}</li>
      </ul>
    </>
  );
}

function SettingsStep() {
  const t = useT();
  return (
    <>
      <p>{t.welcome.settingsIntro}</p>
      <ul className="welcome-tabs">
        {GUIDE_TABS.map((tab) => (
          <li key={tab}>
            <TabIcon tab={tab} />
            <span>
              <strong>{t.settings.tabs[tab]}</strong>: {t.welcome.settingsTabs[tab]}
            </span>
          </li>
        ))}
      </ul>
    </>
  );
}

/** Substituir a barra do sistema ou manter as duas: mostra o que vale e só muda num clique. */
function BarChoice({ platform }: { platform: PlatformInfo }) {
  const { welcome: t, general } = useT();
  const hide = useConfig((s) => s.config!.hideTaskbar);
  const update = useConfig((s) => s.update);
  const question = platform.desktop === "kde" ? t.replaceQuestionKde : t.replaceQuestion[platform.os];
  return (
    <>
      <p>{question}</p>
      <Segmented
        label={general.replaceBar}
        value={hide ? "replace" : "keep"}
        onChange={(value) => void update({ hideTaskbar: value === "replace" })}
        options={[
          { value: "keep", label: t.keepBoth },
          { value: "replace", label: t.replace },
        ]}
      />
    </>
  );
}

function Gnome({ platform, refresh }: SystemProps) {
  const t = useT().welcome;
  const notice = useT().notice;
  const setup = usePlatformSetup(platform, refresh);
  // No X11 as janelas aparecem sem a extensão, mas o Dash só some com ela.
  const missing = platform.windowList === "needs-extension" || (platform.windowList === "ok" && !platform.hideNative);
  let status = platform.windowList === "ok" ? t.gnomeOk : setup.text;
  if (missing) status = setup.installed ? notice.extensionInstalled : t.gnomeMissing;
  return (
    <>
      <p>{t.gnomeIntro}</p>
      <p role="status">
        {status}
        {setup.error}
      </p>
      {missing && setup.install && (
        <button className="btn" onClick={setup.install.run}>
          {setup.install.label}
        </button>
      )}
      {platform.hideNative && <BarChoice platform={platform} />}
    </>
  );
}

function Kde({ platform, refresh }: SystemProps) {
  const t = useT().welcome;
  const notice = useT().notice;
  const hide = useConfig((s) => s.config!.hideTaskbar);
  const [status, setStatus] = useState("ok");
  const [checks, setChecks] = useState(0);
  // O `save_config` já foi chamado quando este efeito roda; a resposta vem depois de tentar o painel.
  useEffect(() => {
    let current = true;
    ipc
      .panelStatus()
      .then((s) => current && setStatus(s))
      .catch(console.error);
    return () => {
      current = false;
    };
  }, [hide, checks]);
  const problem = !platform.hideNative || status === "waiting" ? t.kdeWaiting : status === "failed" ? t.kdeFailed : null;
  const checkAgain = () => {
    refresh();
    setChecks((n) => n + 1);
  };
  return (
    <>
      <p>{t.kdeIntro}</p>
      {platform.windowList !== "ok" && <p>{notice.x11Only}</p>}
      {platform.hideNative && <BarChoice platform={platform} />}
      {problem && (
        <p role="status">
          {problem}{" "}
          <button className="btn-text" onClick={checkAgain}>
            {notice.checkAgain}
          </button>
        </p>
      )}
      <p>{t.kdeHow}</p>
      <p>{t.kdeAutoHide}</p>
    </>
  );
}

function Mac({ platform, refresh }: SystemProps) {
  const t = useT();
  const setup = usePlatformSetup(platform, refresh);
  const [permissions, setPermissions] = useState<Permission[]>([]);
  const [reviewing, setReviewing] = useState(false);
  const reread = useCallback(() => {
    ipc.permissions().then(setPermissions).catch(console.error);
  }, []);
  useEffect(reread, [reread]);
  return (
    <>
      <BarChoice platform={platform} />
      <p>{t.welcome.macos}</p>
      <p>{platform.windowList === "ok" ? t.welcome.macosPermissions : setup.text}</p>
      {permissions.length > 0 && (
        <button className="btn" onClick={() => setReviewing(true)}>
          {t.permissions.review}
        </button>
      )}
      {reviewing && <PermissionsDialog permissions={permissions} refresh={reread} onClose={() => setReviewing(false)} />}
    </>
  );
}

function SystemStep({ platform, refresh }: SystemProps) {
  const t = useT().welcome;
  const notice = usePlatformSetup(platform, refresh).text;
  // O plasmashell pode ter subido, ou a extensão carregado, depois que a janela abriu.
  useEffect(() => {
    refresh();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  if (platform.os === "windows") {
    return (
      <>
        <BarChoice platform={platform} />
        <p>{t.windows}</p>
      </>
    );
  }
  if (platform.os === "macos") return <Mac platform={platform} refresh={refresh} />;
  if (platform.desktop === "gnome") return <Gnome platform={platform} refresh={refresh} />;
  if (platform.desktop === "kde") return <Kde platform={platform} refresh={refresh} />;
  return (
    <>
      <p>{platform.desktop === "hyprland" ? t.hyprland : t.linux}</p>
      {platform.windowList !== "ok" && <p>{notice}</p>}
      {platform.hideNative ? <BarChoice platform={platform} /> : <p>{t.keepsBar}</p>}
    </>
  );
}

function ShortcutsStep({ platform }: { platform: PlatformInfo | null }) {
  const t = useT().welcome;
  const inDock = useConfig((s) => s.config!.showLauncher);
  const update = useConfig((s) => s.update);
  return (
    <>
      <p>
        <Kbd keys={`${keys.appShortcut} 1…9`} /> {t.shortcut}
      </p>
      <p>{platform?.shortcuts === false ? t.noShortcuts : t.shortcutsList}</p>
      <p>{t.launcher}</p>
      {inDock ? (
        <p role="status">{t.launcherAdded}</p>
      ) : (
        <button className="btn" onClick={() => void update({ showLauncher: true })}>
          {t.addLauncher}
        </button>
      )}
    </>
  );
}

/**
 * Guia do primeiro uso, reaberto pela aba Geral. A barra do sistema continua visível até o usuário
 * escolher no passo do sistema. Concluir ou pular grava a config, e o guia não volta sozinho.
 */
export function Welcome({ step, setStep, platform, refresh, done }: { step: number; setStep: (step: number) => void; platform: PlatformInfo | null; refresh: () => void; done: () => void }) {
  const t = useT().welcome;
  const update = useConfig((s) => s.update);
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    heading.current?.focus();
  }, [step]);
  const finish = () => {
    void update({});
    done();
  };
  const content: Record<(typeof STEPS)[number], [string, ReactNode]> = {
    dock: [t.dockTitle, <DockStep platform={platform} />],
    settings: [t.settingsTitle, <SettingsStep />],
    system: [t.systemTitle, platform && <SystemStep platform={platform} refresh={refresh} />],
    shortcuts: [t.shortcutsTitle, <ShortcutsStep platform={platform} />],
  };
  const [title, body] = content[STEPS[step]];
  const last = step === STEPS.length - 1;
  return (
    <section className="welcome" aria-label={t.title}>
      <Logo size={30} />
      <div className="welcome-text">
        <span className="field-hint">
          {t.title} · {t.step(step + 1, STEPS.length)}
        </span>
        <h2 ref={heading} tabIndex={-1}>
          {title}
        </h2>
        {body}
        <div className="welcome-footer">
          <button className="btn-text" onClick={finish}>
            {t.skip}
          </button>
          <div className="welcome-actions">
            {step > 0 && (
              <button className="btn" onClick={() => setStep(step - 1)}>
                {t.back}
              </button>
            )}
            {/* A chave mantém o foco fora do botão que muda de função no último passo. */}
            <button key={last ? "finish" : "next"} className="btn btn-primary" onClick={last ? finish : () => setStep(step + 1)}>
              {last ? t.finish : t.next}
            </button>
          </div>
        </div>
      </div>
    </section>
  );
}
