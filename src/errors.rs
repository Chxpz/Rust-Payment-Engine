use thiserror::Error;

#[derive(Error, Debug)]
pub enum EngineError {
    #[error("csv error: {0}")]
    Csv(#[from] csv::Error),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("decimal parse error: {0}")]
    ParseDecimal(String),

    #[error("invalid row: {0}")]
    InvalidRow(String),
}
