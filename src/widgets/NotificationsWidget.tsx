import { Bell } from "lucide-react";
import { useNotifications } from "../hooks/useNotifications";
import { useT } from "../i18n";
import { Tile } from "./Tile";

/** Sino com a contagem de não lidas; clique abre a central (painel `notifications`). */
export function NotificationsWidget({ wide }: { wide: boolean }) {
  const center = useNotifications();
  const t = useT().notifications;
  const unread = center?.unread ?? 0;
  const latest = center?.groups[0]?.items[0] ?? null;
  const label = unread > 0 ? `${t.title} (${unread})` : t.title;

  return (
    <Tile kind="notifications" label={label} className={`notif-tile ${wide ? "wide" : "small"}`}>
      <span className="notif-bell" aria-hidden>
        <Bell size={wide ? 18 : 19} strokeWidth={1.8} />
      </span>
      {wide && (
        <span className="notif-tile-text">
          <span className="notif-tile-title">{latest ? latest.title : t.empty}</span>
          <span className="notif-tile-sub">{latest ? latest.app : t.emptySub}</span>
        </span>
      )}
      {unread > 0 && <span className="tile-badge notif-badge">{unread > 99 ? "99+" : unread}</span>}
    </Tile>
  );
}
