import { normalize } from "../../popovers/launcherSearch";
import { useEffect, useRef, useState } from "react";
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
  GitCommitHorizontal,
  GitPullRequest,
  Group,
  Inbox,
  Keyboard,
  LayoutGrid,
  Monitor,
  Music,
  Plug,
  Search,
  SlidersHorizontal,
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
import { IconTile, Row, Section } from "../../ui/Card";
import { Checkbox } from "../../ui/Checkbox";
import { Segmented } from "../../ui/Segmented";
import type { TabProps } from "../shared";
import { useT, type Dict } from "../../i18n";

type Category = keyof Dict["widgets"]["groups"];

const groupOf = (config: Config, kind: WidgetKind) => (config.widgetGroups ?? []).find((group) => group.members.includes(kind));

const groupTitle = (group: WidgetGroup, t: Dict["widgets"]) => group.members.filter(widgetSupported).map((kind) => t.info[kind].name).join(", ");

/** Categoria e ícone de cada widget; nome e textos vêm do dicionário. */
const WIDGETS: Record<WidgetKind, { group: Category; icon: LucideIcon }> = {
  media: { group: "nowPlaying", icon: Music },
  "github-mine": { group: "github", icon: GitPullRequest },
  "github-review": { group: "github", icon: Eye },
  "github-commits": { group: "github", icon: GitCommitHorizontal },
  "github-contrib": { group: "github", icon: LayoutGrid },
  tray: { group: "system", icon: Inbox },
  network: { group: "system", icon: Wifi },
  volume: { group: "system", icon: Volume2 },
  bluetooth: { group: "system", icon: Bluetooth },
  battery: { group: "system", icon: BatteryMedium },
  clock: { group: "system", icon: Clock },
  "show-desktop": { group: "system", icon: Monitor },
  "do-not-disturb": { group: "system", icon: BellOff },
  "keyboard-layout": { group: "system", icon: Keyboard },
  weather: { group: "productivity", icon: CloudSun },
  pomodoro: { group: "productivity", icon: Timer },
  "system-usage": { group: "system", icon: Cpu },
  calendar: { group: "productivity", icon: Calendar },
  market: { group: "productivity", icon: TrendingUp },
  notes: { group: "productivity", icon: StickyNote },
  "ai-usage": { group: "productivity", icon: Sparkles },
  "ai-agents": { group: "productivity", icon: Bot },
  pokemon: { group: "fun", icon: Ghost },
  notifications: { group: "system", icon: Bell },
  "git-status": { group: "productivity", icon: FolderGit2 },
  "local-ports": { group: "productivity", icon: Plug },
  pipeline: { group: "github", icon: Workflow },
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
    <div className="widget-stage" aria-hidden ref={(el) => el && (el.inert = true)}>
      {available(kind, data) ? (
        <FitScale>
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

interface WidgetProps extends Pick<TabProps, "config" | "update"> {
  widget: WidgetConfig;
  data: WidgetData;
  actions: WidgetActions;
}

/** Card da grade: a prévia do widget, o que ele faz e se está na dock. O resto fica no modal. */
function WidgetCard({ widget, data, actions, config, onConfigure }: Omit<WidgetProps, "update"> & { onConfigure: () => void }) {
  const t = useT().widgets;
  const info = t.info[widget.kind];
  const { icon, group } = WIDGETS[widget.kind];
  const on = inUse(config, widget);
  return (
    <article className="widget-card" data-kind={widget.kind} data-on={on || undefined} aria-label={info.name}>
      <Stage kind={widget.kind} size={widget.size} data={data} />
      <header className="widget-card-head">
        <IconTile icon={icon} />
        <h2>{info.name}</h2>
        <span className="widget-card-category">{t.groups[group]}</span>
      </header>
      <p className="widget-card-summary">{info.summary}</p>
      <footer className="widget-card-foot">
        <label className="widget-card-state" data-guide={on ? undefined : "widget-add"}>
          <Checkbox checked={on} label={t.show(info.name)} onChange={() => actions.toggle(widget.kind)} />
          {on ? t.filterDock : t.add}
        </label>
        <button className="btn btn-icon" aria-label={t.configure(info.name)} onClick={onConfigure}>
          <SlidersHorizontal size={15} />
        </button>
      </footer>
    </article>
  );
}

function WidgetDialog({ widget, data, actions, config, update, onClose }: WidgetProps & { onClose: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  const { widgets: t, common, dock } = useT();
  useEffect(() => {
    if (!ref.current?.open) ref.current?.showModal();
  }, []);
  const close = () => ref.current?.close();
  const info = t.info[widget.kind];
  const { icon, group: category } = WIDGETS[widget.kind];
  const group = groupOf(config, widget.kind);
  const enabled = config.widgets.filter((w) => w.enabled && widgetSupported(w.kind) && !groupOf(config, w.kind));
  const position = enabled.findIndex((w) => w.kind === widget.kind) + 1;
  const move = (delta: -1 | 1) => {
    const patch = moveAmong(config, widgetKey(widget.kind), delta, isWidget);
    if (patch) update(patch);
  };
  return (
    <dialog
      ref={ref}
      className="widget-dialog widget-options-dialog"
      data-kind={widget.kind}
      aria-labelledby="widget-dialog-title"
      onClose={onClose}
      onClick={(e) => e.target === ref.current && close()}
    >
      <div className="widget-dialog-content">
        <header className="widget-dialog-header">
          <IconTile icon={icon} />
          <span id="widget-dialog-title" className="widget-dialog-name">
            {info.name}
          </span>
          <span className="widget-card-category">{t.groups[category]}</span>
          <button className="icon-button widget-dialog-close" aria-label={t.close} onClick={close}>
            <X size={16} />
          </button>
        </header>
        <div className="widget-dialog-body">
          <Stage kind={widget.kind} size={widget.size} data={data} />
          <p className="field-hint">{info.description}</p>
          {RESIZABLE.has(widget.kind) && (
            <Row label={t.format}>
              <Segmented
                label={t.format}
                value={widget.size}
                onChange={(size) => actions.set(widget.kind, { size })}
                options={formatsOf(widget.kind).map((value) => ({ value, label: formatLabel(widget.kind, value, t) }))}
              />
            </Row>
          )}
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
        <footer className="widget-dialog-footer">
          <label className="widget-card-state">
            <Checkbox checked={inUse(config, widget)} label={t.showInDock} onChange={() => actions.toggle(widget.kind)} />
            {t.showInDock}
          </label>
          <button className="btn btn-primary" onClick={close}>
            {t.done}
          </button>
        </footer>
      </div>
    </dialog>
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

/** Ordem das categorias no filtro. */
const CATEGORIES: Category[] = ["nowPlaying", "productivity", "system", "github", "fun"];

type Status = "all" | "dock" | "off";

/** Quantos widgets estão em uso, ao lado do título da aba. */
export function WidgetCount({ config }: Pick<TabProps, "config">) {
  const t = useT().widgets;
  return <span className="widget-count">{t.inDockCount(config.widgets.filter((w) => widgetSupported(w.kind) && inUse(config, w)).length)}</span>;
}

export function WidgetsTab({ config, update }: TabProps) {
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState<Category | "all">("all");
  const [status, setStatus] = useState<Status>("all");
  const [open, setOpen] = useState<WidgetKind | null>(null);
  const [groupOpen, setGroupOpen] = useState(false);
  const { widgets: t, dock, settings } = useT();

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

  // Os em uso vêm primeiro; a ordenação é estável, então cada grupo mantém a ordem da dock. Vale a
  // ordem de quando a aba abriu: reordenar a cada clique tiraria o próximo cartão de baixo do mouse.
  const [order] = useState(() => [...config.widgets].sort((a, b) => Number(inUse(config, b)) - Number(inUse(config, a))).map((w) => w.kind));
  const supported = config.widgets.filter((w) => widgetSupported(w.kind)).sort((a, b) => order.indexOf(a.kind) - order.indexOf(b.kind));
  const groups = activeGroups(config).filter(
    (group) => group.members.filter((kind) => config.widgets.some((w) => w.kind === kind && widgetSupported(w.kind))).length >= 2,
  );
  const q = normalize(query);
  const matching = supported.filter((w) => {
    if (status !== "all" && inUse(config, w) !== (status === "dock")) return false;
    if (!q) return true;
    const info = t.info[w.kind];
    return normalize(`${info.name} ${t.groups[WIDGETS[w.kind].group]} ${info.summary}`).includes(q);
  });
  const inCategory = (id: Category | "all") => matching.filter((w) => id === "all" || WIDGETS[w.kind].group === id);
  const visible = inCategory(category);
  const opened = supported.find((w) => w.kind === open);

  return (
    <div className="tab-content">
      <div className="list-toolbar">
        <label className="list-search">
          <Search size={16} aria-hidden />
          <span className="visually-hidden">{t.search}</span>
          <input placeholder={t.searchPlaceholder} value={query} onChange={(e) => setQuery(e.target.value)} />
        </label>
        <button className="btn list-action" onClick={() => setGroupOpen(true)}>
          <Group size={15} aria-hidden />
          {dock.groupCreate}
        </button>
      </div>
      <div className="widget-filters">
        <div className="widget-categories" role="group" aria-label={settings.filter}>
          {(["all", ...CATEGORIES] as const).map((id) => (
            <button key={id} className="widget-category" aria-pressed={category === id} onClick={() => setCategory(id)}>
              {id === "all" ? t.filterAll : t.groups[id]}
              <span>{inCategory(id).length}</span>
            </button>
          ))}
        </div>
        <Segmented
          label={t.status}
          value={status}
          onChange={setStatus}
          options={[
            { value: "all", label: t.filterAll },
            { value: "dock", label: t.filterDock },
            { value: "off", label: t.filterOff },
          ]}
        />
      </div>
      {!q && groups.length > 0 && (
        <Section title={dock.groupSection} icon={Group}>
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
        </Section>
      )}
      <div className="widget-cards">
        {visible.map((w) => (
          <WidgetCard key={w.kind} widget={w} data={data} actions={actions} config={config} onConfigure={() => setOpen(w.kind)} />
        ))}
      </div>
      {!visible.length && <p className="table-empty">{q ? t.empty(query.trim()) : t.emptyFilter}</p>}
      {opened && <WidgetDialog key={opened.kind} widget={opened} data={data} actions={actions} config={config} update={update} onClose={() => setOpen(null)} />}
      {groupOpen && <CreateGroupDialog config={config} update={update} onClose={() => setGroupOpen(false)} />}
    </div>
  );
}
