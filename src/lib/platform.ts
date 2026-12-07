import { dict } from "../i18n/index.ts";

/** Sistema em que a dock está rodando, detectado pelo WebView (WebView2, WebKitGTK ou WKWebView). */
export type Os = "windows" | "linux" | "macos";

export const detectOs = (ua: string): Os => (/Windows/i.test(ua) ? "windows" : /Macintosh|Mac OS X/i.test(ua) ? "macos" : "linux");

export const os: Os = detectOs(navigator.userAgent);

/** A bandeja (ícones ocultos), a troca de layout do teclado e o "Não incomodar" só existem no Windows. */
const WINDOWS_ONLY = new Set(["tray", "keyboard-layout", "do-not-disturb"]);

/** O centro de notificações lê o dunst/D-Bus no Linux e o banco do sistema no macOS. */
const NOT_ON_WINDOWS = new Set(["notifications"]);

/** A config pode trazer widgets de uma versão mais nova do app: ficam guardados, mas não aparecem. */
const widgetKnown = (kind: string) => Object.prototype.hasOwnProperty.call(dict().widgets.info, kind);

export const widgetSupported = (kind: string) =>
  widgetKnown(kind) && (!WINDOWS_ONLY.has(kind) || os === "windows") && (!NOT_ON_WINDOWS.has(kind) || os !== "windows");

/** Teclas dos atalhos como aparecem nos chips (`Kbd`), com os símbolos do Mac no macOS. */
export const keys = {
  /** Modificadores do atalho global que abre o app N da dock (Ctrl+Alt+N, ⌃⌥N no Mac). */
  appShortcut: os === "macos" ? "⌃ ⌥" : "Ctrl Alt",
  command: os === "macos" ? "⌘" : "Ctrl",
};

/** Textos que mudam conforme o sistema, no idioma atual. */
export function labels() {
  const t = dict().platform;
  return {
    startButton: t.startButton[os],
    autostart: t.autostart[os],
    nativeBar: t.nativeBar[os],
    quit: t.quit[os],
    dropHint: t.dropHint[os],
    autoHideNever: t.autoHideNever[os],
    keychain: t.keychain[os],
    openSettings: t.openSettings[os],
  };
}
