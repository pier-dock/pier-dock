import { useEffect, useMemo, useState } from "react";
import { BellOff, BellRing, Check, CheckCheck, ListChecks, Lock, Settings2, Trash2, X } from "lucide-react";
import { ipc, type CenterItem } from "../lib/ipc";
import { useNotifications } from "../hooks/useNotifications";
import { useIcon } from "../hooks/useIcon";
import { labels, os } from "../lib/platform";
import { ActionFooter } from "../ui/ActionFooter";
import { locale, useT, type Dict } from "../i18n";

type TNotif = Dict["notifications"];

function age(received: number, t: TNotif): string {
  const mins = Math.max(0, Math.round((Date.now() / 1000 - received) / 60));
  if (mins < 1) return t.justNow;
  if (mins < 60) return t.minutesAgo(mins);
  const hours = Math.floor(mins / 60);
  if (hours < 24) return t.hoursAgo(hours);
  return new Date(received * 1000).toLocaleDateString(locale());
}

function AppAvatar({ app, icon }: { app: string; icon: string }) {
  const resolved = useIcon(icon || app);
  if (resolved) return <img src={resolved} alt="" aria-hidden />;
  return (
    <span className="avatar-fallback notif-avatar" aria-hidden>
      {(app.charAt(0) || "?").toUpperCase()}
    </span>
  );
}

/** Uma linha por notificação, como na lista do GNOME: avatar, app, título, corpo e ações. */
function NotificationRow({
  item,
  selected,
  onSelect,
}: {
  item: CenterItem & { muted: boolean };
  selected: boolean;
  onSelect: () => void;
}) {
  const t = useT().notifications;
  const toggleMute = () => ipc.notificationMute(item.app, !item.muted).catch(() => {});
  // No Windows o ícone é o próprio app no AppsFolder: o clique o abre. O checkbox seleciona.
  const target = item.icon.startsWith("shell:AppsFolder\\") ? item.icon : null;
  const open = () => ipc.launchApp(target!).catch(onSelect);

  return (
    <li className={`notif-item ${selected ? "selected" : ""}`}>
      <button
        className="notif-check"
        role="checkbox"
        aria-checked={selected}
        aria-label={item.title || item.app}
        onClick={onSelect}
      >
        {selected && <Check size={12} strokeWidth={3} aria-hidden />}
      </button>
      <button className="notif-item-main" onClick={target ? open : onSelect} aria-pressed={target ? undefined : selected}>
        <span className="notif-avatar" aria-hidden>
          <AppAvatar app={item.app} icon={item.icon} />
        </span>
        <span className="notif-item-text">
          <span className="notif-app-line">
            <span className="notif-app">{item.app}</span>
            <span className="notif-time">{age(item.received, t)}</span>
          </span>
          <span className="notif-title">{item.title}</span>
          {item.body && <span className="notif-sub">{item.body}</span>}
        </span>
      </button>
      <span className="notif-actions">
        {os === "macos" ? (
          <button
            className="icon-button"
            onClick={() => ipc.notificationAppSettings(item.appId).catch(() => {})}
            aria-label={t.appSettings(item.app)}
          >
            <Settings2 size={14} />
          </button>
        ) : (
          <button
            className="icon-button"
            onClick={toggleMute}
            aria-label={item.muted ? t.unmuteApp(item.app) : t.muteApp(item.app)}
            aria-pressed={item.muted}
          >
            {item.muted ? <BellRing size={14} /> : <BellOff size={14} />}
          </button>
        )}
        <button className="icon-button" onClick={() => ipc.notificationDismiss(item.id).catch(() => {})} aria-label={t.dismiss}>
          <X size={15} />
        </button>
      </span>
    </li>
  );
}

