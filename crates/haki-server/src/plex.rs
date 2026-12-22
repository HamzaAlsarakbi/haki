use haki_core::contract::{PlexEpisodeItem, PlexShowItem};
use reqwest::Client;
use serde::Deserialize;

#[derive(Clone)]
pub struct PlexClient {
    base_url: String,
    token: String,
    http: Client,
}

#[derive(Debug, thiserror::Error)]
pub enum PlexError {
    #[error("Plex HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("Plex returned status {0}: {1}")]
    Status(u16, String),
}

#[derive(Debug, Deserialize)]
struct PlexContainer<T> {
    #[serde(rename = "MediaContainer")]
    media_container: T,
}

#[derive(Debug, Deserialize)]
struct SectionsContainer {
    #[serde(rename = "Directory", default)]
    directories: Vec<SectionDir>,
}

#[derive(Debug, Deserialize)]
struct SectionDir {
    key: String,
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Debug, Deserialize)]
struct ShowsContainer {
    #[serde(rename = "Metadata", default)]
    metadata: Vec<PlexShowDir>,
    #[serde(rename = "Directory", default)]
    directories: Vec<PlexShowDir>,
}

#[derive(Debug, Deserialize)]
struct PlexShowDir {
    #[serde(rename = "ratingKey")]
    rating_key: String,
    title: String,
    #[serde(rename = "originalTitle", default)]
    original_title: Option<String>,
    #[serde(default)]
    year: Option<u32>,
    #[serde(default)]
    summary: Option<String>,
    #[serde(rename = "leafCount", default)]
    leaf_count: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct EpisodesContainer {
    #[serde(rename = "Metadata", default)]
    metadata: Vec<PlexEpisodeMeta>,
}

#[derive(Debug, Deserialize)]
struct PlexEpisodeMeta {
    #[serde(rename = "ratingKey")]
    rating_key: String,
    #[serde(rename = "grandparentRatingKey", default)]
    grandparent_rating_key: Option<String>,
    #[serde(rename = "grandparentTitle", default)]
    grandparent_title: Option<String>,
    #[serde(default)]
    title: String,
    #[serde(rename = "parentIndex", default)]
    parent_index: Option<u32>,
    #[serde(default)]
    index: Option<u32>,
    #[serde(default)]
    duration: Option<u64>,
    #[serde(rename = "Media", default)]
    media: Vec<PlexMedia>,
}

#[derive(Debug, Deserialize)]
struct PlexMedia {
    #[serde(rename = "Part", default)]
    parts: Vec<PlexPart>,
}

#[derive(Debug, Deserialize)]
struct PlexPart {
    #[serde(default)]
    key: String,
    #[serde(default)]
    file: String,
    #[serde(rename = "Stream", default)]
    streams: Vec<PlexStream>,
}

#[derive(Debug, Deserialize)]
struct PlexStream {
    #[serde(rename = "streamType", default)]
    stream_type: u32,
    #[serde(rename = "languageCode", default)]
    language_code: Option<String>,
    #[serde(default)]
    language: Option<String>,
}

impl PlexClient {
    pub fn from_env() -> Option<Self> {
        let base_url = std::env::var("PLEX_URL").ok()?.trim().trim_end_matches('/').to_string();
        let token = std::env::var("PLEX_TOKEN").ok()?.trim().to_string();
        if base_url.is_empty() || token.is_empty() {
            return None;
        }
        Some(Self {
            base_url,
            token,
            http: Client::new(),
        })
    }

    pub fn host_label(&self) -> String {
        if let Ok(url) = reqwest::Url::parse(&self.base_url) {
            let host = url.host_str().unwrap_or("vault");
            if host == "100.125.64.54" {
                return "vault".to_string();
            }
            return host.to_string();
        }
        "vault".to_string()
    }

