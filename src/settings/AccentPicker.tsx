import { ACCENTS, type Accent } from "../theme/accents";
import { useT } from "../i18n";

export function AccentPicker({ label, value, onChange }: { label: string; value: Accent; onChange: (accent: Accent) => void }) {
  const names = useT().appearance.accents;
  return (
    <div className="swatches" role="radiogroup" aria-label={label}>
      {ACCENTS.map(({ key }) => (
        <button
          key={key}
          role="radio"
          aria-checked={value === key}
          aria-label={names[key]}
          title={names[key]}
          className="swatch"
          style={{ background: `var(--${key})` }}
          onClick={() => onChange(key)}
        />
      ))}
    </div>
  );
}
