import { MousePointer2, Palette, PanelBottom } from "lucide-react";
import type { AppEntry, Config } from "../../lib/ipc";
import { labels } from "../../lib/platform";
import { shortDate, percentText } from "../../lib/format";
import { useAppIcon } from "../../hooks/useIcon";
import { normalizePack, type IconPack } from "../../lib/iconPack";
import { useNow } from "../../hooks/useSystem";
import { iconKeyForEntry } from "../../dock/apps";
import { isVertical } from "../../dock/layout";
import { Row, Section } from "../../ui/Card";
import { Checkbox } from "../../ui/Checkbox";
import { Segmented } from "../../ui/Segmented";
import { AccentPicker } from "../AccentPicker";
import type { TabProps } from "../shared";
import { locale, useT } from "../../i18n";

/** Magnificação quando o usuário liga "ampliar" sem ter escolhido um valor. */
const DEFAULT_MAGNIFICATION = 1.6;

function SliderRow({
  id,
  label,
  value,
  display,
  min,
  max,
  step,
  onChange,
}: {
  id: string;
  label: string;
  value: number;
  display: string;
  min: number;
  max: number;
  step: number;
  onChange: (value: number) => void;
}) {
  return (
    <Row label={<label htmlFor={id}>{label}</label>}>
      <input id={id} type="range" min={min} max={max} step={step} value={value} onChange={(e) => onChange(Number(e.target.value))} />
      <span className="slider-value">{display}</span>
    </Row>
  );
}

function PreviewIcon({ entry, size, active, scale }: { entry: AppEntry; size: number; active: boolean; scale: number }) {
  const src = useAppIcon(entry, iconKeyForEntry(entry));
  return (
    <span className="preview-app" style={scale > 1 ? { transform: `scale(${scale})` } : undefined}>
      {src ? <img src={src} alt="" style={{ width: size, height: size }} /> : <span className="preview-fallback" style={{ width: size, height: size }} />}
      <span className={`indicator on ${active ? "active" : ""}`} />
    </span>
  );
}

/** A dock em miniatura sobre o sol de pontos do site, com o material, a opacidade e o destaque atuais. */
function LivePreview({ config }: { config: Config }) {
  const t = useT().appearance;
  const now = useNow(30_000);
  // O palco é baixo: mostra só um terço da ampliação para o ícone não sair do quadro.
  const magnified = 1 + (config.magnification - 1) / 3;
  // Numa barra em pé cabem menos ícones antes de a prévia passar do espaço da tela (e o relógio sai).
  const vertical = isVertical(config.dockPosition);
  const apps = config.pinnedApps.slice(0, vertical ? 2 : 5);
  return (
    <div className={`preview-stage wide ${vertical ? "vertical" : ""}`} data-pos={config.dockPosition} aria-hidden>
      <span className="preview-label">{t.preview}</span>
      <div className="preview-bar dock-like" data-glass>
        {apps.map((app, i) => (
          <PreviewIcon
            key={app.id}
            entry={app}
            size={config.iconSize}
            active={i === Math.min(apps.length - 1, 3)}
            scale={i === 1 ? magnified : 1}
          />
        ))}
        <span className="divider" />
        <span className="preview-clock">
          <span className="clock-time">{now.toLocaleTimeString(locale(), { hour: "2-digit", minute: "2-digit" })}</span>
          <span className="clock-date">{shortDate(now)}</span>
        </span>
      </div>
    </div>
  );
}

function PackSample({ entry, pack }: { entry: AppEntry; pack: IconPack }) {
  const src = useAppIcon(entry, iconKeyForEntry(entry), true, pack);
  return src ? <img src={src} alt="" /> : <span className="preview-fallback" />;
}

/** Cada pacote mostrado nos primeiros apps da própria dock. */
function IconPackPicker({ apps, value, onChange }: { apps: AppEntry[]; value: IconPack; onChange: (pack: IconPack) => void }) {
  const t = useT().appearance;
  const packs: [IconPack, string][] = [
    ["system", t.iconPackSystem],
    ["original", t.iconPackOriginal],
    ["mono-dark", t.iconPackMonoDark],
    ["mono-white", t.iconPackMonoWhite],
    ["gruvbox-dark", t.iconPackGruvboxDark],
    ["gruvbox-light", t.iconPackGruvboxLight],
  ];
  return (
    <span className="pack-picker" role="radiogroup" aria-label={t.iconPack}>
      {packs.map(([pack, label]) => (
        <button key={pack} role="radio" aria-checked={pack === value} onClick={() => onChange(pack)}>
          <span className="pack-samples">
            {apps.slice(0, 4).map((app) => (
              <PackSample key={app.id} entry={app} pack={pack} />
            ))}
          </span>
          {label}
        </button>
      ))}
    </span>
  );
}

/** O visual de uma instalação nova; repete os padrões do Rust (`Config::default` em `config.rs`). */
const DEFAULTS = {
  material: "glass",
  iconPack: "system",
  reducedEffects: false,
  glassOpacity: 0.4,
  accent: "coral",
  iconSize: 40,
  magnification: DEFAULT_MAGNIFICATION,
  showRunningUnpinned: true,
  autoHide: "smart",
  dockWidth: "fit",
  dockHeight: null,
  dockPosition: "bottom",
} satisfies Partial<Config>;

