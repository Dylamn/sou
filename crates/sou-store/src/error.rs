use std::error::Error;
use std::fmt::Display;

#[derive(Debug, PartialEq)]
pub enum StoreError {
    DuplicateCategory(String),
    Sql(rusqlite::Error),
}

impl From<rusqlite::Error> for StoreError {
    fn from(value: rusqlite::Error) -> Self {
        Self::Sql(value)
    }
}

impl Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StoreError::DuplicateCategory(name) => {
                write!(f, "category \"{}\" already exists", name)
            }
            StoreError::Sql(err) => {
                write!(f, "sql error occurred: {}", err)
            }
        }
    }
}

impl Error for StoreError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            StoreError::Sql(err) => Some(err),
            StoreError::DuplicateCategory(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sql_error_exposes_its_cause() {
        let err = StoreError::Sql(rusqlite::Error::QueryReturnedNoRows);

        let source = err.source().expect("Sql should have a source");
        assert_eq!(
            source.to_string(),
            rusqlite::Error::QueryReturnedNoRows.to_string()
        );
    }

    #[test]
    fn duplicate_category_has_no_source() {
        let err = StoreError::DuplicateCategory("rent".to_owned());

        assert!(err.source().is_none());
    }
}
