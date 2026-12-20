# Haki v1 API contract and MCP tool specification

Contract version: `0.1.0` (API major `1`).

Single-tenant, Tailscale-only subtitle platform for Plex and YouTube. The `haki` server owns media ingest, audio preprocessing, show glossaries, chunk leases, forced timing alignment, and Plex subtitle injection. It holds zero LLM API keys, zero provider SDKs, and zero OAuth tokens.

---

## 1. Architecture and boundaries

| Component | Owns | Never holds |
| --- | --- | --- |
| `haki` server | Shows, glossaries, jobs, chunk leases, Plex token, audio prep (`ffmpeg`, silence/VAD chunking, optional RTX CTC forced alignment), SRT render, Plex injection, Tailscale web UI | LLM API keys, provider SDKs, model credentials |
| `haki-connector` | Stdio MCP server (9 tools), `/meta` contract check, local audio chunk cache with SHA-256 verification, bundled Levantine `SKILL.md` | Database, Plex token, GPU models |
| `haki-node` | Polling `/api/v1/chunks/claim`, parallel headless `agy --effort low` execution (`HAKI_CONCURRENCY`), `stream-json` usage capture, pause and rate-limit backoff | Plex token, admin scopes |

### Scoped bearer tokens

| Scope | Allowed routes | Holder |
| --- | --- | --- |
| `chunks:work` | `/meta`, `/chunks/*`, `/stitch/*`, `/shows/*/glossary` (read + propose), `/usage-runs`, `/node/heartbeat` | `haki-node` and headless sessions |
| `jobs:read` | `/meta`, `/jobs` (read), `/shows` (read) | Attended CLI sessions |
| `admin` | All routes including `/plex/*`, `/jobs` (create/inject/edit), `/control/*`, token management | Haki Web UI (Tailscale) |

---

## 2. HTTP contract (`/api/v1/`)

All endpoints return JSON unless noted. Mutating worker calls carry `Idempotency-Key`. Clients call `GET /api/v1/meta` on startup and refuse major contract mismatches or older servers.

### 2.1 Meta and control

- `GET /api/v1/meta`
  Returns `{ api_version: 1, contract_version: "0.1.0", work: { enabled: true, paused: false }, audio: { format: "mp3", bitrate_kbps: 48, sample_rate_hz: 16000 }, recommended_concurrency: 5, scopes: [...] }`.
- `POST /api/v1/control/pause` and `POST /api/v1/control/resume` (`admin`)

### 2.2 Plex discovery and jobs (`admin`)

- `GET /api/v1/plex/libraries`
- `GET /api/v1/plex/shows?library_id=...`
- `GET /api/v1/plex/shows/{rating_key}/episodes`
- `POST /api/v1/jobs` — accepts `{ source: "plex", rating_key, scope: "episode" | "season", target_lang: "en" }` or `{ source: "youtube", url, show_id?, title? }`.
- `GET /api/v1/jobs`, `GET /api/v1/jobs/{job_id}`, `GET /api/v1/jobs/{job_id}/events` (SSE)
- `GET /api/v1/jobs/{job_id}/subtitles`, `PATCH /api/v1/jobs/{job_id}/subtitles/{cue_id}`
- `POST /api/v1/jobs/{job_id}/inject` — writes `<stem>.en.srt` and `<stem>.ar.srt` beside the Plex media path and triggers Plex `PUT /library/metadata/{rating_key}/refresh`.

### 2.3 Shows and glossaries

- `GET /api/v1/shows`
- `GET /api/v1/shows/{show_id}/glossary` (returns `ETag`)
- `PUT /api/v1/shows/{show_id}/glossary` (`admin`, `If-Match`)
- `POST /api/v1/shows/{show_id}/glossary/proposals` (`chunks:work`)

### 2.4 Chunk work queue (`chunks:work`)

- `POST /api/v1/chunks/claim` — returns `204 No Content` when idle or paused, else `{ chunk_id, job_id, show_id, stage: "transcribe" | "translate", chunk_index, total_chunks, offset_ms, duration_ms, lease_expires_at, audio_url?, audio_sha256?, vad_segments?, prev_tail_cues?, glossary }`.
- `GET /api/v1/chunks/{chunk_id}/audio` — streams 48 kbps mono MP3 with `ETag` and `X-Content-SHA256`.
- `POST /api/v1/chunks/{chunk_id}/heartbeat`
- `POST /api/v1/chunks/{chunk_id}/submit` (`Idempotency-Key`)
- `POST /api/v1/chunks/{chunk_id}/fail`

### 2.5 Episode stitch pass (`chunks:work`)

- `POST /api/v1/stitch/claim`
- `POST /api/v1/stitch/{job_id}/submit` (`Idempotency-Key`)

### 2.6 Usage and node health (`chunks:work`)

- `POST /api/v1/usage-runs` (`Idempotency-Key`)
- `POST /api/v1/node/heartbeat`

---

## 3. MCP tools (`haki-connector`)

| Tool | Scope | Purpose |
| --- | --- | --- |
| `haki_status` | `chunks:work` or `jobs:read` | Reads `/meta`, pause state, and pending queue counts |
| `haki_claim_chunk` | `chunks:work` | Claims next chunk, caches and SHA-256 checks audio locally, returns local path and glossary |
| `haki_submit_chunk` | `chunks:work` | Submits cues and glossary proposals, cleans up staged audio |
| `haki_fail_chunk` | `chunks:work` | Releases a claimed chunk with an error code |
| `haki_claim_stitch` | `chunks:work` | Claims completed episode text for continuity and glossary stitch |
| `haki_submit_stitch` | `chunks:work` | Submits harmonized edits, triggers SRT export and Plex injection |
| `haki_get_glossary` | `chunks:work` or `jobs:read` | Fetches show synopsis, characters, and recurring idioms |
| `haki_propose_glossary` | `chunks:work` | Proposes new characters or recurring terms |
| `haki_list_jobs` | `jobs:read` | Lists active and recent subtitle jobs |

---

## 4. `haki-node` headless execution

`haki-node` polls `/api/v1/chunks/claim` at `HAKI_CONCURRENCY` (default `5`), stages each chunk under `$XDG_CACHE_HOME/haki-node/<chunk_id>/`, and runs:

```sh
agy \
  --effort low \
  --output-format stream-json \
  --disable-slash-commands \
  --dangerously-skip-permissions \
  --print-timeout 180s \
  --add-dir "$CHUNK_DIR" \
  -p="$PROMPT"
```

Note the CLI argument order: `--output-format stream-json` precedes `-p="..."` so `-p` does not consume the following flag.
