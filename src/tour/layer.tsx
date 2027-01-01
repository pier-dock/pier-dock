import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode, type RefObject } from "react";
import { motion, useReducedMotion } from "framer-motion";
import { useConfig } from "../store/config";

export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** A viagem do destaque de um alvo ao outro. */
const TRAVEL = { type: "spring", mass: 0.6, stiffness: 260, damping: 26 } as const;
/** Quanto o anel folga do alvo. */
const PAD = 5;
/** Quando conferir se o alvo continua à vista. */
const SETTLE = [500, 1000, 1600];
/** Sem o alvo depois disso, o passo é pulado. */
const MISSING_AFTER = 1500;

export const guideSelector = (target: string) =>
  target.startsWith("app:")
    ? `[data-guide-app="${CSS.escape(target.slice(4))}"]`
    : target.startsWith("widget:")
      ? `[data-item="${CSS.escape(target)}"]`
      : `[data-guide="${target}"]`;

const elements = (selector: string, all: boolean) => {
  const found = Array.from(document.querySelectorAll<HTMLElement>(selector)).filter((el) => el.getClientRects().length > 0);
  return all ? found : found.slice(0, 1);
};

function union(list: HTMLElement[]): Rect {
  const rects = list.map((el) => el.getBoundingClientRect());
  const x = Math.min(...rects.map((r) => r.left));
  const y = Math.min(...rects.map((r) => r.top));
  return { x, y, width: Math.max(...rects.map((r) => r.right)) - x, height: Math.max(...rects.map((r) => r.bottom)) - y };
}

const sameRect = (a: Rect | null, b: Rect) => !!a && a.x === b.x && a.y === b.y && a.width === b.width && a.height === b.height;

export function useStill() {
  const reduced = useReducedMotion();
  const effects = useConfig((s) => s.config?.reducedEffects);
  return !!reduced || !!effects;
}

/**
 * O retângulo do alvo, acompanhando rolagem, redimensionamento e mudanças na página. Nada fica
 * rodando parado: cada medida vem de um evento, juntado num quadro só.
 */
export function useTargetRect(target: string | undefined, all: boolean, key: string, onMissing: () => void, dock = false) {
  const [rect, setRect] = useState<Rect | null>(null);
  const missing = useRef(onMissing);
  missing.current = onMissing;
  const still = useStill();
  useEffect(() => {
    if (!target) {
      setRect(null);
      return;
    }
    const selector = guideSelector(target);
    let frame = 0;
    let found = false;
    let last: Rect | null = null;
    let settle: number[] = [];
    const resize = new ResizeObserver(() => schedule());
    const reveal = (el: HTMLElement) => !dock && el.scrollIntoView({ block: "center", inline: "nearest", behavior: still ? "auto" : "smooth" });
    // Rolar à mão vale mais que o acerto do tour.
    const release = () => settle.forEach((id) => window.clearTimeout(id));
    window.addEventListener("wheel", release, { passive: true });
    const measure = () => {
      frame = 0;
      const list = elements(selector, all);
      if (!list.length) {
        // Na dock um alvo pode deixar de valer depois de achado (o app não estava instalado).
        if (dock && found) {
          found = false;
          setRect((last = null));
          timer = window.setTimeout(() => !found && missing.current(), MISSING_AFTER);
        }
        return;
      }
      if (!found) {
        found = true;
        window.clearTimeout(timer);
        reveal(list[0]);
        // A página ainda se acomoda (chunk da aba, prévia, atualizações) e pode empurrar o alvo.
        settle = SETTLE.map((ms) =>
          window.setTimeout(() => {
            const box = list[0].getBoundingClientRect();
            if (box.top < 0 || box.bottom > window.innerHeight) reveal(list[0]);
            schedule();
          }, ms),
        );
        list.forEach((el) => resize.observe(el));
      }
      const next = union(list);
      if (!sameRect(last, next)) setRect((last = next));
    };
    const schedule = () => {
      if (!frame) frame = requestAnimationFrame(measure);
    };
    let timer = window.setTimeout(() => !found && missing.current(), MISSING_AFTER);
    const changes = new MutationObserver((list) => {
      if (list.some((m) => !(m.target as Element).closest?.(".tour"))) schedule();
    });
    changes.observe(document.body, { subtree: true, childList: true, attributes: true });
    window.addEventListener("resize", schedule);
    window.addEventListener("scroll", schedule, true);
    document.addEventListener("transitionend", schedule, true);
    schedule();
    return () => {
      window.clearTimeout(timer);
      release();
      window.removeEventListener("wheel", release);
      cancelAnimationFrame(frame);
      changes.disconnect();
      resize.disconnect();
      window.removeEventListener("resize", schedule);
      window.removeEventListener("scroll", schedule, true);
      document.removeEventListener("transitionend", schedule, true);
    };
  }, [target, all, key, still, dock]);
  return rect;
}

