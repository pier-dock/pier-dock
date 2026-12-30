import { normalize } from "../../popovers/launcherSearch";
import { useEffect, useRef, useState, type CSSProperties } from "react";
import {
  ArrowDown,
  ArrowUp,
  BatteryMedium,
  Bell,
  BellOff,
  Bluetooth,
  Bot,
  Calendar,
  Clock,
  CloudSun,
  Cpu,
  Eye,
  FolderGit2,
  Ghost,
  GitBranch,
  GitCommitHorizontal,
  GitPullRequest,
  Group,
  Inbox,
  Keyboard,
  LayoutGrid,
  Monitor,
  Music,
  Plug,
  Sparkles,
  StickyNote,
  Timer,
  TrendingUp,
  Volume2,
  Wifi,
  Workflow,
  X,
  type LucideIcon,
} from "lucide-react";
import type { BluetoothState, Config, DoNotDisturbState, KeyboardLayouts, WidgetConfig, WidgetGroup, WidgetKind, WidgetSize } from "../../lib/ipc";
import { os, widgetSupported } from "../../lib/platform";
import { activeGroups, moveAmong, widgetKey } from "../../dock/order";
import { createGroupFromKinds, dissolveGroup, removeFromGroup } from "../../dock/groups";
import { useGithub } from "../../hooks/useGithub";
import { useMedia } from "../../hooks/useMedia";
import { useBluetooth, useSystemStatus } from "../../hooks/useSystem";
import { useWeather } from "../../hooks/useWeather";
import { useCalendar } from "../../hooks/useCalendar";
import { useAiUsage } from "../../hooks/useAiUsage";
import { useMarket } from "../../hooks/useMarket";
import { useNotes } from "../../hooks/useNotes";
import { RESIZABLE, WidgetView, formatsOf, type WidgetData } from "../../widgets/WidgetView";
import { FitScale } from "../../widgets/FitScale";
import { AgentSessionsOptions, AiUsageOptions, CalendarOptions, GitStatusOptions, MarketOptions, PokemonOptions, PomodoroOptions, WeatherOptions } from "./WidgetOptions";
import { Row, Section, Tile, type Tone } from "../../ui/Card";
import { Checkbox } from "../../ui/Checkbox";
import { Segmented } from "../../ui/Segmented";
import { ListToolbar } from "../ListToolbar";
import type { TabProps } from "../shared";
import { useT, type Dict } from "../../i18n";

type Category = keyof Dict["widgets"]["groups"];

const groupOf = (config: Config, kind: WidgetKind) => (config.widgetGroups ?? []).find((group) => group.members.includes(kind));

const groupTitle = (group: WidgetGroup, t: Dict["widgets"]) => group.members.filter(widgetSupported).map((kind) => t.info[kind].name).join(", ");

