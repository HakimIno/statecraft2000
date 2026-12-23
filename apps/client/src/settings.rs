//! What the player chose for every game: `settings.toml` beside the save slots.
use std::path::{Path, PathBuf};

fn file(dir: &Path) -> PathBuf {
    dir.join("settings.toml")
}

fn table(dir: &Path) -> Option<toml::Table> {
    std::fs::read_to_string(file(dir)).ok()?.parse().ok()
}

/// A choice made before. A missing or damaged file means none was.
pub fn get(dir: &Path, key: &str) -> Option<String> {
    Some(table(dir)?.get(key)?.as_str()?.to_owned())
}

/// Keep a choice, and the others with it. Each is one word.
pub fn set(dir: &Path, key: &str, value: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut table = table(dir).unwrap_or_default();
    table.insert(key.to_owned(), value.into());
    let known = table.iter().filter_map(|(k, v)| Some((k, v.as_str()?)));
    let text: String = known.map(|(k, v)| format!("{k} = {v:?}\n")).collect();
    std::fs::write(file(dir), text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_are_kept_side_by_side_and_a_damaged_file_holds_none() {
        let dir = tempfile::tempdir().unwrap();
        let saves = dir.path().join("saves");
        assert_eq!(get(&saves, "language"), None);
        set(&saves, "language", "th").unwrap();
        set(&saves, "size", "small").unwrap();
        set(&saves, "size", "large").unwrap();
        assert_eq!(get(&saves, "language").as_deref(), Some("th"));
        assert_eq!(get(&saves, "size").as_deref(), Some("large"));
        std::fs::write(file(&saves), "language = [").unwrap();
        assert_eq!(get(&saves, "language"), None);
        set(&saves, "language", "en").unwrap();
        assert_eq!(get(&saves, "language").as_deref(), Some("en"));
    }
}
