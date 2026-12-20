<p align="center">
  <img src="docs/icon.png" width="96" height="96" alt="">
</p>

<h1 align="center">DebridDownloader</h1>

<p align="center">
  <strong>Downloads that pick up where you left off.</strong><br>
  One queue for your files on macOS, Windows and Linux.
</p>

[![Latest release](https://img.shields.io/github/v/release/CasaVargas/DebridDownloader?label=release)](https://github.com/CasaVargas/DebridDownloader/releases/latest)
[![Downloads](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2FCasaVargas%2FDebridDownloader%2Fbadges%2Fdownloads.json)](https://github.com/CasaVargas/DebridDownloader/releases)
[![License: GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-blue)](LICENSE)

<p align="center">
  <a href="#download"><b>Download</b></a> ·
  <a href="#getting-started">Get started</a> ·
  <a href="#docker-headless-server">Docker</a> ·
  <a href="https://casavargas.app/DebridDownloader/">Website</a> ·
  <a href="https://github.com/CasaVargas/DebridDownloader/releases">Release notes</a>
</p>

Connect [Real-Debrid](https://real-debrid.com), [TorBox](https://torbox.app), [Premiumize](https://premiumize.me) or [AllDebrid](https://alldebrid.com). Choose the files you want, then follow each connection as it downloads. The app is free and open source. You’ll need a provider account.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screens/downloads-dark.png">
  <img src="docs/screens/downloads-light.png" width="100%" alt="Two Linux installers downloading, two paused and two queued. The selected file shows progress across four connections.">
</picture>

## Inside the app

**Search your trackers.** Sort by name, source, size, seeders or date. Press <kbd>Enter</kbd> to open the highlighted result. The examples below use sample Linux installers.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screens/search-dark.png">
  <img src="docs/screens/search-light.png" width="100%" alt="Search results for Linux sorted by size, with the largest installer first.">
</picture>

<details>
<summary><strong>Torrents</strong> · Inspect a ready torrent and choose files</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screens/torrents-dark.png">
  <img src="docs/screens/torrents-light.png" width="100%" alt="A ready Ubuntu torrent selected, with its size, files and download action in the details panel.">
</picture>

</details>

<details>
<summary><strong>Settings</strong> · Choose a theme, accent color and default sort order</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screens/settings-dark.png">
  <img src="docs/screens/settings-light.png" width="100%" alt="General settings with startup options, torrent sort order and six accent colors.">
</picture>

</details>

## Features

**Downloads that don't start over**
- Multiple connections per file (4 by default, up to 16)
- Resumes after dropped connections, app restarts, and crashes
- Expired debrid links refresh automatically
- Pause, resume, and retry, for one download or all of them
- One app-wide speed limit and concurrent-download limit
- Waits for the network to come back instead of failing

**A native interface**
- Light, dark, or follow your system, with six accent colors
- The same clean layout on macOS, Windows, and Linux
- Keyboard shortcuts for everything common, with ⌘ on macOS and Ctrl elsewhere
- Closing the window keeps downloads running in the tray

**Everything around the download**
- Add magnets or `.torrent` files, pick files, and set it as your default magnet handler
- Connect Torznab, Prowlarr, Jackett or TPB-style JSON sources in **Settings → Search** and check what’s already cached
- A watch list that finds new releases and adds or notifies automatically
- Download a ZIP's or RAR's contents straight into folders, with no extract step afterwards: the archive is read remotely with byte-range requests and each file is pulled out on its own (choose which files, too)
- Auto-extract archives and sort movies and shows into library folders (with TMDB lookups)
- Plex, Jellyfin, and Emby rescans when downloads finish
- rclone remotes as download destinations
- Plain-language error messages from your provider
- A headless server edition with the same interface in a browser, as a [Docker image](#docker-headless-server) for a NAS or home server
- Tokens stored in macOS Keychain, Windows Credential Manager, or Secret Service
- Signed and notarized macOS builds, signed Windows installers, and in-app updates

## Download

| Platform | Build |
|---|---|
| macOS (Apple Silicon, macOS 11+) | `.dmg` |
| Windows 10+ (x64 and ARM64) | `.exe` installer |
| Linux (x64 and ARM64) | `.deb`, `.AppImage`, `.rpm` |
| Linux, Flatpak (x64 and ARM64) | see [Flatpak](#flatpak) |
| Docker and Unraid (amd64 and arm64) | `ghcr.io/casavargas/debriddownloader`, see [Docker](#docker-headless-server) |

Get them from the [website](https://casavargas.app/DebridDownloader/#download) or the [latest release](https://github.com/CasaVargas/DebridDownloader/releases/latest). You'll need a Real-Debrid, TorBox, Premiumize, or AllDebrid account.

### Flatpak

```sh
flatpak install --user https://casavargas.app/DebridDownloader/flatpak/DebridDownloader.flatpakref
flatpak run app.casavargas.DebridDownloader
```

This installs from our own signed repository and sets it up as a remote, so `flatpak update` and your software center keep the app current. Runtimes come from Flathub, which is added for you if it is missing. The `.flatpak` files on the [latest release](https://github.com/CasaVargas/DebridDownloader/releases/latest) set up the same remote, if you would rather download a file.

## Getting started

1. Install and open DebridDownloader.
2. Connect your provider:
   - **Real-Debrid:** sign in with OAuth, or paste a token from [real-debrid.com/apitoken](https://real-debrid.com/apitoken)
   - **TorBox:** paste your API key from [torbox.app](https://torbox.app). Your account details show your plan.
   - **Premiumize:** paste your API key from [premiumize.me/account](https://www.premiumize.me/account)
   - **AllDebrid:** paste an API key from [alldebrid.com/apikeys](https://alldebrid.com/apikeys/)
3. Add a torrent with <kbd>⌘</kbd>/<kbd>Ctrl</kbd> <kbd>N</kbd>, then download it once your provider has it ready.
4. Optional: add tracker sources in **Settings → Search** to search from inside the app.

### Keyboard shortcuts

<kbd>⌘</kbd> on macOS, <kbd>Ctrl</kbd> on Windows and Linux.

| Shortcut | Action |
|---|---|
| <kbd>⌘</kbd> <kbd>K</kbd> | Search |
| <kbd>⌘</kbd> <kbd>N</kbd> | Add a torrent |
| <kbd>⌘</kbd> <kbd>,</kbd> | Settings |
| <kbd>⌘</kbd> <kbd>R</kbd> | Refresh |
| <kbd>⌘</kbd> <kbd>I</kbd> | Show or hide the details panel |
| <kbd>1</kbd>–<kbd>4</kbd> | Torrents, Downloads, Completed, Watch List |
| <kbd>/</kbd> | Filter the current list |
| <kbd>↑</kbd> <kbd>↓</kbd> / <kbd>Enter</kbd> | Select / run the default action |
| <kbd>Space</kbd> | Pause or resume the selected download |
| <kbd>Delete</kbd> | Remove or cancel the selection |
| <kbd>Esc</kbd> | Close the panel or dialog |

## Legal

DebridDownloader is a download manager for paid debrid services. It:

- talks to the official [Real-Debrid](https://api.real-debrid.com/), [TorBox](https://api.torbox.app), Premiumize, and [AllDebrid](https://docs.alldebrid.com) APIs;
- ships with **no tracker sources**, so users add their own;
- does not host, index, or distribute any content;
- works like other download managers such as JDownloader or aria2.

It's a neutral tool. Users are responsible for how they use it and which sources they configure. The developers don't endorse or encourage piracy.

## Docker (headless server)

The same download engine runs without a window as `debriddownloader-headless`, serving the browser UI and the HTTP API on one port. It ships as a slim image (no GTK or webkit) for amd64 and arm64 at `ghcr.io/casavargas/debriddownloader`, published with each release. The server inside runs as a non-root user (`PUID`/`PGID`, `1000:1000` by default).

```bash
docker run -d --name debriddownloader \
  -p 8777:8777 \
  -v debriddownloader-config:/config \
  -v /path/to/downloads:/downloads \
  -e DEBRIDDOWNLOADER_SECRET_SERVER_AUTH_TOKEN=pick-a-long-random-token \
  --restart unless-stopped \
  ghcr.io/casavargas/debriddownloader:latest
```

Then:

1. Open `http://<host>:8777/` and paste the token.
2. Sign in to your debrid provider in the web UI. Its token is saved in `/config`.
3. Add a magnet or a `.torrent` file. Downloads land in the folder you mounted at `/downloads`.

The same thing with Docker Compose:

```yaml
services:
  debriddownloader:
    image: ghcr.io/casavargas/debriddownloader:latest
    container_name: debriddownloader
    ports:
      - "8777:8777"
    volumes:
      - debriddownloader-config:/config
      - /path/to/downloads:/downloads
    environment:
      DEBRIDDOWNLOADER_SECRET_SERVER_AUTH_TOKEN: pick-a-long-random-token
      PUID: "1000"
      PGID: "1000"
    restart: unless-stopped

volumes:
  debriddownloader-config:
```

To update, pull the new image and recreate the container (`docker compose pull && docker compose up -d`); settings and unfinished downloads are kept in `/config`. Tags are `latest` and each version number, such as `1.8.0`.

**Unraid:** the Community Applications template is [`docker/unraid/debriddownloader.xml`](docker/unraid/debriddownloader.xml), published through [debriddownloader-unraid](https://github.com/CasaVargas/debriddownloader-unraid). It sets `PUID`/`PGID` to `99`/`100` and asks for the token.

To build the image yourself: `docker build -t debriddownloader .` from a checkout. `GET /health` answers `200` without a token, for health checks.

| Volume | What's in it |
|---|---|
| `/config` | The data dir: `settings.json`, `downloads.json` (download state, resumes after a restart) and `secrets.json` (your provider token and the server token, mode `0600`). |
| `/downloads` | The default download folder. On first start, with no `settings.json` yet, it's written into the settings; change it later in **Settings → Downloads** (a path inside the container). |

| Env var | Default in the image | What it does |
|---|---|---|
| `DEBRIDDOWNLOADER_SECRET_SERVER_AUTH_TOKEN` | none | The token for the UI and API. If unset, one is generated on first start and saved in `/config/secrets.json` under `server.auth_token`. When set, the env var wins over the file. |
| `PUID` / `PGID` | `1000` / `1000` | The user and group the server runs as and files are written as. Unraid uses `99` / `100`. |
| `DEBRIDDOWNLOADER_BIND` | `0.0.0.0` | Listen address inside the container. |
| `DEBRIDDOWNLOADER_PORT` | `8777` | Listen port; change the `-p` mapping to match. |

The container starts as root, makes the top level of `/config` and `/downloads` owned by `PUID:PGID`, then runs the server as that user. Set `PUID` and `PGID` to the owner of your downloads folder. With `--user $(id -u):$(id -g)` it skips that step, so both mounts must already be writable by that user. Put the port behind a reverse proxy with TLS (or a VPN such as Tailscale) before exposing it beyond your LAN.

## Development

**Prerequisites:** [Node.js](https://nodejs.org) 22+ and [Rust](https://rustup.rs) stable.
- macOS: `xcode-select --install`
- Linux: `sudo apt install libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf`
- Windows: [WebView2](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) (preinstalled on Windows 10/11)

```bash
git clone https://github.com/CasaVargas/DebridDownloader.git
cd DebridDownloader
npm install
npm run tauri dev        # app with hot reload
```

| Task | Command |
|---|---|
| Frontend tests (Vitest) | `npm test` |
| Rust tests (download engine) | `cargo test --manifest-path src-tauri/Cargo.toml` |
| Type check | `npx tsc --noEmit` |
| Production build | `npm run tauri build` |
| Docker image smoke and persistence check | `docker build -t debriddownloader . && bash scripts/docker-smoke.sh debriddownloader` |

Installers land in `src-tauri/target/release/bundle/`. CI runs the tests on every pull request.

### Architecture

A Tauri v2 app: a React 19 + TypeScript + Tailwind v4 frontend in `src/` talks to a Rust backend in `src-tauri/` over Tauri IPC.

| Path | What it is |
|---|---|
| `src-tauri/src/engine/` | The download engine. One actor owns every job; transfers write `{file}.part` with segmented `Range` requests and crash-safe checkpoints, persisted to `downloads.json`. No Tauri dependencies. |
| `src-tauri/src/engine_host.rs` | Connects the engine to Tauri: events, provider link refresh, rclone. |
| `src-tauri/src/providers/` | Real-Debrid, TorBox, Premiumize, and AllDebrid clients behind one `DebridProvider` trait. |
| `src-tauri/src/commands/` | IPC command handlers. |
| `src-tauri/src/scrapers/` | Tracker search. |
| `src/styles/tokens.css` | Every color, size, and spacing value in one place. |
| `src/components/ui/` | Shared, accessible UI components. |
| `src/pages/` | One file per screen; Settings is split into `src/pages/settings/`. |

Design docs live in [`specs/`](specs/). [`AGENTS.md`](AGENTS.md) has the conventions for contributors.

## License

GPL-3.0. See [LICENSE](LICENSE).

## More from Casa Vargas

- **[Nimbus](https://github.com/CasaVargas/Nimbus):** every cloud you use in one Mac window and in Finder, built on rclone. Free and open source
- **[Deckle](https://github.com/CasaVargas/deckle):** a morning newspaper for your Kindle, Kobo or reMarkable, built on your own computer. Free and open source
- **[Unanchored](https://github.com/CasaVargas/Unanchored):** keeps a stock AnkerMake M5 3D printer usable without the vendor's servers. Free, open source and experimental
- **[Beltr](https://beltr.app):** AI karaoke for Windows, macOS, and Linux
- **[OneScribe](https://getonescribe.app):** an on-device document scanner for iOS
- **[casavargas.app](https://casavargas.app):** all projects
