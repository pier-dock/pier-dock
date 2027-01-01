import { invoke } from "@tauri-apps/api/core";
import type { Lang, LanguageSetting } from "../i18n";
import type { Accent } from "../theme/accents";

export interface AppEntry {
  id: string;
  name: string;
  target: string;
  exe?: string | null;
  aumid?: string | null;
}

export type WidgetKind =
  | "media"
  | "github-review"
  | "github-mine"
  | "github-commits"
  | "github-contrib"
  | "tray"
  | "network"
  | "volume"
  | "bluetooth"
  | "battery"
  | "clock"
  | "show-desktop"
  | "do-not-disturb"
  | "keyboard-layout"
  | "notifications"
  | "weather"
  | "pomodoro"
  | "system-usage"
  | "calendar"
  | "ai-usage"
  | "ai-agents"
  | "market"
  | "notes"
  | "pokemon"
  | "git-status"
  | "local-ports"
  | "pipeline";

export interface WidgetConfig {
  kind: WidgetKind;
  enabled: boolean;
  size: WidgetSize;
}

/** Widgets agrupados no mesmo cartão 2x2 da dock; a ordem dos membros é a ordem exibida. */
export interface WidgetGroup {
  id: string;
  members: WidgetKind[];
}

/** Pasta de apps fixados, um ícone só na dock. `members` são ids de `pinnedApps`, na ordem exibida. */
export interface AppFolder {
  id: string;
  /** Vazio usa o nome padrão no idioma atual. */
  name: string;
  members: string[];
}

/** "count": nas contribuições é o total do ano sem o mapa; nos widgets de PR é a contagem com rótulo, sem ícone. */
export type WidgetSize = "small" | "wide" | "count";

export interface WeatherLocation {
  name: string;
  admin: string;
  latitude: number;
  longitude: number;
}

export interface PomodoroConfig {
  preset: "25-5" | "50-10" | "custom";
  focusMinutes: number;
  breakMinutes: number;
}

/** Borda da tela onde a dock fica. Nas laterais a barra é vertical. */
export type DockPosition = "bottom" | "top" | "left" | "right";

export type AgentPetMascot = "clawd" | "pokemon";

/** Som de notificação nativo do sistema, para o alerta das sessões de IA. */
export interface AlertSound {
  id: string;
  label: string;
}

/** Um arranjo da dock. O conteúdo do perfil ativo fica no topo da `Config`, de onde o app lê. */
export interface DockProfile {
  id: string;
  name: string;
  /** Chave de `PROFILE_ICONS`. */
  icon: string;
  accent: Accent;
  pinnedApps: AppEntry[];
  widgets: WidgetConfig[];
  dockOrder: string[];
  widgetGroups: WidgetGroup[];
  appFolders: AppFolder[];
  showStartButton: boolean;
  showLauncher: boolean;
}

