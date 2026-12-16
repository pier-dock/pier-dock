import { Server } from "lucide-react";
import { useT } from "../i18n";
import { useLocalPorts } from "../hooks/useLocalPorts";
import type { LocalPort } from "../lib/ipc";
import { Tile } from "./Tile";

const COMMON = [3000, 5173, 4200, 4321, 8080, 8000, 3001, 5174];

function featured(ports: LocalPort[]) {
  for (const port of COMMON) {
    const found = ports.find((p) => p.port === port);
    if (found) return found;
  }
  return ports.find((p) => p.pid !== null) ?? ports[0];
}

export function LocalPortsWidget({ wide }: { wide: boolean }) {
  const [ports] = useLocalPorts();
  const t = useT().ports;

  if (!ports?.length) {
    return (
      <Tile kind="local-ports" label={t.tileEmpty} className={`ports-tile idle ${wide ? "wide" : "small"}`}>
        <Server size={wide ? 22 : 18} strokeWidth={1.8} aria-hidden />
        {wide && <span className="ports-idle-text">{t.tileEmpty}</span>}
      </Tile>
    );
  }

  const main = featured(ports);
  return (
    <Tile kind="local-ports" label={t.tileLabel(ports.length)} className={`ports-tile ${wide ? "wide" : "small"}`}>
      {wide ? (
        <>
          <Server size={20} strokeWidth={1.8} aria-hidden />
          <span className="ports-body">
            <span className="ports-main">:{main.port}</span>
            <span className="ports-sub">
              {main.name || t.unknown}
              {ports.length > 1 && ` +${ports.length - 1}`}
            </span>
          </span>
        </>
      ) : (
        <>
          <Server size={17} strokeWidth={1.8} aria-hidden />
          <span className="ports-count">{ports.length}</span>
        </>
      )}
    </Tile>
  );
}
