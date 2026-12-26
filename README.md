<div align="center">

<img src="assets/logo/haki-mark.svg" alt="Haki interlocking Damascus Qashani star logo" width="108" height="108" />

# Haki · حكي

**Self-hosted Levantine Arabic TV subtitle pipeline for Plex and YouTube.**

Rust HTTP server with an embedded Svelte 5 UI, silence-aware audio slicing, per-show character glossaries, and a 9-tool MCP worker pipeline.

<p>
  <a href="https://haki-demo.hamzaalsarakbi.com"><img src="https://img.shields.io/badge/Live_Demo-Try_Haki-C8963E?style=for-the-badge&logo=cloudflareworkers&logoColor=0E1214" alt="Try Live Interactive Demo" /></a>
</p>

<p>
  <img src="https://img.shields.io/badge/Rust-2024_Edition-141A1D?style=flat-square&logo=rust&logoColor=EDE6D6" alt="Rust 2024 Edition" />
  <img src="https://img.shields.io/badge/Axum-0.8-0B635B?style=flat-square" alt="Axum 0.8" />
  <img src="https://img.shields.io/badge/Svelte-5-C8963E?style=flat-square&logo=svelte&logoColor=0E1214" alt="Svelte 5" />
  <img src="https://img.shields.io/badge/SQLite-WAL-141A1D?style=flat-square&logo=sqlite&logoColor=EDE6D6" alt="SQLite WAL" />
  <img src="https://img.shields.io/badge/MCP-9_Tools-0B635B?style=flat-square" alt="MCP 9 Tools" />
  <img src="https://img.shields.io/badge/License-MIT-253237?style=flat-square" alt="MIT License" />
</p>

<p>
  <a href="https://haki-demo.hamzaalsarakbi.com">Live demo</a> ·
  <a href="#interface">Interface</a> ·
  <a href="#levantine-translation-examples">Translation examples</a> ·
  <a href="#architecture-and-security-boundary">Architecture</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="docs/CONTRACT.md">API contract</a>
</p>

</div>

<br />

<img src="assets/screenshots/pipeline-live.png" alt="Haki dashboard running parallel Arabic transcription and English translation across Abu Janti episodes with completed subtitles injected into Plex" width="100%" />

## Why Haki exists

Off-the-shelf speech recognition and machine translation tools flatten Syrian and Levantine dialogue into awkward Modern Standard Arabic and translate Damascene idioms word for word. Character names drift in spelling from scene to scene, and exporting subtitles into a home media library still takes manual file shuffling.

Haki splits media processing from language inference. A single Rust binary handles Plex discovery, silence-aware audio slicing, SQLite state, show glossaries, and direct Plex subtitle upload while holding zero LLM API keys. Parallel worker nodes pull SHA-256 verified audio chunks over a scoped HTTP contract, transcribe colloquial Levantine Arabic verbatim, translate with sliding context windows, and push dual `.ar.srt` and `.en.srt` tracks straight back into Plex.

## Production throughput

Measured on real 42 to 51 minute Syrian TV episodes processed with 5 concurrent `haki-node` workers on Linux:

| Show | Episode | Duration | Generated cues | Wall time | Output |
| --- | --- | --- | --- | --- | --- |
| Regret (`الندم`) | S01E01 | 42m 22s | 350 cues | 186.6s | `.en.srt` and `.ar.srt` in Plex |
| Those Who Fall in Love (`أهل الغرام`) | S01E11 | 50m 51s | 602 cues | 191.3s | `.en.srt` and `.ar.srt` in Plex |
| Abu Janti (`أبو جانتي`) | S01E10 | 46m 20s | 636 cues | 225.4s | `.en.srt` and `.ar.srt` in Plex |
| Abu Janti (`أبو جانتي`) | S01E11 | 46m 07s | 548 cues | 312.8s | `.en.srt` and `.ar.srt` in Plex |

## Interface