export function NotificationsPanel() {
  const t = useT().notifications;
  const center = useNotifications();
  const [selected, setSelected] = useState<Set<number>>(new Set());

  const rows = useMemo(
    () =>
      (center?.groups ?? [])
        .flatMap((g) => g.items.map((item) => ({ ...item, muted: g.muted })))
        .sort((a, b) => b.received - a.received),
    [center],
  );

  // Descarta da seleção o que sumiu do centro (dispensado aqui ou em outro lugar).
  useEffect(() => {
    setSelected((prev) => {
      const next = new Set([...prev].filter((id) => rows.some((r) => r.id === id)));
      return next.size === prev.size ? prev : next;
    });
  }, [rows]);

  const allSelected = rows.length > 0 && selected.size === rows.length;

  const toggle = (id: number) =>
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });

  const toggleAll = () => setSelected(allSelected ? new Set() : new Set(rows.map((r) => r.id)));

  const clear = () => {
    ipc.notificationClear().catch(() => {});
    setSelected(new Set());
  };

  const dismissSelected = () => {
    ipc.notificationDismissMany([...selected]).catch(() => {});
    setSelected(new Set());
  };

  const muteSelected = async () => {
    const apps = new Set(rows.filter((r) => selected.has(r.id) && !r.muted).map((r) => r.app));
    // Serial para não disputar o arquivo de estado do backend.
    for (const app of apps) await ipc.notificationMute(app, true).catch(() => {});
    setSelected(new Set());
  };

  const muted = center?.muted ?? [];
  const unread = center?.unread ?? 0;

  return (
    <>
      <div className="popover-header">
        <span className="notif-heading">
          <span className="popover-heading">{t.title}</span>
          {unread > 0 && <span className="popover-meta">{unread}</span>}
        </span>
        <span className="notif-header-actions">
          {rows.length > 0 && (
            <button
              className="icon-button"
              onClick={toggleAll}
              aria-label={allSelected ? t.clearSelection : t.selectAll}
              aria-pressed={allSelected}
            >
              <ListChecks size={16} />
            </button>
          )}
          <button className="icon-button" onClick={clear} aria-label={t.clearAll} disabled={rows.length === 0}>
            <Trash2 size={16} />
          </button>
        </span>
      </div>
      <div className="popover-body">
        {muted.length > 0 && (
          <div className="notif-muted">
            <span className="notif-muted-label">
              <BellOff size={12} aria-hidden />
              {t.mutedApps}
            </span>
            {muted.map((app) => (
              <button key={app} className="notif-chip" onClick={() => ipc.notificationMute(app, false).catch(() => {})}>
                <BellRing size={11} aria-hidden />
                {app}
              </button>
            ))}
          </div>
        )}
        {!center ? null : center.needsAccess ? (
          <div className="popover-empty">
            <span className="empty-icon">
              <Lock size={22} strokeWidth={1.8} />
            </span>
            <span className="empty-title">{os === "windows" ? t.needsAccessWindows : t.needsAccess}</span>
            <span className="empty-sub">{os === "windows" ? t.needsAccessSubWindows : t.needsAccessSub}</span>
            {os === "macos" && (
              <button className="btn notif-empty-action" onClick={() => ipc.permissionAction("full-disk-access").catch(() => {})}>
                {labels().openSettings}
              </button>
            )}
          </div>
        ) : rows.length === 0 ? (
          <div className="popover-empty">
            <span className="empty-icon">
              <CheckCheck size={22} strokeWidth={1.8} />
            </span>
            <span className="empty-title">{t.empty}</span>
            <span className="empty-sub">{t.emptySub}</span>
          </div>
        ) : (
          <ul className="list notif-list">
            {rows.map((item) => (
              <NotificationRow
                key={item.id}
                item={item}
                selected={selected.has(item.id)}
                onSelect={() => toggle(item.id)}
              />
            ))}
          </ul>
        )}
      </div>
      {selected.size > 0 && (
        <ActionFooter
          context={t.selected(selected.size)}
          actions={[
            { label: t.dismissSelected, onClick: dismissSelected },
            ...(os === "macos" ? [] : [{ label: t.muteApps, onClick: muteSelected }]),
            { label: t.clearSelection, onClick: () => setSelected(new Set()) },
          ]}
        />
      )}
    </>
  );
}