/** Grupo, ícone e as duas cores de fundo do palco de cada widget; nome e textos vêm do dicionário. */
const WIDGETS: Record<WidgetKind, { group: Category; icon: LucideIcon; tone: Tone; tint: [string, string] }> = {
  media: { group: "nowPlaying", icon: Music, tone: "green", tint: ["#1F6B3A", "#3A2A12"] },
  "github-mine": { group: "github", icon: GitPullRequest, tone: "graphite", tint: ["#1E2A22", "#20242C"] },
  "github-review": { group: "github", icon: Eye, tone: "red", tint: ["#3A1A1E", "#20242C"] },
  "github-commits": { group: "github", icon: GitCommitHorizontal, tone: "graphite", tint: ["#1E2A3A", "#20242C"] },
  "github-contrib": { group: "github", icon: LayoutGrid, tone: "green", tint: ["#14432A", "#20242C"] },
  tray: { group: "system", icon: Inbox, tone: "gray", tint: ["#2A2A3A", "#1E2A4A"] },
  network: { group: "system", icon: Wifi, tone: "blue", tint: ["#1E2A4A", "#20242C"] },
  volume: { group: "system", icon: Volume2, tone: "gray", tint: ["#2A2A3A", "#20242C"] },
  bluetooth: { group: "system", icon: Bluetooth, tone: "blue", tint: ["#1E3A6A", "#20242C"] },
  battery: { group: "system", icon: BatteryMedium, tone: "green", tint: ["#1E3A2A", "#20242C"] },
  clock: { group: "system", icon: Clock, tone: "gray", tint: ["#2A2A3A", "#3A1E2A"] },
  "show-desktop": { group: "system", icon: Monitor, tone: "sky", tint: ["#2A2A3A", "#1E3A3A"] },
  "do-not-disturb": { group: "system", icon: BellOff, tone: "violet", tint: ["#2A2A3A", "#2E1E4A"] },
  "keyboard-layout": { group: "system", icon: Keyboard, tone: "gray", tint: ["#2A2A3A", "#1E3A4A"] },
  weather: { group: "productivity", icon: CloudSun, tone: "sky", tint: ["#1E3A6A", "#6A4A12"] },
  pomodoro: { group: "productivity", icon: Timer, tone: "red", tint: ["#6A1E22", "#3A1A2A"] },
  "system-usage": { group: "system", icon: Cpu, tone: "violet", tint: ["#3A1E6A", "#1E2A4A"] },
  calendar: { group: "productivity", icon: Calendar, tone: "light", tint: ["#1E2A6A", "#2A1E5A"] },
  market: { group: "productivity", icon: TrendingUp, tone: "green", tint: ["#123A2A", "#1E2A4A"] },
  notes: { group: "productivity", icon: StickyNote, tone: "orange", tint: ["#6A5A12", "#5A2E3A"] },
  "ai-usage": { group: "productivity", icon: Sparkles, tone: "orange", tint: ["#5A2E1E", "#20242C"] },
  "ai-agents": { group: "productivity", icon: Bot, tone: "orange", tint: ["#3A2E1E", "#20242C"] },
  pokemon: { group: "fun", icon: Ghost, tone: "red", tint: ["#3A3A12", "#1E2A4A"] },
  notifications: { group: "system", icon: Bell, tone: "red", tint: ["#3A1E2A", "#20242C"] },
  "git-status": { group: "productivity", icon: FolderGit2, tone: "orange", tint: ["#4A2418", "#20242C"] },
  "local-ports": { group: "productivity", icon: Plug, tone: "sky", tint: ["#123A3A", "#20242C"] },
  pipeline: { group: "github", icon: Workflow, tone: "blue", tint: ["#1E3A24", "#20242C"] },
};

const isWidget = (key: string) => key.startsWith("widget:");

/** Widgets que também têm um mascote andando pela dock; com só o mascote ligado, o ícone fica
 * desligado (`enabled: false`), mas o widget está em uso. */
const PET_FLAGS: Partial<Record<WidgetKind, "claudePetEnabled" | "pokemonPetEnabled">> = {
  "ai-agents": "claudePetEnabled",
  pokemon: "pokemonPetEnabled",
};

const petOn = (config: Config, kind: WidgetKind) => {
  const flag = PET_FLAGS[kind];
  return !!flag && config[flag];
};

const inUse = (config: Config, widget: WidgetConfig) => widget.enabled || petOn(config, widget.kind);

/** Com o widget desligado o Bluetooth não é consultado (no macOS isso pede permissão). */
const SAMPLE_BLUETOOTH: BluetoothState = { available: true, powered: true, canToggle: false, canConnect: false, devices: [] };

/** A prévia é inerte: não lê nem muda o "Não incomodar" de verdade. */
const SAMPLE_DO_NOT_DISTURB: DoNotDisturbState = { available: true, enabled: true };

const SAMPLE_KEYBOARD: KeyboardLayouts = { layouts: [{ id: "sample", code: "ENG", name: "English" }], active: "sample" };

const tintStyle = (kind: WidgetKind) => {
  const [a, b] = WIDGETS[kind].tint;
  return { "--tint-a": a, "--tint-b": b } as CSSProperties;
};

/** O widget só aparece onde o sistema tem o recurso (bateria, adaptador Bluetooth). */
function available(kind: WidgetKind, data: WidgetData): boolean {
  if (kind === "battery") return data.system?.battery.present ?? true;
  if (kind === "bluetooth") return data.bluetooth?.available ?? true;
  return true;
}

/** Palco com o widget de verdade, em vidro como na dock, mas inerte (não abre painel nem pega foco). */
function Stage({ kind, size, data }: { kind: WidgetKind; size: WidgetSize; data: WidgetData }) {
  const t = useT().widgets;
  return (
    <div className="widget-stage" style={tintStyle(kind)} aria-hidden ref={(el) => el && (el.inert = true)}>
      {available(kind, data) ? (
        <FitScale max={1.3}>
          <div className="preview-bar widget-pill" data-glass>
            <WidgetView kind={kind} size={size} data={data} />
          </div>
        </FitScale>
      ) : (
        <span className="widget-stage-note">{t.unavailable}</span>
      )}
    </div>
  );
}

interface WidgetActions {
  toggle: (kind: WidgetKind) => void;
  set: (kind: WidgetKind, patch: Partial<WidgetConfig>) => void;
}

