use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use haki_core::contract::{
    API_VERSION, AudioSpec, CONTRACT_VERSION, ChunkClaimRequest, MetaResponse, TokenScope,
    UsageRunRequest, WorkStatus,
};
use serde_json::json;

use crate::state::AppState;

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/healthz", get(healthz))
        .route("/api/v1/meta", get(get_meta))
        .route("/api/v1/control/pause", post(pause_work))
        .route("/api/v1/control/resume", post(resume_work))
        .route("/api/v1/jobs", get(list_jobs))
        .route("/api/v1/shows/{show_id}/glossary", get(get_glossary))
        .route("/api/v1/chunks/claim", post(claim_chunk))
        .route("/api/v1/usage-runs", post(record_usage))
        .with_state(state)
}

fn extract_bearer(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(axum::http::header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
}

fn require_scope(
    state: &AppState,
    headers: &HeaderMap,
    scope: TokenScope,
) -> Result<Vec<TokenScope>, StatusCode> {
    let token = extract_bearer(headers).ok_or(StatusCode::UNAUTHORIZED)?;
    if state.scopes_for(token).is_none() {
        return Err(StatusCode::UNAUTHORIZED);
    }
    state
        .authorize(token, scope)
        .ok_or(StatusCode::FORBIDDEN)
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
    let paused = state.store.read().expect("store lock").paused;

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

async fn pause_work(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StatusCode> {
    require_scope(&state, &headers, TokenScope::Admin)?;
    state.store.write().expect("store lock").paused = true;
    Ok(Json(json!({ "paused": true })))
}

async fn resume_work(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StatusCode> {
    require_scope(&state, &headers, TokenScope::Admin)?;
    state.store.write().expect("store lock").paused = false;
    Ok(Json(json!({ "paused": false })))
}

async fn list_jobs(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StatusCode> {
    require_scope(&state, &headers, TokenScope::JobsRead)?;
    let jobs = state.store.read().expect("store lock").jobs.clone();
    Ok(Json(json!({ "jobs": jobs })))
}

async fn get_glossary(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(show_id): Path<String>,
) -> Result<impl IntoResponse, StatusCode> {
    require_scope(&state, &headers, TokenScope::ChunksWork)?;
    let glossary = state
        .store
        .read()
        .expect("store lock")
        .glossaries
        .get(&show_id)
        .cloned()
        .ok_or(StatusCode::NOT_FOUND)?;
    Ok(Json(glossary))
}

async fn claim_chunk(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(_req): Json<ChunkClaimRequest>,
) -> Result<StatusCode, StatusCode> {
    require_scope(&state, &headers, TokenScope::ChunksWork)?;
    // Scaffold returns 204 No Content until media ingest and chunk queue persistence land.
    Ok(StatusCode::NO_CONTENT)
}

async fn record_usage(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<UsageRunRequest>,
) -> Result<impl IntoResponse, StatusCode> {
    require_scope(&state, &headers, TokenScope::ChunksWork)?;
    Ok((
        StatusCode::ACCEPTED,
        Json(json!({ "recorded": true, "run_id": req.run_id })),
    ))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    use super::*;
    use crate::state::TokenGrant;

    fn test_state() -> AppState {
        let mut tokens = HashMap::new();
        tokens.insert(
            "worker-tok".to_string(),
            TokenGrant {
                scopes: vec![TokenScope::ChunksWork],
            },
        );
        tokens.insert(
            "admin-tok".to_string(),
            TokenGrant {
                scopes: vec![TokenScope::Admin],
            },
        );
        AppState::new(tokens)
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
}
