use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use haki_core::contract::{JobStage, TokenScope};
use haki_core::srt::render_srt;
use tokio::sync::broadcast;

use crate::db::Database;
use crate::plex::PlexClient;

#[derive(Debug, Clone)]
pub struct TokenGrant {
    pub scopes: Vec<TokenScope>,
}

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Database>,
    pub plex: Option<PlexClient>,
    pub data_dir: PathBuf,
    pub tokens: Arc<HashMap<String, TokenGrant>>,
    pub trust_loopback_ui: bool,
    pub recommended_concurrency: u32,
    pub events: broadcast::Sender<String>,
    pub prep_semaphore: Arc<tokio::sync::Semaphore>,
}

impl AppState {
    pub fn new(
        db: Database,
        plex: Option<PlexClient>,
        data_dir: PathBuf,
        tokens: HashMap<String, TokenGrant>,
        trust_loopback_ui: bool,
    ) -> Self {
        let (events, _) = broadcast::channel(256);
        Self {
            db: Arc::new(db),
            plex,
            data_dir,
            tokens: Arc::new(tokens),
            trust_loopback_ui,
            recommended_concurrency: 5,
            events,
            prep_semaphore: Arc::new(tokio::sync::Semaphore::new(2)),
        }
    }

    pub fn authorize(&self, bearer: &str, required: TokenScope) -> Option<Vec<TokenScope>> {
        let grant = self.tokens.get(bearer)?;
        if grant.scopes.contains(&TokenScope::Admin) || grant.scopes.contains(&required) {
            Some(grant.scopes.clone())
        } else {
            None
        }
    }

    pub fn scopes_for(&self, bearer: &str) -> Option<Vec<TokenScope>> {
        self.tokens.get(bearer).map(|g| g.scopes.clone())
    }

    pub fn emit_job_event(&self, job_id: &str) {
        let _ = self.events.send(job_id.to_string());
    }

    pub fn job_work_dir(&self, job_id: &str) -> PathBuf {
        self.data_dir.join("jobs").join(job_id)
    }

    /// Renders `.ar.srt` and `.en.srt` to disk and uploads them to Plex if this is a Plex job.
    pub async fn finalize_and_inject_job(&self, job_id: &str) -> Result<bool, String> {
        let job = self
            .db
            .get_job_record(job_id)
            .map_err(|e| format!("db error: {e}"))?
            .ok_or_else(|| "job not found".to_string())?;
        let cues = self
            .db
            .get_job_cues(job_id)
            .map_err(|e| format!("db cues error: {e}"))?;

        let work_dir = self.job_work_dir(job_id);
        tokio::fs::create_dir_all(&work_dir)
            .await
            .map_err(|e| format!("mkdir failed: {e}"))?;

        let ar_srt = render_srt(&cues, false);
        let en_srt = render_srt(&cues, true);
        let ar_path = work_dir.join("ar.srt");
        let en_path = work_dir.join("en.srt");
        tokio::fs::write(&ar_path, ar_srt.as_bytes())
            .await
            .map_err(|e| format!("write ar.srt failed: {e}"))?;
        tokio::fs::write(&en_path, en_srt.as_bytes())
            .await
            .map_err(|e| format!("write en.srt failed: {e}"))?;

        let _ = self.db.set_job_srts(
            job_id,
            &ar_path.to_string_lossy(),
            &en_path.to_string_lossy(),
        );

        if job.source == "plex"
            && let (Some(plex), Some(rk)) = (&self.plex, job.plex_rating_key.as_deref())
        {
            let _ = self.db.set_job_stage(job_id, JobStage::Injecting, None);
            self.emit_job_event(job_id);

            let stem = job
                .episode_code
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(job_id);
            let en_name = format!("haki.{stem}.en.srt");
            let ar_name = format!("haki.{stem}.ar.srt");

            let mut upload_errs = Vec::new();
            if !ar_srt.trim().is_empty()
                && let Err(e) = plex
                    .upload_subtitle(rk, &ar_name, ar_srt.into_bytes())
                    .await
            {
                upload_errs.push(format!("AR upload: {e}"));
            }
            if !en_srt.trim().is_empty()
                && let Err(e) = plex
                    .upload_subtitle(rk, &en_name, en_srt.into_bytes())
                    .await
            {
                upload_errs.push(format!("EN upload: {e}"));
            }

            if upload_errs.is_empty() {
                if let Err(e) = plex.refresh_metadata(rk).await {
                    tracing::warn!(%job_id, rating_key = %rk, "plex refresh warning: {e}");
                }
                let _ = self.db.mark_job_plex_injected(job_id);
                self.emit_job_event(job_id);
                return Ok(true);
            }

            let err_msg = format!("SRTs saved, Plex upload failed: {}", upload_errs.join("; "));
            tracing::error!(%job_id, "{err_msg}");
            let _ = self.db.set_job_stage(job_id, JobStage::Done, Some(&err_msg));
            self.emit_job_event(job_id);
            return Err(err_msg);
        }

        let _ = self.db.set_job_stage(job_id, JobStage::Done, None);
        self.emit_job_event(job_id);
        Ok(false)
    }
}
