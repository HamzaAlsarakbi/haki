use std::collections::HashMap;
use std::convert::Infallible;
use std::time::Duration;

use axum::extract::{Path, State};
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, patch, post};
use axum::{Json, Router};
use futures_util::stream::Stream;
use haki_core::contract::{
    API_VERSION, AudioSpec, CONTRACT_VERSION, CharacterEntry, ChunkClaimRequest, ChunkFailRequest,
    ChunkSubmitRequest, JobStage, MetaResponse, NodeHeartbeatRequest, TokenScope, UsageRunRequest,
    WorkStatus,
};
use haki_core::srt::render_srt;
use serde::Deserialize;
use serde_json::json;
use tokio_stream::StreamExt;
use tokio_stream::wrappers::BroadcastStream;

use crate::media;
use crate::state::AppState;
use crate::ui;

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/healthz", get(healthz))
        .route("/api/v1/meta", get(get_meta))
        .route("/api/v1/node/status", get(get_node_status))
        .route("/api/v1/node/heartbeat", post(post_node_heartbeat))
        .route("/api/v1/control/pause", post(pause_work))
        .route("/api/v1/control/resume", post(resume_work))
        .route("/api/v1/plex/shows", get(list_plex_shows))
        .route(
            "/api/v1/plex/shows/{rating_key}/episodes",
            get(list_plex_episodes),
        )
        .route("/api/v1/jobs", get(list_jobs).post(create_job))
        .route("/api/v1/jobs/{job_id}", get(get_job).delete(delete_job))
        .route("/api/v1/jobs/{job_id}/events", get(job_events_sse))
        .route("/api/v1/jobs/{job_id}/subtitles", get(get_job_subtitles))
        .route(
            "/api/v1/jobs/{job_id}/subtitles/{cue_id}",
            patch(patch_job_cue),
        )
        .route("/api/v1/jobs/{job_id}/srt/{lang}", get(download_job_srt))
        .route("/api/v1/jobs/{job_id}/inject", post(inject_job_subtitles))
        .route("/api/v1/jobs/{job_id}/retry", post(retry_job))
        .route("/api/v1/shows/{show_id}/glossary", get(get_glossary))
        .route(
            "/api/v1/shows/{show_id}/glossary/entries",
            post(add_glossary_entry),
        )
        .route(
            "/api/v1/shows/{show_id}/glossary/entries/{entry_id}",
            delete(delete_glossary_entry),
        )
        .route(
            "/api/v1/shows/{show_id}/glossary/approve",
            post(approve_glossary_proposals),
        )
        .route(
            "/api/v1/shows/{show_id}/glossary/proposals",
            post(propose_glossary_entries),
        )
        .route("/api/v1/chunks/claim", post(claim_chunk))
        .route("/api/v1/chunks/{chunk_id}/audio", get(get_chunk_audio))
        .route("/api/v1/chunks/{chunk_id}/submit", post(submit_chunk))
        .route("/api/v1/chunks/{chunk_id}/fail", post(fail_chunk))
        .route("/api/v1/usage-runs", post(record_usage))
        .fallback(ui::serve_embedded_ui)
        .with_state(state)
}

fn extract_bearer(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
}

fn require_bearer_scope(
    state: &AppState,
    headers: &HeaderMap,
    scope: TokenScope,
) -> Result<Vec<TokenScope>, StatusCode> {
    let token = extract_bearer(headers).ok_or(StatusCode::UNAUTHORIZED)?;
    if state.scopes_for(token).is_none() {
        return Err(StatusCode::UNAUTHORIZED);
    }
    state.authorize(token, scope).ok_or(StatusCode::FORBIDDEN)
}

/// Allows either a scoped Bearer token OR a trusted same-origin UI request when `trust_loopback_ui`
/// is enabled (Haki binds 127.0.0.1 behind Tailscale Serve HTTPS). Any request carrying an
/// Authorization header is strictly verified against its token scopes.
fn require_ui_or_scope(
    state: &AppState,
    method: &Method,
    headers: &HeaderMap,
    scope: TokenScope,
) -> Result<(), StatusCode> {
    if headers.contains_key(header::AUTHORIZATION) {
        require_bearer_scope(state, headers, scope)?;
        return Ok(());
    }
    if !state.trust_loopback_ui {
        return Err(StatusCode::UNAUTHORIZED);
    }
    if *method != Method::GET && *method != Method::HEAD {
        if let Some(site) = headers.get("sec-fetch-site").and_then(|v| v.to_str().ok())
            && site != "same-origin"
            && site != "none"
        {
            return Err(StatusCode::FORBIDDEN);
        }
    }
    Ok(())
}

fn err_json(status: StatusCode, msg: impl Into<String>) -> Response {
    (status, Json(json!({ "error": msg.into() }))).into_response()
}

async fn healthz() -> impl IntoResponse {
    Json(json!({ "ok": true }))
}

