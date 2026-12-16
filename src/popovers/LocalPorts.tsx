import { useState } from "react";
import { ExternalLink, Server, X } from "lucide-react";
import { ipc, type LocalPort } from "../lib/ipc";
import { useLocalPorts } from "../hooks/useLocalPorts";
import { useT } from "../i18n";

type Step = "idle" | "confirm" | "stopping" | "alive";

function PortRow({ entry, onChanged }: { entry: LocalPort; onChanged: () => void }) {
  const [step, setStep] = useState<Step>("idle");
  const [error, setError] = useState<string | null>(null);
  const t = useT().ports;
  const name = entry.name || t.unknown;
  const { pid } = entry;

  const stop = async (force: boolean) => {
    if (pid === null) return;
    setStep("stopping");
    setError(null);
    try {
      const stopped = await ipc.stopLocalPort(entry.port, pid, force);
      setStep(stopped ? "idle" : "alive");
    } catch (e) {
      setError(String(e));
      setStep("idle");
    }
    onChanged();
  };

  return (
    <li className="ports-row">
      <span className="ports-row-main">
        <span className="list-title">
          :{entry.port} <span className="ports-row-name">{name}</span>
        </span>
        <span className={`list-sub ${error ? "ports-error" : ""}`} role={error ? "alert" : undefined}>
          {error ?? (step === "alive" ? t.stillRunning : pid === null ? t.otherUser : `PID ${pid}`)}
        </span>
      </span>
      <button className="icon-button" aria-label={t.open(entry.port)} title={t.open(entry.port)} onClick={() => ipc.openLocalPort(entry.port).catch((e) => setError(String(e)))}>
        <ExternalLink size={15} />
      </button>
      {pid !== null &&
        (step === "idle" ? (
          <button className="icon-button" aria-label={t.stop(name, entry.port)} title={t.stop(name, entry.port)} onClick={() => setStep("confirm")}>
            <X size={15} />
          </button>
        ) : (
          <button
            className="btn btn-danger ports-action"
            disabled={step === "stopping"}
            autoFocus
            onBlur={() => step === "confirm" && setStep("idle")}
            onClick={() => void stop(step === "alive")}
          >
            {step === "confirm" ? t.confirm : step === "alive" ? t.force : t.stopping}
          </button>
        ))}
    </li>
  );
}

export function LocalPortsPanel() {
  const [ports, refresh] = useLocalPorts();
  const t = useT().ports;

  return (
    <>
      <header className="popover-header">
        <span className="popover-heading">{t.title}</span>
      </header>
      <div className="popover-body">
        {ports?.length === 0 ? (
          <div className="popover-empty">
            <span className="empty-icon">
              <Server size={22} />
            </span>
            <span className="empty-title">{t.empty}</span>
          </div>
        ) : (
          <ul className="list" aria-label={t.title}>
            {(ports ?? []).map((entry) => (
              <PortRow key={`${entry.port}:${entry.pid}`} entry={entry} onChanged={refresh} />
            ))}
          </ul>
        )}
      </div>
    </>
  );
}
