import type { Config, PlatformInfo, WidgetKind } from "../lib/ipc";

export interface TabProps {
  config: Config;
  update: (patch: Partial<Config> | ((c: Config) => Partial<Config>)) => void;
  platform: PlatformInfo | null;
  /** Abre a aba de apps ou de widgets editando este perfil. */
  editProfile?: (id: string, tab: "apps" | "widgets") => void;
  /** Widget que a aba de widgets abre expandido (atalhos da barra lateral). */
  openWidget?: WidgetKind | null;
}
