import { createContext, useContext, useLayoutEffect, useMemo, useRef, type ReactNode } from "react";
import { motion, useMotionValue, useMotionValueEvent, useReducedMotion, useSpring, useTransform, type MotionValue } from "framer-motion";
import { magnifiedSize, measureCenters, projectedCenters, settledSizes } from "./magnifyGeometry";
import type { DockPosition } from "../lib/ipc";
import { isVertical } from "./layout";
import { HOVER_SPRING } from "./hoverSpring";

interface MagnifyContext {
  mouse: MotionValue<number>;
  base: number;
  scale: number;
  position: DockPosition;
}
interface Geometry {
  register: (element: HTMLElement, center: MotionValue<number>, size: MotionValue<number>) => () => void;
  measure: () => void;
  project: () => void;
}
export const MagnifyCtx = createContext<MagnifyContext | null>(null);
const GeometryCtx = createContext<Geometry | null>(null);

/** Geometry changes with layout, not every pointer event. One observer serves the whole dock. */
export function MagnifyGeometry({ mouse, base, scale, position, children }: MagnifyContext & { children: ReactNode }) {
  const geometry = useMemo(() => {
    type Item = { center: MotionValue<number>; anchor: number; length: number };
    const items = new Map<HTMLElement, Item>();
    const project = () => {
      const ordered = [...items.values()].sort((a, b) => a.anchor - b.anchor);
      // Centers are those of the settled row, not of the springs mid-flight: see `settledSizes`.
      const row = ordered.map((item) => ({ center: item.anchor, initial: item.length }));
      const sizes = settledSizes(mouse.get(), row, base, scale);
      const centers = projectedCenters(row.map((item, i) => ({ ...item, current: sizes[i] })));
      ordered.forEach((item, i) => item.center.set(centers[i]));
    };
    const measure = () => {
      // Record layout only on entry, configuration/reordering, or widget resizes.
      measureCenters(items.keys(), (element) => {
        const rect = element.getBoundingClientRect();
        const item = items.get(element)!;
        item.length = isVertical(position) ? rect.height : rect.width;
        return isVertical(position) ? rect.top + rect.height / 2 : rect.left + rect.width / 2;
      }, (element, center) => { items.get(element)!.anchor = center; });
      project();
    };
    return {
      measure,
      project,
      register(element: HTMLElement, center: MotionValue<number>, size: MotionValue<number>) {
        items.set(element, { center, anchor: Infinity, length: size.get() });
        return () => { items.delete(element); };
      },
    };
  }, [mouse, base, scale, position]);
  // Reordering, widget changes and configuration updates can move an unchanged-size icon.
  useLayoutEffect(() => geometry.measure());
  useLayoutEffect(() => {
    const bar = document.querySelector<HTMLElement>(".dock-bar");
    const observer = new ResizeObserver(geometry.measure);
    const settled = (event: TransitionEvent) => {
      if (event.target === bar && event.propertyName === "transform") geometry.measure();
    };
    bar?.addEventListener("transitionend", settled);
    bar?.addEventListener("transitioncancel", settled);
    // App slot resizes are accounted for algebraically. Watch other items for
    // independent changes (clock text, media metadata, battery state, etc.).
    bar?.querySelectorAll(":scope > .widget-slot, :scope > .divider-item").forEach((element) => observer.observe(element));
    window.addEventListener("resize", geometry.measure);
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", geometry.measure);
      bar?.removeEventListener("transitionend", settled);
      bar?.removeEventListener("transitioncancel", settled);
    };
  });
  const outside = useRef(true);
  useMotionValueEvent(mouse, "change", (cursor) => {
    if (Number.isFinite(cursor) && outside.current) geometry.measure();
    else geometry.project();
    outside.current = !Number.isFinite(cursor);
  });
  return <GeometryCtx.Provider value={geometry}>{children}</GeometryCtx.Provider>;
}

/** The slot preserves spacing, tooltips and hit targets; only the artwork is scaled. */
export function Magnify({ children }: { children: ReactNode }) {
  const ctx = useContext(MagnifyCtx)!;
  const geometry = useContext(GeometryCtx)!;
  const ref = useRef<HTMLDivElement>(null);
  const center = useMotionValue(Infinity);
  const size = useTransform([ctx.mouse, center], ([cursor, midpoint]: number[]) => magnifiedSize(cursor, midpoint, ctx.base, ctx.scale));
  const reducedMotion = useReducedMotion();
  const spring = useSpring(size, reducedMotion ? { duration: 0 } : HOVER_SPRING);
  useLayoutEffect(() => geometry.register(ref.current!, center, spring), [geometry, center, spring]);
  // The layer is rasterized once: draw it at its largest size (`zoom`) and only ever scale it down,
  // otherwise the WebView stretches the resting bitmap and the magnified icon looks blurry.
  const zoom = Math.max(1, ctx.scale);
  const scale = useTransform(spring, (value) => value / (ctx.base * zoom));
  return (
    <motion.div ref={ref} className="magnify" style={{ width: spring, height: spring }}>
      <motion.div className="magnify-artwork" style={{ width: ctx.base, height: ctx.base, zoom, scale }}>
        {children}
      </motion.div>
    </motion.div>
  );
}