export interface Config {
  pinnedApps: AppEntry[];
  widgets: WidgetConfig[];
  material: "glass" | "solid";
  iconPack: "system" | "original" | "mono-dark" | "mono-white" | "gruvbox-dark" | "gruvbox-light";
  /** Disable native blur and decorative dock/icon shadows without changing the chosen material. */
  reducedEffects: boolean;
  /** Opacidade da tinta sobre o vidro da dock (0 a 1). */
  glassOpacity: number;
  accent: Accent;
  iconSize: number;
  magnification: number;
  showRunningUnpinned: boolean;
  hideTaskbar: boolean;
  autoHide: "never" | "smart" | "always";
  /** "fit" (barra do tamanho do conteúdo) ou "full" (ponta a ponta, como um painel). */
  dockWidth: "fit" | "full";
  /** Altura da barra em pixels; `null` acompanha o tamanho do ícone (`iconSize + 24`). */
  dockHeight: number | null;
  /** Borda da tela onde a dock fica. */
  dockPosition: DockPosition;
  /** `primary`, `cursor`, `all` ou o id de um monitor (`MonitorInfo.id`). */
  dockMonitor: string;
  githubPollMinutes: number;
  aiPollMinutes: number;
  /** Qual IA o widget de uso lê: "auto" (a de leitura mais recente), "claude" ou "codex". */
  aiProvider: AiProviderChoice;
  /** Ordem dos itens na dock: `start`, `app:<id>`, `widget:<kind>`, `group:<id>` e `divider:<id>`. */
  dockOrder: string[];
  /** Widgets agrupados; cada grupo ocupa um único lugar na dock. */
  widgetGroups: WidgetGroup[];
  appFolders: AppFolder[];
  showStartButton: boolean;
  /** Botão do lançador de apps do próprio Pier (a lista de todos os instalados). */
  showLauncher: boolean;
  /** Atalhos personalizados pelo id do app (`lib/shortcuts.ts`); "" é sem atalho. Valem em todos os perfis. */
  appShortcuts: Record<string, string>;
  /** Atalho que abre o lançador no meio do monitor; "" é nenhum. */
  launcherShortcut: string;
  /** KDE: o lançador assume as teclas globais do KRunner. */
  replaceKrunner: boolean;
  /** Apps fixados no topo do lançador, em galeria. Independe dos fixados na dock. */
  launcherPinned: AppEntry[];
  weatherLocation: WeatherLocation | null;
  /** Ações e FIIs acompanhados pelo widget de mercado. */
  marketTickers: string[];
  /** Criptomoedas acompanhadas pelo widget de mercado, cotadas em BRL. */
  marketCoins: string[];
  /** De quantos em quantos minutos o widget de mercado relê as cotações. */
  marketPollMinutes: number;
  pomodoro: PomodoroConfig;
  devRepos: string[];
  devRepoPinned: string | null;
  language: LanguageSetting;
  /** Instala sozinho a atualização encontrada logo depois de abrir. */
  autoUpdate: boolean;
  /** Mascote decorativo que anda sobre a borda da dock, reagindo às sessões dos CLIs de IA. */
  claudePetEnabled: boolean;
  /** Mascote das sessões de IA que anda na dock: o Clawd ou um Pokémon. */
  agentPetMascot: AgentPetMascot;
  /** Sprite do Pokémon do mascote, independente do `pokemonPetIds`. */
  agentPokemonId: number;
  /** Som nativo tocado quando uma sessão de IA pede permissão (id de `alertSounds`), ou "off". */
  agentAlertSound: string;
  /** Pokémon que andam sobre a borda da dock, com o ícone de time da PokeAPI; o primeiro também é o ícone do widget. */
  pokemonPetEnabled: boolean;
  pokemonPetIds: number[];
  /** Sempre com pelo menos um perfil. */
  dockProfiles: DockProfile[];
  /** Perfil da dock principal e o que os campos de conteúdo do topo espelham. */
  activeProfile: string;
  /** Com a dock em todos os monitores, cada dock extra troca de perfil sozinha. */
  profilePerMonitor: boolean;
  /** Perfil de cada dock extra, pelo id do monitor. */
  monitorProfiles: Record<string, string>;
  /** Scroll sobre a dock troca de perfil. */
  profileScroll: boolean;
  profileScrollInvert: boolean;
}

/** Quantos Pokémon o widget aceita; o mesmo limite vale no Rust (`config.rs`). */
export const MAX_POKEMON = 10;

/** Quantos ativos o widget de mercado aceita no total (tickers + moedas); o mesmo limite vale no Rust. */
export const MAX_MARKET_ASSETS = 12;

export interface PokemonEntry {
  id: number;
  name: string;
}

export interface WindowInfo {
  /** Identificador opaco da janela (HWND no Windows, id do Mutter/X11 no Linux, CGWindowID no macOS). */
  id: number;
  title: string;
  exe: string;
  aumid?: string | null;
  minimized: boolean;
  /** Pid do processo dono da janela. */
  pid: number;
  /** Notificações pendentes do app na central do sistema (Windows); 0 ou ausente quando não há. */
  badge?: number;
}

export interface WindowsSnapshot {
  windows: WindowInfo[];
  foreground: number;
}

export interface MediaSession {
  id: string;
  title: string;
  artist: string;
  album: string;
  playing: boolean;
  positionMs: number;
  durationMs: number;
  updatedAtMs: number;
  thumbnailKey?: string | null;
  canNext: boolean;
  canPrev: boolean;
  canSeek: boolean;
}

