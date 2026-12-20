use std::path::Path;
use std::sync::Mutex;

use chrono::{Duration, Utc};
use haki_core::contract::{
    CharacterEntry, ChunkClaimResponse, ChunkStatusItem, JobStage, JobSummary, NodeHeartbeatRequest,
    NodeStatusResponse, ShowGlossary, SubmittedCue, SubtitleCue, TermEntry, TranslateBatchPayload,
    TranslateContextCue, UsageRunRequest,
};
use haki_core::srt::reading_speed_cps;
use rusqlite::{Connection, OptionalExtension, params};

pub struct Database {
    conn: Mutex<Connection>,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct ChunkRecord {
    pub id: String,
    pub job_id: String,
    pub stage: String,
    pub chunk_index: u32,
    pub total_chunks: u32,
    pub offset_ms: u64,
    pub duration_ms: u64,
    pub audio_path: Option<String>,
    pub audio_sha256: Option<String>,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct JobRecord {
    pub job_id: String,
    pub show_id: String,
    pub source: String,
    pub plex_rating_key: Option<String>,
    pub plex_part_key: Option<String>,
    pub youtube_url: Option<String>,
    pub title: String,
    pub episode_code: Option<String>,
    pub duration_ms: u64,
    pub stage: JobStage,
    pub ar_srt_path: Option<String>,
    pub en_srt_path: Option<String>,
}

impl Database {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.migrate()?;
        Ok(db)
    }

    pub fn open_in_memory() -> rusqlite::Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> rusqlite::Result<()> {
        let conn = self.conn.lock().expect("db lock");
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS shows (
                id TEXT PRIMARY KEY,
                plex_rating_key TEXT UNIQUE,
                title_en TEXT NOT NULL,
                title_ar TEXT NOT NULL DEFAULT '',
                year INTEGER,
                synopsis TEXT NOT NULL DEFAULT '',
                dialect TEXT NOT NULL DEFAULT 'levantine-syrian',
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS glossary_entries (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                show_id TEXT NOT NULL REFERENCES shows(id) ON DELETE CASCADE,
                kind TEXT NOT NULL DEFAULT 'character',
                ar TEXT NOT NULL,
                en TEXT NOT NULL,
                note TEXT NOT NULL DEFAULT '',
                approved INTEGER NOT NULL DEFAULT 1,
                created_at TEXT NOT NULL,
                UNIQUE(show_id, kind, ar)
            );

            CREATE TABLE IF NOT EXISTS jobs (
                id TEXT PRIMARY KEY,
                show_id TEXT NOT NULL REFERENCES shows(id),
                source TEXT NOT NULL,
                plex_rating_key TEXT,
                plex_part_key TEXT,
                youtube_url TEXT,
                title TEXT NOT NULL,
                episode_code TEXT,
                duration_ms INTEGER NOT NULL DEFAULT 0,
                stage TEXT NOT NULL DEFAULT 'queued',
                error_message TEXT,
                ar_srt_path TEXT,
                en_srt_path TEXT,
                plex_injected_at TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS chunks (
                id TEXT PRIMARY KEY,
                job_id TEXT NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
                stage TEXT NOT NULL,
                chunk_index INTEGER NOT NULL,
                total_chunks INTEGER NOT NULL,
                offset_ms INTEGER NOT NULL DEFAULT 0,
                duration_ms INTEGER NOT NULL DEFAULT 0,
                audio_path TEXT,
                audio_sha256 TEXT,
                input_payload_json TEXT,
                status TEXT NOT NULL DEFAULT 'pending',
                worker_id TEXT,
                lease_expires_at TEXT,
                attempts INTEGER NOT NULL DEFAULT 0,
                result_json TEXT,
                error_code TEXT,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS cues (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                job_id TEXT NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
                cue_index INTEGER NOT NULL,
                start_ms INTEGER NOT NULL,
                end_ms INTEGER NOT NULL,
                speaker TEXT NOT NULL DEFAULT 'Unknown',
                ar TEXT NOT NULL,
                en TEXT NOT NULL DEFAULT '',
                cps REAL NOT NULL DEFAULT 0.0,
                UNIQUE(job_id, cue_index)
            );

            CREATE TABLE IF NOT EXISTS usage_runs (
                run_id TEXT PRIMARY KEY,
                kind TEXT NOT NULL,
                job_id TEXT NOT NULL,
                chunk_id TEXT,
                model TEXT NOT NULL,
                effort TEXT NOT NULL,
                status TEXT NOT NULL,
                duration_ms INTEGER NOT NULL,
                input_tokens INTEGER NOT NULL,
                output_tokens INTEGER NOT NULL,
                thinking_tokens INTEGER NOT NULL,
                cache_read_tokens INTEGER NOT NULL,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS nodes (
                node_id TEXT PRIMARY KEY,
                status TEXT NOT NULL,
                active_workers INTEGER NOT NULL DEFAULT 0,
                version TEXT,
                last_seen_at TEXT NOT NULL
            );
            ",
        )?;
        Ok(())
    }

    pub fn is_paused(&self) -> bool {
        let conn = self.conn.lock().expect("db lock");
        conn.query_row(
            "SELECT value FROM settings WHERE key = 'work.paused'",
            [],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .ok()
        .flatten()
        .map(|v| v == "1" || v == "true")
        .unwrap_or(false)
    }

    pub fn set_paused(&self, paused: bool) -> rusqlite::Result<()> {
        let conn = self.conn.lock().expect("db lock");
        conn.execute(
            "INSERT INTO settings(key, value) VALUES('work.paused', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![if paused { "1" } else { "0" }],
        )?;
        Ok(())
    }

    pub fn upsert_show(
        &self,
        id: &str,
        plex_rating_key: Option<&str>,
        title_en: &str,
        title_ar: &str,
        year: Option<u32>,
        synopsis: &str,
    ) -> rusqlite::Result<String> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().expect("db lock");
        if let Some(rk) = plex_rating_key
            && let Some(existing) = conn
                .query_row(
                    "SELECT id FROM shows WHERE plex_rating_key = ?1",
                    params![rk],
                    |r| r.get::<_, String>(0),
                )
                .optional()?
        {
            conn.execute(
                "UPDATE shows SET title_en = ?1, title_ar = CASE WHEN ?2 != '' THEN ?2 ELSE title_ar END,
                 year = COALESCE(?3, year), synopsis = CASE WHEN synopsis = '' THEN ?4 ELSE synopsis END,
                 updated_at = ?5 WHERE id = ?6",
                params![title_en, title_ar, year, synopsis, now, existing],
            )?;
            return Ok(existing);
        }
        conn.execute(
            "INSERT INTO shows(id, plex_rating_key, title_en, title_ar, year, synopsis, updated_at)
             VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(id) DO UPDATE SET
               title_en = excluded.title_en,
               updated_at = excluded.updated_at",
            params![id, plex_rating_key, title_en, title_ar, year, synopsis, now],
        )?;
        Ok(id.to_string())
    }

    pub fn get_glossary(&self, show_id: &str) -> rusqlite::Result<Option<ShowGlossary>> {
        let conn = self.conn.lock().expect("db lock");
        let show = conn
            .query_row(
                "SELECT id, title_ar, title_en, dialect, synopsis FROM shows WHERE id = ?1",
                params![show_id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                    ))
                },
            )
            .optional()?;
        let Some((id, title_ar, title_en, dialect, synopsis)) = show else {
            return Ok(None);
        };

        let mut stmt = conn.prepare(
            "SELECT id, kind, ar, en, note, approved FROM glossary_entries WHERE show_id = ?1 ORDER BY id ASC",
        )?;
        let mut characters = Vec::new();
        let mut proposals = Vec::new();
        let mut terms = Vec::new();
        let rows = stmt.query_map(params![show_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, i64>(5)? != 0,
            ))
        })?;
        for row in rows {
            let (eid, kind, ar, en, note, approved) = row?;
            let note_opt = if note.is_empty() { None } else { Some(note) };
            if kind == "term" {
                terms.push(TermEntry {
                    ar,
                    en,
                    note: note_opt,
                });
            } else if approved {
                characters.push(CharacterEntry {
                    id: Some(eid),
                    ar,
                    en,
                    note: note_opt,
                    approved: true,
                });
            } else {
                proposals.push(CharacterEntry {
                    id: Some(eid),
                    ar,
                    en,
                    note: note_opt,
                    approved: false,
                });
            }
        }
        Ok(Some(ShowGlossary {
            show_id: id,
            title_ar,
            title_en,
            dialect,
            synopsis,
            characters,
            proposals,
            terms,
        }))
    }