const formatLabel = (kind: WidgetKind, size: WidgetSize, t: Dict["widgets"]) =>
  kind === "github-review" || kind === "github-mine" ? t.counterFormats[size as "small" | "count"] : t.formats[size];

interface WidgetRowProps extends Pick<TabProps, "config" | "update"> {
  widget: WidgetConfig;
  data: WidgetData;
  actions: WidgetActions;
  open: boolean;
  onToggleOpen: () => void;
}

/** Linha da tabela; aberta, mostra a prévia, o formato e as opções do widget. */
function WidgetRow({ widget, data, actions, config, update, open, onToggleOpen }: WidgetRowProps) {
  const t = useT().widgets;
  const info = t.info[widget.kind];
  const { icon, tone } = WIDGETS[widget.kind];
  return (
    <div className="table-item" data-kind={widget.kind} data-open={open || undefined}>
      <div className="table-row widgets-grid">
        <button className="table-name" aria-expanded={open} aria-label={t.configure(info.name)} onClick={onToggleOpen}>
          <Tile icon={icon} tone={tone} />
          <span>{info.name}</span>
          <span className="table-text table-value">{info.summary}</span>
        </button>
        <span className="table-value">{RESIZABLE.has(widget.kind) && formatLabel(widget.kind, widget.size, t)}</span>
        <Checkbox checked={inUse(config, widget)} label={t.show(info.name)} onChange={() => actions.toggle(widget.kind)} />
      </div>
      {open && <WidgetDetail widget={widget} data={data} actions={actions} config={config} update={update} />}
    </div>
  );
}

function WidgetDetail({ widget, data, actions, config, update }: Omit<WidgetRowProps, "open" | "onToggleOpen">) {
  const { widgets: t, common, dock } = useT();
  const group = groupOf(config, widget.kind);
  const enabled = config.widgets.filter((w) => w.enabled && widgetSupported(w.kind) && !groupOf(config, w.kind));
  const position = enabled.findIndex((w) => w.kind === widget.kind) + 1;
  const move = (delta: -1 | 1) => {
    const patch = moveAmong(config, widgetKey(widget.kind), delta, isWidget);
    if (patch) update(patch);
  };
  return (
    <div className="widget-detail">
      <div className="widget-detail-preview">
        <Stage kind={widget.kind} size={widget.size} data={data} />
        {RESIZABLE.has(widget.kind) && (
          <Segmented
            label={t.format}
            value={widget.size}
            onChange={(size) => actions.set(widget.kind, { size })}
            options={formatsOf(widget.kind).map((value) => ({ value, label: formatLabel(widget.kind, value, t) }))}
          />
        )}
        <p className="field-hint">{t.info[widget.kind].description}</p>
      </div>
      <div className="widget-detail-options">
        {widget.kind === "media" && (
          <Row label={t.source} description={t.mediaSource[os]}>
            <span className="row-value">{t.automatic}</span>
          </Row>
        )}
        {widget.kind === "weather" && <WeatherOptions config={config} update={update} />}
        {widget.kind === "market" && <MarketOptions config={config} update={update} />}
        {widget.kind === "pomodoro" && <PomodoroOptions config={config} update={update} />}
        {widget.kind === "calendar" && <CalendarOptions />}
        {(widget.kind === "git-status" || widget.kind === "pipeline") && <GitStatusOptions config={config} update={update} />}
        {widget.kind === "ai-usage" && <AiUsageOptions config={config} update={update} />}
        {widget.kind === "ai-agents" && <AgentSessionsOptions config={config} update={update} />}
        {widget.kind === "pokemon" && <PokemonOptions config={config} update={update} />}
        {widget.enabled && group && <Row label={t.position} description={dock.groupInGroup(groupTitle(group, t))} />}
        {widget.enabled && !group && (
          <Row label={t.position} description={common.dragInDock}>
            <span className="stepper">
              {common.positionOf(position, enabled.length)}
              <button className="btn btn-icon" aria-label={common.moveUp} disabled={position <= 1} onClick={() => move(-1)}>
                <ArrowUp size={14} />
              </button>
              <button className="btn btn-icon" aria-label={common.moveDown} disabled={position >= enabled.length} onClick={() => move(1)}>
                <ArrowDown size={14} />
              </button>
            </span>
          </Row>
        )}
      </div>
    </div>
  );
}

