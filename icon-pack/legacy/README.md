# Legacy Pier icon set

These are the 32 icons from the previous inline `src/lib/iconPack.ts` pack, extracted before Pier switched to the new generated pack.

- `old-icons/<id>.svg` — standalone 64×64 SVG of each old icon, including the old gradient squircle background.
- `old-icons.json` — old icon IDs and their match regexes.

## Old ID coverage in the new pack

The new pack now lives in `icon-pack/pack/` (`original/dark`, `original/white`, `mono-dark`, `mono-white`) and is wired into Pier via `src/lib/packIcons.generated.ts`.

Mapped one-to-one: VS Code, Spotify, Terminal, Brave, Firefox, Chrome, Edge, Arc, Safari, Files, Settings, Calculator, Cursor, Zed, Windsurf, Neovim, Docker, Figma, Obsidian, Notion, Discord, Slack, Telegram, WhatsApp, VLC, Steam, Music.

Aliases / replacements:
- `zen` → `zen-browser`
- `github` → `github-desktop`
- `jetbrains` → dedicated JetBrains app entries (`intellij-idea`, `goland`, `webstorm`, `datagrip`, `phpstorm`, `clion`, `rider`, `rustrover`, `jetbrains-toolbox`)
- `mail` → Thunderbird/Gmail entries (Geary and Apple Mail fall back to Thunderbird)
- `t3` → T3 Code mark generated from the installed T3 Code app icon

Select the pack in Pier under **Settings → Appearance → Icon pack**: **System**, **Original**, **Mono Dark**, or **Mono White**.
