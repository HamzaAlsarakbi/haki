use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use haki_core::contract::{JobSummary, ShowGlossary, TokenScope};

#[derive(Debug, Clone)]
pub struct TokenGrant {
    pub scopes: Vec<TokenScope>,
}

#[derive(Debug, Default)]
pub struct Store {
    pub paused: bool,
    pub jobs: Vec<JobSummary>,
    pub glossaries: HashMap<String, ShowGlossary>,
}

#[derive(Clone)]
pub struct AppState {
    pub tokens: Arc<HashMap<String, TokenGrant>>,
    pub store: Arc<RwLock<Store>>,
    pub recommended_concurrency: u32,
}

impl AppState {
    pub fn new(tokens: HashMap<String, TokenGrant>) -> Self {
        Self {
            tokens: Arc::new(tokens),
            store: Arc::new(RwLock::new(Store::default())),
            recommended_concurrency: 5,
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
}
