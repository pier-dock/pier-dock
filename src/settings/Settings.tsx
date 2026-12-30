import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { AppWindow, Calendar, Clock, CloudSun, GitBranch, LayoutGrid, Layers, Music, Palette, SlidersHorizontal, Timer, type LucideIcon } from "lucide-react";
import { ipc, type PlatformInfo, type WidgetKind } from "../lib/ipc";
import { currentView } from "../lib/view";
import { os, widgetSupported } from "../lib/platform";
import { useConfig } from "../store/config";
import { ErrorBoundary } from "../ui/ErrorBoundary";
import { Logo } from "../ui/Logo";
import { Tile, type Tone } from "../ui/Card";
import { PlatformNotice } from "./PlatformNotice";
import { Welcome } from "./Welcome";
import type { TabProps } from "./shared";
import { AppsTab } from "./tabs/AppsTab";
import { WidgetsTab } from "./tabs/WidgetsTab";
import { AppearanceTab, RestoreAppearance } from "./tabs/AppearanceTab";
import { GithubTab } from "./tabs/GithubTab";
import { GeneralTab } from "./tabs/GeneralTab";
import { profileView, scopedUpdate } from "../dock/profiles";
import { ProfileScope } from "./ProfileScope";
import { ProfilesTab } from "./tabs/ProfilesTab";
import { useT } from "../i18n";

const TABS = [
  { id: "general", icon: SlidersHorizontal, tone: "gray", Content: GeneralTab },
  { id: "apps", icon: AppWindow, tone: "red", Content: AppsTab },
  { id: "profiles", icon: Layers, tone: "violet", Content: ProfilesTab },
  { id: "widgets", icon: LayoutGrid, tone: "blue", Content: WidgetsTab },
  { id: "appearance", icon: Palette, tone: "orange", Content: AppearanceTab },
  { id: "github", icon: GitBranch, tone: "graphite", Content: GithubTab },
] as const;
type TabId = (typeof TABS)[number]["id"];

/** Widgets com atalho na barra lateral: abrem a aba de widgets já com as opções expandidas. */
const SHORTCUTS: { kind: WidgetKind; icon: LucideIcon; tone: Tone }[] = [
  { kind: "media", icon: Music, tone: "green" },
  { kind: "weather", icon: CloudSun, tone: "sky" },
  { kind: "pomodoro", icon: Timer, tone: "red" },
  { kind: "calendar", icon: Calendar, tone: "light" },
  { kind: "clock", icon: Clock, tone: "gray" },
];

const tabId = (id: string) => TABS.find((t) => t.id === id)?.id;