/**
 * Durante o tour só o balão e o alvo respondem. Esc encerra, e o Tab anda entre os dois.
 * `allows` restringe o que vale dentro do alvo.
 */
export function useTourGuard(target: string | undefined, onSkip: () => void, allows?: (event: Event) => boolean) {
  const skip = useRef(onSkip);
  skip.current = onSkip;
  const allowed = useRef(allows);
  allowed.current = allows;
  useEffect(() => {
    const inside = (node: EventTarget | null) => {
      const el = node as Element | null;
      if (el?.closest?.(".tour-bubble")) return "bubble";
      // Um diálogo que o próprio alvo abriu (permissões do macOS) precisa responder.
      if (el?.closest?.("dialog[open]")) return "bubble";
      return target && el?.closest?.(guideSelector(target)) ? "target" : null;
    };
    const block = (e: Event) => {
      const where = inside(e.target);
      if (where === "bubble" || (where === "target" && (allowed.current?.(e) ?? true))) return;
      e.preventDefault();
      e.stopImmediatePropagation();
    };
    const keys = (e: KeyboardEvent) => {
      if (document.querySelector("dialog[open]")) return;
      // Gravando um atalho, o teclado é todo do gravador.
      if (document.querySelector('.shortcut-cell[aria-pressed="true"]')) return;
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopImmediatePropagation();
        skip.current();
        return;
      }
      if (e.key !== "Tab") return;
      const roots = [document.querySelector(".tour-bubble"), ...(target ? elements(guideSelector(target), true) : [])];
      const focusable = 'button:not(:disabled), [href], input, select, [tabindex]:not([tabindex="-1"])';
      const stops = roots.flatMap((root) => (root ? [...(root.matches(focusable) ? [root as HTMLElement] : []), ...root.querySelectorAll<HTMLElement>(focusable)] : []));
      if (!stops.length) return;
      e.preventDefault();
      const at = stops.indexOf(document.activeElement as HTMLElement);
      stops[(at + (e.shiftKey ? -1 : 1) + stops.length) % stops.length].focus();
    };
    const events = ["pointerdown", "mousedown", "click", "dblclick", "contextmenu"];
    events.forEach((name) => window.addEventListener(name, block, true));
    window.addEventListener("keydown", keys, true);
    return () => {
      events.forEach((name) => window.removeEventListener(name, block, true));
      window.removeEventListener("keydown", keys, true);
    };
  }, [target]);
}

/** Pausa as animações do tour com a janela escondida. */
function useWindowHidden() {
  const [hidden, setHidden] = useState(document.hidden);
  useEffect(() => {
    const update = () => setHidden(document.hidden);
    document.addEventListener("visibilitychange", update);
    return () => document.removeEventListener("visibilitychange", update);
  }, []);
  return hidden;
}

/** Cursor que desliza até o alvo, mostra o clique uma vez e sai. */
function Pointer({ rect, kind }: { rect: Rect; kind: "click" | "context" }) {
  const x = rect.x + rect.width / 2;
  const y = rect.y + rect.height / 2;
  return (
    <motion.div className="tour-pointer" data-kind={kind} initial={{ x: x + 90, y: y + 70 }} animate={{ x, y }} transition={{ delay: 0.35, duration: 0.7, ease: [0.2, 0.8, 0.2, 1] }}>
      <span className="tour-pointer-ripple" />
      <svg width="22" height="22" viewBox="0 0 24 24">
        <path d="M4 3l16 8-7 2-3 7z" />
      </svg>
      {kind === "context" && (
        <svg className="tour-pointer-mouse" width="16" height="22" viewBox="0 0 16 22">
          <rect x="1" y="1" width="14" height="20" rx="7" />
          <path className="tour-pointer-button" d="M8 1a7 7 0 0 1 7 7v1H8z" />
        </svg>
      )}
    </motion.div>
  );
}

/**
 * O destaque: um único elemento que viaja entre os alvos e escurece o resto. Na dock o escuro fica
 * recortado na barra (`clip`), porque o resto da janela é a área de trabalho.
 */
export function Spotlight({ rect, clip, radius, pointer, stopKey }: { rect: Rect | null; clip?: Rect | null; radius?: number; pointer?: "click" | "context"; stopKey: string }) {
  const still = useStill();
  const hidden = useWindowHidden();
  const box = rect
    ? { x: rect.x - PAD, y: rect.y - PAD, width: rect.width + 2 * PAD, height: rect.height + 2 * PAD }
    : { x: window.innerWidth / 2, y: window.innerHeight / 2, width: 0, height: 0 };
  const transition = still ? { duration: 0 } : TRAVEL;
  const dim = clip === undefined ? undefined : clip;
  return (
    <div className="tour tour-spotlight" data-still={still || undefined} data-paused={hidden || undefined} aria-hidden>
      {dim !== null && (
        <div className="tour-dim-clip" style={dim ? ({ left: dim.x, top: dim.y, width: dim.width, height: dim.height, borderRadius: radius } as CSSProperties) : undefined}>
          <motion.div
            className="tour-hole"
            initial={false}
            animate={{ x: box.x - (dim?.x ?? 0), y: box.y - (dim?.y ?? 0), width: box.width, height: box.height }}
            transition={transition}
          />
        </div>
      )}
      {rect && (
        <motion.div className="tour-ring" initial={false} animate={box} transition={transition}>
          <span className="tour-halo" />
        </motion.div>
      )}
      {rect && pointer && !still && <Pointer key={stopKey} rect={rect} kind={pointer} />}
    </div>
  );
}

