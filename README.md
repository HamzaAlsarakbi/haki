# Haki

Self-hosted Levantine Arabic TV subtitle pipeline for Plex and YouTube.

Haki splits media processing from language inference:

- **Server (`crates/haki-server`):** Single-tenant Rust HTTP server over Tailscale. Owns Plex discovery, subtitle injection (`.en.srt` and `.ar.srt`), YouTube ingest, show glossaries, audio extraction, silence-aware chunking, forced alignment, and chunk leases. Holds no LLM API keys or provider SDKs.
- **Connector (`connector/`):** Thin TypeScript stdio MCP server (`haki-connector`) exposing 9 contract-backed tools, local SHA-256 audio staging, and the bundled Levantine subtitling guide (`runtime/haki-subtitling/SKILL.md`).
- **Node (`haki-node`):** Unattended local daemon polling `/api/v1/chunks/claim`, fanning out parallel headless `agy --effort low` sessions, and reporting `stream-json` usage back to the server.
- **Web UI (`web/`):** Tailscale dashboard for 1-button Plex episode subtitling, live progress, and glossary editing.

## Layout

- `crates/haki-core` — Shared `/api/v1/` contract types (`0.1.0`) and SRT formatting/parsing.
- `crates/haki-server` — Axum HTTP server (`haki serve --bind <tailscale-ip>:8080`).
- `connector/` — `@hamza/haki-connector` (`haki-connector` stdio MCP server and `haki-node` daemon).
- `assets/logo/` — Vector Haki mark (`haki-mark.svg`).
- `docs/CONTRACT.md` — Versioned `/api/v1/` HTTP contract and 9-tool MCP specification.
- `docs/BRAND.md` — Damascus palette tokens and logo motion states.

## Development

```sh
# Rust server and core crates
cargo test

# TypeScript MCP connector and node
cd connector
npm install
npm run typecheck
npm test
```