export interface MediaState {
  sessions: MediaSession[];
  current?: string | null;
}

export interface PullRequest {
  number: number;
  title: string;
  url: string;
  repo: string;
  author: string;
  authorAvatar: string;
  isDraft: boolean;
  updatedAt: string;
  checks?: "SUCCESS" | "FAILURE" | "ERROR" | "PENDING" | "EXPECTED" | null;
  reviewDecision?: string | null;
}

export interface Commit {
  sha: string;
  message: string;
  repo: string;
  url: string;
  date: string;
}

export interface GithubData {
  login: string;
  avatarUrl: string;
  reviewCount: number;
  reviewRequests: PullRequest[];
  myPrCount: number;
  myPrs: PullRequest[];
  commits: Commit[];
  totalContributions: number;
  weeks: { date: string; count: number }[][];
  fetchedAt: number;
  error?: string | null;
}

export interface SystemStatus {
  battery: { present: boolean; percent: number; charging: boolean };
  network: { connected: boolean; internet: boolean; wifi: boolean; signalBars?: number | null; name: string };
}

export interface BluetoothDevice {
  id: string;
  name: string;
  kind: "audio" | "mouse" | "keyboard" | "gamepad" | "phone" | "other";
  battery: number | null;
  connected: boolean;
}

export interface KeyboardLayout {
  id: string;
  /** Código curto do idioma, como a taskbar mostra: "ENG", "POR". */
  code: string;
  name: string;
}

export interface KeyboardLayouts {
  layouts: KeyboardLayout[];
  active: string | null;
}

export interface BluetoothState {
  available: boolean;
  powered: boolean;
  canToggle: boolean;
  /** Dá para conectar e desconectar pelo Pier; senão o clique abre as configurações. */
  canConnect: boolean;
  /** Os pareados, com os conectados primeiro. */
  devices: BluetoothDevice[];
}

export interface DoNotDisturbState {
  /** O sistema deixa o Pier ler e mudar o "Não incomodar"; senão o clique abre as configurações. */
  available: boolean;
  enabled: boolean;
}

export interface WeatherData {
  location: string;
  current: { temperature: number; apparentTemperature: number; humidity: number; code: number; isDay: boolean } | null;
  /** A hora atual e as 5 seguintes, no horário da cidade (`2026-10-16T16:00`). */
  hourly: { time: string; temperature: number; code: number; precipitationProbability: number; isDay: boolean }[];
  daily: { date: string; code: number; min: number; max: number }[];
  fetchedAt: number;
  error?: string | null;
}

export interface MarketAsset {
  symbol: string;
  name: string;
  /** "ticker" (ação ou FII) ou "crypto". */
  kind: "ticker" | "crypto";
  price: number;
  change: number;
  changePercent: number;
  currency: string;
  logoUrl?: string | null;
  dayLow?: number | null;
  dayHigh?: number | null;
  weekLow?: number | null;
  weekHigh?: number | null;
  volume?: number | null;
  marketCap?: number | null;
  /** Horário da cotação, em ISO 8601. */
  updatedAt: string;
}

/** Limite de caracteres de um lembrete; espelha `MAX_NOTE_CHARS` em `notes.rs`. */
export const MAX_NOTE_CHARS = 280;
export const NOTE_COLORS = ["yellow", "pink", "blue", "green"] as const;
export type NoteColor = (typeof NOTE_COLORS)[number];
export interface Note {
  id: string;
  text: string;
  color: NoteColor;
  modifiedAt: number;
}

export interface MarketData {
  assets: MarketAsset[];
  /** Símbolos ignorados por falta de chave (fora da lista gratuita da brapi). */
  unavailable: string[];
  /** Símbolos pedidos que a brapi não devolveu. */
  missing: string[];
  fetchedAt: number;
  error?: string | null;
}

export interface PomodoroState {
  phase: "focus" | "short-break" | "long-break";
  running: boolean;
  started: boolean;
  endsAtMs?: number | null;
  remainingMs: number;
  totalMs: number;
  session: number;
  sessions: number;
  focusTodayMs: number;
}

export interface SystemUsage {
  cpu: number;
  mem: number;
  memUsed: number;
  memTotal: number;
  diskUsed: number;
  diskTotal: number;
  netRx: number;
  netTx: number;
  cpuHistory: number[];
  memHistory: number[];
}

