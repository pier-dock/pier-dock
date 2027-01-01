use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

use crate::util::{data_dir, write_atomic, ErrStr};

const MAX_POKEMON: usize = 10;
const MAX_MARKET_ASSETS: usize = 12;

fn normalize_market_symbols(values: Vec<String>, slots: &mut usize) -> Vec<String> {
    let mut seen = Vec::new();
    for value in values {
        let symbol = value.trim().to_uppercase();
        if !symbol.is_empty() && !seen.contains(&symbol) && seen.len() < *slots {
            seen.push(symbol);
        }
    }
    *slots -= seen.len();
    seen
}

/// Ações e FIIs que a brapi responde sem chave; o widget usa estas por padrão.
pub const FREE_MARKET_TICKERS: [&str; 4] = ["PETR4", "VALE3", "MGLU3", "ITUB4"];

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    /// O que é aberto ao clicar: caminho de .exe/.lnk/pasta ou `shell:AppsFolder\<AUMID>` no
    /// Windows, arquivo .desktop no Linux, bundle .app no macOS.
    pub target: String,
    /// Executável real, usado para casar o app fixado com janelas abertas.
    pub exe: Option<String>,
    /// Identidade do app, também usada para casar janelas: AppUserModelID (apps da Store, PWAs)
    /// no Windows, desktop id (`firefox.desktop`) no Linux, bundle id no macOS.
    pub aumid: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct WidgetConfig {
    pub kind: String,
    pub enabled: bool,
    pub size: String,
}

impl Default for WidgetConfig {
    fn default() -> Self {
        Self { kind: String::new(), enabled: true, size: "small".into() }
    }
}

/// Widgets agrupados no mesmo cartão da dock. `members` guarda a ordem exibida; um membro
/// desligado continua no grupo para voltar ao ligar o widget.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct WidgetGroup {
    pub id: String,
    pub members: Vec<String>,
}

/// Pasta de apps fixados, um ícone só na dock. `members` são ids de `pinned_apps`, na ordem exibida.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AppFolder {
    pub id: String,
    /// Vazio usa o nome padrão no idioma atual.
    pub name: String,
    pub members: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct WeatherLocation {
    pub name: String,
    /// Estado ou região, para diferenciar cidades homônimas.
    pub admin: String,
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct PomodoroConfig {
    /// "25-5", "50-10" ou "custom" (usa `focus_minutes` e `break_minutes`).
    pub preset: String,
    pub focus_minutes: u32,
    pub break_minutes: u32,
}

impl Default for PomodoroConfig {
    fn default() -> Self {
        Self { preset: "25-5".into(), focus_minutes: 25, break_minutes: 5 }
    }
}

impl PomodoroConfig {
    /// Minutos de foco e de pausa curta do ciclo escolhido.
    pub fn durations(&self) -> (u32, u32) {
        match self.preset.as_str() {
            "50-10" => (50, 10),
            "custom" => (self.focus_minutes.clamp(1, 180), self.break_minutes.clamp(1, 60)),
            _ => (25, 5),
        }
    }
}

/// Um arranjo da dock. Os campos de conteúdo do perfil ativo também ficam no topo da `Config`, que é
/// de onde o resto do app lê; `normalize` copia o topo de volta para o perfil ativo.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct DockProfile {
    pub id: String,
    pub name: String,
    /// Nome do ícone (ver `src/dock/profileIcons.ts`).
    pub icon: String,
    pub accent: String,
    pub pinned_apps: Vec<AppEntry>,
    pub widgets: Vec<WidgetConfig>,
    pub dock_order: Vec<String>,
    pub widget_groups: Vec<WidgetGroup>,
    pub app_folders: Vec<AppFolder>,
    pub show_start_button: bool,
    pub show_launcher: bool,
}

impl Default for DockProfile {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            icon: DEFAULT_PROFILE_ICON.into(),
            accent: "coral".into(),
            pinned_apps: Vec::new(),
            widgets: Vec::new(),
            dock_order: Vec::new(),
            widget_groups: Vec::new(),
            app_folders: Vec::new(),
            show_start_button: true,
            show_launcher: false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    pub pinned_apps: Vec<AppEntry>,
    pub widgets: Vec<WidgetConfig>,
    /// "glass" (vidro líquido, onde o sistema permite) ou "solid".
    pub material: String,
    /// Pacote de ícones dos apps: "system", "original" (legado "pier"), "mono-dark", "mono-white", "gruvbox-dark" ou
    /// "gruvbox-light".
    pub icon_pack: String,
    /// Usa material sólido e remove sombras decorativas sem perder o material escolhido.
    pub reduced_effects: bool,
    /// Opacidade da tinta sobre o vidro da dock (0 a 1).
    pub glass_opacity: f32,
    /// Cor de destaque: "coral", "blue", "green", "amber", "lilac" ou "frost".
    pub accent: String,
    pub icon_size: u32,
    pub magnification: f32,
    pub show_running_unpinned: bool,
    pub hide_taskbar: bool,
    /// No KDE, `hide_taskbar` já é uma escolha do usuário sobre os painéis do Plasma
    /// (ver `ask_before_hiding_panels`).
    pub plasma_panel_asked: bool,
    /// "never", "smart" (esconde quando um app está em foco) ou "always".
    pub auto_hide: String,
    /// "fit" (barra do tamanho do conteúdo, centralizada) ou "full" (ponta a ponta, como um painel).
    pub dock_width: String,
    /// Borda da tela onde a dock fica: "bottom", "top", "left" ou "right".
    pub dock_position: String,
    /// Monitor da dock: "primary", "cursor", "all" ou o id de um monitor (`dock_window::list_monitors`).
    pub dock_monitor: String,
    /// Altura da barra em pixels; `None` acompanha o tamanho do ícone (`iconSize + 24`).
    pub dock_height: Option<u32>,
    pub github_poll_minutes: u32,
    /// De quantos em quantos minutos o uso das IAs de linha de comando é relido do disco.
    pub ai_poll_minutes: u32,
    /// Qual IA o widget de uso lê: "auto" (a de leitura mais recente), "claude" ou "codex".
    pub ai_provider: String,
    /// Ordem dos itens na dock: `start`, `app:<id>`, `widget:<kind>`, `group:<id>` e
    /// `divider:<id>`. Vazia em configs antigas; o frontend completa e limpa a lista.
    pub dock_order: Vec<String>,
    /// Widgets agrupados; cada grupo ocupa um único lugar na dock.
    pub widget_groups: Vec<WidgetGroup>,
    /// Pastas de apps fixados; cada uma ocupa um único lugar na dock.
    pub app_folders: Vec<AppFolder>,
    pub show_start_button: bool,
    /// Botão do lançador de apps do próprio Pier (a lista de todos os instalados).
    pub show_launcher: bool,
    /// Atalhos personalizados, pelo id do app (ver `shortcuts/accel.rs`); vazio = sem atalho. Valem
    /// para todos os perfis.
    pub app_shortcuts: BTreeMap<String, String>,
    /// Atalho que abre o lançador no meio do monitor; vazio = nenhum.
    pub launcher_shortcut: String,
    /// KDE: o lançador assume as teclas globais do KRunner (ver `platform/linux/krunner.rs`).
    pub replace_krunner: bool,
    /// Apps fixados no topo do lançador, em galeria. Independe dos fixados na dock.
    pub launcher_pinned: Vec<AppEntry>,
    pub weather_location: Option<WeatherLocation>,
    /// Ações e FIIs acompanhados pelo widget de mercado (ver `market.rs`).
    pub market_tickers: Vec<String>,
    /// Criptomoedas acompanhadas pelo widget de mercado, na moeda BRL.
    pub market_coins: Vec<String>,
    /// De quantos em quantos minutos as cotações do mercado são relidas.
    pub market_poll_minutes: u32,
    pub pomodoro: PomodoroConfig,
    pub dev_repos: Vec<String>,
    pub dev_repo_pinned: Option<String>,
    /// Idioma da interface: "system", "pt" ou "en".
    pub language: String,
    /// Instala sozinho a atualização encontrada logo depois de abrir.
    pub auto_update: bool,
    /// Mascote decorativo que anda sobre a borda da dock, reagindo às sessões dos CLIs de IA (ver
    /// `agent_sessions.rs`). Puramente visual; sem hooks instalados fica só parado.
    pub claude_pet_enabled: bool,
    /// Mascote das sessões de IA: "clawd" ou "pokemon". O Pokémon usa `agent_pokemon_id`,
    /// independente do `pokemon_pet_ids` do widget Pokémon.
    pub agent_pet_mascot: String,
    /// Sprite do Pokémon usado como mascote das sessões de IA.
    pub agent_pokemon_id: u32,
    /// Som nativo tocado quando uma sessão de IA pede permissão (ver `alert_sound.rs`), ou "off".
    pub agent_alert_sound: String,
    /// Pokémon que andam sobre a borda da dock, com o ícone de time da PokeAPI (ver `pokemon.rs`).
    /// Até `MAX_POKEMON`, sem repetir; o primeiro também é o ícone do widget.
    pub pokemon_pet_enabled: bool,
    pub pokemon_pet_ids: Vec<u32>,
    /// Sempre com pelo menos um perfil; `normalize` garante.
    pub dock_profiles: Vec<DockProfile>,
    /// Perfil da dock principal e o que os campos de conteúdo do topo espelham.
    pub active_profile: String,
    /// Com a dock em todos os monitores, cada dock extra troca de perfil sozinha.
    pub profile_per_monitor: bool,
    /// Perfil de cada dock extra, pelo id do monitor. Fica guardado com o monitor desconectado.
    pub monitor_profiles: BTreeMap<String, String>,
    /// Scroll sobre a dock troca de perfil.
    pub profile_scroll: bool,
    pub profile_scroll_invert: bool,
}