    pub fn add_glossary_entry(
        &self,
        show_id: &str,
        kind: &str,
        ar: &str,
        en: &str,
        note: &str,
        approved: bool,
    ) -> rusqlite::Result<()> {
        let ar = ar.trim();
        let en = en.trim();
        if ar.is_empty() || en.is_empty() {
            return Ok(());
        }
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().expect("db lock");
        conn.execute(
            "INSERT INTO glossary_entries(show_id, kind, ar, en, note, approved, created_at)
             VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(show_id, kind, ar) DO UPDATE SET
               en = CASE WHEN glossary_entries.approved = 1 AND excluded.approved = 0 THEN glossary_entries.en ELSE excluded.en END,
               note = CASE WHEN excluded.note != '' THEN excluded.note ELSE glossary_entries.note END,
               approved = MAX(glossary_entries.approved, excluded.approved)",
            params![show_id, kind, ar, en, note.trim(), if approved { 1 } else { 0 }, now],
        )?;
        Ok(())
    }

    pub fn approve_all_proposals(&self, show_id: &str) -> rusqlite::Result<usize> {
        let conn = self.conn.lock().expect("db lock");
        conn.execute(
            "UPDATE glossary_entries SET approved = 1 WHERE show_id = ?1 AND approved = 0",
            params![show_id],
        )
    }

