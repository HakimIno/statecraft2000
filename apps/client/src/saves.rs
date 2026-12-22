//! Save slots: a persistence envelope around the played session's checkpoint
//! and the player's nation. The baseline is not saved, because the scenario
//! and the tick determine it.
use game_core::{NationId, Tick, calendar::Date};
use serde::{Deserialize, Serialize};
use simulation::Checkpoint;
use std::path::{Path, PathBuf};

pub const SLOTS: usize = 3;
/// Raised when the slot layout changes. Other formats are refused.
pub const FORMAT: u32 = 1;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveGame {
    pub format: u32,
    pub player: NationId,
    /// For people who read the file. The checkpoint's tick is authoritative.
    pub date: String,
    pub checkpoint: Checkpoint,
}

impl SaveGame {
    pub fn new(player: NationId, checkpoint: Checkpoint) -> Self {
        Self {
            format: FORMAT,
            player,
            date: Date::of(checkpoint.tick()).to_string(),
            checkpoint,
        }
    }
}

/// `slot-1.json` to `slot-3.json` in `dir`.
pub fn slot_path(dir: &Path, slot: usize) -> PathBuf {
    dir.join(format!("slot-{slot}.json"))
}

pub fn write(path: &Path, save: &SaveGame) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    persistence::save(path, save).map_err(|e| format!("{}: {e}", path.display()))
}

/// A damaged file, another format or an unreadable checkpoint is an error.
/// The scenario is checked when the checkpoint is resumed.
pub fn read(path: &Path) -> Result<SaveGame, String> {
    let save: SaveGame = persistence::load(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if save.format != FORMAT {
        return Err(format!(
            "{}: save format {} is not supported",
            path.display(),
            save.format
        ));
    }
    Ok(save)
}

/// What the menu shows for one slot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Slot {
    Empty,
    Saved { nation: NationId, at: Tick },
    Unreadable(String),
}

pub fn list(dir: &Path) -> Vec<Slot> {
    (1..=SLOTS)
        .map(|slot| {
            let path = slot_path(dir, slot);
            if !path.exists() {
                return Slot::Empty;
            }
            match read(&path) {
                Ok(save) => Slot::Saved {
                    nation: save.player,
                    at: save.checkpoint.tick(),
                },
                Err(e) => Slot::Unreadable(e),
            }
        })
        .collect()
}
