# Awakened Warframe Trade

A fast, lightweight desktop trade companion and in-game OCR overlay for **Warframe**, built with **Tauri v2**, **Rust**, **React 19**, **TypeScript**, and bundled **SQLite**.

## Features

- **In-Game Price-Check Overlay (`Alt+D`):** Hover any Mod, Riven, Arcane, or Prime part in Warframe to price-check live Warframe.market orders, 24h/SMA sales averages, and Riven stat grades without tabbing out. Works without signing in.
- **Void Fissure Relic Helper:** Automatically detects Relic reward screens and shows click-through Platinum SMA + Ducat comparisons (`BEST PLAT`, `BEST DUCATS`, or Platinum-to-Gold gradient when best in both).
- **Riven & Lich / Sister Auctions:** Search Riven, Kuva Lich, and Tenet Sister contracts with stat grade filters, roll layout filters, instant whisper copy, and in-app Warframe.market DMs.
- **My Orders & Auto-Bump:** Create, edit, mark sold, and auto-price listings using Competitive Undercut or SMA (with optional Pretty Number rounding to multiples of 5 and rate-limit-safe Auto-Bump).
- **In-App Warframe.market Direct Messages:** Read, reply, favorite contacts, and start new WFM conversations directly inside the app with desktop notifications and Recent Contact History.
- **In-Game Automation (`EE.log`):** Adaptive Warframe.market status (Online in Game in hubs, Offline in missions), Manual Status control, AFK Auto-Offline, Do Not Disturb, Trade History logging, and System Tray support.
- **2-Color Theme Engine:** Built-in **Obsidian** (default), **Orokin Gold**, **Void Amethyst**, **Corpus Cyan**, **Daylight**, plus a **Custom** 2-color theme editor synced live across Dashboard and Overlays.
- **GitHub Auto-Updater:** Checks your GitHub Releases on startup and installs new releases directly from the app.

## Project Architecture

```text
src/
  api/            Typed Tauri IPC client
  controllers/    Pure TypeScript state & IPC hooks (no JSX)
  components/     Declarative React views grouped by feature (dashboard, auctions, overlay, common)
  styles/         Modular CSS stylesheets (base, dashboard, auctions, overlay)
  types/          Shared TypeScript interfaces
  utils/          Pure helpers (theme generator, Riven grading, whisper builders)

src-tauri/
  src/
    commands/     Tauri IPC command handlers split by domain
    db/           Modular SQLite persistence (cache, models, auth_store, riven_store, settings_store, history_store)
    market/       Warframe.market v1/v2 REST & WebSocket client
    ocr/          Card detector, PaddleOCR runner, mod/Riven/rank parsers
    platform/     OS screen capture, global hotkeys, window management
    ee_log.rs     Warframe EE.log watcher & trade/whisper parser
    updater.rs    GitHub Releases auto-updater
  tests/          Dedicated Rust integration & unit tests
```

## Development

### Prerequisites
- [Node.js](https://nodejs.org/) 20+
- [Rust](https://rustup.rs/) stable toolchain
- Windows 10/11 (WebView2 is preinstalled on Windows 10/11)

### Run Locally
```bash
npm install
npm run tauri dev
```

### Build Production Installer
```bash
npm run tauri build
```

## Publishing & Enabling Auto-Updates on GitHub

1. Set your GitHub repository slug (`"your-username/your-repo"`) in [`src-tauri/src/updater.rs`](src-tauri/src/updater.rs):
   ```rust
   pub const GITHUB_REPO: &str = "your-username/awakened-warframe-trade";
   ```
2. Push your repository to GitHub.
3. Bump the version in `package.json`, `src-tauri/Cargo.toml`, and `src-tauri/tauri.conf.json`, then push a version tag:
   ```bash
   git tag v0.1.0
   git push origin v0.1.0
   ```
4. The included [`.github/workflows/release.yml`](.github/workflows/release.yml) workflow automatically builds the Windows installers (`.exe` / `.msi`) and publishes a GitHub Release that the app's auto-updater will detect and install.

## Troubleshooting

- **Cloudflare WARP / VPN users:** Cloudflare may challenge shared WARP exit IPs on `api.warframe.market`. Add `warframe.market` and `api.warframe.market` to **WARP → Preferences → Advanced → Configure Split Tunnels → Exclude IPs and domains**.

## License

[MIT](LICENSE)
