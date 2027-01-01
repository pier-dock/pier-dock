import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { ipc, type PlatformInfo } from "../lib/ipc";
import { useT } from "../i18n";
import { useConfig } from "../store/config";
import { Logo } from "../ui/Logo";
import { Bubble, Spotlight, useTargetRect, useTourGuard } from "./layer";
import { TourCard, type TourAction } from "./TourCard";
import { completedBy, needsExtension, offersKRunner, neighbour, progress, resolveStop, STOPS, type StopTab, type TourContext } from "./stops";
import { tourText } from "./text";

// Numa tela baixa (1080p a 125%) a dock embaixo cobre o rodapé das configurações, e os botões junto.
const DOCK_COVER = 120;

interface At {
  index: number;
  direction: 1 | -1;
  item: string | null;
}

/**
 * Conduz o tour: a janela de configurações decide o passo, e a dock o acompanha. Ele nunca muda uma
 * config sozinho; só a grava como está no fim, para não voltar.
 */
export function SettingsTour({ platform, refresh, setTab, done }: { platform: PlatformInfo | null; refresh: () => void; setTab: (tab: StopTab) => void; done: () => void }) {
  const t = useT().tour;
  const config = useConfig((s) => s.config!);
  const update = useConfig((s) => s.update);
  const [at, setAt] = useState<At>({ index: 0, direction: 1, item: null });
  const stop = STOPS[at.index];
  const context: TourContext = { config, platform, item: at.item };
  // A config como estava ao entrar no passo: é com ela que se decide a janela dele.
  const before = useRef({ index: at.index, config });
  if (before.current.index !== at.index) before.current = { index: at.index, config };
  const resolved = resolveStop(stop, { ...context, config: before.current.config });
  const dots = progress(at.index, context);
  // A dock avisa que o balão não cabe nela: ele passa para cá.
  const [noFit, setNoFit] = useState<string | null>(null);
  const [panel, setPanel] = useState("ok");

  const state = useRef({ at, context, dockWindow: resolved.window === "dock" });
  state.current = { at, context, dockWindow: resolved.window === "dock" };

  const end = useCallback(() => {
    void ipc.tourSet(null).catch(console.error);
    void update({});
    done();
  }, [update, done]);

  const move = useCallback(
    (direction: 1 | -1) => {
      const { at: current, context: now } = state.current;
      const index = neighbour(current.index, direction, now);
      if (index === null) end();
      else setAt({ index, direction, item: null });
    },
    [end],
  );

  const act = useCallback(
    (action: TourAction) => (action === "skip" ? end() : move(action === "next" ? 1 : -1)),
    [end, move],
  );

  /** O gesto ou a mudança que o passo pedia: vai para o que mostra o resultado, ou adiante. */
  const complete = useCallback(
    (item: string | null) => {
      const { at: current } = state.current;
      // Quem já fez o gesto na dock não precisa ver o resultado nela de novo.
      if (STOPS[current.index + 1]?.follows && !state.current.dockWindow) setAt({ index: current.index + 1, direction: 1, item });
      else move(1);
    },
    [move],
  );

  useEffect(() => {
    const result = completedBy(stop.completes, before.current.config, config);
    // No KDE o passo fica, para mostrar se o painel mudou.
    if (result && !(stop.completes === "bar" && platform?.desktop === "kde")) complete(result.item);
  }, [config, stop, platform, complete]);

  useEffect(() => {
    if (stop.tab) setTab(stop.tab);
    if (stop.id === "system") refresh();
    // `setTab` e `refresh` mudam a cada render; só o passo importa.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [stop]);

  const dock = resolved.window === "dock";
  useEffect(() => {
    const hold = dock || stop.id === "finish";
    void ipc.tourSet({ stop: stop.id, hold, step: dots.step, steps: dots.steps, item: at.item }).catch(console.error);
    setNoFit(null);
  }, [stop, at.item, dock, dots.step, dots.steps]);

  // Voltando da dock pelos botões ou pelo menu dela, a janela de configurações precisa voltar para a
  // frente.
  useEffect(() => {
    const focus = () => void getCurrentWindow().setFocus().catch(() => {});
    const subscription = listen<string>("tour-action", (e) => {
      const action = e.payload;
      if (action === "missing") move(state.current.at.direction);
      else if (action === "nofit") setNoFit(STOPS[state.current.at.index].id);
      else if (action === "done") {
        const back = STOPS[state.current.at.index].completes === "context";
        complete(null);
        if (back) focus();
      } else {
        act(action as TourAction);
        focus();
      }
    });
    return () => {
      void subscription.then((unlisten) => unlisten());
    };
  }, [act, complete, move]);

  useEffect(() => {
    if (stop.id !== "system" || platform?.desktop !== "kde") return;
    let current = true;
    ipc
      .panelStatus()
      .then((status) => current && setPanel(status))
      .catch(console.error);
    return () => {
      current = false;
    };
  }, [stop, platform?.desktop, config.hideTaskbar]);

  const target = dock ? undefined : resolved.target;
  const missing = useCallback(() => move(state.current.at.direction), [move]);
  const rect = useTargetRect(target, !!stop.all, stop.id, missing);
  useTourGuard(target, end);

  // Nos passos da dock os botões ficam nela, que não recebe o teclado: as setas fazem o papel deles.
  const inDock = dock && noFit !== stop.id;
  useEffect(() => {
    if (!inDock) return;
    const arrows = (e: KeyboardEvent) => {
      if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
      e.preventDefault();
      e.stopImmediatePropagation();
      move(e.key === "ArrowRight" ? 1 : -1);
    };
    window.addEventListener("keydown", arrows, true);
    return () => window.removeEventListener("keydown", arrows, true);
  }, [inDock, move]);

  if (stop.id === "intro") {
    return (
      <>
        <Spotlight rect={null} stopKey={stop.id} />
        <Bubble target={null} stopKey={stop.id} labelledBy="tour-title" className="tour-intro">
          <Logo size={72} />
          <h2 id="tour-title">{t.title}</h2>
          <p id="tour-text">{t.intro}</p>
          <div className="tour-footer">
            <button className="btn-text" onClick={end}>
              {t.skip}
            </button>
            <button className="btn btn-primary" onClick={() => move(1)}>
              {t.start}
            </button>
          </div>
        </Bubble>
      </>
    );
  }

  const { title, text } = tourText(t, stop.id, {
    platform,
    panel,
    launcherInDock: config.showLauncher,
    missingExtension: needsExtension(platform),
  });
  // O ponteiro só onde há uma coisa a clicar.
  const nothingToClick = (stop.id === "shortcuts" && platform?.shortcuts === false) || (stop.id === "launcher" && offersKRunner(platform));
  return (
    <>
      <Spotlight rect={rect} pointer={rect && !nothingToClick ? stop.pointer : undefined} stopKey={stop.id} />
      <Bubble target={rect} floor={config.dockPosition === "bottom" ? DOCK_COVER : 0} stopKey={`${stop.id}${inDock ? "-dock" : ""}`} labelledBy="tour-title" quiet={inDock} className={inDock ? "tour-elsewhere" : ""}>
        {inDock ? (
          <>
            <p id="tour-title">{t.lookAtDock}</p>
            <span className="visually-hidden">{`${title}. ${text.join(" ")} ${t.arrows}`}</span>
          </>
        ) : (
          <TourCard title={title} text={text} step={dots.step} steps={dots.steps} last={stop.id === "finish"} onAction={act} />
        )}
      </Bubble>
    </>
  );
}