fn widget(kind: &str, size: &str) -> WidgetConfig {
    WidgetConfig { kind: kind.into(), enabled: true, size: size.into() }
}

fn disabled(kind: &str, size: &str) -> WidgetConfig {
    WidgetConfig { enabled: false, ..widget(kind, size) }
}

/// O gerenciador de arquivos do sistema, fixado na primeira execução.
fn file_manager() -> Option<AppEntry> {
    #[cfg(windows)]
    return Some(AppEntry {
        id: "explorer".into(),
        name: crate::i18n::system().t("Explorador de Arquivos", "File Explorer", "Dosya Gezgini").into(),
        target: r"C:\Windows\explorer.exe".into(),
        exe: Some(r"C:\Windows\explorer.exe".into()),
        aumid: Some("Microsoft.Windows.Explorer".into()),
    });
    #[cfg(target_os = "linux")]
    {
        use crate::platform::linux::{desktop_entry, is_kde};
        linux_file_manager(&desktop_entry::default_ids("inode/directory"), is_kde(), &desktop_entry::all())
    }
    #[cfg(target_os = "macos")]
    return Some(AppEntry {
        id: "finder".into(),
        name: "Finder".into(),
        target: "/System/Library/CoreServices/Finder.app".into(),
        exe: Some("/System/Library/CoreServices/Finder.app".into()),
        aumid: Some("com.apple.finder".into()),
    });
}

/// O app padrão de pastas; sem ele, o Dolphin (no KDE), o Nautilus ou qualquer um que abra pastas.
/// Sem nenhum instalado, nada é fixado: um ícone que não abre nada é pior que nenhum.
#[cfg(target_os = "linux")]
fn linux_file_manager(defaults: &[String], kde: bool, apps: &[crate::platform::linux::desktop_entry::DesktopEntry]) -> Option<AppEntry> {
    let installed = |id: &str| apps.iter().find(|a| a.id == id);
    let entry = defaults
        .iter()
        .find_map(|id| installed(id))
        .or_else(|| kde.then(|| installed("org.kde.dolphin.desktop")).flatten())
        .or_else(|| installed("org.gnome.Nautilus.desktop"))
        // Gerenciadores primeiro, depois pelo id: a ordem da varredura do disco não é estável.
        .or_else(|| apps.iter().filter(|a| a.opens_folders && !a.hidden).min_by_key(|a| (!a.file_manager, &a.id)))?;
    let (id, name) = if entry.file_manager {
        ("files".to_string(), crate::i18n::system().t("Arquivos", "Files", "Dosyalar").to_string())
    } else {
        (entry.id.clone(), entry.name.clone())
    };
    let target = entry.path.to_string_lossy().into_owned();
    Some(AppEntry { id, name, target, exe: entry.executable(), aumid: Some(entry.id.clone()) })
}

const DEFAULT_PROFILE_ID: &str = "default";
const DEFAULT_PROFILE_ICON: &str = "layers";

impl Default for Config {
    fn default() -> Self {
        let mut config = Self {
            pinned_apps: file_manager().into_iter().collect(),
            widgets: vec![
                widget("media", "wide"),
                widget("github-mine", "small"),
                widget("github-review", "small"),
                disabled("github-commits", "small"),
                widget("github-contrib", "wide"),
                if cfg!(windows) { widget("tray", "small") } else { disabled("tray", "small") },
                widget("network", "small"),
                widget("volume", "small"),
                widget("bluetooth", "small"),
                widget("battery", "small"),
                widget("clock", "small"),
                disabled("weather", "wide"),
                disabled("pomodoro", "wide"),
                disabled("system-usage", "wide"),
                disabled("calendar", "wide"),
                disabled("ai-usage", "small"),
                disabled("ai-agents", "small"),
                disabled("pokemon", "small"),
                disabled("show-desktop", "small"),
                disabled("do-not-disturb", "small"),
                disabled("keyboard-layout", "small"),
                disabled("market", "wide"),
                disabled("notes", "wide"),
                disabled("notifications", "small"),
                disabled("git-status", "wide"),
                disabled("local-ports", "wide"),
                disabled("pipeline", "wide"),
            ],
            material: "glass".into(),
            icon_pack: "system".into(),
            reduced_effects: false,
            glass_opacity: 0.4,
            accent: "coral".into(),
            icon_size: 40,
            magnification: 1.6,
            show_running_unpinned: true,
            hide_taskbar: true,
            plasma_panel_asked: false,
            auto_hide: "smart".into(),
            dock_width: "fit".into(),
            dock_position: "bottom".into(),
            dock_monitor: "primary".into(),
            dock_height: None,
            github_poll_minutes: 3,
            ai_poll_minutes: 1,
            ai_provider: "auto".into(),
            dock_order: Vec::new(),
            widget_groups: Vec::new(),
            app_folders: Vec::new(),
            show_start_button: true,
            show_launcher: false,
            app_shortcuts: BTreeMap::new(),
            launcher_shortcut: String::new(),
            replace_krunner: false,
            launcher_pinned: Vec::new(),
            weather_location: None,
            market_tickers: FREE_MARKET_TICKERS.iter().map(|t| t.to_string()).collect(),
            market_coins: Vec::new(),
            market_poll_minutes: 5,
            pomodoro: PomodoroConfig::default(),
            dev_repos: Vec::new(),
            dev_repo_pinned: None,
            language: "system".into(),
            auto_update: true,
            claude_pet_enabled: false,
            agent_pet_mascot: "clawd".into(),
            agent_pokemon_id: 25,
            agent_alert_sound: crate::alert_sound::OFF.into(),
            pokemon_pet_enabled: false,
            pokemon_pet_ids: vec![25],
            dock_profiles: Vec::new(),
            active_profile: DEFAULT_PROFILE_ID.into(),
            profile_per_monitor: false,
            monitor_profiles: BTreeMap::new(),
            profile_scroll: true,
            profile_scroll_invert: false,
        };
        config.dock_profiles = vec![default_profile(&config)];
        config
    }
}

