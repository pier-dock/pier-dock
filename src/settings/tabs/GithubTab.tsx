import { useEffect, useRef, useState } from "react";
import { GitBranch, PanelBottom, RefreshCw } from "lucide-react";
import { ipc, type WidgetKind } from "../../lib/ipc";
import { keys, labels, os } from "../../lib/platform";
import { timeAgo } from "../../lib/format";
import { useGithub } from "../../hooks/useGithub";
import { Row, Section } from "../../ui/Card";
import { Checkbox } from "../../ui/Checkbox";
import { Segmented } from "../../ui/Segmented";
import type { TabProps } from "../shared";
import { useT } from "../../i18n";

const DOCK_WIDGETS = ["github-mine", "github-review", "github-contrib", "github-commits"] as const satisfies WidgetKind[];

const INTERVALS = [1, 3, 5, 15, 30];

export function GithubTab({ config, update }: TabProps) {
  const data = useGithub();
  const [source, setSource] = useState<"pat" | "gh" | null | undefined>(undefined);
  const [editing, setEditing] = useState(false);
  const [token, setToken] = useState("");
  const [syncing, setSyncing] = useState(false);
  const busy = useRef(false);
  const [result, setResult] = useState<string | null>(null);
  const t = useT();
  const tt = t.githubTab;
  const refreshStatus = () => ipc.githubAuthStatus().then((s) => setSource(s.source));
  useEffect(() => {
    refreshStatus();
  }, []);

  const connected = !!source && !data?.error;
  const login = data?.login;
  const description =
    source === "gh"
      ? tt.ghToken
      : source === "pat"
        ? tt.patToken(labels().keychain)
        : source === null
          ? tt.notConnectedHint
          : tt.checking;

  const save = async () => {
    await ipc.githubSetToken(token);
    setToken("");
    setEditing(false);
    await refreshStatus();
    sync();
  };
  const removeToken = async () => {
    await ipc.githubSetToken(null);
    await refreshStatus();
  };
  const sync = async () => {
    if (busy.current) return;
    busy.current = true;
    setSyncing(true);
    setResult(t.common.syncing);
    try {
      const fresh = await ipc.githubFetch();
      setResult(fresh.error ? t.common.error(fresh.error) : tt.syncResult(fresh.reviewCount, fresh.myPrCount));
    } catch (e) {
      setResult(t.common.error(String(e)));
    } finally {
      busy.current = false;
      setSyncing(false);
    }
  };
  const setWidget = (kind: WidgetKind, enabled: boolean) =>
    update((c) => ({ widgets: c.widgets.map((w) => (w.kind === kind ? { ...w, enabled } : w)) }));
  const intervals = INTERVALS.includes(config.githubPollMinutes) ? INTERVALS : [...INTERVALS, config.githubPollMinutes].sort((a, b) => a - b);

  // O atalho valia no rodapé antigo: continua sincronizando com o foco fora de um campo de texto.
  const syncRef = useRef(sync);
  syncRef.current = sync;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const modifier = os === "macos" ? e.metaKey : e.ctrlKey;
      if (!modifier || e.key.toLowerCase() !== "r" || (e.target as Element).closest("input, textarea, select, dialog")) return;
      e.preventDefault();
      void syncRef.current();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <>
      <Section title={tt.account} icon={GitBranch} tone="graphite">
        <Row
          label={
            <span className="account">
              {data?.avatarUrl && <img className="account-avatar" src={data.avatarUrl} alt="" />}
              {login ? `@${login}` : "GitHub"}
            </span>
          }
          description={data?.error}
        >
          <span className="row-value">
            {connected && <span className="connected-dot" aria-hidden />}
            {connected ? tt.connected : source === undefined ? "…" : tt.notConnected}
          </span>
        </Row>
        <Row label={tt.token} description={description}>
          {source === "pat" && (
            <button className="btn btn-danger" onClick={removeToken}>
              {tt.removeToken}
            </button>
          )}
          <button className="btn" onClick={() => setEditing((e) => !e)}>
            {source === "pat" ? tt.changeToken : tt.useToken}
          </button>
        </Row>
        {(editing || source === null) && (
          <div className="row row-stack">
            <form
              className="token-form"
              onSubmit={(e) => {
                e.preventDefault();
                if (token.trim()) save();
              }}
            >
              <label className="visually-hidden" htmlFor="token">
                Personal Access Token
              </label>
              <input
                id="token"
                className="text-input"
                type="password"
                placeholder={tt.tokenPlaceholder}
                value={token}
                onChange={(e) => setToken(e.target.value)}
              />
              <button className="btn btn-primary" type="submit" disabled={!token.trim()}>
                {t.common.save}
              </button>
              <p className="field-hint">{tt.tokenHint}</p>
            </form>
          </div>
        )}
      </Section>

      <Section title={tt.inDock} icon={PanelBottom} tone="blue">
        {DOCK_WIDGETS.map((kind) => {
          const { label, description } = tt.widgets[kind];
          return (
            <Row key={kind} label={label} description={description}>
              <Checkbox checked={!!config.widgets.find((w) => w.kind === kind)?.enabled} label={label} onChange={(on) => setWidget(kind, on)} />
            </Row>
          );
        })}
      </Section>

      <Section title={tt.sync} icon={RefreshCw} tone="green">
        <Row label={tt.every}>
          <Segmented
            label={tt.every}
            value={String(config.githubPollMinutes)}
            onChange={(v) => update({ githubPollMinutes: Number(v) })}
            options={intervals.map((m) => ({ value: String(m), label: `${m} min` }))}
          />
        </Row>
        <Row label={<span role="status">{result ?? (data ? tt.lastSync(timeAgo(data.fetchedAt)) : tt.neverSynced)}</span>}>
          <button className="btn" disabled={syncing} title={`${keys.command} R`} onClick={sync}>
            {t.settings.syncNow}
          </button>
        </Row>
      </Section>
    </>
  );
}