export interface RepoStatus {
  path: string;
  name: string;
  branch: string;
  ahead: number;
  behind: number;
  files: number;
  staged: number;
  changed: number;
  untracked: number;
  conflicts: number;
  error: string | null;
}

export interface GitOverview {
  focused: string | null;
  repos: RepoStatus[];
}

export interface LocalPort {
  port: number;
  pid: number | null;
  name: string;
}

export interface PipelineRun {
  id: number;
  workflow: string;
  title: string;
  branch: string;
  state: "running" | "success" | "failed" | "other";
  startedAt: string;
  updatedAt: string;
  url: string;
}

export interface PipelineData {
  status: "ok" | "no-repo" | "no-github" | "no-token" | "error";
  repo: string;
  runs: PipelineRun[];
  error: string | null;
}

export interface AppUsage {
  name: string;
  cpu: number;
}

export interface CalendarEvent {
  id: string;
  title: string;
  startMs: number;
  endMs: number;
  allDay: boolean;
  location: string;
  meetingUrl?: string | null;
  attendees: number;
}

export interface CalendarData {
  configured: boolean;
  events: CalendarEvent[];
  fetchedAt: number;
  error?: string | null;
}

export interface AiUsageWindow {
  /** Papel da janela na ferramenta (`session`, `weekly`, `primary`, `secondary`); só uma chave. */
  id: string;
  /** Duração da janela em minutos, quando a ferramenta informa (300 = 5h, 10080 = semana). */
  minutes: number | null;
  /** Percentual já usado. `null` é desconhecido — cache ausente ou janela que já virou. */
  percent: number | null;
  /** Minutos até o reset; negativo se a janela já passou. */
  resetsIn: number | null;
}

/** Uso de uma IA de linha de comando, já normalizado entre os provedores. */
export interface AiUsage {
  /** Qual IA respondeu: "claude" ou "codex". */
  provider: AiProviderId;
  windows: AiUsageWindow[];
  /** Idade da leitura dos limites, em minutos. */
  ageMin: number | null;
  stale: boolean;
  todayTokens: number;
  todayMessages: number;
  blockTokens: number;
  topModel: string | null;
  fetchedAt: number;
  error?: string | null;
}

/** As IAs que o widget sabe ler. */
export type AiProviderId = "claude" | "codex";
/** O que fica salvo na config: "auto" segue a IA com a leitura mais recente. */
export type AiProviderChoice = "auto" | AiProviderId;

export interface AiProvider {
  id: AiProviderId;
  /** Se os arquivos de dados da IA existem nesta máquina. */
  detected: boolean;
}

/** As CLIs cujas sessões o Pier acompanha. */
export type AgentProviderId = "claude" | "codex" | "opencode" | "gemini" | "antigravity" | "t3";

/** Estado de uma sessão, visto pelos hooks/plugin instalados pela integração do provider. */
export type AgentSessionState = "running" | "permission" | "error" | "done";

export interface AgentSession {
  provider: AgentProviderId;
  sessionId: string;
  status: AgentSessionState;
  cwd: string;
  project: string;
  updatedAt: number;
  /** Janela do terminal/IDE que lançou a sessão, se o Pier conseguiu resolvê-la. */
  windowId: number | null;
}

export interface AgentIntegration {
  id: AgentProviderId;
  /** Se a CLI/pasta de configuração existe nesta máquina. */
  detected: boolean;
  /** Se os hooks (ou o plugin) do Pier estão instalados. */
  installed: boolean;
}

export interface Volume {
  level: number;
  muted: boolean;
}

export interface MonitorInfo {
  /** Nome do sistema; monitores com o mesmo nome ganham " 2", " 3"… da esquerda para a direita. */
  id: string;
  name: string;
  primary: boolean;
  width: number;
  height: number;
}

export interface Permission {
  id: "accessibility" | "screen-recording" | "automation" | "location" | "bluetooth" | "full-disk-access";
  /** `unknown`: o sistema só responde com o app envolvido aberto (Automação do Spotify e do Música). */
  status: "granted" | "denied" | "not-determined" | "unknown";
}

