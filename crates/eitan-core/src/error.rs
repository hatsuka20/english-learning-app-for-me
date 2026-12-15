pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("cannot prepare the database directory: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid setting in the database: {0}")]
    Settings(#[from] serde_json::Error),
    #[error("scheduler error: {0}")]
    Scheduler(#[from] fsrs::FSRSError),
    #[error("the database has schema version {0}, which this version of eitan does not support")]
    NewerDatabase(i64),
    #[error("card {0} does not exist")]
    CardNotFound(i64),
    #[error("card {existing_id} already has this English text")]
    DuplicateEnglish { existing_id: i64 },
    #[error("{0}")]
    Invalid(String),
}