fn default_profile(config: &Config) -> DockProfile {
    let mut profile = DockProfile {
        id: DEFAULT_PROFILE_ID.into(),
        name: crate::i18n::system().t("Principal", "Main", "Ana").into(),
        ..DockProfile::default()
    };
    copy_top_level_to(config, &mut profile);
    profile
}

fn copy_top_level_to(config: &Config, profile: &mut DockProfile) {
    profile.accent = config.accent.clone();
    profile.pinned_apps = config.pinned_apps.clone();
    profile.widgets = config.widgets.clone();
    profile.dock_order = config.dock_order.clone();
    profile.widget_groups = config.widget_groups.clone();
    profile.app_folders = config.app_folders.clone();
    profile.show_start_button = config.show_start_button;
    profile.show_launcher = config.show_launcher;
}

fn copy_profile_to_top_level(profile: &DockProfile, config: &mut Config) {
    config.accent = profile.accent.clone();
    config.pinned_apps = profile.pinned_apps.clone();
    config.widgets = profile.widgets.clone();
    config.dock_order = profile.dock_order.clone();
    config.widget_groups = profile.widget_groups.clone();
    config.app_folders = profile.app_folders.clone();
    config.show_start_button = profile.show_start_button;
    config.show_launcher = profile.show_launcher;
}

impl Config {
    /// Os dois materiais desfocam o que está atrás; só "reduzir efeitos" desliga.
    pub fn blur(&self) -> bool {
        !self.reduced_effects
    }
}

pub struct ConfigState(pub Mutex<Config>);

fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

/// Abriu sem config salva: instalação nova (ou ninguém mexeu em nada ainda).
static FRESH_INSTALL: AtomicBool = AtomicBool::new(false);

/// A config do primeiro uso: a barra do sistema só some depois que o usuário aceita, nas boas-vindas.
pub fn load_first_run_aware() -> (Config, Option<String>) {
    let path = config_path();
    FRESH_INSTALL.store(!path.exists(), Ordering::Relaxed);
    load_at_start(&path, on_kde())
}

fn load_at_start(path: &Path, kde: bool) -> (Config, Option<String>) {
    let fresh = !path.exists();
    let (mut config, mut issue) = load_from(path);
    if fresh {
        config.hide_taskbar = false;
    }
    let unasked = kde && !config.plasma_panel_asked;
    let config = ask_before_hiding_panels(config, kde);
    // Gravado já, para valer uma vez só. Uma instalação nova continua sem arquivo até as boas-vindas.
    if unasked && path.exists() {
        if let Err(e) = persist_to(path, &config) {
            issue = Some(format!("{}could not save the Plasma panel choice: {e}", issue.map(|i| i + "; ").unwrap_or_default()));
        }
    }
    (config, issue)
}

fn on_kde() -> bool {
    #[cfg(target_os = "linux")]
    return crate::platform::linux::is_kde();
    #[cfg(not(target_os = "linux"))]
    false
}

/// O `hideTaskbar: true` era o padrão salvo sem perguntar, e não fazia nada no KDE. Até o usuário
/// escolher, ele não vale para os painéis do Plasma. Fora do KDE nada muda.
fn ask_before_hiding_panels(mut config: Config, kde: bool) -> Config {
    if kde && !config.plasma_panel_asked {
        config.hide_taskbar = false;
        config.plasma_panel_asked = true;
    }
    config
}

/// As boas-vindas aparecem até a primeira config ser gravada.
#[tauri::command]
pub fn first_run() -> bool {
    FRESH_INSTALL.load(Ordering::Relaxed) && !config_path().exists()
}

/// `config.json` + `.suffix`, na mesma pasta.
fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".{suffix}"));
    PathBuf::from(name)
}

/// A config salva e, se o arquivo estava ilegível, o que foi feito com ele. O aviso volta para quem
/// chama porque o log ainda não existe quando a config é lida.
fn load_from(path: &Path) -> (Config, Option<String>) {
    let error = match read_file(path) {
        Ok(Some(config)) => return (config, None),
        Ok(None) => return (Config::default(), None),
        Err(e) => e,
    };
    // Um arquivo ilegível nunca é sobrescrito: fica de lado para o usuário recuperar, e a cópia da
    // gravação anterior entra no lugar.
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let kept = sibling(path, &format!("corrupt-{secs}"));
    let _ = std::fs::rename(path, &kept);
    let problem = format!("{} could not be read ({error}), kept as {}", path.display(), kept.display());
    match read_file(&sibling(path, "bak")) {
        Ok(Some(config)) => {
            let restored = serde_json::to_string_pretty(&config).map_err(|e| e.to_string()).and_then(|json| write_atomic(path, json).err_str());
            (config, Some(format!("{problem}; restored the backup{}", restored.err().map(|e| format!(" (not saved: {e})")).unwrap_or_default())))
        }
        _ => (Config::default(), Some(format!("{problem}; no usable backup, using the defaults"))),
    }
}

/// `Ok(None)`: o arquivo não existe (instalação nova).
fn read_file(path: &Path) -> Result<Option<Config>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    read(serde_json::from_str(&text).err_str()?).map(Some)
}

/// Uma config salva, com as migrações e os widgets que surgiram depois dela.
fn read(value: serde_json::Value) -> Result<Config, String> {
    serde_json::from_value(migrate(value)).map(add_missing_widgets).map(normalize).err_str()
}

/// Uma config importada ou editada à mão pode trazer ids repetidos, fora da PokeAPI ou demais.
fn normalize(mut config: Config) -> Config {
    // Símbolos do mercado: maiúsculos, sem vazios nem repetidos, com um teto compartilhado entre
    // ações e moedas para não estourar o limite de tickers por chamada da brapi.
    let mut market_slots = MAX_MARKET_ASSETS;
    config.market_tickers = normalize_market_symbols(config.market_tickers, &mut market_slots);
    config.market_coins = normalize_market_symbols(config.market_coins, &mut market_slots);

    let mut seen = Vec::new();
    for id in config.pokemon_pet_ids {
        if (1..=crate::pokemon::MAX_ID).contains(&id) && !seen.contains(&id) && seen.len() < MAX_POKEMON {
            seen.push(id);
        }
    }
    if seen.is_empty() {
        seen.push(25);
    }
    config.pokemon_pet_ids = seen;
    config.agent_alert_sound = crate::alert_sound::normalize(config.agent_alert_sound);
    let icon_pack = std::mem::take(&mut config.icon_pack);
    config.icon_pack = match icon_pack.as_str() {
        "pier" | "original" => "original".into(),
        "mono-dark" => "mono-dark".into(),
        "mono-white" => "mono-white".into(),
        "gruvbox-dark" => "gruvbox-dark".into(),
        "gruvbox-light" => "gruvbox-light".into(),
        _ => "system".into(),
    };

    let mut repos: Vec<String> = Vec::new();
    for path in config.dev_repos {
        if !path.trim().is_empty() && !repos.contains(&path) {
            repos.push(path);
        }
    }
    config.dev_repo_pinned = config.dev_repo_pinned.filter(|pinned| repos.contains(pinned));
    config.dev_repos = repos;

    let mut config = normalize_profiles(config);
    config.app_shortcuts = normalize_shortcuts(&config.pinned_apps, std::mem::take(&mut config.app_shortcuts));
    config.launcher_shortcut =
        config.launcher_shortcut.parse::<crate::shortcuts::accel::Accel>().map(|accel| accel.to_string()).unwrap_or_default();
    config
}

