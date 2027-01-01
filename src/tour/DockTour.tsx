import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { ipc, type TourView } from "../lib/ipc";
import { useT } from "../i18n";
import { useConfig } from "../store/config";
import { Bubble, guideSelector, Spotlight, useTargetRect, useTourGuard, type Rect } from "./layer";
import { TourCard, type TourAction } from "./TourCard";
import { resolveStop, STOPS } from "./stops";
import { fits } from "./fit";
import { tourText } from "./text";

/** Espaço a mais na janela da dock para o balão, saindo da barra. */
export const TOUR_ROOM = { horizontal: 70, vertical: 90 };

/** O menu do fundo da dock fechou. */
export const DOCK_MENU_CLOSED = "pier:dock-menu-closed";

/** O passo que a dock principal deve mostrar; `null` fora do tour e nas docks extras. */
export function useDockTour() {
  const [view, setView] = useState<TourView | null>(null);
  const main = getCurrentWebviewWindow().label === "dock";
  useEffect(() => {
    if (!main) return;
    let told = false;
    const subscription = listen<TourView | null>("tour", (e) => {
      told = true;
      setView(e.payload);
    });
    void subscription.then(() => ipc.tourGet()).then((v) => !told && setView(v ?? null)).catch(() => {});
    return () => {
      void subscription.then((unlisten) => unlisten());
    };
  }, [main]);
  return view;
}

/** Quanto esperar a janela da dock assentar antes de julgar se o balão cabe. */
const FIT_AFTER = 600;
const ignore = () => {};
const action = (name: TourAction | "done" | "missing" | "nofit") => void ipc.tourAction(name).catch(console.error);

export function DockTour({ view }: { view: TourView }) {
  const t = useT().tour;
  const config = useConfig((s) => s.config!);
  const stop = STOPS.find((s) => s.id === view.stop)!;
  const resolved = resolveStop(stop, { config, platform: null, item: view.item });
  const bar = stop.target === "dock-bar";
  const key = `${stop.id}:${view.item ?? ""}`;
  const missing = useCallback(() => action("missing"), []);
  // Sem rolar: a janela da dock não tem o que rolar, e o documento subiria a barra.
  const rect = useTargetRect(resolved.target, false, key, missing, true);
  const barRect = useTargetRect("dock-bar", false, key, ignore, true);
  useEffect(() => () => void ipc.setTourRect(null).catch(console.error), []);

  // No passo do fundo da dock só vale o botão direito, fora dos ícones.
  const allows = useCallback((e: Event) => !bar || (!(e.target as Element).closest("button") && (e.type === "contextmenu" || (e as MouseEvent).button === 2)), [bar]);
  useTourGuard(resolved.target, () => action("skip"), allows);

  // O gesto de verdade conclui o passo.
  const { completes } = stop;
  const { target } = resolved;
  useEffect(() => {
    if (completes === "context") {
      // Com o menu ainda aberto, a janela da dock encolheria e o levaria junto para fora da tela.
      const closed = () => action("done");
      window.addEventListener(DOCK_MENU_CLOSED, closed);
      return () => window.removeEventListener(DOCK_MENU_CLOSED, closed);
    }
    if (!target || (completes !== "click" && completes !== "launcher")) return;
    const clicked = (e: Event) => {
      if ((e.target as Element).closest(guideSelector(target))) action("done");
    };
    // No bubbling, depois que a dock fez a parte dela.
    window.addEventListener("click", clicked);
    return () => window.removeEventListener("click", clicked);
  }, [completes, target, key]);

  // Onde o balão ficou. A janela da dock ainda está crescendo nos primeiros quadros, então só a
  // posição que se mantém decide se ele cabe.
  const [bubble, setBubble] = useState<{ key: string; rect: Rect } | null>(null);
  const [noFit, setNoFit] = useState<string | null>(null);
  const placed = useCallback((r: Rect) => setBubble({ key, rect: r }), [key]);
  const hidden = noFit === key;
  useEffect(() => {
    if (hidden || bubble?.key !== key || !barRect) return;
    void ipc.setTourRect({ ...bubble.rect, radius: 0 }).catch(console.error);
    const timer = window.setTimeout(() => {
      if (fits(bubble.rect, barRect, { width: window.innerWidth, height: window.innerHeight })) return;
      setNoFit(key);
      void ipc.setTourRect(null).catch(console.error);
      action("nofit");
    }, FIT_AFTER);
    return () => window.clearTimeout(timer);
  }, [bubble, barRect, key, hidden]);

  const radius = useRef(0);
  const barEl = document.querySelector('[data-guide="dock-bar"]');
  if (barEl) radius.current = parseFloat(getComputedStyle(barEl).borderTopLeftRadius) || 0;

  const { title, text } = tourText(t, stop.id as Exclude<typeof stop.id, "intro">, { platform: null, panel: "ok", launcherInDock: config.showLauncher, missingExtension: false });
  return (
    <>
      <Spotlight rect={rect} clip={bar ? null : barRect} radius={radius.current} pointer={rect ? stop.pointer : undefined} stopKey={key} />
      {barRect && !hidden && (
        // O balão se ancora na barra inteira no eixo da espessura, para não cobrir os ícones.
        <Bubble target={rect && anchor(rect, barRect)} stopKey={key} labelledBy="tour-title" className="tour-dock" onPlaced={placed} sideways={barRect.height > barRect.width}>
          <TourCard title={title} text={text} step={view.step} steps={view.steps} last={false} onAction={action} />
        </Bubble>
      )}
    </>
  );
}

function anchor(target: Rect, bar: Rect): Rect {
  return bar.width >= bar.height ? { x: target.x, width: target.width, y: bar.y, height: bar.height } : { y: target.y, height: target.height, x: bar.x, width: bar.width };
}
