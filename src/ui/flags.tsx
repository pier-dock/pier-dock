import type { ReactNode } from "react";

/** Bandeiras em SVG: emoji de bandeira não é desenhado no Windows. */
function Flag({ children }: { children: ReactNode }) {
  return (
    <svg className="flag" viewBox="0 0 30 20" width="21" height="14" aria-hidden focusable="false">
      {children}
    </svg>
  );
}

export const BrazilFlag = () => (
  <Flag>
    <rect width="30" height="20" fill="#009c3b" />
    <path d="M15 2.5 27.5 10 15 17.5 2.5 10Z" fill="#ffdf00" />
    <circle cx="15" cy="10" r="4.2" fill="#002776" />
    <path d="M10.9 9.2c2.9-.5 5.9.3 8.1 2.1" fill="none" stroke="#fff" strokeWidth="0.9" />
  </Flag>
);

export const UnitedStatesFlag = () => (
  <Flag>
    <rect width="30" height="20" fill="#b22234" />
    <path d="M0 2.31h30M0 5.38h30M0 8.46h30M0 11.54h30M0 14.62h30M0 17.69h30" stroke="#fff" strokeWidth="1.54" />
    <rect width="13" height="10.77" fill="#3c3b6e" />
    <path d="M2.2 2.2h.1M6.5 2.2h.1M10.8 2.2h.1M4.3 5.4h.1M8.6 5.4h.1M2.2 8.6h.1M6.5 8.6h.1M10.8 8.6h.1" stroke="#fff" strokeWidth="1.4" strokeLinecap="round" />
  </Flag>
);

export const TurkeyFlag = () => (
  <Flag>
    <rect width="30" height="20" fill="#e30a17" />
    <circle cx="10.5" cy="10" r="5" fill="#fff" />
    <circle cx="11.75" cy="10" r="4" fill="#e30a17" />
    <path d="M14.5 10 19 8.55 16.2 12.35V7.65L19 11.45Z" fill="#fff" />
  </Flag>
);
