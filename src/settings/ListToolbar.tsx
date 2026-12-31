import { ChevronDown, Search } from "lucide-react";

interface Props<T extends string> {
  label: string;
  placeholder: string;
  query: string;
  onQuery: (query: string) => void;
  filterLabel: string;
  filter: T;
  onFilter: (filter: T) => void;
  filters: { value: T; label: string }[];
}

/** Busca e filtro no topo das abas de apps e de widgets. */
export function ListToolbar<T extends string>({ label, placeholder, query, onQuery, filterLabel, filter, onFilter, filters }: Props<T>) {
  return (
    <div className="list-toolbar">
      <label className="list-search">
        <Search size={16} aria-hidden />
        <span className="visually-hidden">{label}</span>
        <input placeholder={placeholder} value={query} onChange={(e) => onQuery(e.target.value)} />
      </label>
      <span className="list-filter-field">
        <select className="text-input list-filter" aria-label={filterLabel} value={filter} onChange={(e) => onFilter(e.target.value as T)}>
          {filters.map((f) => (
            <option key={f.value} value={f.value}>
              {f.label}
            </option>
          ))}
        </select>
        <ChevronDown size={14} aria-hidden />
      </span>
    </div>
  );
}
