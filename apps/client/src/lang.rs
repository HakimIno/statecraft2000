//! The player's words, by language. Every sentence a player reads has a key
//! and an entry in each file under `apps/client/lang`. [`t!`] looks it up and
//! fills it in. Logs, captures and measurements stay in English.
use std::{
    cell::Cell,
    collections::HashMap,
    path::{Path, PathBuf},
    sync::OnceLock,
};

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum Lang {
    #[default]
    English,
    Thai,
}

impl Lang {
    pub const ALL: [Self; 2] = [Self::English, Self::Thai];

    pub fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Thai => "th",
        }
    }

    /// Its name for those who speak it.
    pub fn name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Thai => "ไทย",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.code() == code)
    }

    pub fn source(self) -> &'static str {
        match self {
            Self::English => include_str!("../lang/en.toml"),
            Self::Thai => include_str!("../lang/th.toml"),
        }
    }

    fn catalog(self) -> &'static Catalog {
        static CATALOGS: [OnceLock<Catalog>; Lang::ALL.len()] =
            [const { OnceLock::new() }; Lang::ALL.len()];
        CATALOGS[self as usize].get_or_init(|| {
            Catalog::parse(self.source()).unwrap_or_else(|e| panic!("{}.toml: {e}", self.code()))
        })
    }
}

/// One entry. `one` is for languages whose words change with a number.
struct Message {
    one: Option<String>,
    other: String,
}

struct Catalog {
    messages: HashMap<String, Message>,
    /// Words that stay on one line.
    together: Vec<String>,
}

impl Catalog {
    fn parse(source: &str) -> Result<Self, String> {
        let mut out = Self {
            messages: HashMap::new(),
            together: Vec::new(),
        };
        let table: toml::Table = source.parse().map_err(|e| format!("{e}"))?;
        for (section, entries) in &table {
            let entries = entries.as_table().ok_or("text outside a section")?;
            for (name, value) in entries {
                let key = format!("{section}.{name}");
                let text = |v: &toml::Value| v.as_str().map(str::to_owned);
                if key == "terms.together" {
                    let words = value.as_array().ok_or("terms.together is a list")?;
                    out.together = words.iter().filter_map(text).collect();
                    continue;
                }
                let message = match value {
                    toml::Value::Table(forms) => Message {
                        one: forms.get("one").and_then(text),
                        other: forms
                            .get("other")
                            .and_then(text)
                            .ok_or_else(|| format!("{key} has no `other`"))?,
                    },
                    v => Message {
                        one: None,
                        other: text(v).ok_or_else(|| format!("{key} is not text"))?,
                    },
                };
                out.messages.insert(key, message);
            }
        }
        Ok(out)
    }
}

thread_local! {
    /// The interface runs on one thread. Tests each have their own.
    static CURRENT: Cell<Lang> = const { Cell::new(Lang::English) };
}

pub fn current() -> Lang {
    CURRENT.get()
}

pub fn set(lang: Lang) {
    CURRENT.set(lang);
}

/// Run `f` in another language, such as English for a log.
pub fn with<R>(lang: Lang, f: impl FnOnce() -> R) -> R {
    let before = CURRENT.replace(lang);
    let out = f();
    CURRENT.set(before);
    out
}

/// `settings.toml` beside the save slots, so the choice holds for every game.
fn settings(dir: &Path) -> PathBuf {
    dir.join("settings.toml")
}

/// The language chosen before. A missing or damaged file means none was.
pub fn stored(dir: &Path) -> Option<Lang> {
    let table: toml::Table = std::fs::read_to_string(settings(dir)).ok()?.parse().ok()?;
    Lang::from_code(table.get("language")?.as_str()?)
}

pub fn store(dir: &Path, lang: Lang) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let text = format!("language = \"{}\"\n", lang.code());
    std::fs::write(settings(dir), text)
}

/// Words of the current language that never break across two lines.
pub fn together() -> &'static [String] {
    &current().catalog().together
}

