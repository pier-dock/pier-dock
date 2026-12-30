import { useState } from "react";
import { ArrowDown, ArrowUp, Layers, MousePointer2, Pencil } from "lucide-react";
import { addEmptyProfile, duplicateProfile, moveProfile, patchForProfile, profileView, removeProfile, renameProfile, switchProfile } from "../../dock/profiles";
import { profileIcon, PROFILE_ICONS } from "../../dock/profileIcons";
import { Row, Section } from "../../ui/Card";
import { Checkbox } from "../../ui/Checkbox";
import { Segmented } from "../../ui/Segmented";
import { AccentPicker } from "../AccentPicker";
import type { TabProps } from "../shared";
import { useT } from "../../i18n";

export function ProfilesTab({ config, update, editProfile }: TabProps) {
  const dict = useT();
  const t = dict.profiles;
  const [selected, setSelected] = useState<string | null>(null);
  const [creating, setCreating] = useState<{ name: string; from: "empty" | "copy" } | null>(null);
  const [confirming, setConfirming] = useState(false);
  const profiles = config.dockProfiles;
  const current = profiles.find((p) => p.id === selected) ?? profiles.find((p) => p.id === config.activeProfile) ?? profiles[0];
  const view = profileView(config, current.id);
  const index = profiles.indexOf(current);
  const allMonitors = config.dockMonitor === "all";

  const create = () => {
    const name = creating?.name.trim();
    if (!creating || !name) return;
    const made = creating.from === "copy" ? duplicateProfile(config, current.id, name) : addEmptyProfile(config, name);
    if (!made) return;
    update(made.patch);
    setSelected(made.id);
    setCreating(null);
  };

  return (
    <>
      <Section
        title={t.list}
        icon={Layers}
        tone="violet"
        aside={
          !creating && (
            <button className="btn" onClick={() => setCreating({ name: "", from: "empty" })}>
              {t.new}
            </button>
          )
        }
      >
        <div className="table-head profiles-grid" aria-hidden>
          <span>{t.name}</span>
          <span>{dict.settings.tabs.apps}</span>
          <span>{t.widgets}</span>
        </div>
        {profiles.map((p) => {
          const content = profileView(config, p.id);
          const Icon = profileIcon(p.icon);
          return (
            <button
              key={p.id}
              className="table-row profiles-grid"
              aria-current={p.id === current.id}
              onClick={() => {
                setSelected(p.id);
                setConfirming(false);
              }}
            >
              <span className="table-name">
                <span className="icon-tile" style={{ background: `var(--${content.accent})` }} aria-hidden>
                  <Icon size={14} strokeWidth={2.2} />
                </span>
                <span className="table-text">{p.name}</span>
              </span>
              <span className="table-value">{content.pinnedApps.length}</span>
              <span className="table-value">{content.widgets.filter((w) => w.enabled).length}</span>
              <span className="table-value">{p.id === config.activeProfile && t.active}</span>
            </button>
          );
        })}
        {creating && (
          <form
            className="profile-new"
            onSubmit={(e) => {
              e.preventDefault();
              create();
            }}
          >
            <input
              className="text-input"
              autoFocus
              aria-label={t.name}
              placeholder={t.namePlaceholder}
              value={creating.name}
              onChange={(e) => setCreating({ ...creating, name: e.target.value })}
            />
            <Segmented
              label={t.startFrom}
              value={creating.from}
              onChange={(from) => setCreating({ ...creating, from })}
              options={[
                { value: "empty", label: t.empty },
                { value: "copy", label: t.copyOf(current.name) },
              ]}
            />
            <button type="button" className="btn" onClick={() => setCreating(null)}>{t.cancel}</button>
            <button type="submit" className="btn btn-primary" disabled={!creating.name.trim()}>{t.create}</button>
          </form>
        )}
      </Section>

      <Section
        title={t.edit}
        icon={Pencil}
        tone="gray"
        aside={
          current.id !== config.activeProfile && (
            <button className="btn" onClick={() => update(switchProfile(config, current.id))}>{t.use}</button>
          )
        }
      >
        <Row label={<label htmlFor="profile-name">{t.name}</label>}>
          <input id="profile-name" className="text-input profile-name" value={current.name} onChange={(e) => update(renameProfile(config, current.id, { name: e.target.value }))} />
        </Row>
        <Row label={t.icon}>
          <div className="profile-icons" role="radiogroup" aria-label={t.icon}>
            {Object.entries(PROFILE_ICONS).map(([name, Icon]) => {
              const label = t.icons[name as keyof typeof t.icons];
              return (
                <button key={name} role="radio" aria-checked={current.icon === name} aria-label={label} title={label} onClick={() => update(renameProfile(config, current.id, { icon: name }))}>
                  <Icon size={16} aria-hidden />
                </button>
              );
            })}
          </div>
        </Row>
        <Row label={t.accent}>
          <AccentPicker label={t.accent} value={view.accent} onChange={(accent) => update(patchForProfile(config, current.id, { accent }))} />
        </Row>
        <Row label={t.content}>
          <button className="btn" onClick={() => editProfile?.(current.id, "apps")}>{t.editApps}</button>
          <button className="btn" onClick={() => editProfile?.(current.id, "widgets")}>{t.editWidgets}</button>
        </Row>
        <Row label={t.positionHint}>
          <span className="stepper">
            {dict.common.positionOf(index + 1, profiles.length)}
            <button className="btn btn-icon" aria-label={dict.common.moveUp} disabled={index === 0} onClick={() => update(moveProfile(config, current.id, -1) ?? {})}>
              <ArrowUp size={14} />
            </button>
            <button className="btn btn-icon" aria-label={dict.common.moveDown} disabled={index === profiles.length - 1} onClick={() => update(moveProfile(config, current.id, 1) ?? {})}>
              <ArrowDown size={14} />
            </button>
          </span>
        </Row>
        {confirming ? (
          <Row label={<span role="alert">{t.confirmDelete(current.name)}</span>}>
            <button className="btn" onClick={() => setConfirming(false)}>{t.cancel}</button>
            <button
              className="btn btn-danger"
              onClick={() => {
                update(removeProfile(config, current.id) ?? {});
                setSelected(null);
                setConfirming(false);
              }}
            >
              {t.delete}
            </button>
          </Row>
        ) : (
          <Row label={t.profile}>
            <button
              className="btn"
              onClick={() => {
                const made = duplicateProfile(config, current.id, t.copyName(current.name));
                if (!made) return;
                update(made.patch);
                setSelected(made.id);
              }}
            >
              {t.duplicate}
            </button>
            {profiles.length > 1 && (
              <button className="btn btn-danger" onClick={() => setConfirming(true)}>
                {t.delete}
              </button>
            )}
          </Row>
        )}
      </Section>

      <Section title={t.behavior} icon={MousePointer2} tone="blue">
        <Row label={t.scroll}>
          <Checkbox checked={config.profileScroll} label={t.scroll} onChange={(profileScroll) => update({ profileScroll })} />
        </Row>
        <Row label={t.invert}>
          <Checkbox checked={config.profileScrollInvert} label={t.invert} disabled={!config.profileScroll} onChange={(profileScrollInvert) => update({ profileScrollInvert })} />
        </Row>
        <Row label={t.perMonitor} description={allMonitors ? t.perMonitorHint : t.perMonitorOff}>
          <Checkbox checked={config.profilePerMonitor && allMonitors} label={t.perMonitor} disabled={!allMonitors} onChange={(profilePerMonitor) => update({ profilePerMonitor })} />
        </Row>
      </Section>
    </>
  );
}