    pub fn media_url(&self, part_key: &str) -> String {
        if part_key.starts_with("http://") || part_key.starts_with("https://") {
            part_key.to_string()
        } else {
            format!("{}{}", self.base_url, part_key)
        }
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    async fn get_json<T: serde::de::DeserializeOwned>(&self, path: &str) -> Result<T, PlexError> {
        let url = format!("{}{}", self.base_url, path);
        let res = self
            .http
            .get(&url)
            .header("X-Plex-Token", &self.token)
            .header("Accept", "application/json")
            .send()
            .await?;
        let status = res.status();
        if !status.is_success() {
            let text = res.text().await.unwrap_or_default();
            return Err(PlexError::Status(status.as_u16(), text.chars().take(200).collect()));
        }
        Ok(res.json::<T>().await?)
    }

    pub async fn list_tv_shows(&self) -> Result<Vec<PlexShowItem>, PlexError> {
        let sections: PlexContainer<SectionsContainer> = self.get_json("/library/sections").await?;
        let mut shows = Vec::new();
        for dir in sections.media_container.directories {
            if dir.kind != "show" {
                continue;
            }
            let list: PlexContainer<ShowsContainer> = self
                .get_json(&format!("/library/sections/{}/all", dir.key))
                .await?;
            let items = if !list.media_container.metadata.is_empty() {
                list.media_container.metadata
            } else {
                list.media_container.directories
            };
            for s in items {
                let show_id = format!("plex_{}", s.rating_key);
                let title_ar = s.original_title.unwrap_or_default();
                shows.push(PlexShowItem {
                    rating_key: s.rating_key,
                    show_id,
                    title: s.title,
                    title_ar,
                    year: s.year,
                    summary: s.summary.unwrap_or_default(),
                    episode_count: s.leaf_count.unwrap_or(0),
                    subtitled_count: 0,
                });
            }
        }
        Ok(shows)
    }

    pub async fn list_show_episodes(&self, show_rating_key: &str) -> Result<Vec<PlexEpisodeItem>, PlexError> {
        let list: PlexContainer<EpisodesContainer> = self
            .get_json(&format!("/library/metadata/{show_rating_key}/allLeaves"))
            .await?;

        // `/allLeaves` omits Media.Part.Stream; fetch full stream lists in batches of 50.
        let mut streams_by_rk: std::collections::HashMap<String, (bool, bool)> =
            std::collections::HashMap::new();
        let all_keys: Vec<String> = list
            .media_container
            .metadata
            .iter()
            .map(|e| e.rating_key.clone())
            .collect();
        for batch in all_keys.chunks(50) {
            let joined = batch.join(",");
            if let Ok(detail) = self
                .get_json::<PlexContainer<EpisodesContainer>>(&format!("/library/metadata/{joined}"))
                .await
            {
                for ep in detail.media_container.metadata {
                    let mut has_en = false;
                    let mut has_ar = false;
                    if let Some(p) = ep.media.first().and_then(|m| m.parts.first()) {
                        for st in &p.streams {
                            if st.stream_type == 3 {
                                let lc = st.language_code.as_deref().unwrap_or("").to_lowercase();
                                let lang = st.language.as_deref().unwrap_or("").to_lowercase();
                                if lc == "eng" || lc == "en" || lang.contains("english") {
                                    has_en = true;
                                }
                                if lc == "ara" || lc == "ar" || lang.contains("arabic") {
                                    has_ar = true;
                                }
                            }
                        }
                    }
                    streams_by_rk.insert(ep.rating_key, (has_en, has_ar));
                }
            }
        }

        let mut out = Vec::new();
        for ep in list.media_container.metadata {
            let season = ep.parent_index.unwrap_or(1);
            let episode = ep.index.unwrap_or(0);
            let code = format!("S{season:02}E{episode:02}");
            let part = ep.media.first().and_then(|m| m.parts.first());
            let part_key = part.map(|p| p.key.clone()).unwrap_or_default();
            let file_name = part
                .map(|p| {
                    p.file
                        .rsplit(['/', '\\'])
                        .next()
                        .unwrap_or(&p.file)
                        .to_string()
                })
                .unwrap_or_default();
            let (has_en, has_ar) = streams_by_rk
                .get(&ep.rating_key)
                .copied()
                .unwrap_or((false, false));
            out.push(PlexEpisodeItem {
                rating_key: ep.rating_key,
                season,
                episode,
                code,
                title: ep.title,
                duration_ms: ep.duration.unwrap_or(0),
                file_name,
                part_key,
                has_en_sub: has_en,
                has_ar_sub: has_ar,
                job: None,
            });
        }
        out.sort_by_key(|e| (e.season, e.episode));
        Ok(out)
    }

    pub async fn get_episode_detail(&self, rating_key: &str) -> Result<Option<(PlexEpisodeItem, Option<String>, Option<String>)>, PlexError> {
        let list: PlexContainer<EpisodesContainer> = self
            .get_json(&format!("/library/metadata/{rating_key}"))
            .await?;
        let Some(ep) = list.media_container.metadata.into_iter().next() else {
            return Ok(None);
        };
        let gp_key = ep.grandparent_rating_key.clone();
        let gp_title = ep.grandparent_title.clone();
        let season = ep.parent_index.unwrap_or(1);
        let episode = ep.index.unwrap_or(0);
        let part = ep.media.first().and_then(|m| m.parts.first());
        let part_key = part.map(|p| p.key.clone()).unwrap_or_default();
        let file_name = part
            .map(|p| p.file.rsplit(['/', '\\']).next().unwrap_or(&p.file).to_string())
            .unwrap_or_default();
        let mut has_en = false;
        let mut has_ar = false;
        if let Some(p) = part {
            for st in &p.streams {
                if st.stream_type == 3 {
                    let lc = st.language_code.as_deref().unwrap_or("").to_lowercase();
                    let lang = st.language.as_deref().unwrap_or("").to_lowercase();
                    if lc == "eng" || lc == "en" || lang.contains("english") {
                        has_en = true;
                    }
                    if lc == "ara" || lc == "ar" || lang.contains("arabic") {
                        has_ar = true;
                    }
                }
            }
        }
        Ok(Some((
            PlexEpisodeItem {
                rating_key: ep.rating_key,
                season,
                episode,
                code: format!("S{season:02}E{episode:02}"),
                title: ep.title,
                duration_ms: ep.duration.unwrap_or(0),
                file_name,
                part_key,
                has_en_sub: has_en,
                has_ar_sub: has_ar,
                job: None,
            },
            gp_key,
            gp_title,
        )))
    }

    /// Uploads an external `.srt` subtitle track directly into Plex via HTTP API
    /// (`POST /library/metadata/{rating_key}/subtitles`).
    pub async fn upload_subtitle(
        &self,
        rating_key: &str,
        title: &str,
        language: &str,
        srt_bytes: Vec<u8>,
    ) -> Result<(), PlexError> {
        let url = format!("{}/library/metadata/{rating_key}/subtitles", self.base_url);
        let res = self
            .http
            .post(&url)
            .header("X-Plex-Token", &self.token)
            .header("Content-Type", "application/octet-stream")
            .query(&[
                ("title", title),
                ("language", language),
                ("format", "srt"),
                ("forced", "0"),
                ("hearingImpaired", "0"),
            ])
            .body(srt_bytes)
            .send()
            .await?;
        let status = res.status();
        if !status.is_success() {
            let text = res.text().await.unwrap_or_default();
            return Err(PlexError::Status(status.as_u16(), text.chars().take(200).collect()));
        }
        Ok(())
    }

    pub async fn refresh_metadata(&self, rating_key: &str) -> Result<(), PlexError> {
        let url = format!("{}/library/metadata/{rating_key}/refresh", self.base_url);
        let res = self
            .http
            .put(&url)
            .header("X-Plex-Token", &self.token)
            .send()
            .await?;
        let status = res.status();
        if !status.is_success() {
            let text = res.text().await.unwrap_or_default();
            return Err(PlexError::Status(status.as_u16(), text.chars().take(200).collect()));
        }
        Ok(())
    }
}
