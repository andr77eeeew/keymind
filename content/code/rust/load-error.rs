#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("could not read {path}: {source}")]
    Read { path: String, source: io::Error },
    #[error("line {0} is not valid: {1:?}")]
    Line(usize, String),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}