The web dashboard compiles into static Svelte 5 assets and embeds directly inside the `haki` binary via `rust-embed`. You can try the [interactive Cloudflare Workers demo](https://haki-demo.hamzaalsarakbi.com) in the browser to queue simulated episodes, watch the live chunk ribbon progress, approve discovered glossary characters, edit bilingual cues, and export `.srt` files.

### Live chunk pipeline

The hero view above tracks each episode through audio preparation, Step 1 Arabic transcription, Step 2 English translation, and Plex upload. Each tile in the chunk ribbon maps to an individual silence-cut segment, and the sidebar exposes pause and resume controls for `haki-node` without dropping active leases.

### Bilingual cue inspector

Inspect any finished episode line by line with a cinema preview, live reading speed in characters per second, right-to-left Arabic source text, inline English editing, direct SRT downloads, and one-click re-injection into Plex.

<img src="assets/screenshots/cue-inspector.png" alt="Haki bilingual cue inspector showing Abu Janti S01E10 cinema preview at 10 CPS with editable English subtitles beside Arabic source dialogue" width="100%" />

### Show glossary and character auto-discovery

Workers propose newly heard character names during transcription. Approving discovered entries locks consistent English spelling across every subsequent episode and chunk boundary.

<img src="assets/screenshots/show-glossary.png" alt="Haki show glossary showing seven auto-discovered characters from Regret ready for one-click approval" width="100%" />

## Levantine translation examples

Real output from *Abu Janti* (`أبو جانتي`) and *Regret* (`الندم`) shows how Haki keeps spoken dialect intact in Arabic and produces natural TV dialogue in English:

| Spoken Arabic | Register | Literal gloss | Haki English subtitle |
| --- | --- | --- | --- |
| `ولي عالكسرة إن شاء الله.` | Damascene idiom | Woe upon the breaking, God willing. | `Ugh, what a letdown!` |
| `إي والله يا سوسو، ورقة خسة.` | Colloquial Syrian | Yes by God O Susu, a lettuce leaf. | `I swear, Susu, a lettuce leaf.` |
| `لك أنا بعرف الواحد إذا حب وعشق بيهدي` | Colloquial Syrian | To you I know the one if he loved and adored he gifts | `When a guy's in love, he gifts...` |
| `إيه بس مو خسة!` | Colloquial Syrian | Yes but not a lettuce! | `not a lettuce!` |
| `إلى أين وصلنا يا الله؟` | Literary narration | To where have we arrived, O God? | `Where have we ended up, God?` |

## Architecture and security boundary

The server never stores model credentials or provider SDKs, and worker nodes never see Plex tokens or admin routes.

```mermaid
flowchart LR
  Plex["Plex Media Server"] -->|HTTP media stream + SRT upload| Server
  YouTube["YouTube (yt-dlp)"] -->|Audio ingest| Server

  subgraph Core["haki binary (Rust · Axum · SQLite WAL)"]
    Server["API + Media Prep\nffmpeg silence slicing\nShow glossaries · Chunk leases"]
    UI["Embedded Svelte 5 UI\nrust-embed"]
    Server --- UI
  end

  Tailscale["Tailscale Serve HTTPS"] -->|Loopback 127.0.0.1:8080| UI
  Server <-->|"Scoped Bearer /api/v1/\nchunks:work · SHA-256 MP3"| Node["haki-node\n5x parallel workers"]
  Server <-->|"Scoped Bearer /api/v1/\n9 MCP tools"| MCP["haki-connector\nStdio MCP server"]
```

### Component ownership

| Component | Owns | Never holds |
| --- | --- | --- |
| `haki` server (`crates/haki-server`) | Plex discovery, `ffmpeg` and `yt-dlp` ingest, silence chunking, SQLite WAL state, show glossaries, chunk leases, SRT export, Plex upload, embedded Svelte 5 UI | LLM API keys, provider SDKs, model credentials |
| `haki-connector` (`connector/`) | Stdio MCP server with 9 contract-backed tools, `/api/v1/meta` version check, SHA-256 audio staging cache, bundled `haki-subtitling` guide | Database, Plex token, admin scopes |
| `haki-node` (`connector/`) | Polling `/api/v1/chunks/claim`, parallel headless `agy --effort low` workers, `stream-json` usage reporting, pause and backoff handling | Plex token, admin scopes |

## Pipeline stages

1. **Audio extraction and silence slicing.** `crates/haki-server/src/media.rs` pulls audio over HTTP with reconnects and passes `X-Plex-Token` through `ffmpeg -headers` so tokens stay out of URLs and logs. It transcodes to 48 kbps 16 kHz mono MP3, runs `silencedetect=n=-32dB:d=0.6`, and picks the strongest silence pause inside each 200 to 295 second window around a 255 second target.
2. **Step 1 Arabic transcription.** `haki-node` claims leased chunks across up to 5 concurrent workers, verifies each audio file against `X-Content-SHA256`, transcribes Levantine dialogue verbatim without rewriting into Modern Standard Arabic, and proposes new characters for the show glossary.
3. **Step 2 English translation.** `haki-node` translates batched cues with surrounding previous and next cue context plus the approved show glossary, targeting at most 2 lines per cue, 42 characters per line, and 17 to 20 characters per second.
4. **SRT render and Plex upload.** `crates/haki-core/src/srt.rs` renders `.ar.srt` and `.en.srt`, uploads both tracks into Plex, and triggers a library metadata refresh.

Read [docs/CONTRACT.md](docs/CONTRACT.md) for all endpoint payloads, token scopes, and MCP tool contracts.

## Visual identity

Haki uses a Damascus architectural palette defined in [docs/BRAND.md](docs/BRAND.md) paired with an interlocking 8-point Qashani star framing 3 Kufic-beveled acoustic bars ([assets/logo/haki-mark.svg](assets/logo/haki-mark.svg)). The SVG mark transitions across 5 CSS motion states for boot unfold, active transcription, audio prep orbital pulse, Plex completion bloom, and navbar brass glint.

| Token | Swatch | Role |
| --- | --- | --- |
| `--haki-basalt` | ![#0E1214](https://img.shields.io/badge/-0E1214-0E1214?style=flat-square) | Ablaq volcanic basalt, primary dark background |
| `--haki-surface` | ![#141A1D](https://img.shields.io/badge/-141A1D-141A1D?style=flat-square) | Cards and panels |
| `--haki-teal` | ![#0B635B](https://img.shields.io/badge/-0B635B-0B635B?style=flat-square) | Damascus Qashani glaze, primary accent |
| `--haki-brass` | ![#C8963E](https://img.shields.io/badge/-C8963E-C8963E?style=flat-square) | Umayyad hammered brass, secondary accent |
| `--haki-cream` | ![#EDE6D6](https://img.shields.io/badge/-EDE6D6-EDE6D6?style=flat-square) | Ablaq limestone, primary typography and subtitle preview |

## Repository layout

| Path | Description |
| --- | --- |
| [crates/haki-core](crates/haki-core) | Shared `/api/v1/` contract types (`0.1.0`), SRT renderer, and CPS calculator |
| [crates/haki-server](crates/haki-server) | Single-tenant Axum HTTP server, SQLite WAL store, Plex client, and media slicer |
| [web](web) | Svelte 5 and Vite 6 frontend embedded into the Rust binary |
| [connector](connector) | `@hamza/haki-connector` TypeScript stdio MCP server and `haki-node` worker daemon |
| [deploy](deploy) | `systemd --user` unit templates for `haki-server` and `haki-node` |
| [assets](assets) | Vector Qashani star mark and interface screenshots |
| [docs/CONTRACT.md](docs/CONTRACT.md) | Versioned HTTP contract and 9-tool MCP specification |
| [docs/BRAND.md](docs/BRAND.md) | Damascus color tokens and logo animation states |

## Quick start

### Prerequisites

Install these tools on the host before building:

- Rust toolchain, 2024 edition
- Node.js 20 or newer
- `ffmpeg` and `ffprobe`
- `yt-dlp` for YouTube queue jobs

### Configure environment

Create `.env` in the repository root:

```sh
PLEX_URL=http://<plex-tailscale-ip>:32400
PLEX_TOKEN=<x-plex-token>
HAKI_WORKER_TOKEN=<random-hex-token>
```

### Build and test

Build the embedded Svelte 5 UI first so `rust-embed` bundles fresh assets into the Rust binary:

```sh
# 1. Check and build the embedded Svelte 5 UI
cd web && npm install && npm run check && npm run build && cd ..

# 2. Typecheck and test the MCP connector and worker daemon
cd connector && npm install && npm run typecheck && npm test && cd ..

# 3. Test and build the release Rust binary
cargo test
cargo build --release --bin haki
```

### Deploy the static demo on Cloudflare Workers

The demo build swaps `/api/v1/` calls for an in-memory simulation without affecting the embedded production bundle in `web/dist/`:

```sh
cd web && npm run build:demo && npx wrangler deploy
```

## Linux deployment

Install the compiled binary and user units, then publish loopback port `8080` to your tailnet with Tailscale Serve:

```sh
install -m 755 target/release/haki ~/.local/bin/haki
install -m 644 deploy/haki-server.service deploy/haki-node.service ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now haki-server haki-node
tailscale serve --bg http://127.0.0.1:8080
```

## License

MIT. See [LICENSE](LICENSE).