async fn get_meta(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<MetaResponse>, StatusCode> {
    let token = extract_bearer(&headers).ok_or(StatusCode::UNAUTHORIZED)?;
    let scopes = state.scopes_for(token).ok_or(StatusCode::UNAUTHORIZED)?;
    let paused = state.db.is_paused();

    Ok(Json(MetaResponse {
        api_version: API_VERSION,
        contract_version: CONTRACT_VERSION.to_string(),
        work: WorkStatus {
            enabled: true,
            paused,
        },
        audio: AudioSpec {
            format: "mp3".to_string(),
            bitrate_kbps: 48,
            sample_rate_hz: 16_000,
        },
        recommended_concurrency: state.recommended_concurrency,
        scopes,
    }))
}

async fn get_node_status(
    State(state): State<AppState>,
    method: Method,
    headers: HeaderMap,
) -> Response {
    if let Err(code) = require_ui_or_scope(&state, &method, &headers, TokenScope::JobsRead) {
        return code.into_response();
    }
    match state.db.get_node_status() {
        Ok(st) => Json(st).into_response(),
        Err(e) => err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn post_node_heartbeat(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<NodeHeartbeatRequest>,
) -> Response {
    if let Err(code) = require_bearer_scope(&state, &headers, TokenScope::ChunksWork) {
        return code.into_response();
    }
    match state.db.record_heartbeat(&req) {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn pause_work(
    State(state): State<AppState>,
    method: Method,
    headers: HeaderMap,
) -> Response {
    if let Err(code) = require_ui_or_scope(&state, &method, &headers, TokenScope::Admin) {
        return code.into_response();
    }
    if let Err(e) = state.db.set_paused(true) {
        return err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string());
    }
    Json(json!({ "paused": true })).into_response()
}

async fn resume_work(
    State(state): State<AppState>,
    method: Method,
    headers: HeaderMap,
) -> Response {
    if let Err(code) = require_ui_or_scope(&state, &method, &headers, TokenScope::Admin) {
        return code.into_response();
    }
    if let Err(e) = state.db.set_paused(false) {
        return err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string());
    }
    Json(json!({ "paused": false })).into_response()
}

async fn list_plex_shows(
    State(state): State<AppState>,
    method: Method,
    headers: HeaderMap,
) -> Response {
    if let Err(code) = require_ui_or_scope(&state, &method, &headers, TokenScope::JobsRead) {
        return code.into_response();
    }
    let Some(plex) = &state.plex else {
        return Json(json!({
            "configured": false,
            "host": "unconfigured",
            "shows": []
        }))
        .into_response();
    };
    let host = plex.host_label();
    match plex.list_tv_shows().await {
        Ok(mut shows) => {
            let done_counts = state.db.count_done_jobs_by_show().unwrap_or_default();
            for s in &mut shows {
                let _ = state.db.upsert_show(
                    &s.show_id,
                    Some(&s.rating_key),
                    &s.title,
                    &s.title_ar,
                    s.year,
                    &s.summary,
                );
                if let Some(cnt) = done_counts.get(&s.show_id) {
                    s.subtitled_count = *cnt;
                }
            }
            Json(json!({
                "configured": true,
                "host": host,
                "shows": shows
            }))
            .into_response()
        }
        Err(e) => err_json(StatusCode::BAD_GATEWAY, e.to_string()),
    }
}

async fn list_plex_episodes(
    State(state): State<AppState>,
    method: Method,
    headers: HeaderMap,
    Path(rating_key): Path<String>,
) -> Response {
    if let Err(code) = require_ui_or_scope(&state, &method, &headers, TokenScope::JobsRead) {
        return code.into_response();
    }
    let Some(plex) = &state.plex else {
        return err_json(StatusCode::SERVICE_UNAVAILABLE, "Plex is not configured");
    };
    match plex.list_show_episodes(&rating_key).await {
        Ok(mut eps) => {
            let jobs = state.db.list_jobs().unwrap_or_default();
            let mut latest_by_rk = HashMap::new();
            for j in jobs {
                if let Some(rk) = j.plex_rating_key.clone() {
                    latest_by_rk.entry(rk).or_insert(j);
                }
            }
            for ep in &mut eps {
                if let Some(job) = latest_by_rk.get(&ep.rating_key) {
                    ep.job = Some(job.clone());
                }
            }
            Json(json!({ "episodes": eps })).into_response()
        }
        Err(e) => err_json(StatusCode::BAD_GATEWAY, e.to_string()),
    }
}

#[derive(Debug, Deserialize)]
struct CreateJobRequest {
    source: String,
    #[serde(default)]
    plex_rating_key: Option<String>,
    #[serde(default)]
    show_rating_key: Option<String>,
    #[serde(default)]
    season: Option<u32>,
    #[serde(default)]
    youtube_url: Option<String>,
    #[serde(default)]
    show_id: Option<String>,
    #[serde(default)]
    title: Option<String>,
}

async fn create_job(
    State(state): State<AppState>,
    method: Method,
    headers: HeaderMap,
    Json(req): Json<CreateJobRequest>,
) -> Response {
    if let Err(code) = require_ui_or_scope(&state, &method, &headers, TokenScope::Admin) {
        return code.into_response();
    }

    match req.source.as_str() {
        "plex" => {
            let Some(plex) = state.plex.clone() else {
                return err_json(StatusCode::SERVICE_UNAVAILABLE, "Plex is not configured");
            };

            // Season batch queue
            if let (Some(show_rk), Some(season)) = (req.show_rating_key.as_deref(), req.season) {
                let eps = match plex.list_show_episodes(show_rk).await {
                    Ok(v) => v,
                    Err(e) => return err_json(StatusCode::BAD_GATEWAY, e.to_string()),
                };
                let show_id = req
                    .show_id
                    .clone()
                    .unwrap_or_else(|| format!("plex_{show_rk}"));
                let _ = state.db.upsert_show(
                    &show_id,
                    Some(show_rk),
                    req.title.as_deref().unwrap_or(&show_id),
                    "",
                    None,
                    "",
                );

                let mut created = Vec::new();
                for ep in eps.into_iter().filter(|e| e.season == season) {
                    if let Ok(Some(existing)) = state.db.latest_job_for_plex_key(&ep.rating_key)
                        && existing.stage != JobStage::Failed
                    {
                        continue;
                    }
                    if ep.part_key.is_empty() {
                        continue;
                    }
                    if let Ok(summary) = spawn_plex_episode_job(
                        state.clone(),
                        &plex,
                        &show_id,
                        &ep.rating_key,
                        &ep.part_key,
                        &ep.title,
                        &ep.code,
                        ep.duration_ms,
                    ) {
                        created.push(summary);
                    }
                }
                return (StatusCode::CREATED, Json(json!({ "jobs": created }))).into_response();
            }

            // Single episode queue
            let Some(ep_rk) = req.plex_rating_key.as_deref() else {
                return err_json(
                    StatusCode::BAD_REQUEST,
                    "plex_rating_key (or show_rating_key + season) is required",
                );
            };
            let detail = match plex.get_episode_detail(ep_rk).await {
                Ok(Some(d)) => d,
                Ok(None) => return err_json(StatusCode::NOT_FOUND, "Plex episode not found"),
                Err(e) => return err_json(StatusCode::BAD_GATEWAY, e.to_string()),
            };
            let (ep, gp_key, gp_title) = detail;
            if ep.part_key.is_empty() {
                return err_json(StatusCode::BAD_REQUEST, "Plex episode has no media part key");
            }
            let show_id = req
                .show_id
                .or_else(|| gp_key.as_deref().map(|k| format!("plex_{k}")))
                .unwrap_or_else(|| "plex_misc".to_string());
            let _ = state.db.upsert_show(
                &show_id,
                gp_key.as_deref(),
                gp_title.as_deref().unwrap_or(&show_id),
                "",
                None,
                "",
            );

            match spawn_plex_episode_job(
                state.clone(),
                &plex,
                &show_id,
                &ep.rating_key,
                &ep.part_key,
                req.title.as_deref().unwrap_or(&ep.title),
                &ep.code,
                ep.duration_ms,
            ) {
                Ok(summary) => (StatusCode::CREATED, Json(summary)).into_response(),
                Err(e) => err_json(StatusCode::INTERNAL_SERVER_ERROR, e),
            }
        }
        "youtube" => {
            let Some(url) = req.youtube_url.as_deref().map(str::trim).filter(|u| !u.is_empty()) else {
                return err_json(StatusCode::BAD_REQUEST, "youtube_url is required");
            };
            if !(url.starts_with("https://") || url.starts_with("http://")) {
                return err_json(StatusCode::BAD_REQUEST, "youtube_url must be http(s)");
            }
            let show_id = req.show_id.unwrap_or_else(|| "youtube".to_string());
            let _ = state.db.upsert_show(
                &show_id,
                None,
                "YouTube",
                "يوتيوب",
                None,
                "Standalone Levantine Arabic clips and episodes from YouTube.",
            );
            let job_id = format!("job_{}", uuid::Uuid::new_v4().simple());
            let title = req
                .title
                .filter(|t| !t.trim().is_empty())
                .unwrap_or_else(|| url.to_string());
            if let Err(e) = state.db.create_job(
                &job_id,
                &show_id,
                "youtube",
                None,
                None,
                Some(url),
                &title,
                None,
                0,
            ) {
                return err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string());
            }
            state.emit_job_event(&job_id);

            spawn_youtube_audio_prep(state.clone(), job_id.clone(), url.to_string());

            match state.db.get_job_summary(&job_id) {
                Ok(Some(summary)) => (StatusCode::CREATED, Json(summary)).into_response(),
                _ => (StatusCode::CREATED, Json(json!({ "job_id": job_id }))).into_response(),
            }
        }
        _ => err_json(StatusCode::BAD_REQUEST, "source must be 'plex' or 'youtube'"),
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_plex_episode_job(
    state: AppState,
    plex: &crate::plex::PlexClient,
    show_id: &str,
    rating_key: &str,
    part_key: &str,
    title: &str,
    code: &str,
    duration_ms: u64,
) -> Result<haki_core::contract::JobSummary, String> {
    let job_id = format!("job_{}", uuid::Uuid::new_v4().simple());
    state
        .db
        .create_job(
            &job_id,
            show_id,
            "plex",
            Some(rating_key),
            Some(part_key),
            None,
            title,
            Some(code),
            duration_ms,
        )
        .map_err(|e| e.to_string())?;
    state.emit_job_event(&job_id);

    let media_url = plex.media_url(part_key);
    let token = plex.token().to_string();
    spawn_plex_audio_prep(state.clone(), job_id.clone(), media_url, token);

    state
        .db
        .get_job_summary(&job_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "job missing after create".to_string())
}

fn spawn_plex_audio_prep(state: AppState, job_id: String, media_url: String, token: String) {
    tokio::spawn(async move {
        let Ok(_permit) = state.prep_semaphore.clone().acquire_owned().await else {
            return;
        };
        if state.db.get_job_record(&job_id).ok().flatten().is_none() {
            return;
        }
        let _ = state.db.set_job_stage(&job_id, JobStage::Preparing, None);
        state.emit_job_event(&job_id);

        let work_dir = state.job_work_dir(&job_id);
        match media::prepare_plex_audio(&work_dir, &media_url, &token).await {
            Ok(prep) => {
                let _ = state.db.set_job_duration(&job_id, prep.duration_ms);
                let rows: Vec<_> = prep
                    .chunks
                    .into_iter()
                    .map(|c| {
                        (
                            c.chunk_id,
                            c.chunk_index,
                            c.total_chunks,
                            c.offset_ms,
                            c.duration_ms,
                            c.audio_path.to_string_lossy().to_string(),
                            c.audio_sha256,
                        )
                    })
                    .collect();
                if let Err(e) = state.db.insert_transcribe_chunks(&job_id, &rows) {
                    let _ = state
                        .db
                        .set_job_stage(&job_id, JobStage::Failed, Some(&e.to_string()));
                }
            }
            Err(e) => {
                tracing::error!(job_id = %job_id, "plex audio prep failed: {e}");
                let _ = state
                    .db
                    .set_job_stage(&job_id, JobStage::Failed, Some(&e));
            }
        }
        state.emit_job_event(&job_id);
    });
}

fn spawn_youtube_audio_prep(state: AppState, job_id: String, url_owned: String) {
    tokio::spawn(async move {
        let Ok(_permit) = state.prep_semaphore.clone().acquire_owned().await else {
            return;
        };
        if state.db.get_job_record(&job_id).ok().flatten().is_none() {
            return;
        }
        let _ = state.db.set_job_stage(&job_id, JobStage::Preparing, None);
        state.emit_job_event(&job_id);

        let work_dir = state.job_work_dir(&job_id);
        match media::prepare_youtube_audio(&work_dir, &url_owned).await {
            Ok(prep) => {
                let _ = state.db.set_job_duration(&job_id, prep.duration_ms);
                let rows: Vec<_> = prep
                    .chunks
                    .into_iter()
                    .map(|c| {
                        (
                            c.chunk_id,
                            c.chunk_index,
                            c.total_chunks,
                            c.offset_ms,
                            c.duration_ms,
                            c.audio_path.to_string_lossy().to_string(),
                            c.audio_sha256,
                        )
                    })
                    .collect();
                if let Err(e) = state.db.insert_transcribe_chunks(&job_id, &rows) {
                    let _ = state
                        .db
                        .set_job_stage(&job_id, JobStage::Failed, Some(&e.to_string()));
                }
            }
            Err(e) => {
                tracing::error!(job_id = %job_id, "youtube audio prep failed: {e}");
                let _ = state
                    .db
                    .set_job_stage(&job_id, JobStage::Failed, Some(&e));
            }
        }
        state.emit_job_event(&job_id);
    });
}

async fn list_jobs(
    State(state): State<AppState>,
    method: Method,
    headers: HeaderMap,
) -> Response {
    if let Err(code) = require_ui_or_scope(&state, &method, &headers, TokenScope::JobsRead) {
        return code.into_response();
    }
    match state.db.list_jobs() {
        Ok(jobs) => Json(json!({ "jobs": jobs })).into_response(),
        Err(e) => err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn get_job(
    State(state): State<AppState>,
    method: Method,
    headers: HeaderMap,
    Path(job_id): Path<String>,
) -> Response {
    if let Err(code) = require_ui_or_scope(&state, &method, &headers, TokenScope::JobsRead) {
        return code.into_response();
    }
    match state.db.get_job_summary(&job_id) {
        Ok(Some(job)) => Json(job).into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn delete_job(
    State(state): State<AppState>,
    method: Method,
    headers: HeaderMap,
    Path(job_id): Path<String>,
) -> Response {
    if let Err(code) = require_ui_or_scope(&state, &method, &headers, TokenScope::Admin) {
        return code.into_response();
    }
    match state.db.delete_job(&job_id) {
        Ok(0) => StatusCode::NOT_FOUND.into_response(),
        Ok(_) => {
            let work_dir = state.job_work_dir(&job_id);
            let _ = tokio::fs::remove_dir_all(&work_dir).await;
            state.emit_job_event(&job_id);
            Json(json!({ "deleted": true })).into_response()
        }
        Err(e) => err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn retry_job(
    State(state): State<AppState>,
    method: Method,
    headers: HeaderMap,
    Path(job_id): Path<String>,
) -> Response {
    if let Err(code) = require_ui_or_scope(&state, &method, &headers, TokenScope::Admin) {
        return code.into_response();
    }
    match state.db.retry_failed_job(&job_id) {
        Ok(true) => {
            state.emit_job_event(&job_id);
            match state.db.get_job_summary(&job_id) {
                Ok(Some(j)) => Json(j).into_response(),
                _ => Json(json!({ "retried": true })).into_response(),
            }
        }
        Ok(false) => {
            // Job failed during audio prep before chunks existed: re-run audio prep.
            let rec = match state.db.get_job_record(&job_id) {
                Ok(Some(r)) if r.stage == JobStage::Failed => r,
                Ok(Some(_)) => return err_json(StatusCode::BAD_REQUEST, "Job is not in failed state"),
                Ok(None) => return StatusCode::NOT_FOUND.into_response(),
                Err(e) => return err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
            };
            let _ = state.db.set_job_stage(&job_id, JobStage::Queued, None);
            state.emit_job_event(&job_id);
            if rec.source == "plex" {
                let (Some(plex), Some(part_key)) = (&state.plex, rec.plex_part_key.as_deref()) else {
                    return err_json(StatusCode::BAD_REQUEST, "Missing Plex configuration or part key");
                };
                spawn_plex_audio_prep(
                    state.clone(),
                    job_id.clone(),
                    plex.media_url(part_key),
                    plex.token().to_string(),
                );
            } else if let Some(url) = rec.youtube_url {
                spawn_youtube_audio_prep(state.clone(), job_id.clone(), url);
            } else {
                return err_json(StatusCode::BAD_REQUEST, "Cannot retry job without source media");
            }
            match state.db.get_job_summary(&job_id) {
                Ok(Some(j)) => Json(j).into_response(),
                _ => Json(json!({ "retried": true })).into_response(),
            }
        }
        Err(e) => err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn job_events_sse(
    State(state): State<AppState>,
    method: Method,
    headers: HeaderMap,
    Path(job_id): Path<String>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, StatusCode> {
    require_ui_or_scope(&state, &method, &headers, TokenScope::JobsRead)?;
    let rx = state.events.subscribe();
    let db = state.db.clone();
    let jid = job_id.clone();

    let stream = BroadcastStream::new(rx).filter_map(move |msg| match msg {
        Ok(changed_id) if changed_id == jid => db.get_job_summary(&jid).ok().flatten().map(|job| {
            let data = serde_json::to_string(&job).unwrap_or_else(|_| "{}".into());
            Ok(Event::default().event("job").data(data))
        }),
        _ => None,
    });

    Ok(Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(15))))
}

async fn get_job_subtitles(
    State(state): State<AppState>,
    method: Method,
    headers: HeaderMap,
    Path(job_id): Path<String>,
) -> Response {
    if let Err(code) = require_ui_or_scope(&state, &method, &headers, TokenScope::JobsRead) {
        return code.into_response();
    }
    match state.db.get_job_cues(&job_id) {
        Ok(cues) => Json(json!({ "job_id": job_id, "cues": cues })).into_response(),
        Err(e) => err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

#[derive(Debug, Deserialize)]
struct PatchCueRequest {
    #[serde(default)]
    ar: Option<String>,
    #[serde(default)]
    en: Option<String>,
}

async fn patch_job_cue(
    State(state): State<AppState>,
    method: Method,
    headers: HeaderMap,
    Path((job_id, cue_id)): Path<(String, u32)>,
    Json(req): Json<PatchCueRequest>,
) -> Response {
    if let Err(code) = require_ui_or_scope(&state, &method, &headers, TokenScope::Admin) {
        return code.into_response();
    }
    match state
        .db
        .update_cue(&job_id, cue_id, req.ar.as_deref(), req.en.as_deref())
    {
        Ok(true) => Json(json!({ "updated": true, "cue_id": cue_id })).into_response(),
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn download_job_srt(
    State(state): State<AppState>,
    method: Method,
    headers: HeaderMap,
    Path((job_id, lang)): Path<(String, String)>,
) -> Response {
    if let Err(code) = require_ui_or_scope(&state, &method, &headers, TokenScope::JobsRead) {
        return code.into_response();
    }
    let use_english = match lang.as_str() {
        "en" => true,
        "ar" => false,
        _ => return err_json(StatusCode::BAD_REQUEST, "lang must be 'en' or 'ar'"),
    };
    let cues = match state.db.get_job_cues(&job_id) {
        Ok(c) => c,
        Err(e) => return err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    };
    let srt = render_srt(&cues, use_english);
    let fname = format!("{job_id}.{lang}.srt");
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/x-subrip; charset=utf-8".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{fname}\""),
            ),
        ],
        srt,
    )
        .into_response()
}

async fn inject_job_subtitles(
    State(state): State<AppState>,
    method: Method,
    headers: HeaderMap,
    Path(job_id): Path<String>,
) -> Response {
    if let Err(code) = require_ui_or_scope(&state, &method, &headers, TokenScope::Admin) {
        return code.into_response();
    }
    match state.finalize_and_inject_job(&job_id).await {
        Ok(injected) => Json(json!({ "ok": true, "plex_injected": injected })).into_response(),
        Err(e) => err_json(StatusCode::BAD_GATEWAY, e),
    }
}

async fn get_glossary(
    State(state): State<AppState>,
    method: Method,
    headers: HeaderMap,
    Path(show_id): Path<String>,
) -> Response {
    if let Err(code) = require_ui_or_scope(&state, &method, &headers, TokenScope::ChunksWork) {
        return code.into_response();
    }
    match state.db.get_glossary(&show_id) {
        Ok(Some(g)) => Json(g).into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

#[derive(Debug, Deserialize)]
struct AddGlossaryEntryRequest {
    #[serde(default = "default_char_kind")]
    kind: String,
    ar: String,
    en: String,
    #[serde(default)]
    note: String,
}

fn default_char_kind() -> String {
    "character".to_string()
}

async fn add_glossary_entry(
    State(state): State<AppState>,
    method: Method,
    headers: HeaderMap,
    Path(show_id): Path<String>,
    Json(req): Json<AddGlossaryEntryRequest>,
) -> Response {
    if let Err(code) = require_ui_or_scope(&state, &method, &headers, TokenScope::Admin) {
        return code.into_response();
    }
    if state.db.get_glossary(&show_id).ok().flatten().is_none() {
        let _ = state.db.upsert_show(&show_id, None, &show_id, "", None, "");
    }
    if let Err(e) = state
        .db
        .add_glossary_entry(&show_id, &req.kind, &req.ar, &req.en, &req.note, true)
    {
        return err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string());
    }
    match state.db.get_glossary(&show_id) {
        Ok(Some(g)) => Json(g).into_response(),
        _ => Json(json!({ "ok": true })).into_response(),
    }
}

async fn delete_glossary_entry(
    State(state): State<AppState>,
    method: Method,
    headers: HeaderMap,
    Path((show_id, entry_id)): Path<(String, i64)>,
) -> Response {
    if let Err(code) = require_ui_or_scope(&state, &method, &headers, TokenScope::Admin) {
        return code.into_response();
    }
    match state.db.delete_glossary_entry(&show_id, entry_id) {
        Ok(_) => Json(json!({ "deleted": true })).into_response(),
        Err(e) => err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn approve_glossary_proposals(
    State(state): State<AppState>,
    method: Method,
    headers: HeaderMap,
    Path(show_id): Path<String>,
) -> Response {
    if let Err(code) = require_ui_or_scope(&state, &method, &headers, TokenScope::Admin) {
        return code.into_response();
    }
    match state.db.approve_all_proposals(&show_id) {
        Ok(approved) => Json(json!({ "approved": approved })).into_response(),
        Err(e) => err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

#[derive(Debug, Deserialize)]
struct ProposeGlossaryRequest {
    entries: Vec<CharacterEntry>,
}

async fn propose_glossary_entries(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(show_id): Path<String>,
    Json(req): Json<ProposeGlossaryRequest>,
) -> Response {
    if let Err(code) = require_bearer_scope(&state, &headers, TokenScope::ChunksWork) {
        return code.into_response();
    }
    for e in &req.entries {
        let _ = state.db.add_glossary_entry(
            &show_id,
            "character",
            &e.ar,
            &e.en,
            e.note.as_deref().unwrap_or("Proposed"),
            false,
        );
    }
    Json(json!({ "proposed": req.entries.len() })).into_response()
}

async fn claim_chunk(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ChunkClaimRequest>,
) -> Response {
    if let Err(code) = require_bearer_scope(&state, &headers, TokenScope::ChunksWork) {
        return code.into_response();
    }
    let lease = req.lease_seconds.clamp(30, 900);
    match state.db.claim_next_chunk(&req.worker_id, lease) {
        Ok(Some(claim)) => {
            state.emit_job_event(&claim.job_id);
            Json(claim).into_response()
        }
        Ok(None) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn get_chunk_audio(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(chunk_id): Path<String>,
) -> Response {
    if let Err(code) = require_bearer_scope(&state, &headers, TokenScope::ChunksWork) {
        return code.into_response();
    }
    let rec = match state.db.get_chunk_record(&chunk_id) {
        Ok(Some(r)) => r,
        Ok(None) => return StatusCode::NOT_FOUND.into_response(),
        Err(e) => return err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    };
    let Some(path) = rec.audio_path else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match tokio::fs::read(&path).await {
        Ok(bytes) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "audio/mpeg".to_string())],
            bytes,
        )
            .into_response(),
        Err(e) => err_json(StatusCode::NOT_FOUND, format!("audio file missing: {e}")),
    }
}

async fn submit_chunk(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(chunk_id): Path<String>,
    Json(req): Json<ChunkSubmitRequest>,
) -> Response {
    if let Err(code) = require_bearer_scope(&state, &headers, TokenScope::ChunksWork) {
        return code.into_response();
    }
    match state
        .db
        .submit_chunk(&chunk_id, &req.cues, &req.glossary_proposals)
    {
        Ok(Some((job_id, completed_stage))) => {
            state.emit_job_event(&job_id);
            if completed_stage == Some("translate") {
                let st = state.clone();
                let jid = job_id.clone();
                tokio::spawn(async move {
                    let _ = st.finalize_and_inject_job(&jid).await;
                });
            }
            Json(json!({
                "submitted": true,
                "chunk_id": chunk_id,
                "job_id": job_id,
                "completed_stage": completed_stage
            }))
            .into_response()
        }
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn fail_chunk(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(chunk_id): Path<String>,
    Json(req): Json<ChunkFailRequest>,
) -> Response {
    if let Err(code) = require_bearer_scope(&state, &headers, TokenScope::ChunksWork) {
        return code.into_response();
    }
    match state
        .db
        .fail_chunk(&chunk_id, &req.code, req.detail.as_deref())
    {
        Ok(Some(job_id)) => {
            state.emit_job_event(&job_id);
            Json(json!({ "failed": true, "chunk_id": chunk_id, "job_id": job_id })).into_response()
        }
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn record_usage(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<UsageRunRequest>,
) -> Response {
    if let Err(code) = require_bearer_scope(&state, &headers, TokenScope::ChunksWork) {
        return code.into_response();
    }
    match state.db.record_usage(&req) {
        Ok(()) => (
            StatusCode::ACCEPTED,
            Json(json!({ "recorded": true, "run_id": req.run_id })),
        )
            .into_response(),
        Err(e) => err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::path::PathBuf;

    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use haki_core::contract::{ChunkClaimResponse, JobSummary};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    use super::*;
    use crate::db::Database;
    use crate::state::TokenGrant;

    fn test_state() -> AppState {
        let mut tokens = HashMap::new();
        tokens.insert(
            "worker-tok".to_string(),
            TokenGrant {
                scopes: vec![TokenScope::ChunksWork, TokenScope::JobsRead],
            },
        );
        tokens.insert(
            "admin-tok".to_string(),
            TokenGrant {
                scopes: vec![TokenScope::Admin],
            },
        );
        let db = Database::open_in_memory().unwrap();
        let data_dir = PathBuf::from(format!("/tmp/haki-test-{}", uuid::Uuid::new_v4().simple()));
        AppState::new(db, None, data_dir, tokens, true)
    }

    #[tokio::test]
    async fn meta_requires_auth_and_returns_contract_version() {
        let app = router(test_state());

        let unauth = app
            .clone()
            .oneshot(Request::get("/api/v1/meta").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        let res = app
            .oneshot(
                Request::get("/api/v1/meta")
                    .header("authorization", "Bearer worker-tok")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let meta: MetaResponse = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(meta.api_version, 1);
        assert_eq!(meta.contract_version, CONTRACT_VERSION);
        assert!(!meta.work.paused);
    }

    #[tokio::test]
    async fn worker_token_cannot_pause_admin_control() {
        let app = router(test_state());

        let forbidden = app
            .clone()
            .oneshot(
                Request::post("/api/v1/control/pause")
                    .header("authorization", "Bearer worker-tok")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);

        let allowed = app
            .clone()
            .oneshot(
                Request::post("/api/v1/control/pause")
                    .header("authorization", "Bearer admin-tok")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn claim_chunk_returns_204_when_queue_empty() {
        let app = router(test_state());
        let body = serde_json::to_vec(&json!({
            "node_id": "node-1",
            "worker_id": "w-1"
        }))
        .unwrap();

        let res = app
            .oneshot(
                Request::post("/api/v1/chunks/claim")
                    .header("authorization", "Bearer worker-tok")
                    .header("content-type", "application/json")
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::NO_CONTENT);
    }

    #[tokio::test]
    async fn full_transcribe_to_translate_to_srt_lifecycle() {
        let state = test_state();
        state
            .db
            .upsert_show("al-nadam", Some("100"), "Al Nadam", "الندم", Some(2016), "Damascus drama")
            .unwrap();
        state
            .db
            .create_job(
                "job_1",
                "al-nadam",
                "youtube",
                None,
                None,
                Some("https://youtube.com/watch?v=test"),
                "Al Nadam E01",
                Some("S01E01"),
                60_000,
            )
            .unwrap();
        state
            .db
            .insert_transcribe_chunks(
                "job_1",
                &[(
                    "chk_t1".into(),
                    1,
                    1,
                    0,
                    60_000,
                    "/tmp/fake.mp3".into(),
                    "abc123".into(),
                )],
            )
            .unwrap();

        let app = router(state.clone());

        // 1. Claim transcribe chunk
        let claim_res = app
            .clone()
            .oneshot(
                Request::post("/api/v1/chunks/claim")
                    .header("authorization", "Bearer worker-tok")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"node_id":"arch","worker_id":"w1"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(claim_res.status(), StatusCode::OK);
        let claim_bytes = claim_res.into_body().collect().await.unwrap().to_bytes();
        let claim: ChunkClaimResponse = serde_json::from_slice(&claim_bytes).unwrap();
        assert_eq!(claim.stage, "transcribe");
        assert_eq!(claim.chunk_id, "chk_t1");

        // 2. Submit transcribe cues + glossary proposal -> should auto-promote to translate
        let sub_body = serde_json::to_vec(&json!({
            "cues": [
                { "start_s": 1.2, "end_s": 4.1, "speaker": "Orwa", "ar": "هي حكاية يحكمها الندم." }
            ],
            "glossary_proposals": [
                { "ar": "أم عوض", "en": "Umm Awad", "note": "Housekeeper" }
            ]
        }))
        .unwrap();
        let sub_res = app
            .clone()
            .oneshot(
                Request::post("/api/v1/chunks/chk_t1/submit")
                    .header("authorization", "Bearer worker-tok")
                    .header("content-type", "application/json")
                    .body(Body::from(sub_body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(sub_res.status(), StatusCode::OK);

        // Verify glossary proposal persisted
        let gloss = state.db.get_glossary("al-nadam").unwrap().unwrap();
        assert_eq!(gloss.proposals.len(), 1);
        assert_eq!(gloss.proposals[0].en, "Umm Awad");

        // 3. Claim auto-created translate batch
        let tr_claim_res = app
            .clone()
            .oneshot(
                Request::post("/api/v1/chunks/claim")
                    .header("authorization", "Bearer worker-tok")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"node_id":"arch","worker_id":"w1"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(tr_claim_res.status(), StatusCode::OK);
        let tr_claim: ChunkClaimResponse = serde_json::from_slice(
            &tr_claim_res.into_body().collect().await.unwrap().to_bytes(),
        )
        .unwrap();
        assert_eq!(tr_claim.stage, "translate");
        assert_eq!(tr_claim.translate_payload.as_ref().unwrap().cues.len(), 1);

        // 4. Submit translation
        let tr_sub = serde_json::to_vec(&json!({
            "cues": [
                { "id": 1, "speaker": "Orwa", "en": "It is a story ruled by regret." }
            ]
        }))
        .unwrap();
        let tr_res = app
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/chunks/{}/submit", tr_claim.chunk_id))
                    .header("authorization", "Bearer worker-tok")
                    .header("content-type", "application/json")
                    .body(Body::from(tr_sub))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(tr_res.status(), StatusCode::OK);

        // Give async finalize_and_inject_job a moment to write SRTs & flip stage to Done
        tokio::time::sleep(Duration::from_millis(80)).await;

        let job_res = app
            .clone()
            .oneshot(Request::get("/api/v1/jobs/job_1").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(job_res.status(), StatusCode::OK);
        let job: JobSummary = serde_json::from_slice(
            &job_res.into_body().collect().await.unwrap().to_bytes(),
        )
        .unwrap();
        assert_eq!(job.stage, JobStage::Done);
        assert_eq!(job.cue_count, 1);

        // 5. Download rendered English SRT
        let srt_res = app
            .oneshot(
                Request::get("/api/v1/jobs/job_1/srt/en")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(srt_res.status(), StatusCode::OK);
        let srt_text = String::from_utf8(
            srt_res.into_body().collect().await.unwrap().to_bytes().to_vec(),
        )
        .unwrap();
        assert!(srt_text.contains("It is a story ruled by regret."));
        let _ = std::fs::remove_dir_all(&state.data_dir);
    }
}
