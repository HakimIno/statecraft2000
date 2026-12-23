//! Works out large buildings before they come into view, so that no frame has
//! to wait for them.
//!
//! One thread goes through the map, nearest chunk first, and does what
//! [`Sites::of`](super::Sites::of) would do in the frame. A place looks the
//! same whoever came first. The frame still makes what it needs and does not
//! have yet, so the game goes on without the thread if it ever stops.
use super::Held;
use crate::roads::Roads;
use simulation::Snapshot;
use std::sync::mpsc::{self, Receiver};

pub struct Ahead {
    ready: Receiver<(usize, Held)>,
}

impl Ahead {
    /// Work out these chunks in this order. The thread ends after the last one,
    /// or when this is dropped.
    pub fn start(snapshot: &Snapshot, roads: &Roads, chunks: Vec<usize>) -> Option<Self> {
        let (snapshot, roads) = (snapshot.clone(), roads.lots());
        let (done, ready) = mpsc::channel();
        let work = move || {
            for chunk in chunks {
                // One processor is enough. The others draw the game.
                let held = Held::new(&snapshot, &roads, roads.around(chunk), chunk, 1);
                if done.send((chunk, held)).is_err() {
                    return;
                }
            }
        };
        let thread = std::thread::Builder::new().name("buildings ahead".into());
        thread.spawn(work).ok()?;
        Some(Self { ready })
    }

    /// What is done by now.
    pub fn ready(&self) -> impl Iterator<Item = (usize, Held)> + '_ {
        self.ready.try_iter()
    }

    /// Everything, as soon as it is done.
    #[cfg(test)]
    pub fn all(&self) -> impl Iterator<Item = (usize, Held)> + '_ {
        self.ready.iter()
    }
}