/// Atalhos ilegíveis somem e os demais ficam na escrita canônica. Uma combinação repetida fica com
/// o primeiro app fixado que a usa.
fn normalize_shortcuts(pinned: &[AppEntry], mut shortcuts: BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut ids: Vec<String> = pinned.iter().map(|app| app.id.clone()).filter(|id| shortcuts.contains_key(id)).collect();
    ids.extend(shortcuts.keys().filter(|id| !pinned.iter().any(|app| app.id == **id)).cloned());
    let mut taken = Vec::new();
    let mut kept = BTreeMap::new();
    for id in ids {
        let Some(text) = shortcuts.remove(&id) else { continue };
        if text.is_empty() {
            kept.insert(id, text);
        } else if let Ok(accel) = text.parse::<crate::shortcuts::accel::Accel>() {
            if !taken.contains(&accel) {
                taken.push(accel);
                kept.insert(id, accel.to_string());
            }
        }
    }
    kept
}

/// Grupos: ids vazios ou repetidos somem; cada widget fica em um grupo só e membros que não existem
/// mais (widget removido de uma versão antiga) são descartados. Um grupo de um membro fica guardado:
/// ao religar o outro membro ele volta a aparecer.
fn normalize_groups(widgets: &[WidgetConfig], groups: Vec<WidgetGroup>) -> Vec<WidgetGroup> {
    let known: Vec<&str> = widgets.iter().map(|w| w.kind.as_str()).collect();
    let mut group_ids: Vec<String> = Vec::new();
    let mut member_kinds: Vec<String> = Vec::new();
    let mut kept = Vec::new();
    for mut group in groups {
        if group.id.is_empty() || group_ids.contains(&group.id) {
            continue;
        }
        let mut members = Vec::new();
        for kind in group.members {
            if known.contains(&kind.as_str()) && !member_kinds.contains(&kind) {
                member_kinds.push(kind.clone());
                members.push(kind);
            }
        }
        if members.is_empty() {
            continue;
        }
        group_ids.push(group.id.clone());
        group.members = members;
        kept.push(group);
    }
    kept
}

/// Pastas: ids vazios ou repetidos somem; cada app fixado fica em uma pasta só e uma pasta com menos
/// de dois apps se desfaz.
fn normalize_folders(pinned: &[AppEntry], folders: Vec<AppFolder>) -> Vec<AppFolder> {
    let mut folder_ids: Vec<String> = Vec::new();
    let mut taken: Vec<String> = Vec::new();
    let mut kept = Vec::new();
    for mut folder in folders {
        if folder.id.is_empty() || folder_ids.contains(&folder.id) {
            continue;
        }
        let mut members: Vec<String> = Vec::new();
        for id in std::mem::take(&mut folder.members) {
            if pinned.iter().any(|app| app.id == id) && !taken.contains(&id) && !members.contains(&id) {
                members.push(id);
            }
        }
        if members.len() < 2 {
            continue;
        }
        taken.extend(members.iter().cloned());
        folder_ids.push(folder.id.clone());
        folder.members = members;
        kept.push(folder);
    }
    kept
}

/// Deixa a lista de perfis válida e o perfil ativo igual ao topo da config. Se o ativo sumiu (perfil
/// excluído em um arquivo importado, por exemplo), o primeiro assume e o conteúdo dele vai para o
/// topo.
fn normalize_profiles(mut config: Config) -> Config {
    let mut ids: Vec<String> = Vec::new();
    let mut profiles = Vec::new();
    for mut profile in std::mem::take(&mut config.dock_profiles) {
        if profile.id.is_empty() || ids.contains(&profile.id) {
            continue;
        }
        ids.push(profile.id.clone());
        profile.widget_groups = normalize_groups(&profile.widgets, profile.widget_groups);
        profile.app_folders = normalize_folders(&profile.pinned_apps, profile.app_folders);
        profiles.push(profile);
    }
    config.widget_groups = normalize_groups(&config.widgets, std::mem::take(&mut config.widget_groups));
    config.app_folders = normalize_folders(&config.pinned_apps, std::mem::take(&mut config.app_folders));
    if profiles.is_empty() {
        config.active_profile = DEFAULT_PROFILE_ID.into();
        ids.push(DEFAULT_PROFILE_ID.into());
        profiles.push(default_profile(&config));
    }
    match profiles.iter_mut().find(|p| p.id == config.active_profile) {
        Some(active) => copy_top_level_to(&config, active),
        None => {
            config.active_profile = profiles[0].id.clone();
            copy_profile_to_top_level(&profiles[0], &mut config);
        }
    }
    config.monitor_profiles.retain(|_, profile| ids.contains(profile));
    config.dock_profiles = profiles;
    config
}

/// Uma config importada de um arquivo. Os campos que faltam ganham o padrão, como no `load`, mas um
/// JSON sem `widgets` nem `pinnedApps` não é uma config do Pier.
pub fn parse(json: &str) -> Result<Config, String> {
    let value: serde_json::Value = serde_json::from_str(json).err_str()?;
    let is_config = value.as_object().is_some_and(|o| o.contains_key("widgets") || o.contains_key("pinnedApps"));
    if !is_config {
        return Err(crate::i18n::tr("o arquivo não é uma configuração do Pier", "the file isn't a Pier configuration", "dosya bir Pier yapılandırması değil").into());
    }
    read(value)
}

fn imported(json: &str, kde: bool) -> Result<Config, String> {
    parse(json).map(|config| ask_before_hiding_panels(config, kde))
}

/// Widgets que surgiram depois que a config foi salva entram desligados, no fim da lista; sem
/// isso eles nunca apareceriam nas configurações.
fn add_missing_widgets(mut config: Config) -> Config {
    let defaults = Config::default().widgets;
    let add = |widgets: &mut Vec<WidgetConfig>| {
        for default in &defaults {
            if !widgets.iter().any(|w| w.kind == default.kind) {
                widgets.push(WidgetConfig { enabled: false, ..default.clone() });
            }
        }
    };
    add(&mut config.widgets);
    config.dock_profiles.iter_mut().for_each(|profile| add(&mut profile.widgets));
    config
}

/// Reescritas que a config acumulou:
///
/// - os temas antigos viram material + cor de destaque: "glass" continua vidro; os outros eram
///   opacos e ficam sólidos, com o destaque mais próximo da cor do tema;
/// - o widget "claude-usage" virou "ai-usage" quando ele passou a ler mais de uma IA, na lista de
///   widgets e na ordem da dock, e `claudePollMinutes` virou `aiPollMinutes`;
/// - o widget "claude-agents" virou "ai-agents" quando passou a mostrar sessões de outros CLIs;
/// - `pokemonPetId` virou a lista `pokemonPetIds` quando o widget Pokémon passou a aceitar vários;
/// - o "theme" já aplicado é removido sem tocar no resto.
fn migrate(mut value: serde_json::Value) -> serde_json::Value {
    let Some(obj) = value.as_object_mut() else { return value };

    if let Some(theme) = obj.remove("theme") {
        if !obj.contains_key("material") {
            let (material, accent) = match theme.as_str().unwrap_or("glass") {
                "glass" => ("glass", "coral"),
                "midnight" => ("solid", "lilac"),
                "canarinho" => ("solid", "amber"),
                _ => ("solid", "blue"),
            };
            obj.insert("material".into(), material.into());
            obj.entry("accent").or_insert(accent.into());
        }
    }

    if !obj.contains_key("aiPollMinutes") {
        if let Some(minutes) = obj.remove("claudePollMinutes") {
            obj.insert("aiPollMinutes".into(), minutes);
        }
    }

    if !obj.contains_key("pokemonPetIds") {
        if let Some(id) = obj.remove("pokemonPetId") {
            obj.insert("pokemonPetIds".into(), vec![id].into());
        }
    }

    if let Some(widgets) = obj.get_mut("widgets").and_then(serde_json::Value::as_array_mut) {
        for widget in widgets {
            match widget.get("kind").and_then(serde_json::Value::as_str) {
                Some("claude-usage") => widget["kind"] = "ai-usage".into(),
                Some("claude-agents") => widget["kind"] = "ai-agents".into(),
                _ => {}
            }
        }
    }
    if let Some(order) = obj.get_mut("dockOrder").and_then(serde_json::Value::as_array_mut) {
        for key in order {
            match key.as_str() {
                Some("widget:claude-usage") => *key = "widget:ai-usage".into(),
                Some("widget:claude-agents") => *key = "widget:ai-agents".into(),
                _ => {}
            }
        }
    }
    value
}

