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

/// Which screen savers are shown. Not remembered: Osrung starts by showing them all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Installed,
    NotInstalled,
    Updates,
}

impl Filter {
    pub const ALL: [Self; 4] = [
        Self::All,
        Self::Installed,
        Self::NotInstalled,
        Self::Updates,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Installed => "Installed",
            Self::NotInstalled => "Not installed",
            Self::Updates => "Updates",
        }
    }

    /// Whether a saver is shown, given whether it is installed and whether it has an update.
    pub fn admits(self, installed: bool, has_update: bool) -> bool {
        match self {
            Self::All => true,
            Self::Installed => installed,
            Self::NotInstalled => !installed,
            Self::Updates => has_update,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_filter_admits_its_own_savers() {
        // (installed, has an update)
        let cases = [(false, false), (true, false), (true, true)];
        let shown = |f: Filter| cases.map(|(i, u)| f.admits(i, u));
        assert_eq!(shown(Filter::All), [true, true, true]);
        assert_eq!(shown(Filter::Installed), [false, true, true]);
        assert_eq!(shown(Filter::NotInstalled), [true, false, false]);
        assert_eq!(shown(Filter::Updates), [false, false, true]);
    }

    #[test]
    fn remembers_each_view_by_its_label() {
        for view in View::ALL {
            assert_eq!(View::from_label(view.label()), view);
        }
        assert_eq!(View::from_label("nonsense"), View::Panels);
    }
}
