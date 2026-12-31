import { useState, type ReactNode } from "react";
import { ChevronDown, type LucideIcon } from "lucide-react";

/** Ícone num bloco escuro, como no pacote de ícones do Pier: cabeçalhos de seção e de widget. */
export function IconTile({ icon: Icon }: { icon: LucideIcon }) {
  return (
    <span className="icon-tile" aria-hidden>
      <Icon size={14} strokeWidth={2.2} />
    </span>
  );
}

/** Seção das configurações: cabeçalho com ícone, que recolhe as linhas de ajuste ou a tabela de baixo. */
export function Section({ title, icon, aside, children }: { title: string; icon: LucideIcon; aside?: ReactNode; children?: ReactNode }) {
  const [open, setOpen] = useState(true);
  return (
    <section className="section" aria-label={title}>
      <header className="section-head">
        <IconTile icon={icon} />
        <h2>
          <button className="section-toggle" aria-expanded={open} onClick={() => setOpen(!open)}>
            {title}
            <ChevronDown size={14} aria-hidden />
          </button>
        </h2>
        {open && aside && <span className="section-aside">{aside}</span>}
      </header>
      {open && children}
    </section>
  );
}

/** Lista de linhas dentro de um diálogo. */
export function Card({ children }: { children: ReactNode }) {
  return <div className="card">{children}</div>;
}

/** Linha de ajuste: rótulo e descrição à esquerda, controle à direita. */
export function Row({ label, description, guide, children }: { label: ReactNode; description?: ReactNode; guide?: string; children?: ReactNode }) {
  return (
    <div className="row" data-guide={guide}>
      <div className="row-text">
        <span className="row-label">{label}</span>
        {description && <span className="row-description">{description}</span>}
      </div>
      {children && <div className="row-control">{children}</div>}
    </div>
  );
}