type Side = "bottom" | "top" | "right" | "left" | "center";

/** Ao lado do alvo, no primeiro lado em que cabe, sem sair da janela. */
export function place(target: Rect | null, size: { width: number; height: number }, view: { width: number; height: number }, sideways = false, floor = 0, gap = 16) {
  const edge = 8;
  const clamp = (v: number, max: number) => Math.min(Math.max(v, edge), Math.max(edge, max - edge));
  if (!target) return { side: "center" as Side, x: (view.width - size.width) / 2, y: (view.height - size.height) / 2 };
  const centerX = clamp(target.x + target.width / 2 - size.width / 2, view.width - size.width);
  const centerY = clamp(target.y + target.height / 2 - size.height / 2, view.height - size.height);
  const options: [Side, boolean, number, number][] = [
    ["bottom", target.y + target.height + gap + size.height <= view.height - edge - floor, centerX, target.y + target.height + gap],
    ["top", target.y - gap - size.height >= edge, centerX, target.y - gap - size.height],
    ["right", target.x + target.width + gap + size.width <= view.width - edge, target.x + target.width + gap, centerY],
    ["left", target.x - gap - size.width >= edge, target.x - gap - size.width, centerY],
  ];
  // Numa dock em pé, o balão sai pela lateral para não cobrir os outros ícones.
  if (sideways) options.push(...options.splice(0, 2));
  const fit = options.find(([, fits]) => fits);
  if (fit) return { side: fit[0], x: fit[2], y: fit[3] };
  // Alvo grande demais: o balão fica embaixo, por cima dele.
  return { side: "bottom" as Side, x: centerX, y: view.height - size.height - edge };
}

/** O balão, que entra pelo lado do alvo e recebe o foco a cada passo. */
export function Bubble({
  target,
  stopKey,
  labelledBy,
  className = "",
  children,
  innerRef,
  onPlaced,
  sideways,
  floor,
  quiet,
}: {
  target: Rect | null;
  stopKey: string;
  labelledBy: string;
  className?: string;
  children: ReactNode;
  innerRef?: RefObject<HTMLDivElement>;
  onPlaced?: (rect: Rect) => void;
  sideways?: boolean;
  /** Faixa de baixo da janela que a dock cobre: o balão não desce até ela. */
  floor?: number;
  /** Só um aviso: os botões estão na outra janela, então não pega o foco. */
  quiet?: boolean;
}) {
  const own = useRef<HTMLDivElement>(null);
  const ref = innerRef ?? own;
  const [size, setSize] = useState({ width: 0, height: 0 });
  const [view, setView] = useState({ width: window.innerWidth, height: window.innerHeight });
  const hidden = useWindowHidden();
  const still = useStill();
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const measure = () => {
      setSize({ width: el.offsetWidth, height: el.offsetHeight });
      setView({ width: window.innerWidth, height: window.innerHeight });
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    window.addEventListener("resize", measure);
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", measure);
    };
  }, [ref, stopKey]);
  const at = place(target, size, view, sideways, floor);
  useEffect(() => {
    if (size.width) onPlaced?.({ x: at.x, y: at.y, width: size.width, height: size.height });
  }, [onPlaced, at.x, at.y, size.width, size.height]);
  // Só depois de medido: um elemento escondido não recebe foco.
  const shown = size.width > 0;
  useEffect(() => {
    if (shown && !quiet) ref.current?.focus({ preventScroll: true });
  }, [ref, stopKey, quiet, shown]);
  return (
    <div
      key={stopKey}
      ref={ref}
      className={`tour tour-bubble ${className}`}
      data-side={at.side}
      data-still={still || undefined}
      data-paused={hidden || undefined}
      role={quiet ? "status" : "dialog"}
      aria-labelledby={labelledBy}
      aria-describedby={quiet ? undefined : "tour-text"}
      tabIndex={quiet ? undefined : -1}
      style={{ left: at.x, top: at.y, visibility: size.width ? undefined : "hidden" }}
    >
      {children}
    </div>
  );
}

export function Dots({ step, steps, label }: { step: number; steps: number; label: string }) {
  return (
    <span className="tour-dots" role="img" aria-label={label}>
      {Array.from({ length: steps }, (_, i) => (
        <span key={i} data-current={i === step || undefined} />
      ))}
    </span>
  );
}
