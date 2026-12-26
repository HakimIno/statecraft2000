//! Street-scale details. Only the underlying structure has a parcel identity.
use crate::{
    crowd, flora,
    homes::place::Home,
    models::{Catalog, Country, Street},
    paving::Paving,
    roads::{Furniture, Hop, Plot, Post, Roads},
    scene::{Detail, Drawing, Inputs, Instance, Layer, VisualKey as K, Walker, cell_at},
    street, terrain, woods,
};
use game_core::grid::Cell;
use std::sync::Arc;

fn block(out: &mut Vec<Instance>, center: [f32; 3], half: [f32; 3], key: K) {
    out.push(Instance {
        center,
        half,
        turn: 0.0,
        key,
        layer: Layer::Opaque,
    });
}

/// Each parcel keeps one shell at all scales. Setbacks, balconies and the
/// utility room vary with its address and stay within the 16 m lot.
pub fn building(out: &mut Vec<Instance>, cell: Cell, shell: Instance, detailed: bool) {
    let (x, z) = cell.coordinates();
    let id = x.wrapping_mul(73_856_093) ^ z.wrapping_mul(19_349_663);
    let [cx, h, cz] = shell.center;
    let w = 5.15 + (id % 5) as f32 * 0.31;
    let d = 5.35 + ((id >> 5) % 4) as f32 * 0.31;
    out.push(Instance {
        half: [w, h, d],
        ..shell
    });
    if !detailed {
        return;
    }
    let top = h * 2.;
    // Concrete roof parapets, a stair penthouse and mechanical equipment.
    for sign in [-1., 1.] {
        block(
            out,
            [cx, top + 0.19, cz + sign * (d - 0.11)],
            [w, 0.19, 0.11],
            K::Limestone,
        );
        block(
            out,
            [cx + sign * (w - 0.11), top + 0.19, cz],
            [0.11, 0.19, d - 0.22],
            K::Limestone,
        );
    }
    let sx = cx + (id % 7) as f32 - 3.;
    let sz = cz + (id % 3) as f32 - 2.;
    block(out, [sx, top + 0.82, sz], [1.55, 0.82, 1.2], K::Frame);
    block(out, [sx, top + 1.72, sz], [1.69, 0.09, 1.34], K::Limestone);
    for j in 0..=id % 3 {
        let x = cx - 3.4 + j as f32 * 1.6;
        block(out, [x, top + 0.4, cz + 2.9], [0.59, 0.4, 0.64], K::Frame);
        block(
            out,
            [x, top + 0.815, cz + 2.9],
            [0.42, 0.02, 0.48],
            K::Steel,
        );
    }
    // Two projecting bays. The glass line is recessed behind the balcony.
    let residential = shell.key == K::Apartment;
    for east in [true, false] {
        let (along, depth) = if east { (d, w) } else { (w, d) };
        let mut face = |u, y, v, a, b, c, key| {
            let (point, half) = if east {
                ([cx + depth + v, y, cz + u], [c, b, a])
            } else {
                ([cx + u, y, cz + depth + v], [a, b, c])
            };
            block(out, point, half, key);
        };
        let bay = if id & 1 == 0 {
            -along * 0.48
        } else {
            along * 0.48
        };
        if residential || id % 3 == 0 {
            for floor in 1..(top / 3.) as u32 {
                let y = floor as f32 * 3.;
                face(bay, y, 0.54, 2.35, 0.12, 0.56, K::Limestone);
                face(bay, y + 0.56, 1.02, 2.27, 0.45, 0.065, K::Balcony);
                face(bay, y + 1.05, 1.02, 2.31, 0.045, 0.08, K::Steel);
            }
        } else {
            for j in [-1., 0., 1.] {
                face(j * along * 0.66, h, 0.12, 0.16, h, 0.13, K::Limestone);
            }
        }
        face(0., 2.86, 0.52, along * 0.75, 0.13, 0.54, K::Steel);
    }
}

/// The ground of a built lot, up to the middle of the road before it. The road
/// is drawn over it, so no strip of meadow shows between them.
pub fn lot(out: &mut Vec<Instance>, plot: Plot, lawn: bool) {
    let d = plot.size[1] / 2.0;
    let whole = plot.part([0.0, 1.0], [-d, d + 7.0]);
    if lawn {
        crate::scene::drape(out, &whole, [0.0, 0.012], K::Lawn);
        return;
    }
    let own = Paving::lot(plot.at);
    for (open, piece) in crate::scene::pieces(&whole) {
        let key = K::Paving(Paving { open, ..own });
        out.push(crate::scene::flat(&piece, [0.0, 0.02], key));
    }
}

/// A paved driveway or garden path running from a building on a lawn out to the
/// street before it. Drawn over the lawn and under the road surface so it meets
/// any road width cleanly at the sidewalk edge.
pub fn approach(out: &mut Vec<Instance>, plot: Plot, x: f32, from_z: f32, width: f32) {
    let own = Paving::path(plot.at);
    paved(out, plot, x, [Some(from_z), None], width, own);
}

/// Paving on the ground of a lot from one distance to another. Without an end it
/// goes on under the edge of the street.
pub fn paved(
    out: &mut Vec<Instance>,
    plot: Plot,
    x: f32,
    ends: [Option<f32>; 2],
    width: f32,
    own: Paving,
) {
    let half = width * 0.5;
    let street = plot.size[1] * 0.5 + 7.0;
    let [from, to] = ends.map(|z| z.unwrap_or(street));
    if to > from {
        let strip = plot.between([x - half, from], [x + half, to]);
        crate::scene::drape(out, &strip, [0.0, 0.02], K::Paving(own));
    }
}