    pub fn delete_glossary_entry(&self, show_id: &str, entry_id: i64) -> rusqlite::Result<usize> {
        let conn = self.conn.lock().expect("db lock");
        conn.execute(
            "DELETE FROM glossary_entries WHERE show_id = ?1 AND id = ?2",
            params![show_id, entry_id],
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_job(
        &self,
        job_id: &str,
        show_id: &str,
        source: &str,
        plex_rating_key: Option<&str>,
        plex_part_key: Option<&str>,
        youtube_url: Option<&str>,
        title: &str,
        episode_code: Option<&str>,
        duration_ms: u64,
    ) -> rusqlite::Result<()> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().expect("db lock");
        conn.execute(
            "INSERT INTO jobs(id, show_id, source, plex_rating_key, plex_part_key, youtube_url, title, episode_code, duration_ms, stage, created_at, updated_at)
             VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'preparing', ?10, ?10)",
            params![job_id, show_id, source, plex_rating_key, plex_part_key, youtube_url, title, episode_code, duration_ms as i64, now],
        )?;
        Ok(())
    }

    pub fn set_job_stage(&self, job_id: &str, stage: JobStage, err: Option<&str>) -> rusqlite::Result<()> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().expect("db lock");
        conn.execute(
            "UPDATE jobs SET stage = ?1, error_message = ?2, updated_at = ?3 WHERE id = ?4",
            params![stage.as_str(), err, now, job_id],
        )?;
        Ok(())
    }

    pub fn set_job_duration(&self, job_id: &str, duration_ms: u64) -> rusqlite::Result<()> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().expect("db lock");
        conn.execute(
            "UPDATE jobs SET duration_ms = ?1, updated_at = ?2 WHERE id = ?3",
            params![duration_ms as i64, now, job_id],
        )?;
        Ok(())
    }

    pub fn set_job_srts(
        &self,
        job_id: &str,
        ar_path: &str,
        en_path: &str,
    ) -> rusqlite::Result<()> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().expect("db lock");
        conn.execute(
            "UPDATE jobs SET ar_srt_path = ?1, en_srt_path = ?2, updated_at = ?3 WHERE id = ?4",
            params![ar_path, en_path, now, job_id],
        )?;
        Ok(())
    }

    pub fn mark_job_plex_injected(&self, job_id: &str) -> rusqlite::Result<()> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().expect("db lock");
        conn.execute(
            "UPDATE jobs SET plex_injected_at = ?1, stage = 'done', error_message = NULL, updated_at = ?1 WHERE id = ?2",
            params![now, job_id],
        )?;
        Ok(())
    }

    pub fn get_job_record(&self, job_id: &str) -> rusqlite::Result<Option<JobRecord>> {
        let conn = self.conn.lock().expect("db lock");
        conn.query_row(
            "SELECT id, show_id, source, plex_rating_key, plex_part_key, youtube_url, title, episode_code, duration_ms, stage, ar_srt_path, en_srt_path
             FROM jobs WHERE id = ?1",
            params![job_id],
            |r| {
                Ok(JobRecord {
                    job_id: r.get(0)?,
                    show_id: r.get(1)?,
                    source: r.get(2)?,
                    plex_rating_key: r.get(3)?,
                    plex_part_key: r.get(4)?,
                    youtube_url: r.get(5)?,
                    title: r.get(6)?,
                    episode_code: r.get(7)?,
                    duration_ms: r.get::<_, i64>(8)? as u64,
                    stage: JobStage::from_db(&r.get::<_, String>(9)?),
                    ar_srt_path: r.get(10)?,
                    en_srt_path: r.get(11)?,
                })
            },
        )
        .optional()
    }

    pub fn insert_transcribe_chunks(
        &self,
        job_id: &str,
        chunks: &[(String, u32, u32, u64, u64, String, String)],
    ) -> rusqlite::Result<()> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().expect("db lock");
        for (cid, idx, total, offset_ms, dur_ms, audio_path, sha) in chunks {
            conn.execute(
                "INSERT INTO chunks(id, job_id, stage, chunk_index, total_chunks, offset_ms, duration_ms, audio_path, audio_sha256, status, updated_at)
                 VALUES(?1, ?2, 'transcribe', ?3, ?4, ?5, ?6, ?7, ?8, 'pending', ?9)",
                params![cid, job_id, idx, total, *offset_ms as i64, *dur_ms as i64, audio_path, sha, now],
            )?;
        }
        conn.execute(
            "UPDATE jobs SET stage = 'transcribing', updated_at = ?1 WHERE id = ?2",
            params![now, job_id],
        )?;
        Ok(())
    }

    pub fn list_jobs(&self) -> rusqlite::Result<Vec<JobSummary>> {
        let conn = self.conn.lock().expect("db lock");
        let mut stmt = conn.prepare(
            "SELECT id, show_id, title, episode_code, source, plex_rating_key, youtube_url, duration_ms, stage, error_message, plex_injected_at, created_at, updated_at
             FROM jobs ORDER BY created_at DESC LIMIT 100",
        )?;
        let rows: Vec<_> = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, Option<String>>(5)?,
                    r.get::<_, Option<String>>(6)?,
                    r.get::<_, i64>(7)? as u64,
                    r.get::<_, String>(8)?,
                    r.get::<_, Option<String>>(9)?,
                    r.get::<_, Option<String>>(10)?,
                    r.get::<_, String>(11)?,
                    r.get::<_, String>(12)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        let mut out = Vec::with_capacity(rows.len());
        for (
            job_id,
            show_id,
            title,
            episode_code,
            source,
            plex_rating_key,
            youtube_url,
            duration_ms,
            stage_s,
            error_message,
            plex_injected_at,
            created_at,
            updated_at,
        ) in rows
        {
            let chunks = Self::load_job_chunks_locked(&conn, &job_id)?;
            let cue_count: u32 = conn.query_row(
                "SELECT COUNT(*) FROM cues WHERE job_id = ?1",
                params![job_id],
                |r| r.get(0),
            )?;
            let stage = JobStage::from_db(&stage_s);
            let active_stage_chunks: Vec<_> = match stage {
                JobStage::Translating => chunks.iter().filter(|c| c.stage == "translate").collect(),
                _ => chunks.iter().filter(|c| c.stage == "transcribe").collect(),
            };
            let chunks_total = active_stage_chunks.len() as u32;
            let chunks_done = active_stage_chunks
                .iter()
                .filter(|c| c.status == "done")
                .count() as u32;
            let elapsed_s = if stage == JobStage::Done {
                if let (Ok(t0), Ok(t1)) = (
                    chrono::DateTime::parse_from_rfc3339(&created_at),
                    chrono::DateTime::parse_from_rfc3339(&updated_at),
                ) {
                    Some(((t1 - t0).num_milliseconds().max(0) as f64 / 1000.0 * 10.0).round() / 10.0)
                } else {
                    None
                }
            } else {
                None
            };
            out.push(JobSummary {
                job_id,
                show_id,
                title,
                episode_code,
                source,
                plex_rating_key,
                youtube_url,
                duration_ms,
                stage,
                error_message,
                chunks_total,
                chunks_done,
                cue_count,
                elapsed_s,
                plex_injected: plex_injected_at.is_some(),
                chunks,
                created_at,
                updated_at,
            });
        }
        Ok(out)
    }

    pub fn get_job_summary(&self, job_id: &str) -> rusqlite::Result<Option<JobSummary>> {
        Ok(self.list_jobs()?.into_iter().find(|j| j.job_id == job_id))
    }

    pub fn latest_job_for_plex_key(&self, rating_key: &str) -> rusqlite::Result<Option<JobSummary>> {
        Ok(self
            .list_jobs()?
            .into_iter()
            .find(|j| j.plex_rating_key.as_deref() == Some(rating_key)))
    }

    fn load_job_chunks_locked(
        conn: &Connection,
        job_id: &str,
    ) -> rusqlite::Result<Vec<ChunkStatusItem>> {
        let mut stmt = conn.prepare(
            "SELECT id, stage, chunk_index, status FROM chunks WHERE job_id = ?1 ORDER BY stage ASC, chunk_index ASC",
        )?;
        let items = stmt
            .query_map(params![job_id], |r| {
                Ok(ChunkStatusItem {
                    chunk_id: r.get(0)?,
                    stage: r.get(1)?,
                    chunk_index: r.get(2)?,
                    status: r.get(3)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(items)
    }

    pub fn claim_next_chunk(
        &self,
        worker_id: &str,
        lease_seconds: u32,
    ) -> rusqlite::Result<Option<ChunkClaimResponse>> {
        if self.is_paused() {
            return Ok(None);
        }
        let now = Utc::now();
        let now_str = now.to_rfc3339();
        let expires = (now + Duration::seconds(lease_seconds as i64)).to_rfc3339();

        let (chunk_id, job_id, show_id, stage, chunk_index, total_chunks, offset_ms, duration_ms, audio_sha, payload_json) = {
            let conn = self.conn.lock().expect("db lock");
            // Reclaim expired leases automatically
            conn.execute(
                "UPDATE chunks SET status = 'pending', worker_id = NULL, lease_expires_at = NULL
                 WHERE status = 'leased' AND lease_expires_at IS NOT NULL AND lease_expires_at < ?1",
                params![now_str],
            )?;

            let candidate = conn
                .query_row(
                    "SELECT c.id, c.job_id, j.show_id, c.stage, c.chunk_index, c.total_chunks,
                            c.offset_ms, c.duration_ms, c.audio_sha256, c.input_payload_json
                     FROM chunks c
                     JOIN jobs j ON j.id = c.job_id
                     WHERE c.status = 'pending' AND j.stage IN ('transcribing', 'translating')
                     ORDER BY CASE WHEN c.stage = 'translate' THEN 0 ELSE 1 END, j.created_at ASC, c.chunk_index ASC
                     LIMIT 1",
                    [],
                    |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, String>(2)?,
                            r.get::<_, String>(3)?,
                            r.get::<_, u32>(4)?,
                            r.get::<_, u32>(5)?,
                            r.get::<_, i64>(6)? as u64,
                            r.get::<_, i64>(7)? as u64,
                            r.get::<_, Option<String>>(8)?,
                            r.get::<_, Option<String>>(9)?,
                        ))
                    },
                )
                .optional()?;

            let Some(row) = candidate else {
                return Ok(None);
            };

            conn.execute(
                "UPDATE chunks SET status = 'leased', worker_id = ?1, lease_expires_at = ?2,
                 attempts = attempts + 1, updated_at = ?3 WHERE id = ?4",
                params![worker_id, expires, now_str, row.0],
            )?;
            row
        };

        let glossary = self.get_glossary(&show_id)?.unwrap_or(ShowGlossary {
            show_id: show_id.clone(),
            title_ar: String::new(),
            title_en: show_id.clone(),
            dialect: "levantine-syrian".into(),
            synopsis: String::new(),
            characters: vec![],
            proposals: vec![],
            terms: vec![],
        });

        let audio_url = if stage == "transcribe" {
            Some(format!("/chunks/{chunk_id}/audio"))
        } else {
            None
        };
        let translate_payload = payload_json
            .as_deref()
            .and_then(|j| serde_json::from_str::<TranslateBatchPayload>(j).ok());

        Ok(Some(ChunkClaimResponse {
            chunk_id,
            job_id,
            show_id,
            stage,
            chunk_index,
            total_chunks,
            offset_ms,
            duration_ms,
            lease_expires_at: expires,
            audio_url,
            audio_sha256: audio_sha,
            translate_payload,
            glossary,
        }))
    }

    pub fn get_chunk_record(&self, chunk_id: &str) -> rusqlite::Result<Option<ChunkRecord>> {
        let conn = self.conn.lock().expect("db lock");
        conn.query_row(
            "SELECT id, job_id, stage, chunk_index, total_chunks, offset_ms, duration_ms, audio_path, audio_sha256
             FROM chunks WHERE id = ?1",
            params![chunk_id],
            |r| {
                Ok(ChunkRecord {
                    id: r.get(0)?,
                    job_id: r.get(1)?,
                    stage: r.get(2)?,
                    chunk_index: r.get(3)?,
                    total_chunks: r.get(4)?,
                    offset_ms: r.get::<_, i64>(5)? as u64,
                    duration_ms: r.get::<_, i64>(6)? as u64,
                    audio_path: r.get(7)?,
                    audio_sha256: r.get(8)?,
                })
            },
        )
        .optional()
    }

    /// Submits a chunk result. Returns `(job_id, stage_completed)` where `stage_completed` is
    /// `Some("transcribe")` when all transcribe chunks are done (and translate batches were enqueued),
    /// or `Some("translate")` when all translate chunks are done (ready to render SRT & inject Plex).
    pub fn submit_chunk(
        &self,
        chunk_id: &str,
        cues: &[SubmittedCue],
        proposals: &[CharacterEntry],
    ) -> rusqlite::Result<Option<(String, Option<&'static str>)>> {
        let now = Utc::now().to_rfc3339();
        let (job_id, show_id, stage, prev_status) = {
            let conn = self.conn.lock().expect("db lock");
            let meta = conn
                .query_row(
                    "SELECT c.job_id, j.show_id, c.stage, c.status FROM chunks c JOIN jobs j ON j.id = c.job_id WHERE c.id = ?1",
                    params![chunk_id],
                    |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, String>(2)?,
                            r.get::<_, String>(3)?,
                        ))
                    },
                )
                .optional()?;
            let Some(meta) = meta else {
                return Ok(None);
            };
            if meta.3 == "done" {
                return Ok(Some((meta.0, None)));
            }
            let result_json = serde_json::to_string(cues).unwrap_or_else(|_| "[]".into());
            conn.execute(
                "UPDATE chunks SET status = 'done', result_json = ?1, lease_expires_at = NULL, error_code = NULL, updated_at = ?2 WHERE id = ?3",
                params![result_json, now, chunk_id],
            )?;
            meta
        };
        let _ = prev_status;

        for p in proposals {
            let _ = self.add_glossary_entry(
                &show_id,
                "character",
                &p.ar,
                &p.en,
                p.note.as_deref().unwrap_or("Discovered automatically"),
                false,
            );
        }

        // Check whether all chunks in this stage for this job are now done
        let remaining: i64 = {
            let conn = self.conn.lock().expect("db lock");
            conn.query_row(
                "SELECT COUNT(*) FROM chunks WHERE job_id = ?1 AND stage = ?2 AND status != 'done'",
                params![job_id, stage],
                |r| r.get(0),
            )?
        };
        if remaining > 0 {
            return Ok(Some((job_id, None)));
        }

        if stage == "transcribe" {
            self.promote_transcribe_to_translate(&job_id)?;
            return Ok(Some((job_id, Some("transcribe"))));
        }
        if stage == "translate" {
            self.finalize_translations(&job_id)?;
            return Ok(Some((job_id, Some("translate"))));
        }
        Ok(Some((job_id, None)))
    }

    fn promote_transcribe_to_translate(&self, job_id: &str) -> rusqlite::Result<()> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().expect("db lock");

        // Guard idempotency: skip if translate chunks already exist
        let existing_tr: i64 = conn.query_row(
            "SELECT COUNT(*) FROM chunks WHERE job_id = ?1 AND stage = 'translate'",
            params![job_id],
            |r| r.get(0),
        )?;
        if existing_tr > 0 {
            return Ok(());
        }

        let mut stmt = conn.prepare(
            "SELECT offset_ms, result_json FROM chunks WHERE job_id = ?1 AND stage = 'transcribe' ORDER BY chunk_index ASC",
        )?;
        let rows: Vec<(u64, String)> = stmt
            .query_map(params![job_id], |r| {
                Ok((
                    r.get::<_, i64>(0)? as u64,
                    r.get::<_, Option<String>>(1)?.unwrap_or_else(|| "[]".into()),
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        conn.execute("DELETE FROM cues WHERE job_id = ?1", params![job_id])?;

        let mut all_cues: Vec<TranslateContextCue> = Vec::new();
        for (offset_ms, rjson) in rows {
            let parsed: Vec<SubmittedCue> = serde_json::from_str(&rjson).unwrap_or_default();
            for c in parsed {
                let ar = c.ar.unwrap_or_default().trim().to_string();
                if ar.is_empty() {
                    continue;
                }
                let start_local_ms = c
                    .start_ms
                    .or_else(|| c.start_s.map(|s| (s.max(0.0) * 1000.0).round() as u64))
                    .unwrap_or(0);
                let end_local_ms = c
                    .end_ms
                    .or_else(|| c.end_s.map(|s| (s.max(0.0) * 1000.0).round() as u64))
                    .unwrap_or(start_local_ms + 2000);
                let start_ms = offset_ms + start_local_ms;
                let end_ms = (offset_ms + end_local_ms).max(start_ms + 300);
                let speaker = c
                    .speaker
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| "Unknown".into());
                let idx = (all_cues.len() + 1) as u32;
                conn.execute(
                    "INSERT INTO cues(job_id, cue_index, start_ms, end_ms, speaker, ar, en, cps)
                     VALUES(?1, ?2, ?3, ?4, ?5, ?6, '', 0.0)",
                    params![job_id, idx, start_ms as i64, end_ms as i64, speaker, ar],
                )?;
                all_cues.push(TranslateContextCue {
                    id: idx,
                    start_s: (start_ms as f64) / 1000.0,
                    end_s: (end_ms as f64) / 1000.0,
                    speaker,
                    ar,
                });
            }
        }

        if all_cues.is_empty() {
            conn.execute(
                "UPDATE jobs SET stage = 'done', updated_at = ?1 WHERE id = ?2",
                params![now, job_id],
            )?;
            return Ok(());
        }

        // Split into ~75-cue batches with 5-cue preceding/following overlap context
        let batch_size = 75usize;
        let total_batches = all_cues.len().div_ceil(batch_size) as u32;
        for (bidx, start) in (0..all_cues.len()).step_by(batch_size).enumerate() {
            let end = (start + batch_size).min(all_cues.len());
            let prev_start = start.saturating_sub(5);
            let next_end = (end + 5).min(all_cues.len());
            let payload = TranslateBatchPayload {
                prev_context: all_cues[prev_start..start].to_vec(),
                cues: all_cues[start..end].to_vec(),
                next_context: all_cues[end..next_end].to_vec(),
            };
            let cid = format!("chk_{}", uuid::Uuid::new_v4().simple());
            let payload_str = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".into());
            conn.execute(
                "INSERT INTO chunks(id, job_id, stage, chunk_index, total_chunks, input_payload_json, status, updated_at)
                 VALUES(?1, ?2, 'translate', ?3, ?4, ?5, 'pending', ?6)",
                params![cid, job_id, (bidx + 1) as u32, total_batches, payload_str, now],
            )?;
        }

        conn.execute(
            "UPDATE jobs SET stage = 'translating', updated_at = ?1 WHERE id = ?2",
            params![now, job_id],
        )?;
        Ok(())
    }

    fn finalize_translations(&self, job_id: &str) -> rusqlite::Result<()> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().expect("db lock");
        let mut stmt = conn.prepare(
            "SELECT result_json FROM chunks WHERE job_id = ?1 AND stage = 'translate' ORDER BY chunk_index ASC",
        )?;
        let rows: Vec<String> = stmt
            .query_map(params![job_id], |r| {
                Ok(r.get::<_, Option<String>>(0)?.unwrap_or_else(|| "[]".into()))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        for rjson in rows {
            let parsed: Vec<SubmittedCue> = serde_json::from_str(&rjson).unwrap_or_default();
            for item in parsed {
                let Some(cue_idx) = item.id else { continue };
                let en = item.en.unwrap_or_default().trim().to_string();
                let spk = item.speaker.filter(|s| !s.trim().is_empty());
                if let Some((start_ms, end_ms)) = conn
                    .query_row(
                        "SELECT start_ms, end_ms FROM cues WHERE job_id = ?1 AND cue_index = ?2",
                        params![job_id, cue_idx],
                        |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)? as u64)),
                    )
                    .optional()?
                {
                    let cps = reading_speed_cps(&en, start_ms, end_ms);
                    if let Some(sp) = spk {
                        conn.execute(
                            "UPDATE cues SET en = ?1, speaker = ?2, cps = ?3 WHERE job_id = ?4 AND cue_index = ?5",
                            params![en, sp, cps, job_id, cue_idx],
                        )?;
                    } else {
                        conn.execute(
                            "UPDATE cues SET en = ?1, cps = ?2 WHERE job_id = ?3 AND cue_index = ?4",
                            params![en, cps, job_id, cue_idx],
                        )?;
                    }
                }
            }
        }
        conn.execute(
            "UPDATE jobs SET stage = 'injecting', updated_at = ?1 WHERE id = ?2",
            params![now, job_id],
        )?;
        Ok(())
    }

    pub fn fail_chunk(&self, chunk_id: &str, code: &str, detail: Option<&str>) -> rusqlite::Result<Option<String>> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().expect("db lock");
        let row = conn
            .query_row(
                "SELECT job_id, attempts FROM chunks WHERE id = ?1",
                params![chunk_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
            )
            .optional()?;
        let Some((job_id, attempts)) = row else {
            return Ok(None);
        };
        if attempts >= 3 && code != "rate_limited" {
            conn.execute(
                "UPDATE chunks SET status = 'failed', error_code = ?1, lease_expires_at = NULL, updated_at = ?2 WHERE id = ?3",
                params![code, now, chunk_id],
            )?;
            let msg = format!("Chunk {chunk_id} failed ({code}): {}", detail.unwrap_or(""));
            conn.execute(
                "UPDATE jobs SET stage = 'failed', error_message = ?1, updated_at = ?2 WHERE id = ?3",
                params![msg, now, job_id],
            )?;
        } else {
            conn.execute(
                "UPDATE chunks SET status = 'pending', worker_id = NULL, lease_expires_at = NULL, error_code = ?1, updated_at = ?2 WHERE id = ?3",
                params![code, now, chunk_id],
            )?;
        }
        Ok(Some(job_id))
    }

    pub fn get_job_cues(&self, job_id: &str) -> rusqlite::Result<Vec<SubtitleCue>> {
        let conn = self.conn.lock().expect("db lock");
        let mut stmt = conn.prepare(
            "SELECT cue_index, start_ms, end_ms, speaker, ar, en, cps FROM cues WHERE job_id = ?1 ORDER BY cue_index ASC",
        )?;
        let rows = stmt
            .query_map(params![job_id], |r| {
                let en_s: String = r.get(5)?;
                Ok(SubtitleCue {
                    id: r.get(0)?,
                    start_ms: r.get::<_, i64>(1)? as u64,
                    end_ms: r.get::<_, i64>(2)? as u64,
                    speaker: Some(r.get(3)?),
                    ar: r.get(4)?,
                    en: if en_s.is_empty() { None } else { Some(en_s) },
                    cps: r.get(6)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn update_cue(&self, job_id: &str, cue_index: u32, ar: Option<&str>, en: Option<&str>) -> rusqlite::Result<bool> {
        let conn = self.conn.lock().expect("db lock");
        let existing = conn
            .query_row(
                "SELECT start_ms, end_ms, ar, en FROM cues WHERE job_id = ?1 AND cue_index = ?2",
                params![job_id, cue_index],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)? as u64,
                        r.get::<_, i64>(1)? as u64,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                    ))
                },
            )
            .optional()?;
        let Some((start_ms, end_ms, old_ar, old_en)) = existing else {
            return Ok(false);
        };
        let new_ar = ar.unwrap_or(&old_ar).trim();
        let new_en = en.unwrap_or(&old_en).trim();
        let cps = reading_speed_cps(new_en, start_ms, end_ms);
        conn.execute(
            "UPDATE cues SET ar = ?1, en = ?2, cps = ?3 WHERE job_id = ?4 AND cue_index = ?5",
            params![new_ar, new_en, cps, job_id, cue_index],
        )?;
        Ok(true)
    }

    pub fn record_usage(&self, req: &UsageRunRequest) -> rusqlite::Result<()> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().expect("db lock");
        conn.execute(
            "INSERT OR IGNORE INTO usage_runs(run_id, kind, job_id, chunk_id, model, effort, status, duration_ms, input_tokens, output_tokens, thinking_tokens, cache_read_tokens, created_at)
             VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                req.run_id,
                req.kind,
                req.job_id,
                req.chunk_id,
                req.model,
                req.effort,
                req.status,
                req.duration_ms as i64,
                req.input_tokens as i64,
                req.output_tokens as i64,
                req.thinking_tokens as i64,
                req.cache_read_tokens as i64,
                now
            ],
        )?;
        Ok(())
    }

    pub fn record_heartbeat(&self, req: &NodeHeartbeatRequest) -> rusqlite::Result<()> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().expect("db lock");
        conn.execute(
            "INSERT INTO nodes(node_id, status, active_workers, version, last_seen_at)
             VALUES(?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(node_id) DO UPDATE SET
               status = excluded.status,
               active_workers = excluded.active_workers,
               version = excluded.version,
               last_seen_at = excluded.last_seen_at",
            params![req.node_id, req.status, req.active_workers, req.version, now],
        )?;
        Ok(())
    }

    pub fn count_done_jobs_by_show(&self) -> rusqlite::Result<std::collections::HashMap<String, u32>> {
        let conn = self.conn.lock().expect("db lock");
        let mut stmt = conn.prepare(
            "SELECT show_id, COUNT(DISTINCT COALESCE(plex_rating_key, id)) FROM jobs WHERE stage = 'done' GROUP BY show_id",
        )?;
        let mut map = std::collections::HashMap::new();
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?)))?;
        for row in rows {
            let (k, v) = row?;
            map.insert(k, v);
        }
        Ok(map)
    }

    pub fn delete_job(&self, job_id: &str) -> rusqlite::Result<usize> {
        let conn = self.conn.lock().expect("db lock");
        conn.execute("DELETE FROM jobs WHERE id = ?1", params![job_id])
    }

    pub fn retry_failed_job(&self, job_id: &str) -> rusqlite::Result<bool> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().expect("db lock");
        let stage: Option<String> = conn
            .query_row(
                "SELECT stage FROM jobs WHERE id = ?1",
                params![job_id],
                |r| r.get(0),
            )
            .optional()?;
        if stage.is_none() {
            return Ok(false);
        }
        let reset = conn.execute(
            "UPDATE chunks SET status = 'pending', attempts = 0, worker_id = NULL, lease_expires_at = NULL, error_code = NULL, updated_at = ?1
             WHERE job_id = ?2 AND status = 'failed'",
            params![now, job_id],
        )?;
        if reset > 0 {
            let has_tr: i64 = conn.query_row(
                "SELECT COUNT(*) FROM chunks WHERE job_id = ?1 AND stage = 'translate' AND status != 'done'",
                params![job_id],
                |r| r.get(0),
            )?;
            let next_stage = if has_tr > 0 { "translating" } else { "transcribing" };
            conn.execute(
                "UPDATE jobs SET stage = ?1, error_message = NULL, updated_at = ?2 WHERE id = ?3",
                params![next_stage, now, job_id],
            )?;
            return Ok(true);
        }
        Ok(false)
    }

    pub fn get_node_status(&self) -> rusqlite::Result<NodeStatusResponse> {
        let paused = self.is_paused();
        let conn = self.conn.lock().expect("db lock");
        let row = conn
            .query_row(
                "SELECT node_id, status, active_workers, last_seen_at FROM nodes ORDER BY last_seen_at DESC LIMIT 1",
                [],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, u32>(2)?,
                        r.get::<_, String>(3)?,
                    ))
                },
            )
            .optional()?;
        if let Some((node_id, status, active_workers, last_seen_at)) = row {
            let online = chrono::DateTime::parse_from_rfc3339(&last_seen_at)
                .map(|t| (Utc::now() - t.with_timezone(&Utc)).num_seconds() < 35)
                .unwrap_or(false);
            Ok(NodeStatusResponse {
                online,
                node_id: Some(node_id),
                status: if !online {
                    "offline".into()
                } else if paused {
                    "paused".into()
                } else {
                    status
                },
                active_workers: if online { active_workers } else { 0 },
                paused,
                last_seen_at: Some(last_seen_at),
            })
        } else {
            Ok(NodeStatusResponse {
                online: false,
                node_id: None,
                status: "offline".into(),
                active_workers: 0,
                paused,
                last_seen_at: None,
            })
        }
    }
}
