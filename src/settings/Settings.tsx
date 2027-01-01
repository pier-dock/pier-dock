import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { User } from "lucide-react";
import { ipc, type PlatformInfo } from "../lib/ipc";
import { currentView } from "../lib/view";
import { os } from "../lib/platform";
import { useGithub } from "../hooks/useGithub";
import { useConfig } from "../store/config";
import { ErrorBoundary } from "../ui/ErrorBoundary";
import { Logo } from "../ui/Logo";
import { PlatformNotice } from "./PlatformNotice";
import { SettingsTour } from "../tour/SettingsTour";
import type { TabProps } from "./shared";
import { AppsTab } from "./tabs/AppsTab";
import { WidgetCount, WidgetsTab } from "./tabs/WidgetsTab";
import { AppearanceTab, RestoreAppearance } from "./tabs/AppearanceTab";
import { GithubTab } from "./tabs/GithubTab";
import { GeneralTab } from "./tabs/GeneralTab";
import { profileView, scopedUpdate } from "../dock/profiles";
import { TabIcon } from "./TabIcon";
import { ProfileScope } from "./ProfileScope";
import { ProfilesTab } from "./tabs/ProfilesTab";
import { useT } from "../i18n";

const TABS = [
  { id: "general", Content: GeneralTab },
  { id: "apps", Content: AppsTab },
  { id: "profiles", Content: ProfilesTab },
  { id: "widgets", Content: WidgetsTab },
  { id: "appearance", Content: AppearanceTab },
  { id: "github", Content: GithubTab },
] as const;
type TabId = (typeof TABS)[number]["id"];

/** Conta do GitHub no topo da barra lateral; o clique abre a aba dela. */
function Account({ onOpen }: { onOpen: () => void }) {
  const t = useT().githubTab;
  const data = useGithub();
  const login = data?.error ? null : data?.login;
  return (
    <button className="settings-account" onClick={onOpen}>
      <span className="settings-avatar">{login && data?.avatarUrl ? <img src={data.avatarUrl} alt="" /> : <User size={22} aria-hidden />}</span>
      <span className="settings-account-text">
        <span className="settings-account-name">{login || "GitHub"}</span>
        <span>{login ? t.account : t.notConnected}</span>
      </span>
    </button>
  );
}

const tabId = (id: string) => TABS.find((t) => t.id === id)?.id;

export function Settings() {
  const config = useConfig((s) => s.config)!;
  const update = useConfig((s) => s.update);
  const t = useT();
  const [tab, setTab] = useState<TabId>(() => tabId(currentView.kind) ?? "apps");
  const [platform, setPlatform] = useState<PlatformInfo | null>(null);
  const tabRefs = useRef<Record<string, HTMLButtonElement | null>>({});
  const refreshPlatform = () => void ipc.platformInfo().then(setPlatform).catch(() => {});
  useEffect(refreshPlatform, []);
  // No primeiro uso o tour abre sozinho; depois, só pela aba Geral.
  const [touring, setTouring] = useState(false);
  useEffect(() => {
    // Um reload no meio do tour não pode deixar a dock presa nele. No primeiro uso ela já está à
    // mostra, e continua.
    const release = () => void ipc.tourSet(null).catch(() => {});
    ipc.firstRun().then((first) => (first ? setTouring(true) : release())).catch(release);
  }, []);
  const closeTour = useCallback(() => {
    setTouring(false);
    document.querySelector<HTMLElement>('.settings-nav [aria-selected="true"]')?.focus();
  }, []);

  useEffect(() => {
    // No tour a aba é a do passo: trocada pelo menu da dock, ela tiraria o alvo da tela.
    if (touring) return;
    const unlisten = listen<string>("settings-tab", (e) => {
      const id = tabId(e.payload);
      if (id) setTab(id);
    });
    return () => {
      unlisten.then((f) => f());
    };
  }, [touring]);

  // Setas e Home/End andam entre as abas, como num tablist nativo.
  const onTabKey = (e: React.KeyboardEvent) => {
    const i = TABS.findIndex((t) => t.id === tab);
    const next = { ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: TABS.length - 1 }[e.key];
    if (next === undefined) return;
    e.preventDefault();
    const target = TABS[(next + TABS.length) % TABS.length];
    setTab(target.id);
    tabRefs.current[target.id]?.focus();
  };

  // Apps e Widgets editam o conteúdo de um perfil; o resto da config é um só.
  const [editing, setEditing] = useState<string | null>(null);
  const editingId = config.dockProfiles.some((p) => p.id === editing) ? editing! : config.activeProfile;
  const scoped = tab === "apps" || tab === "widgets";
  const editProfile = (id: string, target: "apps" | "widgets") => {
    setEditing(id);
    setTab(target);
  };
  const props: TabProps = scoped
    ? { config: profileView(config, editingId), update: (p) => void scopedUpdate(update, editingId)(p), platform }
    : { config, update: (p) => void update(p), platform, editProfile, openGuide: () => setTouring(true) };
  const { Content } = TABS.find((t) => t.id === tab)!;
  const contentKey = scoped ? `${tab}:${editingId}` : tab;

  // Cada aba começa do topo.
  const main = useRef<HTMLElement>(null);
  useEffect(() => {
    main.current?.scrollTo(0, 0);
  }, [tab]);

  return (
    <div className="settings" data-glass>
      {/* No macOS a barra de título é a do app (os semáforos ficam por cima); nos outros, a nativa. */}
      {os === "macos" && (
        <header className="settings-header" data-tauri-drag-region>
          <Logo size={16} />
          {t.settings.title}
        </header>
      )}
      <div className="settings-body">
        <nav className="settings-nav" aria-label={t.settings.sections}>
          <Account onOpen={() => setTab("github")} />
          <div className="settings-nav-group" role="tablist" aria-orientation="vertical" aria-label={t.settings.sections} onKeyDown={onTabKey}>
            {TABS.map(({ id }) => (
              <button
                key={id}
                ref={(el) => (tabRefs.current[id] = el)}
                id={`tab-${id}`}
                role="tab"
                aria-selected={tab === id}
                aria-controls="settings-panel"
                tabIndex={tab === id ? 0 : -1}
                className="settings-nav-item"
                onClick={() => setTab(id)}
              >
                <TabIcon tab={id} />
                {t.settings.tabs[id]}
              </button>
            ))}
          </div>
        </nav>
        <main ref={main} className="settings-main" id="settings-panel" role="tabpanel" aria-labelledby={`tab-${tab}`}>
          <div className="settings-title">
            <h1>{t.settings.tabs[tab]}</h1>
            {tab === "widgets" && <WidgetCount config={props.config} />}
            {scoped && <ProfileScope config={config} editingId={editingId} onChange={setEditing} />}
            {tab === "appearance" && <RestoreAppearance config={config} update={props.update} />}
          </div>
          <PlatformNotice platform={platform} refresh={refreshPlatform} offerExtension={touring} />
          {scoped && editingId !== config.activeProfile && <p className="field-hint profile-scope-hint">{t.profiles.notActive}</p>}
          <ErrorBoundary key={contentKey}>
            <Content {...props} />
          </ErrorBoundary>
        </main>
      </div>
      {touring && <SettingsTour platform={platform} refresh={refreshPlatform} setTab={setTab} done={closeTour} />}
    </div>
  );
}