/// Metres from one walker in a stream to the next, on average on a usual late morning.
/// Busier chunks are denser, and [the hour](crate::crowd) changes it.
pub fn spacing(activity: usize) -> u8 {
    120usize.saturating_sub(activity).max(Hop::LONGEST as usize) as u8
}

/// The ground before houses that street furniture leaves free, so that people get in and
/// out with their cars.
struct Clear<'a> {
    ways: Vec<Plot>,
    posts: &'a [Post],
}

impl<'a> Clear<'a> {
    fn of(homes: &[Home], posts: &'a [Post]) -> Self {
        // Only what stands near a home has to move.
        let near = |h: &&Home| {
            let reach = h.lot.reach() + 12.0;
            posts.iter().any(|p| {
                Self::half(p.what).is_some()
                    && (p.at[0] - h.lot.at[0]).hypot(p.at[1] - h.lot.at[1]) < reach
            })
        };
        Self {
            ways: homes.iter().filter(near).flat_map(Home::ways).collect(),
            posts,
        }
    }

    /// Half of the length along the road of what may stand elsewhere. Signs, signals and
    /// what carries wires stay where they are.
    fn half(what: Furniture) -> Option<f32> {
        match what {
            Furniture::Street(Street::Shelter) => Some(1.9),
            Furniture::Street(Street::Bench | Street::Kiosk | Street::Rack) => Some(1.1),
            Furniture::Street(Street::Bin | Street::Lamp | Street::LampTall | Street::Lantern)
            | Furniture::Tree => Some(0.5),
            // Nobody stops to talk where a car comes out.
            Furniture::Group => Some(1.0),
            Furniture::Sweeper => Some(1.2),
            _ => None,
        }
    }

    /// The same post, some metres along the road if it would stand before a drive or a
    /// path. None if there is no room for it.
    fn moved(&self, post: &Post) -> Option<Post> {
        /// Metres that two things along a road stay apart.
        const APART: f32 = 0.7;
        let Some(half) = Self::half(post.what).filter(|_| !post.middle) else {
            return Some(*post);
        };
        let (s, c) = post.turn.sin_cos();
        let at = |by: f32| [post.at[0] + c * by, post.at[1] - s * by];
        let steps = [0.0, 1.5, -1.5, 3.0, -3.0, 4.5, -4.5, 6.0, -6.0];
        let by = steps.into_iter().find(|&by| {
            let mut ends = [-half, 0.0, half].into_iter().map(|e| at(by + e));
            let free = !ends.any(|p| self.ways.iter().any(|w| w.covers(p, 0.3)));
            let [x, z] = at(by);
            let alone = |o: &Post| {
                let room = half + Self::half(o.what).unwrap_or(0.2) + APART;
                o.at == post.at || (o.at[0] - x).hypot(o.at[1] - z) > room
            };
            free && (by == 0.0 || self.posts.iter().all(alone))
        })?;
        Some(Post {
            at: at(by),
            ..*post
        })
    }
}

/// Those who walk, lights and street trees along a chunk's roads. `country` tells who
/// lives there.
pub fn streets(
    out: &mut Drawing,
    catalog: Option<&Catalog>,
    roads: &Roads,
    place: &Inputs,
    country: impl Fn(Cell) -> Country,
) {
    // Busier blocks draw more people. Presentation only.
    let spacing = spacing(place.standing().count());
    let local = roads.local(place.view().index);
    let around = roads.around(place.view().index);
    let sites = place.sites();
    let homes = place.homes_on(roads);
    let clear = Clear::of(&homes, &local.posts);
    let posts: Vec<Post> = local.posts.iter().filter_map(|p| clear.moved(p)).collect();
    let near = || {
        let others = around.iter().flatten().filter(|l| !Arc::ptr_eq(l, local));
        others.flat_map(|l| &l.posts).chain(&posts)
    };
    for &(cell, passage) in &local.passages {
        if passage.sidewalk {
            out.walkers.push(Walker {
                hop: passage.hop,
                spacing,
                country: country(cell),
                narrows: crowd::narrows(&passage.hop, near()),
            });
        }
    }
    for post in &posts {
        let [x, z] = post.at;
        let Some(cell) = cell_at(x, z) else { continue };
        let country = country(cell);
        if post.what != Furniture::Tree {
            street::furnish(&mut out.instances, catalog, country, post);
            if place.view().detail == Detail::Near {
                let busy = (45.0 / f32::from(spacing)).min(1.0);
                crowd::beside(&mut out.instances, country, post, busy);
            }
            continue;
        }
        let h = 5.2 + (post.own % 7) as f32 * 0.25;
        // Large buildings may reach to the edge of the sidewalk.
        if sites.iter().any(|s| s.ground.covers(post.at, h * 0.2)) {
            continue;
        }
        // One kind lines the streets of a quarter.
        let (cx, cz) = cell.coordinates();
        let grove = woods::waves(cx + 300, cz + 700, 14);
        // The first streets of a town are green in its first winter.
        let (site, own) = if place.harbours().iter().any(|h| h.is_near(post.at)) {
            (flora::Site::Shore, 0)
        } else {
            (flora::Site::Street, post.own)
        };
        let plant = flora::tree(country, site, grove, own);
        // Trimmed, so that it stays off the walls and the road.
        let r = flora::radius(plant, h).min(h * 0.33);
        let at = terrain::point(x, z);
        out.instances.push(flora::stand(plant, at, h, r));
        street::furnish(&mut out.instances, catalog, country, post);
    }
}
