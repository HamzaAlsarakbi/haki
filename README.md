# Haki

Self-hosted Levantine Arabic TV subtitle pipeline for Plex and YouTube.

Haki separates media processing from language inference:

- **Server (`crates/haki-server`):** Single-tenant Rust HTTP server (Axum + SQLite WAL + embedded Svelte 5 UI). Owns Plex discovery, HTTP subtitle upload (`.en.srt` and `.ar.srt`), YouTube ingest, editable show glossaries, silence-aware audio slicing, and chunk leases.
- **Connector (`connector/`):** Thin TypeScript stdio MCP server (`haki-connector`) exposing 9 contract-backed tools, SHA-256 audio staging, and the bundled Levantine subtitling guide (`runtime/haki-subtitling/SKILL.md`).
- **Node (`haki-node`):** Parallel local daemon polling `/api/v1/chunks/claim`, driving 5 concurrent headless `agy --effort low` sessions across Step 1 transcription and Step 2 translation, and reporting usage runs.
- **Web UI (`web/`):** Svelte 5 dashboard compiled into `web/dist/` and embedded directly inside the `haki` binary for 1-button Plex subtitling, live chunk progress, glossary approval, and cue editing.

## Layout

- `crates/haki-core`: Shared `/api/v1/` contract types (`0.1.0`) and SRT rendering.
- `crates/haki-server`: Axum HTTP server (`haki`) binding `127.0.0.1:8080` behind Tailscale Serve HTTPS.
- `connector/`: `@hamza/haki-connector` (`haki-connector` stdio MCP server and `haki-node` worker daemon).
- `web/`: Svelte 5 + Vite 6 frontend.
- `deploy/`: `systemd --user` unit templates for `haki-server` and `haki-node`.
- `assets/logo/`: Vector Haki mark (`haki-mark.svg`).
- `docs/CONTRACT.md`: Versioned `/api/v1/` HTTP contract and 9-tool MCP specification.
- `docs/BRAND.md`: Damascus palette tokens and logo motion states.

## Configuration

Create `.env` in the repository root:

```sh
PLEX_URL=http://<plex-tailscale-ip>:32400
PLEX_TOKEN=<x-plex-token>
HAKI_WORKER_TOKEN=<random-hex-token>
```

## Build and test

```sh
# 1. Build embedded Svelte 5 UI first
cd web && npm install && npm run check && npm run build && cd ..

# 2. Typecheck and test connector + node daemon
cd connector && npm install && npm run typecheck && npm test && cd ..

# 3. Test and build release Rust binary
cargo test
cargo build --release --bin haki
```

## Deploy on Linux with systemd and Tailscale Serve

```sh
install -m 755 target/release/haki ~/.local/bin/haki
install -m 644 deploy/haki-server.service deploy/haki-node.service ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now haki-server haki-node
tailscale serve --bg http://127.0.0.1:8080
```