export function Settings() {
  const config = useConfig((s) => s.config)!;
  const update = useConfig((s) => s.update);
  const t = useT();
  const [tab, setTab] = useState<TabId>(() => tabId(currentView.kind) ?? "apps");
  const [platform, setPlatform] = useState<PlatformInfo | null>(null);
  // `visit` remonta a aba a cada atalho, para a busca e o filtro não esconderem o widget pedido.
  const [shortcut, setShortcut] = useState<{ kind: WidgetKind | null; visit: number }>({ kind: null, visit: 0 });
  const [openKind, setOpenKind] = useState<WidgetKind | null>(null);
  const tabRefs = useRef<Record<string, HTMLButtonElement | null>>({});
  const refreshPlatform = () => void ipc.platformInfo().then(setPlatform).catch(() => {});
  useEffect(refreshPlatform, []);
  const [firstRun, setFirstRun] = useState(false);
  useEffect(() => {
    ipc.firstRun().then(setFirstRun).catch(() => {});
  }, []);

  const openTab = (id: TabId) => {
    setTab(id);
    setShortcut((s) => (s.kind ? { ...s, kind: null } : s));
  };
  const openWidget = (kind: WidgetKind) => {
    setTab("widgets");
    setShortcut((s) => ({ kind, visit: s.visit + 1 }));
  };
  useEffect(() => {
    const unlisten = listen<string>("settings-tab", (e) => {
      const id = tabId(e.payload);
      if (id) openTab(id);
    });
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  // Setas e Home/End andam entre as abas, como num tablist nativo.
  const onTabKey = (e: React.KeyboardEvent) => {
    const i = TABS.findIndex((t) => t.id === tab);
    const next = { ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: TABS.length - 1 }[e.key];
    if (next === undefined) return;
    e.preventDefault();
    const target = TABS[(next + TABS.length) % TABS.length];
    openTab(target.id);
    tabRefs.current[target.id]?.focus();
  };

  // Apps e Widgets editam o conteúdo de um perfil; o resto da config é um só.
  const [editing, setEditing] = useState<string | null>(null);
  const editingId = config.dockProfiles.some((p) => p.id === editing) ? editing! : config.activeProfile;
  const scoped = tab === "apps" || tab === "widgets";
  const editProfile = (id: string, target: "apps" | "widgets") => {
    setEditing(id);
    openTab(target);
  };
  const props: TabProps = scoped
    ? { config: profileView(config, editingId), update: (p) => void scopedUpdate(update, editingId)(p), platform, openWidget: shortcut.kind, onWidgetOpen: setOpenKind }
    : { config, update: (p) => void update(p), platform, editProfile };
  const { Content } = TABS.find((t) => t.id === tab)!;
  const contentKey = scoped ? `${tab}:${editingId}:${shortcut.visit}` : tab;

  // Cada aba começa do topo; a de widgets rola sozinha até o widget de um atalho.
  const main = useRef<HTMLElement>(null);
  useEffect(() => {
    if (!shortcut.kind) main.current?.scrollTo(0, 0);
  }, [tab, shortcut.kind]);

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
          <div className="settings-nav-group" role="tablist" aria-orientation="vertical" aria-label={t.settings.sections} onKeyDown={onTabKey}>
            {TABS.map(({ id, icon, tone }) => (
              <button
                key={id}
                ref={(el) => (tabRefs.current[id] = el)}
                id={`tab-${id}`}
                role="tab"
                aria-selected={tab === id}
                aria-controls="settings-panel"
                tabIndex={tab === id ? 0 : -1}
                className="settings-nav-item"
                onClick={() => openTab(id)}
              >
                <Tile icon={icon} tone={tone} />
                {t.settings.tabs[id]}
              </button>
            ))}
          </div>
          <div className="settings-nav-group" role="group" aria-labelledby="settings-nav-widgets">
            <h2 id="settings-nav-widgets" className="settings-nav-title">
              {t.settings.widgetShortcuts}
            </h2>
            {SHORTCUTS.filter(({ kind }) => widgetSupported(kind)).map(({ kind, icon, tone }) => (
              <button key={kind} className="settings-nav-item" aria-current={tab === "widgets" && openKind === kind ? "true" : undefined} onClick={() => openWidget(kind)}>
                <Tile icon={icon} tone={tone} />
                {t.widgets.info[kind].name}
              </button>
            ))}
          </div>
        </nav>
        <main ref={main} className="settings-main" id="settings-panel" role="tabpanel" aria-labelledby={`tab-${tab}`}>
          <div className="settings-title">
            <h1>{t.settings.tabs[tab]}</h1>
            {scoped && <ProfileScope config={config} editingId={editingId} onChange={setEditing} />}
            {tab === "appearance" && <RestoreAppearance config={config} update={props.update} />}
          </div>
          <PlatformNotice platform={platform} refresh={refreshPlatform} />
          {firstRun && <Welcome platform={platform} update={props.update} done={() => setFirstRun(false)} />}
          {scoped && editingId !== config.activeProfile && <p className="field-hint profile-scope-hint">{t.profiles.notActive}</p>}
          <ErrorBoundary key={contentKey}>
            <Content {...props} />
          </ErrorBoundary>
        </main>
      </div>
    </div>
  );
}
