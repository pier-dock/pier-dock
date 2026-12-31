import type { ReactNode } from "react";

const FOCUS = "var(--accent)";

/** Os glifos das abas falam a língua do logo (`Logo.tsx`): peças claras, uma apagada e uma na cor de destaque. */
const GLYPHS = {
  // Dois controles deslizantes.
  general: (
    <>
      <rect x="3" y="6.5" width="18" height="3" rx="1.5" opacity="0.35" />
      <rect x="3" y="14.5" width="18" height="3" rx="1.5" opacity="0.35" />
      <rect x="13" y="4.5" width="4.5" height="7" rx="2" />
      <rect x="6.5" y="12.5" width="4.5" height="7" rx="2" fill={FOCUS} />
    </>
  ),
  // Quatro apps, um em foco.
  apps: (
    <>
      <rect x="3.5" y="3.5" width="7.75" height="7.75" rx="2.4" />
      <rect x="12.75" y="3.5" width="7.75" height="7.75" rx="2.4" fill={FOCUS} />
      <rect x="3.5" y="12.75" width="7.75" height="7.75" rx="2.4" opacity="0.35" />
      <rect x="12.75" y="12.75" width="7.75" height="7.75" rx="2.4" />
    </>
  ),
  // Docks empilhadas, a da frente em foco.
  profiles: (
    <>
      <rect x="7" y="4" width="10" height="3.5" rx="1.75" opacity="0.35" />
      <rect x="5" y="9" width="14" height="4" rx="2" />
      <rect x="3" y="14.5" width="18" height="5.5" rx="2.4" fill={FOCUS} />
    </>
  ),
  // Um widget largo e dois quadrados.
  widgets: (
    <>
      <rect x="3.5" y="4" width="17" height="7.25" rx="2.4" />
      <rect x="3.5" y="12.75" width="7.75" height="7.25" rx="2.4" fill={FOCUS} />
      <rect x="12.75" y="12.75" width="7.75" height="7.25" rx="2.4" opacity="0.35" />
    </>
  ),
  // Meio claro, meio apagado, com a cor de destaque no centro.
  appearance: (
    <>
      <path d="M12 3a9 9 0 0 1 0 18z" opacity="0.35" />
      <path d="M12 3a9 9 0 0 0 0 18z" />
      <circle cx="12" cy="12" r="3.75" fill={FOCUS} />
    </>
  ),
  // Um branch que sai do tronco.
  github: (
    <>
      <path d="M7 7v10M17 10c0 3.5-4.5 3.5-10 5" fill="none" stroke="currentColor" strokeWidth="2.4" opacity="0.35" />
      <circle cx="7" cy="6" r="3" />
      <circle cx="7" cy="18" r="3" />
      <circle cx="17" cy="8" r="3" fill={FOCUS} />
    </>
  ),
} satisfies Record<string, ReactNode>;

/** Ícone de uma aba na barra lateral, no bloco escuro do pacote de ícones do Pier. */
export function TabIcon({ tab }: { tab: keyof typeof GLYPHS }) {
  return (
    <span className="icon-tile" aria-hidden>
      <svg width="17" height="17" viewBox="0 0 24 24" fill="currentColor">
        {GLYPHS[tab]}
      </svg>
    </span>
  );
}
