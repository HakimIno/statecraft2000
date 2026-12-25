//! Makes the next scene while the last one is on the screen.
//!
//! A step of the game that changes a town would otherwise hold up the frame it
//! falls into. One thread takes the land with all that is known of it, does what
//! [`scene::gather`] and [`scene::join`] would do in the frame, and hands both back.
//! What comes out does not depend on who did it. If the thread ever stops, the
//! frame makes its scenes by itself again.
//! [ADR 0072](../../../docs/adr/0072-scenes-made-beside-the-frame.md) tells why.
use crate::{
    land::LandCache,
    models::CATALOG,
    palette::Palette,
    render::{self, Packed, Renderer},
    review::Review,
    scene::{self, Scene, ViewParams},
};
use game_core::grid::Cell;
use simulation::Snapshot;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

/// What a scene is to be made from.
pub struct Job {
    pub snapshot: Snapshot,
    pub land: LandCache,
    pub params: ViewParams,
    pub selected: Option<Cell>,
    /// Join a scene even if no chunk has changed, for another view.
    pub anyway: bool,
}

/// The land comes back, with a scene if there is a new one.
pub struct Done {
    pub job: Job,
    pub made: Option<(Scene, Packed)>,
}

/// The thread has ended, and the land that it had is lost.
#[derive(Debug)]
pub struct Stopped;

pub struct Workshop {
    jobs: Sender<Job>,
    done: Receiver<Done>,
}

impl Workshop {
    /// `palette` colours what is packed for the graphics card.
    pub fn open(palette: Palette) -> Option<Self> {
        let (jobs, orders) = mpsc::channel::<Job>();
        let (finished, done) = mpsc::channel();
        let work = move || {
            for job in orders {
                if finished.send(make(job, &palette)).is_err() {
                    return;
                }
            }
        };
        let thread = std::thread::Builder::new().name("scenes".into());
        thread.spawn(work).ok()?;
        Some(Self { jobs, done })
    }

    /// One that nobody works in.
    #[cfg(test)]
    pub fn closed() -> Self {
        Self {
            jobs: mpsc::channel().0,
            done: mpsc::channel().1,
        }
    }

    /// Hand in a job, or have it back if nobody works here any more.
    pub fn start(&self, job: Job) -> Result<(), Box<Job>> {
        self.jobs.send(job).map_err(|e| Box::new(e.0))
    }

    /// What is done by now. An error if nobody works here any more.
    pub fn ready(&self) -> Result<Option<Done>, Stopped> {
        match self.done.try_recv() {
            Ok(done) => Ok(Some(done)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(Stopped),
        }
    }

    /// Wait for the job in hand. `None` if it was lost.
    pub fn wait(&self) -> Option<Done> {
        self.done.recv().ok()
    }
}

fn make(mut job: Job, palette: &Palette) -> Done {
    let Job {
        snapshot,
        land,
        params,
        selected,
        anyway,
    } = &mut job;
    let changed = scene::gather(snapshot, land, params, *selected, CATALOG.as_ref());
    let made = (changed || *anyway).then(|| {
        let scene = scene::join(snapshot.tick(), land, params, *selected);
        let packed = render::pack(&scene, palette);
        (scene, packed)
    });
    Done { job, made }
}

/// Hand the renderer the scene, if it holds another than `sent`. One that was made
/// beside the frame waits until all its buildings have arrived. Returns whether it
/// was sent.
pub fn deliver(
    review: &mut Review,
    renderer: &mut Renderer,
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    palette: &Palette,
    sent: &mut Option<u64>,
) -> bool {
    let revision = review.revision();
    if *sent == Some(revision) {
        return false;
    }
    if let Some(packed) = review.packed()
        && !renderer.approach(device, queue, packed)
    {
        return false;
    }
    *sent = Some(revision);
    match review.take_packed() {
        Some(packed) => renderer.send(device, queue, (review.scene(), packed), palette),
        None => renderer.upload(device, queue, review.scene(), palette),
    }
    true
}