/** O passo do tour que a dock acompanha (ver `src/tour`). */
export interface TourView {
  stop: string;
  hold: boolean;
  step: number;
  steps: number;
  item: string | null;
}

export interface PlatformInfo {
  os: "windows" | "linux" | "macos";
  windowList: "ok" | "needs-extension" | "needs-relogin" | "needs-accessibility" | "x11-only" | "unsupported";
  hideNative: boolean;
  /** No Linux, o ambiente detectado; nos outros sistemas, "other". */
  desktop: "gnome" | "kde" | "hyprland" | "other";
  shortcuts: boolean;
  /** O sistema desenha o vidro; sem ele o material é sempre sólido. */
  glass: boolean;
  /** A extensão do GNOME carregada é antiga e não desenha o vidro. */
  glassNeedsExtension: boolean;
  /** O vidro é o Liquid Glass do macOS 26. */
  liquidGlass: boolean;
  /** Dá para ler o cursor em qualquer monitor (a dock pode seguir o cursor). */
  followCursor: boolean;
  /** Os menus nativos precisam de uma posição na janela que os abre (Hyprland). */
  anchorMenus: boolean;
  /** A área reservada acompanha a dock fora do monitor principal (falso com a extensão do GNOME antiga). */
  reserveAnyMonitor: boolean;
  fullscreenPerMonitor: boolean;
}

export interface UpdateInfo {
  version: string;
  notes?: string | null;
}

export type ReportKind = "bug" | "feature";

export interface ReportEnvironment {
  version: string;
  os: string;
  arch: string;
  /** Só no Linux: área de trabalho, compositor e sessão. */
  desktop: string | null;
}

/** "fallback": sem conta conectada (ou a API recusou), a página issues/new preenchida. */
export type ReportResult = { kind: "created"; url: string } | { kind: "fallback"; url: string; reason: string | null };

export interface PowerProfiles { profiles: string[]; active: string | null; canSet: boolean; }

export interface OutputDevice {
  id: string;
  name: string;
  default: boolean;
}

/** Um app tocando áudio; `id` cobre todos os streams dele. */
export interface AppStream {
  id: string;
  name: string;
  /** Chave para o `getIcon` (caminho do executável). */
  icon: string | null;
  outputId: string | null;
  level: number;
  muted: boolean;
}

export interface AudioState {
  outputs: OutputDevice[];
  /** `null` quando o sistema não permite o volume por app (macOS antes do 14.2). */
  apps: AppStream[] | null;
  /** No macOS, a Gravação de Áudio do Sistema foi negada e os volumes dos apps não valem. */
  appsNeedPermission: boolean;
  canRouteApps: boolean;
}

export interface WifiNetwork {
  ssid: string;
  /** 0–100. */
  strength: number;
  signalBars: number;
  secured: boolean;
  /** Tem perfil salvo: conecta sem pedir a senha. */
  known: boolean;
  connected: boolean;
}

export interface WifiState {
  available: boolean;
  enabled: boolean;
  canToggle: boolean;
  /** Sem isso, clicar numa rede abre as configurações do sistema. */
  canConnect: boolean;
  /** O sistema só mostra as redes com a permissão de Localização. */
  needsPermission: boolean;
  networks: WifiNetwork[];
}

export interface CenterItem {
  id: number;
  app: string;
  /** Bundle id no macOS, AUMID no Windows; vazio no Linux. */
  appId: string;
  title: string;
  body: string;
  icon: string;
  urgency: string;
  received: number;
}

export interface AppGroup {
  app: string;
  icon: string;
  latest: number;
  count: number;
  muted: boolean;
  items: CenterItem[];
}

export interface CenterState {
  groups: AppGroup[];
  unread: number;
  muted: string[];
  /** Falta o Acesso Total ao Disco (macOS) ou o acesso foi negado (Windows). */
  needsAccess: boolean;
}

/** "unknown": registrado, mas o sistema não diz se vale. */
export type ShortcutStatus = "active" | "refused" | "unknown" | "needs-extension";
/** Por ação: `app:<id>`, `position:<n>`, `launcher` ou `launcher:krunner<n>`. */
export type ShortcutStatuses = Record<string, ShortcutStatus>;

