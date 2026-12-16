export type IconPack = "system" | "pier";

export interface PackTarget {
  id?: string | null;
  name?: string | null;
  target?: string | null;
  exe?: string | null;
  aumid?: string | null;
  iconKey?: string | null;
}

interface PackEntry {
  id: string;
  /** Tokens matched against normalized desktop IDs, executables, bundle IDs, and app names. */
  match: RegExp;
  glyph: string;
}

const SQUIRCLE_OPEN =
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">` +
  `<defs><linearGradient id="bg" x1="0" y1="0" x2="0" y2="1">` +
  `<stop offset="0%" stop-color="#27292f"/><stop offset="100%" stop-color="#191b20"/>` +
  `</linearGradient></defs>` +
  `<rect x="2" y="2" width="60" height="60" rx="14" fill="url(#bg)" stroke="rgba(255,255,255,0.11)" stroke-width="1"/>`;

const SQUIRCLE_CLOSE = `</svg>`;

const PACK_ENTRIES: PackEntry[] = [
  // Website hero icons (VS Code, Spotify, Terminal, Brave)
  {
    id: "vscode",
    match: /(^|[^a-z])(vscode|vscodium|codium|visual studio code|com\.visualstudio\.code|code(\.exe|\.desktop|\.app)?)$|\bvisual-studio-code\b/i,
    glyph:
      `<path d="M44.5 16.2 37 13.5 23.2 26.8 16.5 21.7l-3.3 1.7v17.2l3.3 1.7 6.7-5.1L37 50.5l7.5-2.7c1.1-.4 1.5-1.3 1.5-2.4V18.6c0-1.1-.4-2-1.5-2.4z" fill="#1e9cf0"/>` +
      `<path d="M37 22.8v18.4l-9.2-9.2z" fill="#191b20"/>` +
      `<path d="M16.5 26.8 20.6 32l-4.1 5.2z" fill="#191b20"/>`,
  },
  {
    id: "spotify",
    match: /\bspotify\b|com\.spotify\.client/i,
    glyph:
      `<circle cx="32" cy="32" r="15.5" fill="#1ed760"/>` +
      `<path d="M23.2 27.6c5.8-1.7 13.4-1.4 18.4 1.2" fill="none" stroke="#181a1e" stroke-width="2.7" stroke-linecap="round"/>` +
      `<path d="M24.6 32.8c4.8-1.3 11.1-1 15.2 1.1" fill="none" stroke="#181a1e" stroke-width="2.4" stroke-linecap="round"/>` +
      `<path d="M26 37.6c3.8-.9 8.7-.7 12 .9" fill="none" stroke="#181a1e" stroke-width="2.1" stroke-linecap="round"/>`,
  },
  {
    id: "terminal",
    match: /\b(terminal|konsole|gnome-terminal|kgx|ptyxis|alacritty|kitty|wezterm|ghostty|foot|warp|iterm2?|windowsterminal|wt|powershell|pwsh|cmd)\b/i,
    glyph:
      `<path d="M20 22.5 29.5 30.5 20 38.5" fill="none" stroke="#f4f5f7" stroke-width="3.6" stroke-linecap="round" stroke-linejoin="round"/>` +
      `<path d="M33 41.5h11.5" fill="none" stroke="#f4f5f7" stroke-width="3.6" stroke-linecap="round"/>`,
  },
  {
    id: "brave",
    match: /\bbrave\b|com\.brave\.browser/i,
    glyph:
      `<path d="M32 16c-5 0-9.6 1.5-11.2 4.3l-1.5 2.7 1.7 12.6c.4 3.5 5.4 9.5 11 12.4 5.6-2.9 10.6-8.9 11-12.4l1.7-12.6-1.5-2.7C41.6 17.5 37 16 32 16z" fill="#fb542b"/>` +
      `<path d="M24.5 26.5 28 29l-2 2.5-2.5-2zm15 0L36 29l2 2.5 2.5-2zM28.5 34.5h7l-2 3.2-1.5 1.3-1.5-1.3z" fill="#191b20"/>` +
      `<path d="M26 22.5 32 25l6-2.5" fill="none" stroke="#191b20" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>`,
  },

  // Browsers
  {
    id: "firefox",
    match: /\bfirefox\b|org\.mozilla\.firefox/i,
    glyph:
      `<circle cx="32" cy="32" r="14.5" fill="#ff7139"/>` +
      `<circle cx="33.5" cy="33" r="8.2" fill="#4f6ef7"/>` +
      `<path d="M21 24c2-4.8 7-7.8 12.5-7.2 4 .4 7.5 2.7 9.6 6-3-.8-6.4 0-8.4 2.4 2.8.8 4.4 3.6 3.9 6.6-.7 3.8-4.5 6.2-8.4 5.3-4.3-1-6.5-5.6-4.7-9.7-2.2.8-3.8 2.5-4.5 4.6-.9-2.5-.9-5.4 0-8z" fill="#ffbd4f" opacity="0.92"/>`,
  },
  {
    id: "chrome",
    match: /\b(google-?chrome|chromium)\b|com\.google\.chrome/i,
    glyph:
      `<circle cx="32" cy="32" r="14.5" fill="#fbbc04"/>` +
      `<path d="M32 17.5a14.5 14.5 0 0 1 12.6 7.3H32a7.2 7.2 0 0 0-6.2 3.6l-6.4-11.1A14.4 14.4 0 0 1 32 17.5z" fill="#ea4335"/>` +
      `<path d="M19.4 24.7 25.8 35.8a7.2 7.2 0 0 0 6.2 3.5l-6.2 10.7a14.5 14.5 0 0 1-6.4-25.3z" fill="#34a853"/>` +
      `<circle cx="32" cy="32" r="6.8" fill="#191b20"/>` +
      `<circle cx="32" cy="32" r="5" fill="#4285f4"/>`,
  },
  {
    id: "edge",
    match: /\b(msedge|microsoft-edge|edge)\b/i,
    glyph:
      `<path d="M44.8 36.2c-2.6 5.6-8.4 9.3-14.8 8.8-7.4-.6-13-7-12.5-14.4.4-5.9 4.5-11 10-12.6 7.4-2.1 15.1 2.2 17.1 9.6.5 1.8.4 3.4-.5 4.4-.9 1-2.5 1.2-4.6 1.2H27.4c.4 3.3 3.2 5.8 6.7 5.8 2.4 0 4.6-.9 6.3-2.2z" fill="#0ca5f2"/>` +
      `<path d="M19.5 34.5c2 6 8.3 9.7 14.7 8.4 3.6-.7 6.7-2.8 8.7-5.7-2.7 1.4-6.2 1.8-9.5.6-4.5-1.6-7.6-5.8-7.5-10.5 0-3.1 1.4-6 3.8-7.9-6.6.8-11.5 6.8-10.2 15.1z" fill="#32d583" opacity="0.9"/>`,
  },
  {
    id: "arc",
    match: /\barc\b|company\.thebrowser\.browser/i,
    glyph:
      `<path d="M22 45c2.2-15.5 6.4-27 10-27s7.8 11.5 10 27" fill="none" stroke="#ff6b7a" stroke-width="4" stroke-linecap="round"/>` +
      `<path d="M25.5 36.5h13" fill="none" stroke="#6ea8fe" stroke-width="3.4" stroke-linecap="round"/>`,
  },
  {
    id: "zen",
    match: /\bzen(-browser)?\b|app\.zen_browser\.zen/i,
    glyph:
      `<circle cx="32" cy="32" r="14" fill="none" stroke="#f2f3f5" stroke-width="2.8"/>` +
      `<circle cx="32" cy="32" r="8.5" fill="none" stroke="#f2f3f5" stroke-width="2.4" opacity="0.72"/>` +
      `<circle cx="32" cy="32" r="3.2" fill="#f76b4b"/>`,
  },
  {
    id: "safari",
    match: /\bsafari\b|com\.apple\.safari/i,
    glyph:
      `<circle cx="32" cy="32" r="14.5" fill="#218bff"/>` +
      `<path d="m38.5 25.5-4.3 8.7-8.7 4.3 4.3-8.7z" fill="#f4f5f7"/>` +
      `<path d="m38.5 25.5-4.3 8.7-4.4-4.4z" fill="#ff5a4f"/>`,
  },

  // Files & OS utilities
  {
    id: "files",
    match: /\b(nautilus|dolphin|thunar|nemo|pcmanfm|finder|explorer|files)\b|org\.gnome\.nautilus|org\.kde\.dolphin/i,
    glyph:
      `<path d="M18 23.5c0-2 1.6-3.5 3.5-3.5h7.6l3.1 3.3h10.3c1.9 0 3.5 1.5 3.5 3.5v14.7c0 2-1.6 3.5-3.5 3.5h-21c-1.9 0-3.5-1.5-3.5-3.5z" fill="#4c9aff"/>` +
      `<rect x="18" y="27" width="28" height="18" rx="3.2" fill="#73b3ff"/>`,
  },
  {
    id: "settings",
    match: /\b(gnome-control-center|systemsettings|settings|preferences|system preferences)\b/i,
    glyph:
      `<circle cx="32" cy="32" r="11" fill="none" stroke="#a6b0bf" stroke-width="4.5" stroke-dasharray="5.2 3.4"/>` +
      `<circle cx="32" cy="32" r="4.8" fill="#e6e9ef"/>`,
  },
  {
    id: "calculator",
    match: /\b(calculator|gnome-calculator|kcalc|calc)\b/i,
    glyph:
      `<rect x="21" y="17" width="22" height="30" rx="4.5" fill="#3a3f4b"/>` +
      `<rect x="24.5" y="20.5" width="15" height="6" rx="1.5" fill="#f4f5f7" opacity="0.85"/>` +
      `<circle cx="26.5" cy="32" r="1.8" fill="#cbd2df"/><circle cx="32" cy="32" r="1.8" fill="#cbd2df"/><circle cx="37.5" cy="32" r="1.8" fill="#ff9f2e"/>` +
      `<circle cx="26.5" cy="37.5" r="1.8" fill="#cbd2df"/><circle cx="32" cy="37.5" r="1.8" fill="#cbd2df"/><circle cx="37.5" cy="37.5" r="1.8" fill="#ff9f2e"/>` +
      `<circle cx="26.5" cy="43" r="1.8" fill="#cbd2df"/><circle cx="32" cy="43" r="1.8" fill="#cbd2df"/><circle cx="37.5" cy="43" r="1.8" fill="#ff9f2e"/>`,
  },

  // Dev tools & creative
  {
    id: "cursor",
    match: /\bcursor\b/i,
    glyph:
      `<path d="M32 16 45.5 23.8v16.4L32 48 18.5 40.2V23.8z" fill="#e9ecf1"/>` +
      `<path d="M32 16v16l13.5-8.2z" fill="#9ea6b5"/>` +
      `<path d="M32 32v16l13.5-7.8z" fill="#6b7280"/>`,
  },
  {
    id: "zed",
    match: /\bzed\b|dev\.zed\.zed/i,
    glyph:
      `<path d="M20 21h24l-18 22h18" fill="none" stroke="#3b82f6" stroke-width="4.2" stroke-linecap="round" stroke-linejoin="round"/>`,
  },
  {
    id: "windsurf",
    match: /\bwindsurf\b/i,
    glyph:
      `<path d="M18 39c4.5-6 9-9 14-9s8.5 3 14-6c-3.5 11-8.5 16-14 16s-8.5-3-14-1z" fill="#2ee5b5"/>`,
  },
  {
    id: "neovim",
    match: /\b(neovim|nvim)\b/i,
    glyph:
      `<path d="M21 19.5 27.5 15v34L21 44.5z" fill="#38bdf8"/>` +
      `<path d="M43 44.5 36.5 49V15L43 19.5z" fill="#22c55e"/>` +
      `<path d="M27.5 15 43 44.5l-6.5 4.5L21 19.5z" fill="#4ade80"/>`,
  },
  {
    id: "jetbrains",
    match: /\b(intellij|idea|pycharm|webstorm|rustrover|clion|goland|rider)\b/i,
    glyph:
      `<rect x="19" y="19" width="26" height="26" rx="4" fill="#ff4d6d"/>` +
      `<rect x="23" y="23" width="18" height="18" rx="2" fill="#191b20"/>` +
      `<path d="M26 37h8" stroke="#f4f5f7" stroke-width="2.6" stroke-linecap="round"/>`,
  },
  {
    id: "github",
    match: /\bgithub(-desktop)?\b/i,
    glyph:
      `<path d="M32 17.5a14.5 14.5 0 0 0-4.6 28.3c.7.1 1-.3 1-.7v-2.7c-4 .9-4.9-1.7-4.9-1.7-.7-1.6-1.6-2-1.6-2-1.3-.9.1-.9.1-.9 1.5.1 2.2 1.5 2.2 1.5 1.3 2.2 3.4 1.6 4.2 1.2.1-.9.5-1.6.9-2-3.2-.4-6.6-1.6-6.6-7.2 0-1.6.6-2.9 1.5-3.9-.2-.4-.7-1.8.1-3.8 0 0 1.2-.4 4 1.5a13.8 13.8 0 0 1 7.3 0c2.8-1.9 4-1.5 4-1.5.8 2 .3 3.4.1 3.8.9 1 1.5 2.3 1.5 3.9 0 5.6-3.4 6.8-6.6 7.2.5.5 1 1.4 1 2.8v4.1c0 .4.3.8 1 .7A14.5 14.5 0 0 0 32 17.5z" fill="#f4f5f7"/>`,
  },
  {
    id: "docker",
    match: /\bdocker\b/i,
    glyph:
      `<path d="M24 25h4v4h-4zm5 0h4v4h-4zm5 0h4v4h-4zm-5-5h4v4h-4zm-10 10h25c-.7 6.5-5.6 11-12.5 11-7 0-12-4.3-12.5-11z" fill="#2496ed"/>`,
  },
  {
    id: "figma",
    match: /\bfigma\b/i,
    glyph:
      `<circle cx="36.5" cy="32" r="4.5" fill="#1abcfe"/>` +
      `<path d="M27.5 18.5h4.5v9h-4.5a4.5 4.5 0 0 1 0-9z" fill="#f24e1e"/>` +
      `<path d="M32 18.5h4.5a4.5 4.5 0 0 1 0 9H32z" fill="#ff7262"/>` +
      `<path d="M27.5 27.5H32v9h-4.5a4.5 4.5 0 0 1 0-9z" fill="#a259ff"/>` +
      `<path d="M27.5 36.5H32V41a4.5 4.5 0 1 1-4.5-4.5z" fill="#0acf83"/>`,
  },
  {
    id: "obsidian",
    match: /\bobsidian\b|md\.obsidian\.obsidian/i,
    glyph:
      `<path d="m34.5 16.5-10 6.8L20 35.8l9.8 11.7 11.7-4.5 2.5-13.7z" fill="#7c3aed"/>` +
      `<path d="m34.5 16.5-3.2 15.8-1.5 15.2 11.7-4.5 2.5-13.7z" fill="#a78bfa" opacity="0.8"/>`,
  },
  {
    id: "notion",
    match: /\bnotion\b/i,
    glyph:
      `<rect x="20" y="19" width="24" height="26" rx="3" fill="#f4f5f7"/>` +
      `<path d="M26 39V25h3l6 9.5V25h3v14h-3l-6-9.5V39z" fill="#191b20"/>`,
  },
  {
    id: "t3",
    match: /\bt3(-code|code)?\b/i,
    glyph:
      `<path d="M21 22h22M32 22v20" stroke="#f4f5f7" stroke-width="4.2" stroke-linecap="round"/>` +
      `<circle cx="42" cy="39" r="3.5" fill="#ff6b57"/>`,
  },

  // Messaging & Media
  {
    id: "discord",
    match: /\bdiscord\b|com\.discordapp\.discord/i,
    glyph:
      `<path d="M40.5 22.8c-2-.9-4.1-1.5-6.2-1.8l-.8 1.6a18 18 0 0 0-3 0l-.8-1.6c-2.1.3-4.2.9-6.2 1.8-3.9 5.8-5 11.4-4.5 17 2.6 1.9 5.1 3.1 7.6 3.8l1.6-2.2c-.9-.3-1.7-.7-2.5-1.2l.6-.5c4.7 2.2 9.9 2.2 14.6 0l.6.5c-.8.5-1.6.9-2.5 1.2l1.6 2.2c2.5-.7 5-1.9 7.6-3.8.6-6.5-1-12-4.5-17z" fill="#5865f2"/>` +
      `<circle cx="27.5" cy="32.5" r="2.3" fill="#191b20"/><circle cx="36.5" cy="32.5" r="2.3" fill="#191b20"/>`,
  },
  {
    id: "slack",
    match: /\bslack\b|com\.slack\.slack/i,
    glyph:
      `<rect x="20" y="29" width="9" height="4" rx="2" fill="#36c5f0"/>` +
      `<rect x="29" y="19" width="4" height="9" rx="2" fill="#2eb67d"/>` +
      `<rect x="35" y="29" width="9" height="4" rx="2" fill="#ecb22e"/>` +
      `<rect x="29" y="36" width="4" height="9" rx="2" fill="#e01e5a"/>`,
  },
  {
    id: "telegram",
    match: /\btelegram\b|org\.telegram\.desktop/i,
    glyph:
      `<circle cx="32" cy="32" r="14.5" fill="#29a9eb"/>` +
      `<path d="m40 24.5-17.5 6.8 5.2 2 2 6.2 3.1-3.3 5.2 3.8z" fill="#f4f5f7"/>`,
  },
  {
    id: "whatsapp",
    match: /\bwhatsapp\b/i,
    glyph:
      `<path d="M32 17.5a14 14 0 0 0-12.1 21L18 46l7.7-1.9A14 14 0 1 0 32 17.5z" fill="#25d366"/>` +
      `<path d="M27.3 25.5c-.4-.9-.9-.9-1.3-.9h-1.1c-.4 0-1 .2-1.5.7-.5.6-2 1.9-2 4.7s2 5.4 2.3 5.8c.3.4 3.9 6.2 9.6 8.4 4.7 1.8 5.7 1.5 6.7 1.4 1-.1 3.3-1.4 3.8-2.7.4-1.3.4-2.4.3-2.7-.2-.2-.5-.4-1.1-.7s-3.3-1.6-3.8-1.8c-.5-.2-.9-.3-1.3.3-.4.6-1.5 1.8-1.8 2.2-.3.4-.7.4-1.2.1-.6-.3-2.4-.9-4.5-2.8-1.7-1.5-2.8-3.3-3.1-3.9-.3-.6 0-.9.2-1.2.3-.3.6-.7.9-1 .3-.3.4-.6.6-1 .2-.4.1-.7 0-1z" fill="#191b20"/>`,
  },
  {
    id: "mail",
    match: /\b(thunderbird|geary|apple-?mail|mail)\b|com\.apple\.mail/i,
    glyph:
      `<rect x="18" y="21" width="28" height="22" rx="4" fill="#3b82f6"/>` +
      `<path d="M20 23.5 32 33l12-9.5" fill="none" stroke="#f4f5f7" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/>`,
  },
  {
    id: "vlc",
    match: /\bvlc\b|org\.videolan\.vlc/i,
    glyph:
      `<path d="M28.5 18h7l6 24h-19z" fill="#ff7a00"/>` +
      `<path d="M25.5 29h13l1.3 5.2H24.2z" fill="#f4f5f7"/>` +
      `<rect x="19" y="41" width="26" height="4.5" rx="2" fill="#ff7a00"/>`,
  },
  {
    id: "steam",
    match: /\bsteam\b|com\.valvesoftware\.steam/i,
    glyph:
      `<circle cx="32" cy="32" r="14.5" fill="#2a475e"/>` +
      `<circle cx="37" cy="27" r="4.8" fill="none" stroke="#f4f5f7" stroke-width="2.5"/>` +
      `<circle cx="26.5" cy="36.5" r="3.6" fill="none" stroke="#f4f5f7" stroke-width="2.4"/>` +
      `<path d="m28.5 34.2 5.2-4.6" stroke="#f4f5f7" stroke-width="3" stroke-linecap="round"/>`,
  },
  {
    id: "music",
    match: /\b(music|apple-?music|rhythmbox|elisa|amberol)\b|com\.apple\.music/i,
    glyph:
      `<circle cx="32" cy="32" r="14.5" fill="#fa2d48"/>` +
      `<path d="M27 38V25l12-2.5V35" fill="none" stroke="#f4f5f7" stroke-width="2.8" stroke-linecap="round" stroke-linejoin="round"/>` +
      `<circle cx="24.5" cy="38" r="2.8" fill="#f4f5f7"/><circle cx="36.5" cy="35" r="2.8" fill="#f4f5f7"/>`,
  },
];

const encodedCache = new Map<string, string>();

function toDataUrl(entry: PackEntry): string {
  const hit = encodedCache.get(entry.id);
  if (hit) return hit;
  const svg = `${SQUIRCLE_OPEN}${entry.glyph}${SQUIRCLE_CLOSE}`;
  const url = `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
  encodedCache.set(entry.id, url);
  return url;
}

export function normalizePack(pack?: string | null): IconPack {
  return pack === "pier" ? "pier" : "system";
}

/**
 * Returns a Pier Icon Pack SVG data URL matching `target` when a bundled glyph exists, or `null`
 * so the caller falls back to the system/native icon.
 */
export function resolvePackIcon(target: PackTarget): string | null {
  const candidates = [target.aumid, target.id, target.exe, target.target, target.iconKey, target.name]
    .filter((v): v is string => Boolean(v && v.trim()))
    .map((v) => v.trim());
  for (const raw of candidates) {
    const base = raw.split(/[\\/]/).pop() ?? raw;
    for (const candidate of [raw, base]) {
      const match = PACK_ENTRIES.find((entry) => entry.match.test(candidate));
      if (match) return toDataUrl(match);
    }
  }
  return null;
}

export const PACK_ICON_IDS = PACK_ENTRIES.map((e) => e.id);
