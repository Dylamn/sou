use std::error::Error;
use std::fmt::{Display, Formatter};

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum CategoryError {
    Empty,
}

impl Display for CategoryError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => write!(f, "Provided category name is empty"),
        }
    }
}


impl Error for CategoryError {}

#[derive(Debug, Eq, PartialEq)]
pub struct Category(String);

impl Category {
    pub fn name(&self) -> &str {
        &self.0
    }

    pub fn new(name: &str) -> Result<Category, CategoryError> {
        let clean_name = name.trim().to_lowercase();
        if clean_name.is_empty() {
            return Err(CategoryError::Empty);
        }

        Ok(Category(clean_name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_category_is_rejected() {
        assert_eq!(Category::new(""), Err(CategoryError::Empty));
        assert_eq!(Category::new("   "), Err(CategoryError::Empty));
    }

    #[test]
    fn category_is_case_insensitive() {
        assert_eq!(
            Category::new("Category").unwrap(),
            Category::new("CATegory").unwrap()
        );
    }

    #[test]
    fn category_is_trimmed() {
        assert_eq!(
            Category::new("spam ").unwrap(),
            Category::new(" spam").unwrap()
        );
    }

    #[test]
    fn tabs_and_newlines_are_trimmed() {
        assert_eq!(
            Category::new("\tRent\n").unwrap(),
            Category::new("rent").unwrap()
        );
        assert_eq!(Category::new("\t\n "), Err(CategoryError::Empty));
    }

    #[test]
    fn trimming_and_case_combine() {
        assert_eq!(
            Category::new("  Groceries ").unwrap(),
            Category::new("groceries").unwrap()
        );
    }

    #[test]
    fn non_ascii_letters_are_case_insensitive() {
        assert_eq!(
            Category::new("ÉPICERIE").unwrap(),
            Category::new("épicerie").unwrap()
        );
    }

    #[test]
    fn inner_whitespace_is_kept() {
        assert_ne!(
            Category::new("eating out").unwrap(),
            Category::new("eatingout").unwrap()
        );
    }

    #[test]
    fn different_names_are_different_categories() {
        assert_ne!(
            Category::new("rent").unwrap(),
            Category::new("groceries").unwrap()
        );
    }
}
