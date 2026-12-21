//! File envelope and atomic replacement for local Statecraft checkpoints.
//! Gameplay validation belongs to simulation.

use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs::File,
    io::{self, Read, Write},
    path::Path,
};
use tempfile::NamedTempFile;

const HEADER: &[u8] = b"STATECRAFT2000\x01";
const MAX_BYTES: u64 = 64 * 1024 * 1024;

fn invalid(message: impl ToString) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_string())
}

fn check_header(file: &mut File) -> io::Result<()> {
    let mut header = [0; HEADER.len()];
    file.read_exact(&mut header)?;
    if header != HEADER {
        return Err(invalid("unknown file type or save format version"));
    }
    Ok(())
}

/// Write a complete sibling file before replacing the destination.
pub fn save(path: impl AsRef<Path>, checkpoint: &impl Serialize) -> io::Result<()> {
    let path = path.as_ref();
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let bytes = serde_json::to_vec(checkpoint).map_err(invalid)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(invalid("checkpoint exceeds file size limit"));
    }
    let mut file = NamedTempFile::new_in(parent)?;
    file.write_all(HEADER)?;
    file.write_all(&crc32fast::hash(&bytes).to_le_bytes())?;
    file.write_all(&bytes)?;
    file.as_file().sync_all()?;
    match File::open(path) {
        Ok(mut previous) => {
            check_header(&mut previous)
                .map_err(|_| invalid("refusing to replace a non-save file"))?;
            file.persist(path).map_err(|e| e.error)?;
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            file.persist_noclobber(path).map_err(|e| e.error)?;
        }
        Err(e) => return Err(e),
    }
    Ok(())
}

/// Validate framing and detect accidental damage before deserializing.
pub fn load<T: DeserializeOwned>(path: impl AsRef<Path>) -> io::Result<T> {
    let mut file = File::open(path)?;
    check_header(&mut file)?;
    let mut checksum = [0; 4];
    file.read_exact(&mut checksum)?;
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES || crc32fast::hash(&bytes) != u32::from_le_bytes(checksum) {
        return Err(invalid("oversized or damaged checkpoint"));
    }
    serde_json::from_slice(&bytes).map_err(invalid)
}