/// The current language's entry, or the English one.
fn message(key: &str) -> Option<&'static Message> {
    let of = |lang: Lang| lang.catalog().messages.get(key);
    of(current()).or_else(|| of(Lang::English))
}

/// An entry for a name that comes from content, such as a milestone.
pub fn find(key: &str) -> Option<&'static str> {
    message(key).map(|m| m.other.as_str())
}

/// An entry with nothing to fill in. Use [`t!`].
pub fn text(key: &'static str) -> &'static str {
    find(key).unwrap_or(key)
}

/// What goes into an entry. Numbers are grouped, and `n` picks the plural.
pub enum Arg {
    Number(u64),
    Text(String),
}

impl From<u64> for Arg {
    fn from(v: u64) -> Self {
        Self::Number(v)
    }
}

impl From<u32> for Arg {
    fn from(v: u32) -> Self {
        Self::Number(v.into())
    }
}

impl From<usize> for Arg {
    fn from(v: usize) -> Self {
        Self::Number(v as u64)
    }
}

impl From<String> for Arg {
    fn from(v: String) -> Self {
        Self::Text(v)
    }
}

impl From<&str> for Arg {
    fn from(v: &str) -> Self {
        Self::Text(v.to_owned())
    }
}

/// An entry with its `{names}` filled in. Use [`t!`].
pub fn fill(key: &str, args: &[(&str, Arg)]) -> String {
    let Some(message) = message(key) else {
        return key.to_owned();
    };
    let single = args
        .iter()
        .any(|(name, v)| *name == "n" && matches!(v, Arg::Number(1)));
    let mut rest = match &message.one {
        Some(one) if single => one.as_str(),
        _ => message.other.as_str(),
    };
    let mut out = String::with_capacity(rest.len() + 16);
    while let Some((before, (name, after))) = rest
        .split_once('{')
        .and_then(|(before, tail)| Some((before, tail.split_once('}')?)))
    {
        out.push_str(before);
        match args.iter().find(|a| a.0 == name) {
            Some((_, Arg::Number(v))) => out.push_str(&crate::format::grouped(*v)),
            Some((_, Arg::Text(v))) => out.push_str(v),
            None => out.push_str(name),
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

/// `t!("page.close")` is a plain entry, `t!("time.days", n = 3)` fills one in.
macro_rules! t {
    ($key:literal) => {
        $crate::lang::text($key)
    };
    ($key:literal, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::lang::fill($key, &[$((stringify!($name), $crate::lang::Arg::from($value))),+])
    };
}
pub(crate) use t;

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    /// Names from content and the calendar, looked up by [`find`].
    const FOUND: [&str; 4] = ["milestone.", "material.", "month.", "month_short."];

    fn names(text: &str) -> BTreeSet<&str> {
        text.split('{')
            .skip(1)
            .map(|s| s.split_once('}').expect("a closed name").0)
            .collect()
    }

    fn sources(dir: &std::path::Path, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("lang.rs") {
                out.push(std::fs::read_to_string(path).unwrap());
            }
        }
    }

    /// Every `t!` in the client, with the names it fills in.
    fn calls() -> BTreeMap<String, Vec<BTreeSet<String>>> {
        let mut files = Vec::new();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        sources(&root.join("src"), &mut files);
        let mut out: BTreeMap<String, Vec<_>> = BTreeMap::new();
        for file in &files {
            for (at, _) in file.match_indices("t!(") {
                let before = file[..at].chars().next_back();
                if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                // Up to the closing bracket, without what is inside others.
                let (mut depth, mut quoted, mut body) = (0, false, String::new());
                for c in file[at + 2..].chars() {
                    match c {
                        '"' => quoted = !quoted,
                        '(' | '[' | '{' if !quoted => depth += 1,
                        ')' | ']' | '}' if !quoted => depth -= 1,
                        _ => {}
                    }
                    if depth == 0 {
                        break;
                    }
                    if depth == 1 {
                        body.push(c);
                    }
                }
                let key = body.split('"').nth(1).expect("a literal key").to_owned();
                let args = body
                    .split(',')
                    .skip(1)
                    .filter_map(|a| Some(a.split_once('=')?.0.trim().to_owned()))
                    .collect();
                out.entry(key).or_default().push(args);
            }
        }
        out
    }

    #[test]
    fn every_language_has_every_sentence() {
        let english = &Lang::English.catalog().messages;
        for lang in Lang::ALL {
            let own = &lang.catalog().messages;
            for key in english.keys() {
                assert!(own.contains_key(key), "{} lacks {key}", lang.code());
            }
            for (key, m) in own {
                let model = english
                    .get(key)
                    .unwrap_or_else(|| panic!("{} has {key} alone", lang.code()));
                let wanted = names(&model.other);
                for text in [Some(&m.other), m.one.as_ref()].into_iter().flatten() {
                    assert_eq!(names(text), wanted, "{} {key}", lang.code());
                    assert_eq!(text.trim(), text, "{} {key}", lang.code());
                    assert!(!text.contains("  "), "{} {key}", lang.code());
                }
                assert!(m.one.is_none() || wanted.contains("n"), "{key} needs {{n}}");
            }
            for word in &lang.catalog().together {
                let used = own.values().any(|m| m.other.contains(word.as_str()));
                assert!(used, "{} never says {word}", lang.code());
            }
        }
    }

    #[test]
    fn the_game_and_the_files_name_the_same_sentences() {
        let calls = calls();
        let english = &Lang::English.catalog().messages;
        for (key, uses) in &calls {
            let m = english
                .get(key)
                .unwrap_or_else(|| panic!("no entry for {key}"));
            for given in uses {
                let given: BTreeSet<&str> = given.iter().map(String::as_str).collect();
                assert_eq!(given, names(&m.other), "{key}");
            }
        }
        for key in english.keys() {
            let used = calls.contains_key(key) || FOUND.iter().any(|f| key.starts_with(f));
            assert!(used, "nothing shows {key}");
        }
    }

    #[test]
    fn names_from_the_scenario_are_translated() {
        let snapshot = simulation::Simulation::from_toml(simulation::TERM_SCENARIO, None)
            .unwrap()
            .snapshot();
        for lang in Lang::ALL {
            let has = |key: String| lang.catalog().messages.contains_key(&key);
            for m in snapshot.milestones() {
                let key = format!("milestone.{}", m.name.to_lowercase());
                assert!(has(key), "{} lacks {}", lang.code(), m.name);
            }
            assert!(has(format!("material.{}", snapshot.material().key)));
        }
    }

    #[test]
    fn the_choice_is_kept_beside_the_saves() {
        let dir = tempfile::tempdir().unwrap();
        let saves = dir.path().join("saves");
        assert_eq!(stored(&saves), None);
        store(&saves, Lang::Thai).unwrap();
        assert_eq!(stored(&saves), Some(Lang::Thai));
        std::fs::write(settings(&saves), "language = [").unwrap();
        assert_eq!(stored(&saves), None, "a damaged file is no choice");
    }

    #[test]
    fn numbers_pick_the_form_and_are_grouped() {
        assert_eq!(t!("time.days", n = 1_u32), "1 day");
        assert_eq!(t!("time.days", n = 1_200_u32), "1,200 days");
        assert_eq!(t!("time.days", n = "0.5"), "0.5 days");
        with(Lang::Thai, || {
            assert_eq!(t!("time.days", n = 1_u32), "1 วัน");
            assert_eq!(t!("page.close"), "ปิด (Esc)");
        });
        assert_eq!(current(), Lang::English);
        assert_eq!(Lang::from_code("th"), Some(Lang::Thai));
        assert_eq!(Lang::from_code("xx"), None);
    }
}
