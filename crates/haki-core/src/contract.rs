use serde::{Deserialize, Serialize};

pub const API_VERSION: u32 = 1;
pub const CONTRACT_VERSION: &str = "0.1.0";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TokenScope {
    #[serde(rename = "chunks:work")]
    ChunksWork,
    #[serde(rename = "jobs:read")]
    JobsRead,
    #[serde(rename = "admin")]
    Admin,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkStatus {
    pub enabled: bool,
    pub paused: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioSpec {
    pub format: String,
    pub bitrate_kbps: u32,
    pub sample_rate_hz: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetaResponse {
    pub api_version: u32,
    pub contract_version: String,
    pub work: WorkStatus,
    pub audio: AudioSpec,
    pub recommended_concurrency: u32,
    pub scopes: Vec<TokenScope>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobStage {
    Queued,
    Preparing,
    Transcribing,
    Translating,
    Stitching,
    Aligning,
    Injecting,
    Done,
    Failed,
}

impl JobStage {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Preparing => "preparing",
            Self::Transcribing => "transcribing",
            Self::Translating => "translating",
            Self::Stitching => "stitching",
            Self::Aligning => "aligning",
            Self::Injecting => "injecting",
            Self::Done => "done",
            Self::Failed => "failed",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "preparing" => Self::Preparing,
            "transcribing" => Self::Transcribing,
            "translating" => Self::Translating,
            "stitching" => Self::Stitching,
            "aligning" => Self::Aligning,
            "injecting" => Self::Injecting,
            "done" => Self::Done,
            "failed" => Self::Failed,
            _ => Self::Queued,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkStatusItem {
    pub chunk_id: String,
    pub stage: String,
    pub chunk_index: u32,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobSummary {
    pub job_id: String,
    pub show_id: String,
    pub title: String,
    pub episode_code: Option<String>,
    pub source: String,
    pub plex_rating_key: Option<String>,
    pub youtube_url: Option<String>,
    pub duration_ms: u64,
    pub stage: JobStage,
    pub error_message: Option<String>,
    pub chunks_total: u32,
    pub chunks_done: u32,
    pub cue_count: u32,
    pub elapsed_s: Option<f64>,
    pub plex_injected: bool,
    pub chunks: Vec<ChunkStatusItem>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterEntry {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<i64>,
    pub ar: String,
    pub en: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default = "default_true")]
    pub approved: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TermEntry {
    pub ar: String,
    pub en: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShowGlossary {
    pub show_id: String,
    pub title_ar: String,
    pub title_en: String,
    pub dialect: String,
    pub synopsis: String,
    pub characters: Vec<CharacterEntry>,
    pub proposals: Vec<CharacterEntry>,
    pub terms: Vec<TermEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubtitleCue {
    pub id: u32,
    pub start_ms: u64,
    pub end_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker: Option<String>,
    pub ar: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub en: Option<String>,
    #[serde(default)]
    pub cps: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkClaimRequest {
    pub node_id: String,
    pub worker_id: String,
    #[serde(default = "default_lease_seconds")]
    pub lease_seconds: u32,
}

fn default_lease_seconds() -> u32 {
    300
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslateContextCue {
    pub id: u32,
    pub start_s: f64,
    pub end_s: f64,
    pub speaker: String,
    pub ar: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslateBatchPayload {
    pub prev_context: Vec<TranslateContextCue>,
    pub cues: Vec<TranslateContextCue>,
    pub next_context: Vec<TranslateContextCue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkClaimResponse {
    pub chunk_id: String,
    pub job_id: String,
    pub show_id: String,
    pub stage: String,
    pub chunk_index: u32,
    pub total_chunks: u32,
    pub offset_ms: u64,
    pub duration_ms: u64,
    pub lease_expires_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translate_payload: Option<TranslateBatchPayload>,
    pub glossary: ShowGlossary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmittedCue {
    #[serde(default)]
    pub id: Option<u32>,
    #[serde(default)]
    pub start_s: Option<f64>,
    #[serde(default)]
    pub end_s: Option<f64>,
    #[serde(default)]
    pub start_ms: Option<u64>,
    #[serde(default)]
    pub end_ms: Option<u64>,
    #[serde(default)]
    pub speaker: Option<String>,
    #[serde(default)]
    pub ar: Option<String>,
    #[serde(default)]
    pub en: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkSubmitRequest {
    pub cues: Vec<SubmittedCue>,
    #[serde(default)]
    pub glossary_proposals: Vec<CharacterEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkFailRequest {
    pub code: String,
    #[serde(default)]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageRunRequest {
    pub run_id: String,
    pub kind: String,
    pub job_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chunk_id: Option<String>,
    pub model: String,
    pub effort: String,
    pub status: String,
    pub duration_ms: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub thinking_tokens: u64,
    pub cache_read_tokens: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeHeartbeatRequest {
    pub node_id: String,
    pub status: String,
    pub active_workers: u32,
    #[serde(default)]
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeStatusResponse {
    pub online: bool,
    pub node_id: Option<String>,
    pub status: String,
    pub active_workers: u32,
    pub paused: bool,
    pub last_seen_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlexShowItem {
    pub rating_key: String,
    pub show_id: String,
    pub title: String,
    pub title_ar: String,
    pub year: Option<u32>,
    pub summary: String,
    pub episode_count: u32,
    pub subtitled_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlexEpisodeItem {
    pub rating_key: String,
    pub season: u32,
    pub episode: u32,
    pub code: String,
    pub title: String,
    pub duration_ms: u64,
    pub file_name: String,
    pub part_key: String,
    pub has_en_sub: bool,
    pub has_ar_sub: bool,
    pub job: Option<JobSummary>,
}
