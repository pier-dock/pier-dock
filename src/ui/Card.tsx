import type { ReactNode } from "react";
import type { LucideIcon } from "lucide-react";

/** Cor do bloco atrás do ícone (`--tile-*` em `tokens.css`). */
export type Tone = "gray" | "graphite" | "red" | "orange" | "green" | "sky" | "blue" | "violet" | "light";

/** Ícone branco num bloco colorido: barra lateral, cabeçalhos de seção e linhas de widget. */
export function Tile({ icon: Icon, tone }: { icon: LucideIcon; tone: Tone }) {
  return (
    <span className="icon-tile" data-tone={tone} aria-hidden>
      <Icon size={14} strokeWidth={2.2} />
    </span>
  );
}

/** Seção das configurações: cabeçalho com ícone e, embaixo, as linhas de ajuste ou uma tabela. */
export function Section({ title, icon, tone, aside, children }: { title: string; icon: LucideIcon; tone: Tone; aside?: ReactNode; children?: ReactNode }) {
  return (
    <section className="section" aria-label={title}>
      <header className="section-head">
        <Tile icon={icon} tone={tone} />
        <h2>{title}</h2>
        {aside && <span className="section-aside">{aside}</span>}
      </header>
      {children}
    </section>
  );
}

/** Lista de linhas dentro de um diálogo. */
export function Card({ children }: { children: ReactNode }) {
  return <div className="card">{children}</div>;
}

/** Linha de ajuste: rótulo e descrição à esquerda, controle à direita. */
export function Row({ label, description, children }: { label: ReactNode; description?: ReactNode; children?: ReactNode }) {
  return (
    <div className="row">
      <div className="row-text">
        <span className="row-label">{label}</span>
        {description && <span className="row-description">{description}</span>}
      </div>
      {children && <div className="row-control">{children}</div>}
    </div>
  );
}