export function RestoreAppearance({ config, update }: Pick<TabProps, "config" | "update">) {
  const t = useT().appearance;
  const changed = Object.entries(DEFAULTS).some(([key, value]) => config[key as keyof typeof DEFAULTS] !== value);
  return (
    <button className="btn-text" disabled={!changed} onClick={() => update(DEFAULTS)}>
      {t.restore}
    </button>
  );
}

export function AppearanceTab({ config, update, platform }: TabProps) {
  const glassAvailable = platform?.glass !== false;
  const glass = config.material === "glass" && glassAvailable;
  const magnify = config.magnification > 1;
  const customHeight = config.dockHeight != null;
  const t = useT().appearance;

  return (
    <>
      <LivePreview config={config} />
      <Section title={t.style} icon={Palette}>
        <Row label={t.iconPack}>
          <IconPackPicker apps={config.pinnedApps} value={normalizePack(config.iconPack)} onChange={(iconPack) => update({ iconPack })} />
        </Row>
        <Row label={t.material} description={glassAvailable ? undefined : t.noGlass}>
          <Segmented
            label={t.material}
            value={glass ? "glass" : "solid"}
            onChange={(material) => update({ material })}
            options={glassAvailable ? [{ value: "glass", label: t.glass }, { value: "solid", label: t.solid }] : [{ value: "solid", label: t.solid }]}
          />
        </Row>
        {glass && !config.reducedEffects && (
          <SliderRow
            id="opacity"
            label={t.opacity}
            value={Math.round(config.glassOpacity * 100)}
            display={percentText(Math.round(config.glassOpacity * 100))}
            min={15}
            max={90}
            step={5}
            onChange={(v) => update({ glassOpacity: v / 100 })}
          />
        )}
        <Row label={t.reducedEffects}>
          <Checkbox label={t.reducedEffects} checked={config.reducedEffects} onChange={(reducedEffects) => update({ reducedEffects })} />
        </Row>
        <Row label={t.accent}>
          <AccentPicker label={t.accent} value={config.accent} onChange={(accent) => update({ accent })} />
        </Row>
      </Section>

      <Section title={t.dock} icon={PanelBottom}>
        <SliderRow id="icon-size" label={t.iconSize} value={config.iconSize} display={`${config.iconSize} px`} min={32} max={72} step={2} onChange={(iconSize) => update({ iconSize })} />
        <Row label={t.dockPosition} guide="dock-position">
          <Segmented
            label={t.dockPosition}
            value={config.dockPosition}
            onChange={(dockPosition) => update({ dockPosition })}
            options={[
              { value: "bottom", label: t.dockPositionBottom },
              { value: "top", label: t.dockPositionTop },
              { value: "left", label: t.dockPositionLeft },
              { value: "right", label: t.dockPositionRight },
            ]}
          />
        </Row>
        <Row label={t.dockWidth}>
          <Segmented
            label={t.dockWidth}
            value={config.dockWidth}
            onChange={(dockWidth) => update({ dockWidth })}
            options={[
              { value: "fit", label: t.dockWidthFit },
              { value: "full", label: t.dockWidthFull },
            ]}
          />
        </Row>
        <Row label={t.panelHeight}>
          <Segmented
            label={t.panelHeight}
            value={customHeight ? "custom" : "auto"}
            onChange={(mode) => update({ dockHeight: mode === "custom" ? config.iconSize + 32 : null })}
            options={[
              { value: "auto", label: t.panelAuto },
              { value: "custom", label: t.panelCustom },
            ]}
          />
        </Row>
        {customHeight && (
          <SliderRow
            id="dock-height"
            label={t.panelHeight}
            value={config.dockHeight!}
            display={`${config.dockHeight} px`}
            min={config.iconSize + 16}
            max={160}
            step={2}
            onChange={(dockHeight) => update({ dockHeight })}
          />
        )}
      </Section>

      <Section title={t.behavior} icon={MousePointer2}>
        <Row label={t.autoHide} description={config.autoHide === "never" ? labels().autoHideNever : undefined}>
          <Segmented
            label={t.autoHide}
            value={config.autoHide}
            onChange={(autoHide) => update({ autoHide })}
            options={[
              { value: "smart", label: t.autoHideSmart },
              { value: "always", label: t.autoHideAlways },
              { value: "never", label: t.autoHideNever },
            ]}
          />
        </Row>
        <Row label={t.magnify}>
          <Checkbox label={t.magnify} checked={magnify} onChange={(on) => update({ magnification: on ? DEFAULT_MAGNIFICATION : 1 })} />
        </Row>
        {magnify && (
          <SliderRow
            id="magnification"
            label={t.magnification}
            value={config.magnification}
            display={`${config.magnification.toFixed(1)}×`}
            min={1.1}
            max={2.2}
            step={0.1}
            onChange={(magnification) => update({ magnification })}
          />
        )}
        <Row label={t.showRunning}>
          <Checkbox label={t.showRunning} checked={config.showRunningUnpinned} onChange={(showRunningUnpinned) => update({ showRunningUnpinned })} />
        </Row>
      </Section>
    </>
  );
}