/** Se há KRunner para substituir (Plasma), as teclas que estão com o lançador e se falhou. */
export interface KRunnerStatus {
  available: boolean;
  keys: string[];
  failed: boolean;
}

/** Uma página de configuração do sistema: abre pelo `target` (`launchApp`) ou pelo `kind` (`openShell`). */
export interface SettingsPage {
  /** Vazio: o nome vem da tradução do `kind`. */
  name: string;
  target: string;
  kind: "" | "bluetooth" | "sound" | "network";
}

export const ipc = {
  getConfig: () => invoke<Config>("get_config"),
  saveConfig: (config: Config) => invoke<void>("save_config", { config }),
  /** `false` quando o usuário cancela o diálogo. */
  exportConfig: () => invoke<boolean>("export_config"),
  importConfig: () => invoke<boolean>("import_config"),
  resetConfig: () => invoke<void>("reset_config"),
  quit: () => invoke<void>("quit_app"),
  shortcutStatus: () => invoke<ShortcutStatuses>("shortcut_status"),
  /** Solta os atalhos do Pier enquanto um é gravado. */
  suspendShortcuts: (suspended: boolean) => invoke<void>("suspend_shortcuts", { suspended }),

  krunnerStatus: () => invoke<KRunnerStatus>("krunner_status"),
  settingsPages: () => invoke<SettingsPage[]>("settings_pages"),
  /** A primeira palavra é um executável do `PATH`? */
  isCommand: (line: string) => invoke<boolean>("is_command", { line }),
  runCommand: (line: string) => invoke<void>("run_command", { line }),

  setDockLayout: (layout: { reserved: number; windowSize: number; hoverHeadroom: number; tourRoom: number }) =>
    invoke<void>("set_dock_layout", { layout }),
  setHitRect: (rect: { x: number; y: number; width: number; height: number; radius: number }) =>
    invoke<void>("set_hit_rect", { rect }),
  setPetRect: (rect: { x: number; y: number; width: number; height: number; radius: number } | null) =>
    invoke<void>("set_pet_rect", { rect }),
  setPreviewGlass: (rect: { x: number; y: number; width: number; height: number; radius: number } | null) =>
    invoke<void>("set_preview_glass", { rect }),
  dockVisible: () => invoke<boolean>("window_visible"),
  setDockHover: (hovering: boolean) => invoke<void>("set_dock_hover", { hovering }),

  getWindows: () => invoke<WindowsSnapshot>("get_windows"),
  toggleAppWindows: (ids: number[]) => invoke<void>("toggle_app_windows", { ids }),
  activateWindow: (id: number) => invoke<void>("activate_window", { id }),
  closeWindows: (ids: number[]) => invoke<void>("close_windows", { ids }),
  toggleDesktop: () => invoke<void>("toggle_desktop"),
  windowThumbnail: (id: number) => invoke<string | null>("window_thumbnail", { id }),

  listInstalledApps: () => invoke<AppEntry[]>("list_installed_apps"),
  launchApp: (target: string) => invoke<void>("launch_app", { target }),
  resolveAppPath: (path: string) => invoke<AppEntry>("resolve_app_path", { path }),
  /** `small` pede a versão reduzida, para listas e popovers (o dock usa a de tamanho cheio). */
  getIcon: (key: string, small = false) => invoke<string>("get_icon", { key, small }),
  pokemonList: () => invoke<PokemonEntry[]>("pokemon_list"),
  pokemonSprite: (id: number) => invoke<string>("pokemon_sprite", { id }),

  mediaState: () => invoke<MediaState>("media_state"),
  mediaThumbnail: (key: string) => invoke<string | null>("media_thumbnail", { key }),
  mediaControl: (id: string, action: "toggle" | "next" | "prev" | "seek", positionMs?: number) =>
    invoke<void>("media_control", { id, action, positionMs }),

  notificationCenter: () => invoke<CenterState>("notification_center"),
  notificationDismiss: (id: number) => invoke<void>("notification_dismiss", { id }),
  notificationDismissMany: (ids: number[]) => invoke<void>("notification_dismiss_many", { ids }),
  notificationClear: () => invoke<void>("notification_clear"),
  notificationMute: (app: string, muted: boolean) => invoke<CenterState>("notification_mute", { app, muted }),
  notificationAppSettings: (appId: string) => invoke<void>("notification_app_settings", { appId }),

  systemStatus: () => invoke<SystemStatus>("system_status"),
  bluetoothStatus: () => invoke<BluetoothState>("bluetooth_status"),
  setBluetooth: (powered: boolean) => invoke<void>("set_bluetooth", { powered }),
  doNotDisturbStatus: () => invoke<DoNotDisturbState>("do_not_disturb_status"),
  setDoNotDisturb: (enabled: boolean) => invoke<void>("set_do_not_disturb", { enabled }),
  alertSounds: () => invoke<AlertSound[]>("alert_sounds"),
  playAlertSound: (id: string) => invoke<void>("play_alert_sound", { id }),
  keyboardLayouts: () => invoke<KeyboardLayouts>("keyboard_layouts"),
  setKeyboardLayout: (id: string) => invoke<void>("set_keyboard_layout", { id }),
  bluetoothConnect: (id: string) => invoke<void>("bluetooth_connect", { id }),
  bluetoothDisconnect: (id: string) => invoke<void>("bluetooth_disconnect", { id }),
  getVolume: () => invoke<Volume>("get_volume"),
  setVolume: (args: { level?: number; muted?: boolean }) => invoke<void>("set_volume", args),
  openTray: (anchorX: number, anchorY: number) => invoke<void>("open_tray", { anchorX, anchorY }),
  openShell: (kind: "start" | "quick-settings" | "notifications" | "system-monitor" | "calendar" | "bluetooth" | "sound" | "network" | "do-not-disturb" | "audio-capture") =>
    invoke<void>("open_shell", { kind }),
  powerProfiles: () => invoke<PowerProfiles>("power_profiles"),
  setPowerProfile: (profile: string) => invoke<void>("set_power_profile", { profile }),
  audioStatus: () => invoke<AudioState>("audio_status"),
  setAppOutput: (id: string, output: string) => invoke<void>("set_app_output", { id, output }),
  setOutputDevice: (id: string) => invoke<void>("set_output_device", { id }),
  setAppVolume: (id: string, patch: { level?: number; muted?: boolean }) => invoke<void>("set_app_volume", { id, ...patch }),
  wifiStatus: () => invoke<WifiState>("wifi_status"),
  wifiScan: () => invoke<void>("wifi_scan"),
  wifiSetEnabled: (enabled: boolean) => invoke<void>("wifi_set_enabled", { enabled }),
  /** Rejeita com "auth" (senha errada ou faltando) ou "unsupported" (só pelas configurações do sistema). */
  wifiConnect: (ssid: string, password: string | null) => invoke<void>("wifi_connect", { ssid, password }),
  wifiDisconnect: () => invoke<void>("wifi_disconnect"),
  wifiRequestPermission: () => invoke<void>("wifi_request_permission"),

  githubFetch: () => invoke<GithubData>("github_fetch"),
  githubCached: () => invoke<GithubData | null>("github_cached"),
  githubAuthStatus: () => invoke<{ source: "pat" | "gh" | null }>("github_auth_status"),
  githubSetToken: (token: string | null) => invoke<void>("github_set_token", { token }),

  weatherFetch: () => invoke<WeatherData>("weather_fetch"),
  weatherCached: () => invoke<WeatherData | null>("weather_cached"),
  weatherSearch: (query: string) => invoke<WeatherLocation[]>("weather_search", { query }),

  marketFetch: () => invoke<MarketData>("market_fetch"),
  marketCached: () => invoke<MarketData | null>("market_cached"),
  notesList: () => invoke<Note[]>("notes_list"),
  notesSave: (id: string | null, text: string, color: NoteColor) => invoke<Note[]>("notes_save", { id, text, color }),
  notesDelete: (id: string) => invoke<Note[]>("notes_delete", { id }),
  marketTokenStatus: () => invoke<boolean>("market_token_status"),
  marketSetToken: (token: string | null) => invoke<void>("market_set_token", { token }),

  pomodoroState: () => invoke<PomodoroState>("pomodoro_state"),
  pomodoroControl: (action: "toggle" | "skip" | "reset") => invoke<PomodoroState>("pomodoro_control", { action }),

  systemUsage: () => invoke<SystemUsage>("system_usage"),
  topApps: () => invoke<AppUsage[]>("top_apps_usage"),
  quitAppProcesses: (name: string) => invoke<number>("quit_app_processes", { name }),

  gitOverview: () => invoke<GitOverview>("git_overview"),
  pickDevRepos: () => invoke<string[]>("pick_dev_repos"),
  openDevRepo: (path: string) => invoke<void>("open_dev_repo", { path }),

  localPorts: () => invoke<LocalPort[]>("local_ports"),
  openLocalPort: (port: number) => invoke<void>("open_local_port", { port }),
  stopLocalPort: (port: number, pid: number, force: boolean) => invoke<boolean>("stop_local_port", { port, pid, force }),

  pipelineStatus: () => invoke<PipelineData>("pipeline_status"),
  openPipelineRun: (url: string) => invoke<void>("open_pipeline_run", { url }),

  calendarFetch: () => invoke<CalendarData>("calendar_fetch"),
  calendarCached: () => invoke<CalendarData | null>("calendar_cached"),
  calendarSetUrl: (url: string | null) => invoke<void>("calendar_set_url", { url }),

  aiUsage: (provider: AiProviderChoice) => invoke<AiUsage>("ai_usage", { provider }),
  aiUsageCached: () => invoke<AiUsage | null>("ai_usage_cached"),
  aiProviders: () => invoke<AiProvider[]>("ai_providers"),

  getAgentSessions: () => invoke<AgentSession[]>("get_agent_sessions"),
  focusAgentSession: (provider: AgentProviderId, sessionId: string) => invoke<void>("focus_agent_session", { provider, sessionId }),
  agentIntegrations: () => invoke<AgentIntegration[]>("agent_integrations"),
  installAgentIntegration: (provider: AgentProviderId) => invoke<void>("install_agent_integration", { provider }),
  uninstallAgentIntegration: (provider: AgentProviderId) => invoke<void>("uninstall_agent_integration", { provider }),

  openPanel: (kind: string, anchorX: number, anchorY: number, width: number, height: number) =>
    invoke<void>("open_panel", { kind, anchorX, anchorY, width, height }),
  closePanel: () => invoke<void>("close_panel"),
  focusPanel: () => invoke<void>("focus_panel"),
  openSettings: (tab?: string) => invoke<void>("open_settings", { tab }),
  openWhatsNew: () => invoke<void>("open_whats_new"),
  firstRun: () => invoke<boolean>("first_run"),

  platformInfo: () => invoke<PlatformInfo>("platform_info"),
  systemLanguage: () => invoke<Lang>("system_language"),
  /** Espera o último pedido sobre os painéis do Plasma e diz como ficou. */
  panelStatus: () => invoke<"ok" | "waiting" | "failed">("panel_status"),
  tourSet: (view: TourView | null) => invoke<void>("tour_set", { view }),
  tourGet: () => invoke<TourView | null>("tour_get"),
  tourAction: (action: string) => invoke<void>("tour_action", { action }),
  setTourRect: (rect: { x: number; y: number; width: number; height: number; radius: number } | null) => invoke<void>("set_tour_rect", { rect }),
  platformSetup: (action: "install-extension" | "request-accessibility") => invoke<void>("platform_setup", { action }),
  listMonitors: () => invoke<MonitorInfo[]>("list_monitors"),
  extraDockMonitor: () => invoke<string | null>("extra_dock_monitor"),
  permissions: () => invoke<Permission[]>("permissions"),
  permissionAction: (id: Permission["id"]) => invoke<void>("permission_action", { id }),

  checkUpdate: () => invoke<UpdateInfo | null>("check_update"),
  installUpdate: () => invoke<void>("install_update"),
  pendingUpdate: () => invoke<UpdateInfo | null>("pending_update"),

  reportEnvironment: () => invoke<ReportEnvironment>("report_environment"),
  recentLogs: () => invoke<string>("recent_logs"),
  reportIssue: (args: { kind: ReportKind; title: string; description: string; logs: string | null }) =>
    invoke<ReportResult>("report_issue", args),
};