function CreateGroupDialog({ config, update, onClose }: Pick<TabProps, "config" | "update"> & { onClose: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  const { widgets: t, dock } = useT();
  const [selected, setSelected] = useState<WidgetKind[]>([]);
  useEffect(() => {
    if (!ref.current?.open) ref.current?.showModal();
  }, []);

  const candidates = config.widgets.filter((w) => w.enabled && widgetSupported(w.kind) && !groupOf(config, w.kind));
  const toggle = (kind: WidgetKind) =>
    setSelected((current) => (current.includes(kind) ? current.filter((item) => item !== kind) : [...current, kind]));
  const create = () => {
    if (selected.length < 2) return;
    update((c) => createGroupFromKinds(c, selected) ?? {});
    onClose();
  };

  return (
    <dialog
      ref={ref}
      className="widget-dialog group-dialog"
      aria-labelledby="group-dialog-title"
      onClose={onClose}
      onClick={(e) => e.target === ref.current && ref.current?.close()}
    >
      <div className="widget-dialog-content">
        <header className="widget-dialog-header">
          <span id="group-dialog-title" className="widget-dialog-name">
            {dock.groupCreateTitle}
          </span>
          <button className="icon-button widget-dialog-close" aria-label={t.close} onClick={() => ref.current?.close()}>
            <X size={16} />
          </button>
        </header>
        <div className="widget-dialog-body group-dialog-body">
          <p className="widget-dialog-description">{dock.groupCreateHint}</p>
          {candidates.length ? (
            <div className="group-dialog-options">
              {candidates.map((w) => (
                <label key={w.kind} className="group-dialog-option">
                  <input type="checkbox" checked={selected.includes(w.kind)} onChange={() => toggle(w.kind)} />
                  <span>{t.info[w.kind].name}</span>
                </label>
              ))}
            </div>
          ) : (
            <p className="table-empty">{dock.groupHint}</p>
          )}
        </div>
        <footer className="widget-dialog-footer">
          <span>{dock.groupPanelCount(selected.length)}</span>
          <button className="btn" onClick={() => ref.current?.close()}>
            {t.close}
          </button>
          <button className="btn btn-primary" disabled={selected.length < 2} onClick={create}>
            {dock.groupCreateConfirm}
          </button>
        </footer>
      </div>
    </dialog>
  );
}

/** Ordem das categorias na aba, com o ícone de cada cabeçalho. */
const GROUPS: { id: Category; icon: LucideIcon; tone: Tone }[] = [
  { id: "nowPlaying", icon: Music, tone: "green" },
  { id: "productivity", icon: Calendar, tone: "orange" },
  { id: "system", icon: Cpu, tone: "gray" },
  { id: "github", icon: GitBranch, tone: "graphite" },
  { id: "fun", icon: Ghost, tone: "red" },
];

export function WidgetsTab({ config, update, openWidget, onWidgetOpen }: TabProps) {
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<"all" | "dock">("all");
  const [open, setOpen] = useState<WidgetKind | null>(openWidget ?? null);
  const root = useRef<HTMLDivElement>(null);
  const [groupOpen, setGroupOpen] = useState(false);
  const { widgets: t, dock, settings } = useT();

  // Pelo atalho da barra lateral a aba já abre no widget pedido.
  useEffect(() => onWidgetOpen?.(open), [open, onWidgetOpen]);
  useEffect(() => {
    if (openWidget) root.current?.querySelector(`[data-kind="${openWidget}"]`)?.scrollIntoView({ block: "start" });
  }, [openWidget]);

  const enabled = (kind: WidgetKind) => config.widgets.some((w) => w.kind === kind && w.enabled);
  const [bluetooth] = useBluetooth(enabled("bluetooth"));
  const data: WidgetData = {
    media: useMedia(),
    github: useGithub(),
    system: useSystemStatus(),
    bluetooth: enabled("bluetooth") ? bluetooth : SAMPLE_BLUETOOTH,
    doNotDisturb: SAMPLE_DO_NOT_DISTURB,
    keyboard: SAMPLE_KEYBOARD,
    weather: useWeather(),
    weatherConfigured: !!config.weatherLocation,
    calendar: useCalendar(),
    ai: useAiUsage(),
    market: useMarket(),
    notes: useNotes(true),
  };

  const actions: WidgetActions = {
    toggle: (kind) =>
      update((c) => {
        const flag = PET_FLAGS[kind];
        const on = c.widgets.some((w) => w.kind === kind && inUse(c, w));
        const extra = flag && on ? { [flag]: false } : {};
        if (on) {
          const widgets = c.widgets.map((w) => (w.kind === kind ? { ...w, enabled: false } : w));
          const group = groupOf(c, kind);
          const remaining = group?.members.filter((member) => member !== kind && c.widgets.some((w) => w.kind === member && w.enabled)).length ?? 0;
          return { ...(group && remaining < 2 ? dissolveGroup(c, group.id) : {}), widgets, ...extra };
        }
        // O recém-ligado entra logo depois do último da dock, como na ordem dela (`resolveOrder`).
        const target = c.widgets.find((w) => w.kind === kind);
        if (!target) return {};
        const rest = c.widgets.filter((w) => w.kind !== kind);
        const end = rest.reduce((last, w, i) => (w.enabled ? i : last), -1) + 1;
        return { widgets: [...rest.slice(0, end), { ...target, enabled: true }, ...rest.slice(end)] };
      }),
    set: (kind, patch) => update((c) => ({ widgets: c.widgets.map((w) => (w.kind === kind ? { ...w, ...patch } : w)) })),
  };

  // Os em uso vêm primeiro; a ordenação é estável, então cada grupo mantém a ordem da dock.
  const supported = config.widgets
    .filter((w) => widgetSupported(w.kind))
    .sort((a, b) => Number(inUse(config, b)) - Number(inUse(config, a)));
  const active = supported.filter((w) => inUse(config, w)).length;
  const groups = activeGroups(config).filter(
    (group) => group.members.filter((kind) => config.widgets.some((w) => w.kind === kind && widgetSupported(w.kind))).length >= 2,
  );
  const q = normalize(query);
  const visible = supported.filter((w) => {
    if (filter === "dock" && !inUse(config, w)) return false;
    if (!q) return true;
    const info = t.info[w.kind];
    return normalize(`${info.name} ${t.groups[WIDGETS[w.kind].group]}`).includes(q);
  });

  return (
    <div className="tab-content" ref={root}>
      <ListToolbar
        label={t.search}
        placeholder={t.searchPlaceholder}
        query={query}
        onQuery={setQuery}
        filterLabel={settings.filter}
        filter={filter}
        onFilter={setFilter}
        filters={[
          { value: "all", label: `${t.filterAll} (${supported.length})` },
          { value: "dock", label: `${t.filterDock} (${active})` },
        ]}
      />
      {!q && (
        <Section
          title={dock.groupSection}
          icon={Group}
          tone="blue"
          aside={
            <button className="btn" onClick={() => setGroupOpen(true)}>
              {dock.groupCreate}
            </button>
          }
        >
          {groups.map((group) => {
            const members = group.members
              .map((kind) => config.widgets.find((w) => w.kind === kind))
              .filter((w): w is WidgetConfig => !!w && w.enabled && widgetSupported(w.kind));
            return (
              <div key={group.id} className="row widget-group-row">
                <div className="row-text">
                  <span className="widget-group-row-name">{groupTitle(group, t)}</span>
                  <span className="widget-group-members">
                    {members.map((w) => (
                      <span key={w.kind} className="widget-group-member">
                        {t.info[w.kind].name}
                        <button
                          className="icon-button"
                          aria-label={dock.groupRemove(t.info[w.kind].name)}
                          onClick={() => update((c) => removeFromGroup(c, group.id, w.kind) ?? {})}
                        >
                          <X size={12} />
                        </button>
                      </span>
                    ))}
                  </span>
                </div>
                <button className="btn" onClick={() => update((c) => dissolveGroup(c, group.id))}>
                  {dock.groupUngroup}
                </button>
              </div>
            );
          })}
          {!groups.length && (
            <div className="section-foot">
              <p className="field-hint">{dock.groupHint}</p>
            </div>
          )}
        </Section>
      )}
      {GROUPS.map(({ id, icon, tone }) => {
        const rows = visible.filter((w) => WIDGETS[w.kind].group === id);
        if (!rows.length) return null;
        return (
          <Section key={id} title={t.groups[id]} icon={icon} tone={tone}>
            <div className="table-head widgets-grid" aria-hidden>
              <span>{t.name}</span>
              <span>{t.formatColumn}</span>
            </div>
            {rows.map((w) => (
              <WidgetRow
                key={w.kind}
                widget={w}
                data={data}
                actions={actions}
                config={config}
                update={update}
                open={open === w.kind}
                onToggleOpen={() => setOpen(open === w.kind ? null : w.kind)}
              />
            ))}
          </Section>
        );
      })}
      {!visible.length && <p className="table-empty">{q ? t.empty(query.trim()) : t.emptyDock}</p>}
      {groupOpen && <CreateGroupDialog config={config} update={update} onClose={() => setGroupOpen(false)} />}
    </div>
  );
}