fn persist(config: &Config) -> Result<(), String> {
    persist_to(&config_path(), config)
}

fn persist_to(path: &Path, config: &Config) -> Result<(), String> {
    let json = serde_json::to_string_pretty(config).err_str()?;
    // A gravação anterior vira o backup que o `load` usa se esta ficar ilegível.
    if path.exists() {
        let _ = std::fs::copy(path, sibling(path, "bak"));
    }
    write_atomic(path, json).err_str()
}

#[tauri::command]
pub fn get_config(state: State<ConfigState>) -> Config {
    state.0.lock().unwrap().clone()
}

#[tauri::command]
pub fn save_config(app: AppHandle, state: State<ConfigState>, config: Config) -> Result<(), String> {
    apply(&app, &state, config)
}

/// Salva a config atual num arquivo escolhido pelo usuário. `false` se ele cancelar. O token do
/// GitHub e o link da agenda ficam no chaveiro, fora da config, e não vão junto.
#[tauri::command]
pub async fn export_config(app: AppHandle, window: WebviewWindow) -> Result<bool, String> {
    let json = serde_json::to_string_pretty(&*app.state::<ConfigState>().0.lock().unwrap()).err_str()?;
    let title = crate::i18n::current(&app).t("Exportar configuração", "Export settings", "Ayarları dışa aktar");
    let dialog = app.dialog().file().set_parent(&window).set_title(title).set_file_name("pier-config.json").add_filter("JSON", &["json"]);
    let Some(path) = tauri::async_runtime::spawn_blocking(move || dialog.blocking_save_file()).await.err_str()? else {
        return Ok(false);
    };
    std::fs::write(path.into_path().err_str()?, json).err_str()?;
    Ok(true)
}

/// Troca a config pela de um arquivo exportado. `false` se o usuário cancelar.
#[tauri::command]
pub async fn import_config(app: AppHandle, window: WebviewWindow) -> Result<bool, String> {
    let title = crate::i18n::current(&app).t("Importar configuração", "Import settings", "Ayarları içe aktar");
    let dialog = app.dialog().file().set_parent(&window).set_title(title).add_filter("JSON", &["json"]);
    let Some(path) = tauri::async_runtime::spawn_blocking(move || dialog.blocking_pick_file()).await.err_str()? else {
        return Ok(false);
    };
    let config = imported(&std::fs::read_to_string(path.into_path().err_str()?).err_str()?, on_kde())?;
    apply(&app, &app.state::<ConfigState>(), config)?;
    Ok(true)
}

/// Volta todas as configurações ao padrão. As contas (token do GitHub, link da agenda) ficam no
/// chaveiro e continuam.
#[tauri::command]
pub fn reset_config(app: AppHandle, state: State<ConfigState>) -> Result<(), String> {
    apply(&app, &state, ask_before_hiding_panels(Config::default(), on_kde()))
}

