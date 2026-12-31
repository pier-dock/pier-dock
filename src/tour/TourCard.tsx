import { useT } from "../i18n";
import { Dots } from "./layer";

export type TourAction = "next" | "back" | "skip";

/** O conteúdo do balão: um título, uma ou duas frases e os botões. O texto é anunciado a cada passo. */
export function TourCard({ title, text, step, steps, last, onAction }: { title: string; text: string[]; step: number; steps: number; last: boolean; onAction: (action: TourAction) => void }) {
  const t = useT().tour;
  return (
    <>
      <div className="tour-text" aria-live="polite">
        <h2 id="tour-title">{title}</h2>
        <div id="tour-text">
          {text.map((line) => (
            <p key={line}>{line}</p>
          ))}
        </div>
      </div>
      <div className="tour-footer">
        <Dots step={step} steps={steps} label={t.progress(step + 1, steps)} />
        {!last && (
          <button className="btn-text" onClick={() => onAction("skip")}>
            {t.skip}
          </button>
        )}
        {step > 0 && (
          <button className="btn" onClick={() => onAction("back")}>
            {t.back}
          </button>
        )}
        <button className="btn btn-primary" onClick={() => onAction(last ? "skip" : "next")}>
          {last ? t.finish : t.next}
        </button>
      </div>
    </>
  );
}
