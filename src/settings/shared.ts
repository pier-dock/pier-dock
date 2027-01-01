import type { Config, PlatformInfo } from "../lib/ipc";

export interface TabProps {
  config: Config;
  update: (patch: Partial<Config> | ((c: Config) => Partial<Config>)) => void;
  platform: PlatformInfo | null;
  /** Reabre o guia do primeiro uso. */
  openGuide?: () => void;
  /** Abre a aba de apps ou de widgets editando este perfil. */
  editProfile?: (id: string, tab: "apps" | "widgets") => void;
}
