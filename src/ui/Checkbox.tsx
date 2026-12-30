import { Check } from "lucide-react";

/** Caixa de marcar das configurações. Os popovers continuam com o `Switch`. */
export function Checkbox({ checked, onChange, label, disabled }: { checked: boolean; onChange: (on: boolean) => void; label: string; disabled?: boolean }) {
  return (
    <button type="button" role="checkbox" className="checkbox" aria-checked={checked} aria-label={label} disabled={disabled} onClick={() => onChange(!checked)}>
      {checked && <Check size={12} strokeWidth={3.4} aria-hidden />}
    </button>
  );
}