/// Grava a config e aplica o que muda fora da página (idioma, dock, material, barra nativa); as
/// janelas recebem a nova pelo `config-changed`.
pub fn apply(app: &AppHandle, state: &ConfigState, config: Config) -> Result<(), String> {
    let config = normalize(config);
    persist(&config)?;
    let (old_hide, old_language) = {
        let mut guard = state.0.lock().unwrap();
        let old = (guard.hide_taskbar, guard.language.clone());
        *guard = config.clone();
        old
    };
    if old_language != config.language {
        crate::i18n::apply(app);
    }
    crate::dock_window::set_auto_hide(app, &config.auto_hide);
    crate::dock_window::set_position(app, &config.dock_position);
    crate::dock_window::set_monitor(app, &config.dock_monitor);
    crate::backdrop::set_blur(app, config.blur());
    crate::pomodoro::config_changed(app);
    crate::shortcuts::sync();
    if old_hide != config.hide_taskbar && !crate::dock_window::tour_owns_native_bar() {
        if config.hide_taskbar {
            crate::taskbar::hide();
        } else {
            crate::taskbar::restore();
            #[cfg(target_os = "linux")]
            {
                // O `restore` solta o que só vale com o Pier aberto, e ele continua aberto.
                crate::platform::linux::kwin::resume();
                crate::shortcuts::reapply();
            }
        }
    }
    app.emit("config-changed", &config).err_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pier-config-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn leftovers(dir: &Path) -> Vec<String> {
        let mut names: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    /// Uma config de antes do Pier esconder painéis do Plasma, com o `hideTaskbar` dado.
    fn old_config(hide: bool) -> String {
        let mut value = serde_json::to_value(Config { hide_taskbar: hide, ..Config::default() }).unwrap();
        value.as_object_mut().unwrap().remove("plasmaPanelAsked");
        value.to_string()
    }

    #[test]
    fn kde_does_not_hide_panels_for_an_old_saved_choice() {
        for hide in [true, false] {
            let dir = temp_dir(&format!("kde-old-{hide}"));
            let path = dir.join("config.json");
            std::fs::write(&path, old_config(hide)).unwrap();
            let (config, issue) = load_at_start(&path, true);
            assert!(!config.hide_taskbar && config.plasma_panel_asked && issue.is_none());
            assert_eq!(read_file(&path).unwrap().unwrap(), config);
        }
    }

    #[test]
    fn a_choice_made_on_kde_survives_restarts() {
        let dir = temp_dir("kde-choice");
        let path = dir.join("config.json");
        std::fs::write(&path, old_config(true)).unwrap();
        let (mut config, _) = load_at_start(&path, true);
        // O usuário aceita; a config vai e volta pelo frontend como JSON.
        config.hide_taskbar = true;
        let sent: Config = serde_json::from_value(serde_json::to_value(&config).unwrap()).unwrap();
        persist_to(&path, &sent).unwrap();
        for _ in 0..2 {
            assert!(load_at_start(&path, true).0.hide_taskbar);
        }
    }

    #[test]
    fn other_systems_keep_the_saved_choice() {
        let dir = temp_dir("not-kde");
        let path = dir.join("config.json");
        std::fs::write(&path, old_config(true)).unwrap();
        let (config, _) = load_at_start(&path, false);
        assert!(config.hide_taskbar && !config.plasma_panel_asked);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), old_config(true));
        assert!(imported(&old_config(true), false).unwrap().hide_taskbar);
        assert!(ask_before_hiding_panels(Config::default(), false).hide_taskbar);
    }

    #[test]
    fn a_fresh_kde_install_stays_unsaved_until_the_guide_ends() {
        let dir = temp_dir("kde-fresh");
        let (config, _) = load_at_start(&dir.join("config.json"), true);
        assert!(!config.hide_taskbar && config.plasma_panel_asked);
        assert!(leftovers(&dir).is_empty());
    }

    #[test]
    fn reset_and_old_imports_do_not_hide_kde_panels() {
        let reset = ask_before_hiding_panels(Config::default(), true);
        assert!(!reset.hide_taskbar && reset.plasma_panel_asked);
        let old = imported(&old_config(true), true).unwrap();
        assert!(!old.hide_taskbar && old.plasma_panel_asked);
        // Um arquivo exportado depois da escolha traz a escolha junto.
        let chosen = Config { hide_taskbar: true, plasma_panel_asked: true, ..Config::default() };
        assert!(imported(&serde_json::to_string(&chosen).unwrap(), true).unwrap().hide_taskbar);
    }

    #[test]
    fn missing_config_is_a_fresh_install() {
        let dir = temp_dir("missing");
        let (config, issue) = load_from(&dir.join("config.json"));
        assert_eq!(config, Config::default());
        assert!(issue.is_none());
        assert!(leftovers(&dir).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn persist_keeps_the_previous_save_as_backup() {
        let dir = temp_dir("persist");
        let path = dir.join("config.json");
        persist_to(&path, &Config { icon_size: 40, ..Config::default() }).unwrap();
        persist_to(&path, &Config { icon_size: 56, ..Config::default() }).unwrap();
        assert_eq!(load_from(&path).0.icon_size, 56);
        assert_eq!(read_file(&sibling(&path, "bak")).unwrap().unwrap().icon_size, 40);
        assert_eq!(leftovers(&dir), ["config.json", "config.json.bak"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn unreadable_config_is_kept_aside_and_the_backup_restored() {
        let dir = temp_dir("restore");
        let path = dir.join("config.json");
        persist_to(&path, &Config { icon_size: 40, ..Config::default() }).unwrap();
        persist_to(&path, &Config { icon_size: 56, ..Config::default() }).unwrap();
        std::fs::write(&path, r#"{"iconSize": 56, "widg"#).unwrap();
        let (config, issue) = load_from(&path);
        assert_eq!(config.icon_size, 40);
        assert!(issue.unwrap().contains("restored the backup"));
        assert_eq!(read_file(&path).unwrap().unwrap().icon_size, 40);
        let corrupt = leftovers(&dir).into_iter().find(|n| n.starts_with("config.json.corrupt-")).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join(corrupt)).unwrap(), r#"{"iconSize": 56, "widg"#);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn unreadable_config_without_backup_falls_back_to_defaults_without_deleting_it() {
        let dir = temp_dir("nobackup");
        let path = dir.join("config.json");
        std::fs::write(&path, "not json").unwrap();
        let (config, issue) = load_from(&path);
        assert_eq!(config, Config::default());
        assert!(issue.unwrap().contains("using the defaults"));
        assert!(!path.exists());
        let names = leftovers(&dir);
        assert_eq!(names.len(), 1);
        assert_eq!(std::fs::read_to_string(dir.join(&names[0])).unwrap(), "not json");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn config_roundtrip() {
        let config = Config::default();
        let json = serde_json::to_string(&config).unwrap();
        assert_eq!(serde_json::from_str::<Config>(&json).unwrap(), config);
    }

    #[test]
    fn app_folders_keep_only_pinned_apps_and_need_two() {
        let config = normalize(
            serde_json::from_str(
                r#"{
                    "pinnedApps": [
                        { "id": "a", "name": "A", "target": "a" },
                        { "id": "b", "name": "B", "target": "b" },
                        { "id": "c", "name": "C", "target": "c" }
                    ],
                    "appFolders": [
                        { "id": "f", "name": "Work", "members": ["a", "b", "a", "ghost"] },
                        { "id": "g", "members": ["b", "c"] }
                    ]
                }"#,
            )
            .unwrap(),
        );
        let expected = vec![AppFolder { id: "f".into(), name: "Work".into(), members: vec!["a".into(), "b".into()] }];
        assert_eq!(config.app_folders, expected);
        assert_eq!(config.dock_profiles[0].app_folders, expected);
    }

    #[test]
    fn widget_groups_roundtrip() {
        let config = Config {
            widget_groups: vec![WidgetGroup { id: "g".into(), members: vec!["clock".into(), "volume".into()] }],
            ..Config::default()
        };
        let json = serde_json::to_string(&config).unwrap();
        assert_eq!(serde_json::from_str::<Config>(&json).unwrap(), config);
    }

    #[test]
    fn widget_groups_are_deduped_and_unknown_members_dropped() {
        let config = normalize(
            serde_json::from_str(
                r#"{
                    "widgets": [
                        { "kind": "clock", "enabled": true, "size": "small" },
                        { "kind": "volume", "enabled": true, "size": "small" },
                        { "kind": "network", "enabled": true, "size": "small" },
                        { "kind": "battery", "enabled": false, "size": "small" }
                    ],
                    "widgetGroups": [
                        { "id": "a", "members": ["clock", "volume", "clock", "ghost"] },
                        { "id": "a", "members": ["network"] },
                        { "id": "b", "members": ["volume", "battery"] },
                        { "id": "", "members": ["clock"] },
                        { "id": "c", "members": [] }
                    ]
                }"#,
            )
            .unwrap(),
        );
        assert_eq!(
            config.widget_groups,
            vec![
                WidgetGroup { id: "a".into(), members: vec!["clock".into(), "volume".into()] },
                // Um grupo de um membro sobrevive para o outro voltar ao ser religado.
                WidgetGroup { id: "b".into(), members: vec!["battery".into()] },
            ]
        );
    }

    #[test]
    fn reduced_effects_turn_the_blur_off_without_losing_the_material() {
        let old: Config = serde_json::from_str(r#"{"material":"glass"}"#).unwrap();
        assert!(!old.reduced_effects);
        assert!(old.blur());
        let mut reduced = Config { reduced_effects: true, ..old };
        assert!(!reduced.blur());
        assert_eq!(reduced.material, "glass");
        let json = serde_json::to_string(&reduced).unwrap();
        assert!(serde_json::from_str::<Config>(&json).unwrap().reduced_effects);
        reduced.reduced_effects = false;
        reduced.material = "solid".into();
        assert!(reduced.blur());
    }

    #[test]
    fn partial_config_fills_defaults() {
        let config: Config = serde_json::from_str(r#"{"iconSize":40}"#).unwrap();
        assert_eq!(config.material, "glass");
        assert_eq!(config.icon_size, 40);
        assert_eq!(config.accent, "coral");
        assert_eq!(config.dock_width, "fit");
        assert_eq!(config.dock_position, "bottom");
        assert_eq!(config.ai_provider, "auto");
        assert_eq!(config.agent_pet_mascot, "clawd");
        assert_eq!(config.agent_pokemon_id, 25);
        assert_eq!(config.agent_alert_sound, "off");
        assert_eq!(config.pokemon_pet_ids, vec![25]);
        assert!(!config.widgets.is_empty());
        assert!(config.dock_order.is_empty());
        assert!(config.widget_groups.is_empty());
        assert!(config.show_start_button);
        assert!(config.launcher_pinned.is_empty());
    }

    fn profile(id: &str) -> DockProfile {
        DockProfile { id: id.into(), name: id.to_uppercase(), ..DockProfile::default() }
    }

    #[test]
    fn a_config_without_profiles_moves_into_a_single_profile() {
        let config = parse(r#"{"pinnedApps":[{"id":"a","name":"A","target":"a"}],"dockOrder":["app:a"],"accent":"blue"}"#).unwrap();
        assert_eq!(config.dock_profiles.len(), 1);
        let only = &config.dock_profiles[0];
        assert_eq!(only.id, config.active_profile);
        assert_eq!(only.pinned_apps, config.pinned_apps);
        assert_eq!(only.pinned_apps[0].id, "a");
        assert_eq!(only.dock_order, ["app:a"]);
        assert_eq!(only.accent, "blue");
        assert_eq!(only.widgets, config.widgets);
    }

    #[test]
    fn an_explicitly_empty_profile_list_gets_a_profile() {
        let config = normalize(serde_json::from_str(r#"{"dockProfiles":[],"activeProfile":"gone"}"#).unwrap());
        assert_eq!(config.dock_profiles.len(), 1);
        assert_eq!(config.active_profile, config.dock_profiles[0].id);
    }

    #[test]
    fn the_active_profile_follows_the_top_level_fields() {
        let config = normalize(Config {
            dock_profiles: vec![profile("a"), profile("b")],
            active_profile: "b".into(),
            dock_order: vec!["start".into()],
            ..Config::default()
        });
        assert_eq!(config.dock_profiles[1].dock_order, ["start"]);
        assert!(config.dock_profiles[0].dock_order.is_empty());
    }

    #[test]
    fn a_missing_active_profile_falls_back_to_the_first_and_loads_it() {
        let first = DockProfile { dock_order: vec!["launcher".into()], show_launcher: true, accent: "green".into(), ..profile("a") };
        let config = normalize(Config {
            dock_profiles: vec![first, profile("b")],
            active_profile: "gone".into(),
            ..Config::default()
        });
        assert_eq!(config.active_profile, "a");
        assert_eq!(config.dock_order, ["launcher"]);
        assert!(config.show_launcher);
        assert_eq!(config.accent, "green");
    }

    #[test]
    fn profiles_are_deduped_and_monitor_links_to_removed_profiles_dropped() {
        let config = normalize(Config {
            dock_profiles: vec![profile("a"), profile("a"), profile("")],
            active_profile: "a".into(),
            monitor_profiles: BTreeMap::from([("m1".to_string(), "a".to_string()), ("m2".to_string(), "gone".to_string())]),
            ..Config::default()
        });
        assert_eq!(config.dock_profiles.len(), 1);
        assert_eq!(config.monitor_profiles, BTreeMap::from([("m1".to_string(), "a".to_string())]));
    }

    #[test]
    fn groups_of_every_profile_are_normalized() {
        let other = DockProfile {
            widgets: vec![widget("clock", "small")],
            widget_groups: vec![WidgetGroup { id: "g".into(), members: vec!["clock".into(), "ghost".into()] }],
            ..profile("b")
        };
        let config = normalize(Config { dock_profiles: vec![profile("a"), other], active_profile: "a".into(), ..Config::default() });
        assert_eq!(config.dock_profiles[1].widget_groups[0].members, ["clock"]);
    }

    #[test]
    fn new_widgets_reach_every_profile() {
        let config = parse(
            r#"{
                "widgets": [{ "kind": "clock", "enabled": true, "size": "small" }],
                "activeProfile": "a",
                "dockProfiles": [
                    { "id": "a", "widgets": [{ "kind": "clock", "enabled": true, "size": "small" }] },
                    { "id": "b", "widgets": [{ "kind": "volume", "enabled": true, "size": "small" }] }
                ]
            }"#,
        )
        .unwrap();
        let total = Config::default().widgets.len();
        assert_eq!(config.dock_profiles[1].widgets.len(), total);
        let added = config.dock_profiles[1].widgets.iter().find(|w| w.kind == "clock").unwrap();
        assert!(!added.enabled);
        assert_eq!(config.dock_profiles[0].widgets, config.widgets);
    }

    fn migrated(json: &str) -> Config {
        serde_json::from_value(migrate(serde_json::from_str(json).unwrap())).unwrap()
    }

    #[test]
    fn old_themes_become_material_and_accent() {
        let glass = migrated(r#"{"theme":"glass"}"#);
        assert_eq!((glass.material.as_str(), glass.accent.as_str()), ("glass", "coral"));
        let midnight = migrated(r#"{"theme":"midnight"}"#);
        assert_eq!((midnight.material.as_str(), midnight.accent.as_str()), ("solid", "lilac"));
        let paper = migrated(r#"{"theme":"paper","accent":"green"}"#);
        assert_eq!((paper.material.as_str(), paper.accent.as_str()), ("solid", "green"));
    }

    #[test]
    fn single_pokemon_id_becomes_a_list() {
        assert_eq!(migrated(r#"{"pokemonPetId":6}"#).pokemon_pet_ids, vec![6]);
        assert_eq!(migrated(r#"{"pokemonPetId":6,"pokemonPetIds":[1,2]}"#).pokemon_pet_ids, vec![1, 2]);
    }

    #[test]
    fn pokemon_ids_are_deduped_bounded_and_never_empty() {
        let ids = |json: &str| normalize(serde_json::from_str(json).unwrap()).pokemon_pet_ids;
        assert_eq!(ids(r#"{"pokemonPetIds":[6,25,6,0,810,150]}"#), vec![6, 25, 150]);
        assert_eq!(ids(r#"{"pokemonPetIds":[]}"#), vec![25]);
        let many = (1..=15).map(|n| n.to_string()).collect::<Vec<_>>().join(",");
        assert_eq!(ids(&format!(r#"{{"pokemonPetIds":[{many}]}}"#)), (1..=10).collect::<Vec<u32>>());
    }

    #[test]
    fn unknown_alert_sound_falls_back_to_a_native_one() {
        let sound = |json: &str| normalize(serde_json::from_str(json).unwrap()).agent_alert_sound;
        assert_eq!(sound("{}"), "off");
        assert_eq!(sound(r#"{"agentAlertSound":"off"}"#), "off");
        assert_ne!(sound(r#"{"agentAlertSound":"not-a-sound"}"#), "off");
        assert_ne!(sound(r#"{"agentAlertSound":"not-a-sound"}"#), "not-a-sound");
    }

    #[test]
    fn dev_repos_are_deduped_and_a_stale_pin_is_dropped() {
        let config = normalize(serde_json::from_str(r#"{"devRepos":["/a","","/b","/a"],"devRepoPinned":"/gone"}"#).unwrap());
        assert_eq!(config.dev_repos, vec!["/a", "/b"]);
        assert_eq!(config.dev_repo_pinned, None);
        let config = normalize(serde_json::from_str(r#"{"devRepos":["/a","/b"],"devRepoPinned":"/b"}"#).unwrap());
        assert_eq!(config.dev_repo_pinned.as_deref(), Some("/b"));
    }

    #[test]
    fn market_symbols_are_uppercased_deduped_and_bounded() {
        let config = normalize(
            serde_json::from_str(
                r#"{
                    "marketTickers": [" petr4 ", "PETR4", "", "vale3"],
                    "marketCoins": ["btc", "ETH", "btc"]
                }"#,
            )
            .unwrap(),
        );
        assert_eq!(config.market_tickers, vec!["PETR4", "VALE3"]);
        assert_eq!(config.market_coins, vec!["BTC", "ETH"]);

        let many = (1..=15).map(|n| format!(r#""A{n}""#)).collect::<Vec<_>>().join(",");
        let config = normalize(serde_json::from_str(&format!(r#"{{"marketTickers":[{many}]}}"#)).unwrap());
        assert_eq!(config.market_tickers.len(), MAX_MARKET_ASSETS);

        // O limite é compartilhado: as moedas só ocupam o que sobrou das ações.
        let config = normalize(
            serde_json::from_str(
                r#"{"marketTickers":["A","B","C","D","E","F","G","H","I","J"],"marketCoins":["BTC","ETH","SOL"]}"#,
            )
            .unwrap(),
        );
        assert_eq!(config.market_tickers.len(), 10);
        assert_eq!(config.market_coins, vec!["BTC", "ETH"]);
    }

    #[test]
    fn market_defaults_use_the_free_brapi_tickers() {
        let config: Config = serde_json::from_str(r#"{"iconSize":40}"#).unwrap();
        assert_eq!(config.market_tickers, FREE_MARKET_TICKERS);
        assert!(config.market_coins.is_empty());
        assert_eq!(config.market_poll_minutes, 5);
    }

    #[test]
    fn missing_widgets_are_appended_disabled() {
        let config: Config = serde_json::from_str(r#"{"widgets":[{"kind":"clock","enabled":true,"size":"small"}]}"#).unwrap();
        let config = add_missing_widgets(config);
        assert_eq!(config.widgets[0].kind, "clock");
        assert!(config.widgets[0].enabled);
        let weather = config.widgets.iter().find(|w| w.kind == "weather").unwrap();
        assert!(!weather.enabled);
        assert_eq!(weather.size, "wide");
        assert_eq!(config.widgets.len(), Config::default().widgets.len());
    }

    #[test]
    fn parse_migrates_an_exported_config() {
        let config = parse(r#"{"theme":"midnight","widgets":[{"kind":"claude-usage","enabled":true,"size":"small"}]}"#).unwrap();
        assert_eq!((config.material.as_str(), config.accent.as_str()), ("solid", "lilac"));
        assert_eq!(config.widgets[0].kind, "ai-usage");
        assert_eq!(config.widgets.len(), Config::default().widgets.len());
    }

    #[test]
    fn parse_keeps_known_icon_packs() {
        let pack = |name: &str| parse(&format!(r#"{{"widgets":[],"iconPack":"{name}"}}"#)).unwrap().icon_pack;
        for name in ["system", "original", "mono-dark", "mono-white", "gruvbox-dark", "gruvbox-light"] {
            assert_eq!(pack(name), name);
        }
        assert_eq!(pack("pier"), "original");
        assert_eq!(pack("unknown"), "system");
    }

    #[test]
    fn parse_rejects_other_json() {
        assert!(parse(r#"{"name":"package","version":"1.0.0"}"#).is_err());
        assert!(parse("[1, 2]").is_err());
        assert!(parse("not json").is_err());
    }

    #[test]
    fn old_configs_load_without_custom_shortcuts() {
        let config = parse(r#"{"pinnedApps":[{"id":"a","name":"A","target":"a"}]}"#).unwrap();
        assert!(config.app_shortcuts.is_empty());
        assert!(Config::default().app_shortcuts.is_empty());
    }

    #[test]
    fn the_launcher_shortcut_is_opt_in_and_canonical() {
        let config = Config::default();
        assert!(config.launcher_shortcut.is_empty() && !config.replace_krunner);
        assert_eq!(parse(r#"{"pinnedApps":[],"launcherShortcut":"Alt+Ctrl+Space","replaceKrunner":true}"#).unwrap().launcher_shortcut, "Ctrl+Alt+Space");
        assert!(parse(r#"{"pinnedApps":[],"launcherShortcut":"KeyA"}"#).unwrap().launcher_shortcut.is_empty());
    }

    #[test]
    fn shortcuts_are_canonical_unique_and_survive_export() {
        let config = parse(
            r#"{
                "pinnedApps": [{ "id": "b" }, { "id": "a" }],
                "appShortcuts": { "a": "Alt+Ctrl+KeyT", "b": "Ctrl+Alt+KeyT", "c": "", "d": "Shift+KeyD", "gone": "Super+KeyG" }
            }"#,
        )
        .unwrap();
        let expected = BTreeMap::from([("b".to_string(), "Ctrl+Alt+KeyT".to_string()), ("c".into(), String::new()), ("gone".into(), "Super+KeyG".into())]);
        assert_eq!(config.app_shortcuts, expected);
        assert_eq!(parse(&serde_json::to_string(&config).unwrap()).unwrap().app_shortcuts, expected);
    }

    #[test]
    fn pomodoro_presets() {
        let custom = PomodoroConfig { preset: "custom".into(), focus_minutes: 0, break_minutes: 90 };
        assert_eq!(custom.durations(), (1, 60));
        assert_eq!(PomodoroConfig { preset: "50-10".into(), ..Default::default() }.durations(), (50, 10));
        assert_eq!(PomodoroConfig::default().durations(), (25, 5));
    }

    #[test]
    fn migration_keeps_new_configs() {
        let config = migrated(r#"{"material":"solid","accent":"blue"}"#);
        assert_eq!((config.material.as_str(), config.accent.as_str()), ("solid", "blue"));
    }

    #[test]
    fn claude_agents_widget_becomes_ai_agents() {
        let config = migrated(
            r#"{
                "widgets": [
                    { "kind": "claude-agents", "enabled": true, "size": "small" },
                    { "kind": "clock", "enabled": true, "size": "small" }
                ],
                "dockOrder": ["widget:claude-agents", "divider:sistema", "widget:clock"]
            }"#,
        );
        assert_eq!(config.widgets.iter().map(|w| w.kind.as_str()).collect::<Vec<_>>(), vec!["ai-agents", "clock"]);
        assert_eq!(config.dock_order, vec!["widget:ai-agents", "divider:sistema", "widget:clock"]);
    }

    #[test]
    fn claude_widget_becomes_ai_usage() {
        let config = migrated(
            r#"{
                "claudePollMinutes": 7,
                "widgets": [
                    { "kind": "claude-usage", "enabled": true, "size": "small" },
                    { "kind": "clock", "enabled": true, "size": "small" }
                ],
                "dockOrder": ["widget:claude-usage", "divider:sistema", "widget:clock"]
            }"#,
        );
        // O tempo de polling escolhido e o lugar do widget na dock sobrevivem à troca de nome.
        assert_eq!(config.ai_poll_minutes, 7);
        assert_eq!(config.ai_provider, "auto");
        assert_eq!(config.widgets.iter().map(|w| w.kind.as_str()).collect::<Vec<_>>(), vec!["ai-usage", "clock"]);
        assert_eq!(config.dock_order, vec!["widget:ai-usage", "divider:sistema", "widget:clock"]);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn new_configs_pin_an_installed_folder_app() {
        use crate::platform::linux::desktop_entry::DesktopEntry;
        let app = |id: &str, file_manager: bool| DesktopEntry {
            id: id.into(),
            name: id.trim_end_matches(".desktop").into(),
            path: format!("/opt/apps/{id}").into(),
            exec: Some("/usr/bin/app %u".into()),
            opens_folders: true,
            file_manager,
            ..Default::default()
        };
        let pinned = |defaults: &[&str], kde, apps: &[DesktopEntry]| {
            let defaults: Vec<String> = defaults.iter().map(|d| d.to_string()).collect();
            linux_file_manager(&defaults, kde, apps).and_then(|e| e.aumid)
        };
        let apps = [app("code.desktop", false), app("folio.desktop", true), app("org.gnome.Nautilus.desktop", true), app("org.kde.dolphin.desktop", true)];
        // O padrão do sistema ganha, se estiver instalado.
        assert_eq!(pinned(&["gone.desktop", "folio.desktop"], true, &apps).as_deref(), Some("folio.desktop"));
        assert_eq!(pinned(&["gone.desktop"], true, &apps).as_deref(), Some("org.kde.dolphin.desktop"));
        assert_eq!(pinned(&[], false, &apps).as_deref(), Some("org.gnome.Nautilus.desktop"));
        assert_eq!(pinned(&[], false, &apps[..2]).as_deref(), Some("folio.desktop"));
        assert_eq!(pinned(&[], false, &[]), None);

        let files = linux_file_manager(&[], true, &apps).unwrap();
        assert_eq!((files.id.as_str(), files.exe.as_deref()), ("files", Some("/usr/bin/app")));
        assert_eq!(files.target, "/opt/apps/org.kde.dolphin.desktop");
        // Quem não é gerenciador de arquivos mantém o próprio nome e ícone.
        let other = linux_file_manager(&[], false, &apps[..1]).unwrap();
        assert_eq!((other.id.as_str(), other.name.as_str()), ("code.desktop", "code"));
    }
}
