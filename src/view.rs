//! How the savers are laid out, remembered between runs.

use crate::catalog;
use std::fs;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Panels,
    List,
}

impl View {
    pub const ALL: [Self; 2] = [Self::Panels, Self::List];

    pub fn label(self) -> &'static str {
        match self {
            Self::Panels => "Panels",
            Self::List => "List",
        }
    }

    fn from_label(text: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|v| v.label() == text.trim())
            .unwrap_or_default()
    }

    pub fn load() -> Self {
        fs::read_to_string(catalog::data_dir().join("view.txt"))
            .map_or_else(|_| Self::default(), |text| Self::from_label(&text))
    }

    pub fn save(self) {
        // Losing the choice only means choosing again, so failures are ignored.
        let _ = fs::create_dir_all(catalog::data_dir());
        let _ = fs::write(catalog::data_dir().join("view.txt"), self.label());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_each_view_by_its_label() {
        for view in View::ALL {
            assert_eq!(View::from_label(view.label()), view);
        }
        assert_eq!(View::from_label("nonsense"), View::Panels);
    }
}
