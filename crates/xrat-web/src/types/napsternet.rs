use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NapsternetRequest {
    #[serde(default)]
    pub input: String,
    #[serde(default)]
    pub content_base64: Option<String>,
    #[serde(default)]
    pub filename: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub password: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NapsternetResult {
    pub format: String,
    pub links: Vec<String>,
    pub raw_blocks: Vec<String>,
    pub creator_message: Option<String>,
    pub imported_configs: usize,
    pub total_configs: i64,
}
