//! Houses of one or a few homes, made from a short description as large buildings are.
//!
//! A [`HomeBlueprint`] names a country, a level, a size of lot and a [`Style`], and always
//! gives the same shape. The house itself is one mesh. Its [yard](ground) is a list of
//! pieces, since the house is level and its yard is not: [`place`] puts both on the
//! land. All of it is presentation.
mod garage;
pub mod ground;
pub mod kit;
pub mod place;
mod roof;
pub mod style;

use crate::{
    buildings::Shape,
    models::{Coat, Country, Part},
};
use game_core::grid::Cell;
use ground::{AHEAD, BEHIND, Look};
use kit::Out;
use kit::{HomeKit, Mat, Opening, Side, WallFrame};
pub use style::paint_of;
use style::{Style, StyleMats, Top, grade};

/// Key identifying a cached modular residential mesh.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct HomeBlueprint {
    pub country: Country,
    /// How good a house its people can pay for, from 1 to 5.
    pub level: u8,
    /// False for a house that stands by itself, true for houses in a row.
    pub row: bool,
    /// Quantized parcel `[width, depth]` in metres (even steps, clamped `[8..=28, 12..=32]`).
    pub size: [u8; 2],
    pub style: Style,
}

/// The most households of a house that stands by itself. More live in a row.
const DETACHED: u32 = 4;

impl HomeBlueprint {
    /// Deterministic blueprint for a residential structure on a lot of `lot_size` metres.
    pub fn pick(country: Country, level: u8, slots: u32, lot_size: [f32; 2], cell: Cell) -> Self {
        let level = level.clamp(1, 5);
        let row = slots > DETACHED;
        let snap = |m: f32, lo: u8, hi: u8| -> u8 {
            let even = ((m / 2.0).floor() as i32 * 2).clamp(i32::from(lo), i32::from(hi));
            even as u8
        };
        let size = [snap(lot_size[0], 8, 28), snap(lot_size[1], 12, 32)];
        Self {
            country,
            level,
            row,
            size,
            style: Style::of(cell),
        }
    }

    pub fn seed(&self) -> u32 {
        let Style {
            roof,
            walls,
            plan,
            yard,
            car,
        } = self.style;
        let mut h = 0x811c_9dc5_u32;
        for v in [
            self.country as u32,
            u32::from(self.level),
            u32::from(self.row),
            u32::from(self.size[0]),
            u32::from(self.size[1]),
            u32::from_be_bytes([roof, walls, plan, yard | car << 4]),
        ] {
            h = (h ^ v).wrapping_mul(0x0100_0193);
        }
        h ^ (h >> 13)
    }
}

impl HomeBlueprint {
    /// Fewer metres of lot have no room for a garden wall along the sides.
    const SLIM: f32 = 10.5;

    fn is_slim(&self) -> bool {
        f32::from(self.size[0]) <= Self::SLIM
    }

    /// How high the wall of its garden is, and whether it goes all around. Others have one
    /// behind the garden only.
    pub fn wall(&self) -> (f32, bool) {
        match (self.row, self.is_slim()) {
            (true, _) => (if self.level == 1 { 1.0 } else { 1.22 }, false),
            (_, true) => (1.15, false),
            _ => (
                [0.95, 1.10, 1.40, 1.55, 1.70][usize::from(self.level - 1)],
                true,
            ),
        }
    }
}

fn hash_cell(x: u32, z: u32, salt: u32) -> u32 {
    let h =
        x.wrapping_mul(0x9e37_79b9) ^ z.wrapping_mul(0x85eb_ca6b) ^ salt.wrapping_mul(0xc2b2_ae35);
    let h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    let h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^ (h >> 15)
}

/// Build the complete modular [`Shape`] for a [`HomeBlueprint`].
pub fn compose(b: HomeBlueprint) -> Shape {
    let mut k = built(b);
    let grounds = std::mem::take(&mut k.grounds);
    let (mesh, marks) = k.finish();
    Shape {
        mesh,
        marks,
        grounds,
        glass: Shape::WINDOWS,
    }
}

/// All parts of a house with its garden.
fn built(b: HomeBlueprint) -> HomeKit {
    let look = Look {
        country: b.country,
        level: grade(b.level),
        variant: b.style.yard,
    };
    let mut k = HomeKit::new(b.seed(), look);
    let (top, mats) = b.made();
    let lot_w = f32::from(b.size[0]);
    let lot_d = f32::from(b.size[1]);
    if b.row {
        compose_row(&mut k, b, (top, &mats), lot_w, lot_d);
    } else if b.is_slim() {
        compose_narrow(&mut k, b, (top, &mats), lot_w, lot_d);
    } else {
        compose_detached(&mut k, b, (top, &mats), lot_w, lot_d);
    }
    k.garden([lot_w, lot_d], b.seed(), b.level, b.wall().1);
    k
}

/// A volume with walls all around: its middle, its size and where its walls end.
#[derive(Clone, Copy)]
struct Volume {
    at: [f32; 2],
    size: [f32; 2],
    top: f32,
}

impl Top {
    /// Where it hangs over walls that end at some height: front, right, back and left.
    /// A gable has nothing above it that keeps the rain off.
    fn eaves(self, high: f32) -> [f32; 4] {
        match self {
            Top::Gable | Top::Curved => [high, 0.0, high, 0.0],
            Top::Front => [0.0, high, 0.0, high],
            Top::Flat | Top::Shed | Top::Hip => [high; 4],
        }
    }

    /// How far a roof comes down where it hangs over the front, below the top of the wall.
    fn drop(self, [w, d]: [f32; 2], (rise, over): (f32, f32)) -> f32 {
        match self {
            Top::Gable => rise * over / (d * 0.5),
            Top::Hip => rise * over / ((d * 0.5).min(w * 0.5) + over),
            // It hangs over a little more, and is flat there.
            Top::Curved => rise * (over + 0.12) / (d * 0.5),
            Top::Flat | Top::Shed | Top::Front => 0.05,
        }
    }

    /// How high the roof of a house is above its eaves, so far from its side and so far
    /// behind its front.
    fn over(self, [w, d]: [f32; 2], (rise, over): (f32, f32), [aside, behind]: [f32; 2]) -> f32 {
        let [aside, behind] = [aside + over, behind + over];
        let half = d * 0.5 + over;
        match self {
            Top::Gable => rise * (behind - over) / (d * 0.5),
            Top::Hip => rise * aside.min(behind) / half.min(w * 0.5 + over),
            // It hangs over a little more.
            Top::Curved => rise * roof::bend((half - behind) / (half + 0.12)),
            // Their front is a wall.
            Top::Flat | Top::Shed | Top::Front => f32::INFINITY,
        }
    }

    /// The rise of a smaller roof whose ridge runs into this one, `aside` from its side, and
    /// how far that ridge goes behind the front. It is `steep` at most.
    fn valley(self, size: [f32; 2], own: (f32, f32), aside: f32, steep: f32) -> (f32, f32) {
        /// How much higher its ridge is than its rise, with tiles and all.
        const RIDGE: f32 = 0.34;
        let mut rise = steep;
        loop {
            let steps = (3..(size[1] * 5.0) as u32).map(|i| i as f32 * 0.1);
            let mut steps = steps.filter(|&behind| behind < size[1] * 0.5);
            let deep = |behind: &f32| self.over(size, own, [aside, *behind]) > rise + RIDGE;
            if let Some(behind) = steps.find(deep) {
                return (rise, behind);
            }
            if rise < 0.5 {
                return (rise, size[1] * 0.45);
            }
            rise -= 0.1;
        }
    }
}

/// Puts a roof on a volume. All kinds hang over the walls, by `over` at most.
fn crown(k: &mut HomeKit, top: Top, m: &StyleMats, v: Volume, rise: f32, over: f32) {
    let ([x, z], [w, d], y) = (v.at, v.size, v.top);
    let wall = m.wall_main;
    match top {
        Top::Curved => k.curved_roof(x, z, w, d, y, rise, m.roof, m.eave, wall, over + 0.12),
        Top::Flat => k.flat_roof(
            x,
            z,
            w,
            d,
            y,
            over * 0.8,
            wall,
            Mat::SLAB.rgb(0x8A867E),
            Mat::METAL.rgb(0x3A3F44),
            None,
        ),
        Top::Shed => {
            let high = y + (rise * 0.62).min(1.5);
            k.shed_roof(x, z, w, d, high, y, m.roof, wall, m.eave, over);
        }
        Top::Hip => k.hip_roof(x, z, w, d, y, rise, m.roof, m.eave, over),
        Top::Gable | Top::Front => {
            let along = top == Top::Gable;
            let verge = over.min(0.42);
            k.gable_roof(
                x, z, w, d, y, rise, m.roof, wall, m.eave, along, over, verge,
            );
        }
    }
}

/// An oriel: a window that stands out from an upper floor under a roof of its own.
/// It ends below `y1`, where the roof of the house begins to hang over.
fn oriel(k: &mut HomeKit, f: &WallFrame, u: f32, [y0, y1]: [f32; 2], w: f32, m: &StyleMats) {
    const OUT: f32 = 0.55;
    let [x, _, z] = f.at(u, 0.0, OUT * 0.5);
    let (y0, y1) = (y0 + 0.18, y1 - 0.50);
    let along = [u - w * 0.5 - 0.10, u + w * 0.5 + 0.10];
    k.claim(
        Out::Oriel,
        f,
        along,
        [y0 - 0.10, y1 + 0.42],
        [0.0, OUT + 0.10],
    );
    k.under_roof([y1; 4]);
    k.box_part(x, z, w + 0.10, OUT, y0 - 0.10, y0, m.trim, Some(m.trim));
    let glass = [Opening::window(
        0.0,
        y0 + 0.42,
        w - 0.5,
        y1 - y0 - 0.62,
        m.frame,
    )];
    for side in [Side::Front, Side::Right, Side::Left] {
        let own = WallFrame::of(x, z, w, OUT, side);
        let glass: &[Opening] = if side == Side::Front { &glass } else { &[] };
        k.facade(&own, y0, y1, m.wall_main, glass);
    }
    k.shed_roof(
        x,
        z,
        w,
        OUT,
        y1,
        y1 + 0.26,
        m.roof,
        m.wall_main,
        m.eave,
        0.10,
    );
}

/// Metres from the floor of an upper storey to the boards of a terrace before it, and to
/// where a lean-to roof ends on the wall.
const TERRACE: f32 = 0.18;
const LEAN: f32 = 0.85;

/// What is on the room before the living room.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Above {
    /// More rooms, as high as the house.
    Rooms,
    /// The floor above steps out on it.
    Terrace,
    /// A roof against the wall, below the windows of the floor above.
    Lean,
    /// A gable that runs into the roof of a low house.
    Gable,
    /// The roof of a low house with a flat one.
    Flat,
}

/// The room before the living room: how far aside of the middle of the front it stands,
/// and its size.
#[derive(Clone, Copy)]
struct Wing {
    u: f32,
    w: f32,
    d: f32,
    above: Above,
}

/// Builds it before a house, whose floors begin at the height of the plinth.
fn annex(
    k: &mut HomeKit,
    &Wing { u, w, d, above }: &Wing,
    m: &StyleMats,
    (roof, house, [rise, over]): (Top, Volume, [f32; 2]),
    [plinth_h, floor_h, total_top]: [f32; 3],
    glass: bool,
) {
    /// Metres that it reaches into the wall of the house.
    const INTO: f32 = 0.12;
    let ([hx, hz], [hw, hd]) = (house.at, house.size);
    let (x, z) = (hx + u, hz + hd * 0.5 + d * 0.5 - INTO);
    let one_top = plinth_h + floor_h;
    let top = match above {
        Above::Rooms => total_top,
        // Lower than the roof beside it, or both would be one.
        Above::Flat => one_top - 0.32,
        _ => one_top,
    };
    let side = |side| WallFrame::of(x, z, w, d, side);
    let (wf, wr, wl) = (side(Side::Front), side(Side::Right), side(Side::Left));
    let house_front = WallFrame::of(hx, hz, hw, hd, Side::Front);
    let along = [u - w * 0.5, u + w * 0.5];
    let out = d - INTO;
    k.claim(Out::Room, &house_front, along, [0.0, top], [0.0, out]);

    k.plinth(x, z, w, d, plinth_h, m.plinth, m.trim);
    k.under_roof(match above {
        Above::Rooms if roof == Top::Flat => [top; 4],
        Above::Rooms | Above::Gable => [0.0, top, 0.0, top],
        Above::Lean => [top, 0.0, 0.0, 0.0],
        Above::Terrace | Above::Flat => [top; 4],
    });
    let (lower, main) = match m.wing {
        Some(own) => (own, own),
        None => (m.wall_lower, m.wall_main),
    };
    let win_w = (w * 0.58).clamp(1.6, 3.2);
    let mut view = Opening::window(0.0, plinth_h + 0.62, win_w, 1.62, m.frame);
    if above != Above::Rooms {
        view = view.with_visor(m.trim);
    }
    let low = top.min(one_top);
    k.facade(&wf, plinth_h, low, lower, &[view]);
    let small = Opening::window(0.0, plinth_h + 0.80, 1.2, 1.30, m.frame);
    for f in [&wr, &wl] {
        k.facade(f, plinth_h, low, lower, &[small]);
    }
    if above == Above::Rooms {
        if main != lower {
            k.belt(x, z, w, d, one_top, 0.10, 0.045, m.trim);
        }
        let storeys = ((total_top - plinth_h) / floor_h).round() as u32;
        for s in 1..storeys {
            let y0 = plinth_h + s as f32 * floor_h;
            let view = if s == 1 {
                Opening::sliding(0.0, y0 + 0.08, win_w, floor_h - 0.68, m.frame)
            } else {
                Opening::window(0.0, y0 + 0.78, win_w.min(2.4), 1.38, m.frame)
            };
            k.facade(&wf, y0, y0 + floor_h, main, &[view]);
            for f in [&wr, &wl] {
                let small = Opening::window(0.0, y0 + 0.8, 1.15, 1.25, m.frame);
                k.facade(f, y0, y0 + floor_h, main, &[small]);
            }
        }
        // The tall window opens on a balcony.
        let long = (win_w + 0.7).min(w - 0.3);
        k.balcony(&wf, 0.0, one_top + 0.06, long, 0.95, m.trim, m.frame, glass);
    }

    let own = Volume {
        at: [x, z],
        size: [w, d],
        top,
    };
    match above {
        Above::Rooms if roof == Top::Flat => crown(k, roof, m, own, 0.0, 0.45),
        Above::Flat => crown(k, roof, m, own, 0.0, over),
        Above::Rooms | Above::Gable => {
            // Its ridge runs back into the roof of the house, below the ridge of that.
            let wall = if above == Above::Rooms { main } else { lower };
            let steep = if above == Above::Rooms {
                1.65
            } else {
                (w * 0.30).clamp(1.0, 1.5)
            };
            let steep = match roof {
                // There the wall of the house goes up as a gable, or is higher at the front.
                Top::Front => steep.min(rise * w / hw - 0.40).max(0.5),
                Top::Shed => steep.min(1.05),
                _ => steep,
            };
            let (rise, back) = roof.valley([hw, hd], (rise, over), w * 0.5, steep);
            k.gable_roof(
                x,
                z - back * 0.5,
                w,
                d + back,
                top,
                rise,
                m.roof,
                wall,
                m.eave,
                false,
                0.34,
                0.36,
            );
            k.claim_gable(&house_front, u, w, [top, rise], [0.0, out + 0.36]);
        }
        Above::Terrace => {
            // One railing goes around it, from wall to wall.
            let [boards, _] = k.deck_wood();
            let floor = one_top + TERRACE;
            k.box_part(
                x,
                z,
                w + 0.24,
                d + 0.24,
                one_top - 0.04,
                floor,
                m.trim,
                Some(boards),
            );
            k.railing(
                &house_front,
                [u, floor],
                [w + 0.10, out + 0.05],
                m.frame,
                glass,
            );
        }
        Above::Lean => {
            let high = one_top + LEAN;
            k.shed_roof(
                x,
                z,
                w,
                d + 0.2,
                one_top - 0.04,
                high,
                m.roof,
                lower,
                m.eave,
                0.34,
            );
            const SLICES: usize = 6;
            for i in 0..SLICES {
                let [a, b] = [i, i + 1].map(|n| n as f32 / SLICES as f32);
                let deep = [a * out, b * out];
                let up = [one_top, high + 0.16 - (high - one_top) * a];
                k.claim(Out::Roof, &house_front, along, up, deep);
            }
        }
    }
    k.far_block(x, z, w * 0.92, d * 0.92, 0.0, top, Part::Wall, Coat::Wall);
}

/// A house that stands by itself, on any lot from 12 by 16 m.
///
/// | Level | House |
/// | --- | --- |
/// | 1 | A cottage of one storey behind a low wall |
/// | 2 | One storey with a front room and an attic, or two small ones |
/// | 3 | Two storeys, a balcony, a front room and a carport |
/// | 4 | A broader one of fine materials, with a wing as high as the house or a terrace |
/// | 5 | A villa with a double drive, a pool or a pond, and three storeys on a small lot |
fn compose_detached(
    k: &mut HomeKit,
    b: HomeBlueprint,
    (roof, m): (Top, &StyleMats),
    lot_w: f32,
    lot_d: f32,
) {
    let Style {
        walls, plan, yard, ..
    } = b.style;
    let (deep, fine) = (b.style.deep(), b.level >= 4);
    let hw = lot_w * 0.5;
    let hd = lot_d * 0.5;
    let fence_back = BEHIND - hd;
    let fence_front = hd - AHEAD;
    let drive_right = b.style.drive_right();
    let drive_sign = if drive_right { 1.0_f32 } else { -1.0 };

    // The room beside the garage, whether there is one yet or not.
    let garage_w = b.garage_room();
    let avail_w = (lot_w - garage_w - 1.7).max(5.6);
    let (main_w, main_d, storeys, floor_h, plinth_h): (f32, f32, u8, f32, f32) = match b.level {
        1 => (
            avail_w.min(if deep { 6.4 } else { 8.2 }),
            (lot_d * 0.40).clamp(5.4, 7.2),
            1,
            2.80,
            0.36,
        ),
        2 if deep => (
            avail_w.min(6.8),
            (lot_d * 0.42).clamp(6.0, 7.8),
            2,
            2.70,
            0.40,
        ),
        2 => (
            avail_w.min(9.8),
            (lot_d * 0.44).clamp(6.0, 8.4),
            1,
            2.90,
            0.42,
        ),
        3 => (
            avail_w.min(if deep { 7.8 } else { 9.6 }),
            (lot_d * 0.47).clamp(6.8, 9.2),
            2,
            2.90,
            0.46,
        ),
        4 => (
            avail_w.min(if deep { 10.4 } else { 12.6 }),
            (lot_d * 0.49).clamp(7.4, 10.4),
            2,
            3.05,
            0.52,
        ),
        _ => (
            (lot_w * 0.68).min(avail_w).min(16.4),
            (lot_d * 0.50).clamp(7.8, 11.4),
            // Where the lot is small, it builds up.
            if lot_w < 20.0 && (deep || lot_d < 20.0) {
                3
            } else {
                2
            },
            3.15,
            0.55,
        ),
    };

    // It stands aside, so that the garage fits between it and the garden wall.
    let main_x = -drive_sign
        * (main_w * 0.5 + garage_w + 0.45 - hw)
            .max(1.1)
            .min(hw - main_w * 0.5 - 0.7);
    // Deep lots have a garden behind the house that one can sit in.
    let behind = 2.6 + ((lot_d - 16.0) * 0.30).clamp(0.0, 2.8);
    let main_z = -((hd - main_d * 0.5 - behind).clamp(0.4, 4.2));
    let one_top = plinth_h + floor_h;
    let total_top = plinth_h + f32::from(storeys) * floor_h;

    // 1. Stepped chamfered foundation plinth.
    k.plinth(main_x, main_z, main_w, main_d, plinth_h, m.plinth, m.trim);
    // 2. Main volume facades — carved 3D recessed windows, doors, shutters & rain visors on ALL 4 sides!
    let door_u = if drive_right {
        (main_w * 0.22).min(2.1)
    } else {
        -(main_w * 0.22).min(2.1)
    };
    let front = WallFrame::of(main_x, main_z, main_w, main_d, Side::Front);
    let back = WallFrame::of(main_x, main_z, main_w, main_d, Side::Back);
    let right = WallFrame::of(main_x, main_z, main_w, main_d, Side::Right);
    let left = WallFrame::of(main_x, main_z, main_w, main_d, Side::Left);

    // A low house has a high roof, with a room in it.
    let rise = match (storeys, b.level) {
        (1, 1) => 1.60,
        (1, _) => 2.35,
        (_, 2) => 1.70,
        (_, 3) => 2.15,
        _ => 2.60,
    };
    let over = [0.40, 0.46, 0.56, 0.66, 0.78][usize::from(b.level - 1)];
    let drop = roof.drop([main_w, main_d], (rise, over));

    // The porch before the door, and what is left of the front beside it.
    let porch_w = if fine { 2.6 } else { 2.0 };
    let porch_d = if b.level <= 2 { 1.15 } else { 1.55 };
    let porch = porch_w * 0.5 + 0.12;
    let beyond = main_w * 0.5 - door_u.abs() - porch;
    // The room before the living room comes first: what is above it follows from its
    // roof. It keeps clear of the porch.
    let has_wing = b.level >= 2 && !(b.level == 2 && deep);
    let wing = has_wing.then(|| {
        let most = main_w * 0.5 + door_u.abs() - porch.max(1.25) - 0.48;
        let w = (main_w * if plan == 1 { 0.54 } else { 0.44 }).clamp(3.4, 6.4);
        let (w, d) = (w.min(most), (lot_d * 0.20).clamp(2.2, 4.2));
        let u = -drive_sign * (main_w - w) * 0.5;
        let above = match (storeys, fine, roof) {
            (1, _, Top::Flat) => Above::Flat,
            (1, ..) => Above::Gable,
            (_, true, _) if !walls.is_multiple_of(2) => Above::Rooms,
            (_, true, _) => Above::Terrace,
            _ if yard.is_multiple_of(2) => Above::Terrace,
            _ => Above::Lean,
        };
        Wing { u, w, d, above }
    });
    let wing = wing.filter(|own| main_z + main_d * 0.5 + own.d - 0.12 < fence_front - 2.0);
    let above = wing.map(|own| own.above);
    let living_u = wing.map_or(-door_u * 0.95, |own| own.u);
    let bay = storeys >= 2 && b.level >= 3 && deep && walls % 2 == 1;

    // A wall that goes on above has nothing over it but the line where another begins.
    let ledge = if m.wall_main == m.wall_lower {
        [0.0; 4]
    } else {
        [one_top; 4]
    };
    k.under_roof(if storeys >= 2 {
        ledge
    } else {
        roof.eaves(total_top)
    });

    // Windows of the front stand above each other: beyond the porch, and beyond the living
    // room where no wing hides them.
    let liv_w = (main_w * 0.36).clamp(1.7, 3.6);
    let outer = living_u.abs() + liv_w * 0.5 + 0.4;
    let mut lines = Vec::new();
    if beyond > 2.0 {
        lines.push(drive_sign * (main_w - beyond) * 0.5);
    }
    if wing.is_none() && main_w * 0.5 - outer > 2.0 {
        lines.push(-drive_sign * (main_w * 0.5 + outer) * 0.5);
    }

    // Ground floor openings
    let door_mat = if yard >= 2 {
        Mat::WOOD.accent()
    } else {
        m.wood
    };
    let mut front_g = vec![Opening::door(
        door_u,
        plinth_h,
        if fine { 1.45 } else { 1.15 },
        if fine { 2.40 } else { 2.20 },
        door_mat,
        m.frame,
    )];
    if wing.is_none() {
        // Where people like the garden in the room, or can pay for that much glass.
        let open = b.level >= 3 && (b.country == Country::Singapore || walls >= 2);
        let mut living_op = if open {
            Opening::sliding(living_u, plinth_h + 0.04, liv_w, floor_h - 0.62, m.frame)
        } else {
            Opening::window(living_u, plinth_h + 0.72, liv_w, 1.48, m.frame)
        };
        if let Some(sh) = m.shutter {
            living_op = living_op.with_shutter(sh);
        }
        // A balcony keeps the rain off as well.
        if b.level >= 2 && walls != 1 && storeys == 1 {
            living_op = living_op.with_visor(m.trim);
        }
        front_g.push(living_op);
    }
    for &u in &lines {
        front_g.push(Opening::window(u, plinth_h + 0.78, 1.35, 1.42, m.frame));
    }
    k.facade(&front, plinth_h, one_top, m.wall_lower, &front_g);

    // Back ground floor: sliding patio doors + kitchen window
    let covered = b.level >= 3 && (walls + yard) % 2 == 1;
    let (patio_u, patio_w) = (-main_w * 0.16, (main_w * 0.34).clamp(2.0, 3.4));
    let mut patio = Opening::sliding(patio_u, plinth_h + 0.04, patio_w, floor_h - 0.68, m.frame);
    if !covered {
        patio = patio.with_visor(m.trim);
    }
    let kitchen = Opening::window(main_w * 0.28, plinth_h + 0.85, 1.5, 1.28, m.frame);
    k.facade(&back, plinth_h, one_top, m.wall_lower, &[patio, kitchen]);

    // Side walls ground floor. The garage hides one of them.
    let car = b.has_car();
    let (drive_wall, terrace) = (
        if drive_right { &right } else { &left },
        b.has_terrace(roof, storeys),
    );
    for f in [&right, &left] {
        let mut side_ops = Vec::new();
        if car && std::ptr::eq(f, drive_wall) {
        } else if main_d >= 7.0 {
            side_ops.push(Opening::window(
                -main_d * 0.24,
                plinth_h + 0.85,
                1.35,
                1.25,
                m.frame,
            ));
            side_ops.push(Opening::window(
                main_d * 0.24,
                plinth_h + 0.85,
                1.35,
                1.25,
                m.frame,
            ));
        } else {
            side_ops.push(Opening::window(0.0, plinth_h + 0.85, 1.45, 1.25, m.frame));
        }
        k.facade(f, plinth_h, one_top, m.wall_lower, &side_ops);
    }

    // Upper storeys (Lv.2 & Lv.3)
    k.under_roof(roof.eaves(total_top));
    for s in 1..storeys {
        let y0 = plinth_h + f32::from(s) * floor_h;
        let y1 = y0 + floor_h;
        if s == 1 && m.wall_main != m.wall_lower {
            k.belt(main_x, main_z, main_w, main_d, y0, 0.10, 0.045, m.trim);
        }

        let mut fg = Vec::new();
        let door_w = liv_w.min(3.0);
        match (above, s) {
            // They are before this wall.
            (Some(Above::Rooms), _) => {}
            // A door out to the balcony or to the terrace.
            (None, 1) => fg.push(Opening::sliding(
                living_u,
                y0 + 0.06,
                door_w,
                floor_h - 0.65,
                m.frame,
            )),
            (Some(Above::Terrace), 1) => fg.push(Opening::sliding(
                living_u,
                y0 + TERRACE + 0.02,
                door_w,
                floor_h - TERRACE - 0.62,
                m.frame,
            )),
            // Above the tiles of the room below.
            (Some(_), 1) => fg.push(Opening::window(
                living_u,
                y0 + LEAN + 0.34,
                door_w.min(2.4),
                floor_h - LEAN - 0.76,
                m.frame,
            )),
            _ => fg.push(Opening::window(
                living_u,
                y0 + 0.78,
                door_w.min(2.4),
                1.38,
                m.frame,
            )),
        }
        if !(bay && s == 1) {
            let mut own = Opening::window(door_u, y0 + 0.78, 1.55, 1.38, m.frame);
            if let Some(sh) = m.shutter {
                own = own.with_shutter(sh);
            }
            fg.push(own);
        }
        for &u in &lines {
            fg.push(Opening::window(u, y0 + 0.78, 1.35, 1.38, m.frame));
        }
        k.facade(&front, y0, y1, m.wall_main, &fg);

        let bg = vec![
            Opening::window(-main_w * 0.26, y0 + 0.78, 1.6, 1.32, m.frame),
            Opening::window(main_w * 0.26, y0 + 0.78, 1.6, 1.32, m.frame),
        ];
        k.facade(&back, y0, y1, m.wall_main, &bg);

        for f in [&right, &left] {
            let out = s == 1 && terrace && std::ptr::eq(f, drive_wall);
            let side_ops = if out {
                // In the middle of the terrace, with a window behind that if there is room.
                let ends = garage::terrace(main_d);
                let middle = -drive_sign * (ends[0] + ends[1]) * 0.5;
                let mut ops = vec![Opening::sliding(
                    middle,
                    y0 + 0.06,
                    2.0,
                    floor_h - 0.70,
                    m.frame,
                )];
                let last = -main_d * 0.5 + 1.25;
                if last + 0.80 < ends[0] {
                    let u = -drive_sign * last;
                    ops.push(Opening::window(u, y0 + 0.80, 1.30, 1.25, m.frame));
                }
                ops
            } else if main_d >= 7.2 {
                vec![
                    Opening::window(-main_d * 0.24, y0 + 0.80, 1.30, 1.25, m.frame),
                    Opening::window(main_d * 0.24, y0 + 0.80, 1.30, 1.25, m.frame),
                ]
            } else {
                vec![Opening::window(0.0, y0 + 0.80, 1.40, 1.25, m.frame)]
            };
            k.facade(f, y0, y1, m.wall_main, &side_ops);
        }
    }

    // Distant LOD wall proxy
    k.far_block(
        main_x,
        main_z,
        main_w * 0.94,
        main_d * 0.94,
        0.0,
        total_top,
        Part::Wall,
        Coat::Wall,
    );

    // 3. The room before the living room, and what is on it.
    let whole = Volume {
        at: [main_x, main_z],
        size: [main_w, main_d],
        top: total_top,
    };
    if let Some(own) = &wing {
        let glass = fine && yard.is_multiple_of(2);
        let floors = [plinth_h, floor_h, total_top];
        annex(k, own, m, (roof, whole, [rise, over]), floors, glass);
    }

    // 4. Sculpted Entry Porch + Upper Balcony + Rear Wooden Deck + Utilities.
    // Under a roof that hangs over a low house, the porch stays below it.
    let canopy = one_top - if storeys == 1 { drop + 0.24 } else { 0.12 };
    k.entry_porch(
        &front,
        door_u,
        plinth_h,
        canopy,
        porch_w,
        porch_d,
        m.plinth,
        if b.level >= 2 { m.wood } else { m.trim },
        m.roof,
    );
    if storeys >= 2 && wing.is_none() {
        // It ends before the roof of the porch.
        let room = (living_u.abs() + door_u.abs() - porch - 0.10) * 2.0;
        k.balcony(
            &front,
            living_u,
            one_top + 0.06,
            (liv_w + 0.8).min(main_w * 0.56).min(room),
            1.15,
            m.trim,
            m.frame,
            fine || walls >= 2,
        );
    }
    if bay {
        let y1 = one_top + floor_h - if storeys == 2 { drop } else { 0.0 };
        oriel(k, &front, door_u, [one_top, y1], 2.1, m);
    }
    for (side, eave) in [&front, &right, &back, &left]
        .into_iter()
        .zip(roof.eaves(total_top))
    {
        if eave > 0.0 {
            let along = [-side.half_w, side.half_w];
            k.claim(
                Out::Eave,
                side,
                along,
                [total_top - drop, total_top],
                [0.0, over],
            );
        }
    }

    // A deck behind the house, from the door to where one sits below the kitchen window.
    // The bed along the wall stays free where there is room.
    let rear_space = (main_z - main_d * 0.5) - fence_back;
    let deck_d = (rear_space - 1.30).clamp(1.10, 2.3);
    let seats = if b.level >= 3 { 2.9 } else { 0.7 };
    let ends = [
        patio_u - patio_w * 0.5 - 0.45,
        (patio_u + patio_w * 0.5 + seats).min(main_w * 0.5 - 0.15),
    ];
    let floor = plinth_h - 0.03;
    k.deck(&back, ends, deck_d, floor, patio_u);
    if covered {
        // Just above the tall doors.
        k.pergola(&back, ends, deck_d, [floor, one_top - 0.58]);
    }
    if b.level >= 3 {
        k.lounge(&back, ends[1] - 1.35, floor);
    }
    k.pot_mark(&back, [ends[0] + 0.40, deck_d - 0.42], floor, false);
    if b.level >= 2 {
        k.pot_mark(&back, [ends[1] - 0.36, deck_d - 0.36], floor, true);
    }

    // Rainwater downpipes & AC condenser unit on non-driveway side wall
    let util_side = if drive_right { &left } else { &right };
    k.downpipe(util_side, -main_d * 0.44, total_top - 0.05, m.frame);
    k.ac_unit(util_side, main_d * 0.22, 0.10);
    if storeys >= 2 {
        k.ac_unit(util_side, main_d * 0.22, 0.72);
    }

    // 5. The roof.
    if roof == Top::Flat && fine {
        // Some have a pergola on the roof.
        k.flat_roof(
            main_x,
            main_z,
            main_w,
            main_d,
            total_top,
            0.75,
            m.wall_main,
            Mat::SLAB.rgb(0x8A867E),
            Mat::METAL.rgb(0x3A3F44),
            (yard >= 2).then_some(m.wood),
        );
    } else {
        crown(k, roof, m, whole, rise, over);
    }
    if roof == Top::Gable && b.level >= 2 && main_w >= 6.6 {
        let dormers: &[f32] = match (yard, main_w >= 9.0) {
            (0, true) => &[-0.27, 0.27],
            (0 | 1, _) => &[-0.18],
            _ => &[],
        };
        // Not where the roof of the wing runs into this one.
        let ridge = matches!(above, Some(Above::Gable | Above::Rooms));
        for &aside in dormers.iter().filter(|&&aside| aside > 0.0 || !ridge) {
            k.dormer(
                main_x + drive_sign * aside * main_w,
                main_z + main_d * 0.22,
                total_top + 0.45,
                1.75,
                1.25,
                1.8,
                m.wall_main,
                m.roof,
                m.frame,
            );
        }
        if b.country != Country::Singapore && walls >= 1 {
            k.chimney(
                main_x + drive_sign * (main_w * 0.30),
                main_z - main_d * 0.16,
                total_top + 0.8,
                total_top + rise + 0.85,
                m.wall_lower,
                m.trim,
            );
        }
    }

    // 6. The garage and the drive to it. Who has no car has more garden.
    let way = car.then(|| {
        let own = (roof, m);
        let way = garage::attach(k, &b, own, whole, (drive_sign, storeys, one_top));
        k.driveway(way.at[0], way.at[1], way.width);
        way
    });

    // 7. Front Walkway + Concrete Courtyard Apron + Fence-to-Fence Enclosure + Gate Piers!
    let walk_x = main_x + door_u;
    let walk_w = if fine { 1.55 } else { 1.25 };
    k.walkway(
        walk_x,
        main_z + main_d * 0.5 + porch_d,
        fence_front,
        walk_w,
        b.level >= 3 && yard % 2 == 1,
    );
    // Some poured the ground before the door as well, as far as the drive.
    if b.level == 1 || (b.level <= 3 && yard % 2 == 0) {
        let mut ends = [walk_x - walk_w * 0.5, walk_x + walk_w * 0.5];
        if let Some(way) = &way {
            ends[0] = ends[0].min(way.at[0] - way.width * 0.5);
            ends[1] = ends[1].max(way.at[0] + way.width * 0.5);
        } else {
            ends = [ends[0] - 0.9, ends[1] + 0.9];
        }
        let from = main_z + main_d * 0.5 + 0.1;
        k.apron(
            (ends[0] + ends[1]) * 0.5,
            from,
            Some((from + 2.9).min(fence_front - 0.15)),
            ends[1] - ends[0],
        );
    }

    let (fence_h, _) = b.wall();
    // Clean openings for both the pedestrian gate and the driveway!
    let gate_lo = walk_x - walk_w * 0.5 - 0.28;
    let gate_hi = walk_x + walk_w * 0.5 + 0.28;
    let mut gates = vec![[gate_lo, gate_hi]];
    if let Some(way) = &way {
        let [low, high] = [-0.5, 0.5].map(|side| way.at[0] + side * (way.width + 0.3));
        gates.push([low, high]);
        // Where the door of the garage is open, somebody left the gate open too.
        if b.level >= 2 && b.shut() {
            k.gate_leaf([low + 0.14, high - 0.14], fence_front, fence_h);
        }
    }
    gates.sort_by(|a, b| a[0].total_cmp(&b[0]));
    k.fence(fence_h, Some(gates));
    k.gate_leaf([gate_lo + 0.2, gate_hi - 0.2], fence_front, fence_h);

    // Glowing dusk gate piers flanking the front walkway
    let pier_h = fence_h + 0.22;
    k.gate_pier([gate_lo, fence_front], pier_h, true);
    k.gate_pier([gate_hi, fence_front], pier_h, false);

    // 8. Lv.3 Water Feature (Pool in Singapore / Koi Pond in East Asia) & Authentic Garden Flora!
    let front_yard_z = (main_z + main_d * 0.5 + fence_front) * 0.5;
    if b.level == 5 && (lot_d >= 20.0 || lot_w >= 18.0) {
        let is_pool = b.country == Country::Singapore || roof == Top::Flat;
        let wx = if drive_right { -hw + 3.2 } else { hw - 3.2 };
        let wz = if lot_d >= 22.0 {
            fence_back + 2.4
        } else {
            front_yard_z.min(fence_front - 1.8)
        };
        k.water_feature([wx, wz], [lot_w, lot_d], is_pool);
    }
}

/// A slim house for a lot of 8 or 10 m: one storey at level 1, two up to level 3, then three.
fn compose_narrow(
    k: &mut HomeKit,
    b: HomeBlueprint,
    (roof, m): (Top, &StyleMats),
    lot_w: f32,
    lot_d: f32,
) {
    let hd = lot_d * 0.5;
    let w = (lot_w - 1.1).clamp(5.6, 8.8);
    let d = (lot_d * 0.50).clamp(6.4, 8.8);
    let z = -1.2;
    let storeys = [1_u8, 2, 2, 3, 3][usize::from(b.level - 1)];
    // Cars drive in, so the floor of a house with a garage lies low.
    let garage = b.has_car();
    let plinth_h = if garage { 0.16 } else { 0.38 };
    let floor_h = 2.90;
    let one_top = plinth_h + floor_h;
    let total_top = plinth_h + f32::from(storeys) * floor_h;

    k.plinth(0.0, z, w, d, plinth_h, m.plinth, m.trim);
    let front = WallFrame::of(0.0, z, w, d, Side::Front);
    let back = WallFrame::of(0.0, z, w, d, Side::Back);
    let right = WallFrame::of(0.0, z, w, d, Side::Right);
    let left = WallFrame::of(0.0, z, w, d, Side::Left);

    // The garage takes half of the ground floor.
    let front_g = if garage {
        vec![
            Opening::door(-w * 0.28, plinth_h, 1.10, 2.20, m.wood, m.frame),
            if b.shut() {
                Opening::garage(w * 0.18, plinth_h, 2.70, 2.35, m.gate, m.frame)
            } else {
                Opening::bay(w * 0.18, plinth_h, [2.70, 2.35], 5.4, m.gate, m.frame)
            },
        ]
    } else {
        vec![
            Opening::door(-w * 0.24, plinth_h, 1.05, 2.15, m.wood, m.frame),
            Opening::window(w * 0.20, plinth_h + 0.80, 1.55, 1.35, m.frame),
        ]
    };
    let ledge = if m.wall_main == m.wall_lower {
        [0.0; 4]
    } else {
        [one_top; 4]
    };
    k.under_roof(if storeys >= 2 {
        ledge
    } else {
        roof.eaves(total_top)
    });
    k.facade(&front, plinth_h, one_top, m.wall_lower, &front_g);
    k.facade(
        &back,
        plinth_h,
        one_top,
        m.wall_lower,
        &[Opening::sliding(
            0.0,
            plinth_h + 0.06,
            (w * 0.48).min(2.6),
            2.15,
            m.frame,
        )],
    );
    for f in [&right, &left] {
        k.facade(
            f,
            plinth_h,
            one_top,
            m.wall_lower,
            &[Opening::window(0.0, plinth_h + 0.90, 1.15, 1.20, m.frame)],
        );
    }

    k.under_roof(roof.eaves(total_top));
    for s in 1..storeys {
        let y0 = plinth_h + f32::from(s) * floor_h;
        let y1 = y0 + floor_h;
        if s == 1 && m.wall_main != m.wall_lower {
            k.belt(0.0, z, w, d, y0, 0.10, 0.045, m.trim);
        }
        k.facade(
            &front,
            y0,
            y1,
            m.wall_main,
            // Only one floor has a balcony to step out on.
            &[if s == 1 {
                Opening::sliding(0.0, y0 + 0.08, (w * 0.56).min(3.0), 2.15, m.frame)
            } else {
                Opening::window(0.0, y0 + 0.78, (w * 0.40).min(2.4), 1.38, m.frame)
            }],
        );
        k.facade(
            &back,
            y0,
            y1,
            m.wall_main,
            &[Opening::window(0.0, y0 + 0.80, 1.8, 1.30, m.frame)],
        );
        for f in [&right, &left] {
            k.facade(
                f,
                y0,
                y1,
                m.wall_main,
                &[Opening::window(0.0, y0 + 0.85, 1.10, 1.15, m.frame)],
            );
        }
        if s == 1 {
            k.balcony(
                &front,
                0.0,
                y0 + 0.08,
                (w * 0.68).min(3.8),
                1.0,
                m.trim,
                m.frame,
                b.level >= 4,
            );
        }
    }
    k.far_block(
        0.0,
        z,
        w * 0.94,
        d * 0.94,
        0.0,
        total_top,
        Part::Wall,
        Coat::Wall,
    );

    // Little hangs over so close to the neighbours.
    let whole = Volume {
        at: [0.0, z],
        size: [w, d],
        top: total_top,
    };
    let near = if roof == Top::Curved { 0.22 } else { 0.34 };
    crown(k, roof, m, whole, 1.65, near);
    k.porch_lamp(&front, -w * 0.14, plinth_h + 2.0, m.frame);

    // The drive ends at the garage and the path at the steps of the door.
    let front_z = z + d * 0.5;
    let yard_d = (hd - front_z).max(2.6);
    let door_u = if garage { -w * 0.28 } else { -w * 0.24 };
    k.stoop(&front, door_u, plinth_h, 1.35, m.plinth);
    if garage {
        k.garage([w * 0.18, front_z], 2.7, plinth_h);
        k.driveway(w * 0.18, front_z, 2.75);
        if b.shut() {
            k.car_mark([w * 0.18, front_z + yard_d * 0.5 + 0.25], true);
        } else {
            k.car_inside([w * 0.18, front_z - 2.6], plinth_h + 0.01, true);
        }
    }
    k.walkway(door_u, front_z + 0.8, hd - 0.3, 1.10, false);
    // Narrow urban lots pour a concrete front apron out to the street.
    k.apron(0.0, front_z + 0.05, None, (lot_w - 0.8).max(3.6));
    k.fence(b.wall().0, None);

    // Behind the house one steps out on a deck.
    let room = z - d * 0.5 - (BEHIND - hd);
    if room > 1.9 {
        let deep = (room - 1.0).min(2.2);
        let half = (w * 0.36).min(2.6);
        let floor = plinth_h - 0.03;
        k.deck(&back, [-half, half], deep, floor, 0.0);
        k.pot_mark(
            &back,
            [half - 0.36, deep - 0.36],
            floor,
            b.level.is_multiple_of(2),
        );
        if b.level >= 3 && deep > 1.6 {
            k.pot_mark(&back, [0.36 - half, deep - 0.36], floor, b.level % 2 == 1);
        }
    }
}

/// Houses in a row, two to five of them as the lot is wide.
///
/// | Level | Row |
/// | --- | --- |
/// | 1 | Low rooms and plain fronts |
/// | 2 | Balconies on every other house |
/// | 3 | Rooms in the roof, or oriels |
/// | 4 | Three storeys of fine materials |
/// | 5 | Higher floors, and a terrace or a dormer on top |
fn compose_row(
    k: &mut HomeKit,
    b: HomeBlueprint,
    (roof, m): (Top, &StyleMats),
    lot_w: f32,
    lot_d: f32,
) {
    let Style { plan, yard, .. } = b.style;
    let hd = lot_d * 0.5;
    let units = ((lot_w / 5.0).round() as usize).clamp(2, 5);
    let usable_w = lot_w - 0.40;
    let unit_w = usable_w / units as f32;
    let unit_d = (lot_d * 0.48).clamp(6.8, 9.2);
    let base_z = -((hd - unit_d * 0.5 - 2.4).clamp(0.4, 3.6));
    let storeys = if b.level >= 4 { 3_u8 } else { 2 };
    let plinth_h = 0.38;
    let floor_h = [2.45, 2.80, 2.95, 3.00, 3.15][usize::from(b.level - 1)];
    let fence_back = BEHIND - hd;
    let fence_front = hd - 0.42;

    // A terrace is built at once, of one wall and under roofs that go together.
    let gables = roof == Top::Front;
    let oriels = b.level >= 3 && plan >= 2;
    let u_wall = m.wall_main;
    let ledge = [f32::from(u8::from(m.wall_main != m.wall_lower)); 4];

    for i in 0..units {
        let ux = -usable_w * 0.5 + (i as f32 + 0.5) * unit_w;
        let stagger = if i % 2 == 1 && plan % 2 == 0 {
            0.42
        } else {
            0.0
        };
        let rise_step = if gables && i % 2 == 1 { 0.38 } else { 0.0 };
        let uz = base_z + stagger;
        // A hipped roof would leave gaps, so it turns its gable to the street at the ends.
        let end = i == 0 || i + 1 == units;
        let front_gable = gables || (roof == Top::Hip && end && units > 2);
        let own_roof = match roof {
            Top::Flat | Top::Shed => roof,
            _ if front_gable => Top::Front,
            _ => Top::Gable,
        };
        let top = plinth_h + f32::from(storeys) * floor_h + rise_step;
        let one = plinth_h + floor_h;
        let uw = unit_w - 0.06;

        k.plinth(ux, uz, uw, unit_d, plinth_h, m.plinth, m.trim);
        let front = WallFrame::of(ux, uz, uw, unit_d, Side::Front);
        let back = WallFrame::of(ux, uz, uw, unit_d, Side::Back);
        let right = WallFrame::of(ux, uz, uw, unit_d, Side::Right);
        let left = WallFrame::of(ux, uz, uw, unit_d, Side::Left);

        let door_u = -uw * 0.24;
        let win_u = uw * 0.22;
        k.under_roof(ledge.map(|on| on * one));
        k.facade(
            &front,
            plinth_h,
            one,
            m.wall_lower,
            &[
                Opening::door(door_u, plinth_h, 1.05, 2.20, m.wood, m.frame).with_visor(m.frame),
                Opening::window(
                    win_u,
                    plinth_h + 0.72,
                    (uw * 0.36).clamp(1.2, 1.9),
                    1.42,
                    m.frame,
                ),
            ],
        );
        k.facade(
            &back,
            plinth_h,
            one,
            m.wall_lower,
            &[Opening::sliding(
                0.0,
                plinth_h + 0.06,
                (uw * 0.52).clamp(1.8, 2.6),
                2.15,
                m.frame,
            )
            .with_visor(m.frame)],
        );
        if i == 0 {
            k.facade(
                &left,
                plinth_h,
                one,
                m.wall_lower,
                &[
                    Opening::window(-unit_d * 0.24, plinth_h + 0.85, 1.25, 1.25, m.frame),
                    Opening::window(unit_d * 0.24, plinth_h + 0.85, 1.25, 1.25, m.frame),
                ],
            );
            k.downpipe(&left, -unit_d * 0.44, top - 0.05, m.frame);
        }
        if i + 1 == units {
            k.facade(
                &right,
                plinth_h,
                one,
                m.wall_lower,
                &[
                    Opening::window(-unit_d * 0.24, plinth_h + 0.85, 1.25, 1.25, m.frame),
                    Opening::window(unit_d * 0.24, plinth_h + 0.85, 1.25, 1.25, m.frame),
                ],
            );
            k.downpipe(&right, unit_d * 0.44, top - 0.05, m.frame);
        }

        let shade = own_roof.eaves(top);
        k.under_roof(shade);
        for s in 1..storeys {
            let y0 = plinth_h + f32::from(s) * floor_h;
            let y1 = if s + 1 == storeys { top } else { y0 + floor_h };
            if s == 1 && m.wall_main != m.wall_lower {
                k.belt(ux, uz, uw, unit_d, y0, 0.10, 0.045, m.trim);
            }
            // A tall window has a balcony before it, and an oriel has its own.
            let bay = s == 1 && oriels && i % 2 == plan as usize % 2;
            let balcony = s == 1 && !bay && (b.level >= 3 || b.level == 2 && i % 2 == 1);
            let mut fg = Vec::new();
            let wide = (uw * 0.50).clamp(1.8, 2.8);
            if balcony {
                fg.push(Opening::sliding(
                    win_u * 0.5,
                    y0 + 0.06,
                    wide,
                    2.10,
                    m.frame,
                ));
            } else if !bay {
                let own = Opening::window(win_u * 0.5, y0 + 0.78, wide.min(2.2), 1.36, m.frame);
                fg.push(own);
            }
            if uw >= 4.4 {
                fg.push(Opening::window(-uw * 0.32, y0 + 0.80, 0.95, 1.25, m.frame));
            }
            k.facade(&front, y0, y1, u_wall, &fg);
            k.facade(
                &back,
                y0,
                y1,
                u_wall,
                &[Opening::window(
                    0.0,
                    y0 + 0.80,
                    (uw * 0.45).min(2.1),
                    1.30,
                    m.frame,
                )],
            );
            if i == 0 {
                k.facade(
                    &left,
                    y0,
                    y1,
                    u_wall,
                    &[
                        Opening::window(-unit_d * 0.24, y0 + 0.85, 1.20, 1.25, m.frame),
                        Opening::window(unit_d * 0.24, y0 + 0.85, 1.20, 1.25, m.frame),
                    ],
                );
            }
            if i + 1 == units {
                k.facade(
                    &right,
                    y0,
                    y1,
                    u_wall,
                    &[
                        Opening::window(-unit_d * 0.24, y0 + 0.85, 1.20, 1.25, m.frame),
                        Opening::window(unit_d * 0.24, y0 + 0.85, 1.20, 1.25, m.frame),
                    ],
                );
            }
            if bay {
                // Clear of the roof, if it hangs over just above.
                let y1 = if storeys == 2 { y1 - 0.17 } else { y1 };
                oriel(k, &front, win_u * 0.5, [y0, y1], (uw * 0.60).min(2.7), m);
                k.under_roof(shade);
            } else if balcony {
                k.balcony(
                    &front,
                    win_u * 0.5,
                    y0 + 0.06,
                    (uw * 0.62).min(3.2),
                    1.05,
                    m.trim,
                    m.frame,
                    b.level >= 4 && yard % 2 == 0,
                );
            }
        }
        k.porch_lamp(&front, door_u + 0.72, plinth_h + 2.0, m.frame);
        k.far_block(
            ux,
            uz,
            uw * 0.92,
            unit_d * 0.92,
            0.0,
            top,
            Part::Wall,
            Coat::Wall,
        );

        // One roof for each house, close to the next.
        match roof {
            Top::Flat => {
                k.flat_roof(
                    ux,
                    uz,
                    uw,
                    unit_d,
                    top,
                    0.03,
                    u_wall,
                    Mat::SLAB.rgb(0x8A867E),
                    Mat::METAL.rgb(0x3A3F44),
                    (b.level == 5 && i % 2 == 0).then_some(m.wood),
                );
            }
            Top::Shed => {
                k.shed_roof(
                    ux,
                    uz,
                    uw,
                    unit_d,
                    top + 1.25,
                    top,
                    m.roof,
                    u_wall,
                    m.eave,
                    0.22,
                );
            }
            _ => {
                let (rise, over, verge) = if front_gable {
                    (1.75, 0.14, 0.36)
                } else {
                    (1.65, 0.38, 0.08)
                };
                k.gable_roof(
                    ux,
                    uz,
                    uw,
                    unit_d,
                    top,
                    rise,
                    m.roof,
                    u_wall,
                    m.eave,
                    !front_gable,
                    over,
                    verge,
                );
                if !front_gable && matches!(b.level, 3 | 5) && uw >= 3.6 {
                    k.dormer(
                        ux,
                        uz + unit_d * 0.22,
                        top + 0.35,
                        1.6,
                        1.1,
                        1.7,
                        u_wall,
                        m.roof,
                        m.frame,
                    );
                }
            }
        }

        // Rear wooden deck, clear of the bed along the fence.
        let rear_space = (uz - unit_d * 0.5) - fence_back;
        if rear_space > 1.15 {
            let deep = (rear_space - 1.0).clamp(0.85, 1.9);
            let half = uw * 0.34;
            let floor = plinth_h - 0.03;
            k.deck(&back, [-half, half], deep, floor, 0.0);
            if b.level >= 2 {
                let aside = if i % 2 == 0 { half - 0.34 } else { 0.34 - half };
                k.pot_mark(&back, [aside, deep - 0.34], floor, i % 3 == 0);
            }
        }

        // Steps and a path to every door. Beside it is a garden, and before the
        // outer houses a car, clear of the way in.
        let front_face = uz + unit_d * 0.5;
        let yard_d = (fence_front - front_face).max(2.8);
        let door_x = ux + door_u;
        k.stoop(&front, door_u, plinth_h, 1.30, m.plinth);
        k.walkway(door_x, front_face + 0.8, fence_front, 1.05, false);
        let aside = door_x + 0.62;
        let room = ux + uw * 0.5 - aside;
        if (i == 0 || i + 1 == units) && room >= 2.3 && b.has_car() {
            let width = room.min(2.6);
            let x = aside + room * 0.5;
            k.driveway(x, front_face + 0.25, width);
            k.car_mark([x, front_face + 2.75], true);
            let deep = (yard_d - 0.5).min(5.2);
            k.car_porch(
                x,
                [front_face, front_face + deep],
                width,
                2.42,
                m.eave,
                Mat::SEAM.rgb(0x5A6268),
            );
        } else {
            k.gate_pier([door_x - 0.78, fence_front], 1.32, true);
        }
        // Dense row/terrace fronts typically have a continuous poured-concrete forecourt apron.
        if b.level <= 2 || (b.level == 3 && yard % 2 == 0) {
            k.apron(
                ux,
                front_face + 0.05,
                Some(fence_front - 0.12),
                unit_w + 0.04,
            );
        }
    }

    // Continuous rear fence & rear trees
    k.fence(b.wall().0, None);
}

#[cfg(test)]
mod tests {
    use super::{
        ground::{ASIDE, Kind, Way},
        *,
    };
    use crate::models::Item;
    use crate::plants::Plant as P;

    #[test]
    fn every_country_level_and_lot_size_composes_valid_grounded_homes() {
        let sizes = [[8, 16], [16, 16], [16, 24], [24, 24]];
        for country in Country::ALL {
            for level in 1..=5 {
                for row in [false, true] {
                    for size in sizes {
                        if row && size[0] < 12 {
                            continue;
                        }
                        for style in styles() {
                            let bp = HomeBlueprint {
                                country,
                                level,
                                row,
                                size,
                                style,
                            };
                            let shape = compose(bp);
                            assert!(
                                !shape.mesh.vertices.is_empty() && !shape.mesh.indices.is_empty(),
                                "{bp:?} empty mesh"
                            );
                            assert!(!shape.mesh.far.is_empty(), "{bp:?} missing far blocks");
                            let hw = f32::from(size[0]) * 0.5 + 0.35;
                            let hd = f32::from(size[1]) * 0.5 + 0.35;
                            assert!(
                                shape.mesh.half[0] <= hw && shape.mesh.half[2] <= hd,
                                "{bp:?} exceeds lot bounds: half={:?} vs [{hw}, {hd}]",
                                shape.mesh.half
                            );
                            // Every home has real recessed glass panes and at least one street approach.
                            assert!(
                                shape
                                    .mesh
                                    .vertices
                                    .iter()
                                    .any(|v| v.finish[1] == crate::models::GLASS),
                                "{bp:?} missing glass"
                            );
                            let grounds = &shape.grounds;
                            // Who has a car has a place for it with a way in, and nobody
                            // else has a drive.
                            let cars =
                                |m: &&crate::models::Mark| matches!(m.item, Item::Car { .. });
                            let parked = shape.marks.iter().filter(cars).count();
                            let drives = grounds.strips.iter().filter(|s| s.way == Way::Drive);
                            let drives = drives.count();
                            // At the ends of a short row there may be no room.
                            assert!(parked > 0 || row || !bp.has_car(), "{bp:?} no car");
                            assert!(parked == 0 || bp.has_car(), "{bp:?} {parked} cars");
                            assert_eq!(drives > 0, parked > 0, "{bp:?} {drives} drives");
                            let garage = grounds.entries.iter().any(|e| e.cars);
                            assert!(row || garage == bp.has_car(), "{bp:?} garage");
                            // Render has no joints. Of the pictures with joints only
                            // roofs and boards are on a house.
                            for v in &shape.mesh.vertices {
                                let own = crate::material_maps::MATERIALS[usize::from(v.finish[0])];
                                assert!(!JOINTS.contains(&own), "{bp:?} has {own}");
                                let wall = v.finish[1] == crate::models::WALL;
                                assert!(!wall || PLAIN.contains(&own), "{bp:?} has {own}");
                            }
                            // Things in the garden stand apart from walls, decks, ways in
                            // and each other, and nothing grows through them.
                            let part =
                                |[x, z]: [f32; 2], [a, b]: [f32; 2]| [x - a, z - b, x + a, z + b];
                            let meet = |a: &[f32; 4], b: &[f32; 4]| {
                                a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
                            };
                            let things: Vec<[f32; 4]> = (grounds.stands.iter())
                                .filter(|s| !matches!(s.piece.kind, Kind::Pier { .. }))
                                .filter_map(|s| Some(part(s.at, s.piece.kind.half()?)))
                                .collect();
                            // Broad lots have something to do behind the house.
                            let around = !row && size[0] >= 16 && size[1] >= 24;
                            assert!(!around || !things.is_empty(), "{bp:?} bare garden");
                            for (i, t) in things.iter().enumerate() {
                                let end = [f32::from(size[0]) * 0.5, f32::from(size[1]) * 0.5];
                                assert!(t[0] > -end[0] && t[2] < end[0], "{bp:?} {t:?}");
                                assert!(t[1] > -end[1] && t[3] < end[1], "{bp:?} {t:?}");
                                let built = grounds.feet.iter().chain(&grounds.decks);
                                let mut others = built.chain(&things[i + 1..]);
                                assert!(!others.any(|o| meet(t, o)), "{bp:?} {t:?} in the way");
                                for strip in &grounds.strips {
                                    let half = strip.width * 0.5;
                                    let to = strip.to.unwrap_or(end[1]);
                                    let way = [strip.x - half, strip.from, strip.x + half, to];
                                    assert!(!meet(t, &way), "{bp:?} {t:?} on a way");
                                }
                            }
                            // A deck and its step end before the wall of the garden.
                            for d in &grounds.decks {
                                let end = f32::from(size[1]) * 0.5 - 0.40;
                                assert!(d[1] > -end, "{bp:?} deck {d:?} in the wall");
                            }
                            for m in &shape.marks {
                                let at = part([m.at[0], m.at[2]], [0.05; 2]);
                                let grows = matches!(m.item, Item::Tree { .. } | Item::Plant(_));
                                let deck = grounds.decks.iter().any(|d| meet(d, &at));
                                // Pots stand on it.
                                let pot = m.piece == kit::INSIDE && m.at[1] > 0.0;
                                assert!(!grows || deck == pot, "{bp:?} grows through a deck");
                                // Nor does it reach through the wall of the garden.
                                if let Item::Plant(own) = m.item {
                                    let long = matches!(own.plant, P::Hedgerow | P::Border);
                                    let deep = own.radius * if long { 0.40 } else { 0.80 };
                                    let end = size.map(|s| f32::from(s) * 0.5);
                                    let (x, z) = (m.at[0].abs(), m.at[2]);
                                    let aside = !bp.wall().1 || x + deep < end[0] - ASIDE;
                                    let ahead = !bp.wall().1 || z + deep < end[1] - AHEAD;
                                    assert!(aside && ahead, "{bp:?} {m:?} through a wall");
                                    assert!(z - deep > BEHIND - end[1], "{bp:?} {m:?}");
                                }
                                let tree = matches!(m.item, Item::Tree { .. });
                                let under = things.iter().any(|t| meet(t, &at));
                                assert!(!tree || !under, "{bp:?} tree in a table");
                            }
                            // Nothing grows where a car stands.
                            for car in shape.marks.iter().filter(cars) {
                                for m in &shape.marks {
                                    let Item::Tree { .. } = m.item else { continue };
                                    let off = [0, 2].map(|i| (m.at[i] - car.at[i]).abs());
                                    assert!(off[0] > 1.3 || off[1] > 2.8, "{bp:?} tree in a car");
                                }
                            }
                            let doors = grounds.entries.iter().filter(|e| !e.cars);
                            assert!(doors.clone().count() > 0, "{bp:?} no door");
                            // A path leads from every door to the street, and no car
                            // stands on it.
                            for door in doors {
                                let paths = grounds
                                    .strips
                                    .iter()
                                    .filter(|s| (s.x - door.at[0]).abs() < 0.3 && s.width < 2.0);
                                assert!(paths.clone().any(|s| s.to.is_none()), "{bp:?}");
                                let first = paths.map(|s| s.from).fold(f32::MAX, f32::min);
                                assert!(first < door.at[1] + 0.3, "{bp:?} {first} {door:?}");
                                for m in &shape.marks {
                                    let aside = (m.at[0] - door.at[0]).abs();
                                    let car = matches!(m.item, Item::Car { .. });
                                    assert!(!car || aside > 1.2, "{bp:?} car at the door");
                                }
                            }
                            for v in &shape.mesh.vertices {
                                assert!(v.normal != [0; 4], "{bp:?} zero normal");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn no_part_of_a_house_runs_into_another() {
        // Metres that two may share, such as a frame in the plaster.
        const TOUCH: f32 = 0.03;
        let mut wrong = std::collections::BTreeMap::new();
        let mut seen = [0; 7];
        for level in 1..=5 {
            for (row, size) in [
                (false, [8, 16]),
                (false, [8, 24]),
                (false, [16, 16]),
                (false, [16, 24]),
                (false, [24, 16]),
                (false, [24, 24]),
                (true, [16, 16]),
                (true, [16, 24]),
                (true, [24, 24]),
            ] {
                for country in [Country::China, Country::Singapore] {
                    for style in styles() {
                        let bp = HomeBlueprint {
                            country,
                            level,
                            row,
                            size,
                            style,
                        };
                        let blocks = built(bp).blocks;
                        for (i, a) in blocks.iter().enumerate() {
                            seen[a.what as usize] += 1;
                            for b in &blocks[i + 1..] {
                                let pair = [a.what, b.what];
                                // One railing has three sides, roofs run into each other, and
                                // a room carries its roof.
                                // An oriel has its own windows, out on its face.
                                let own = pair.contains(&Out::Oriel)
                                    && pair.contains(&Out::Glass)
                                    && (a.min[2] - b.min[2]).abs() > TOUCH;
                                let kin = own
                                    || a.what == b.what && a.what != Out::Glass
                                    || pair.contains(&Out::Eave)
                                        && (pair.contains(&Out::Room) || pair.contains(&Out::Roof))
                                    || pair.contains(&Out::Room) && pair.contains(&Out::Roof);
                                let apart = |i: usize| {
                                    a.max[i] - b.min[i] < TOUCH || b.max[i] - a.min[i] < TOUCH
                                };
                                if !kin && !(0..3).any(apart) {
                                    let key = format!("{level} {row} {pair:?} {:?}", bp.made().0);
                                    let own = wrong.entry(key).or_insert((0, bp, *a, *b));
                                    own.0 += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(seen.iter().all(|&n| n > 0), "{seen:?}");
        let said: Vec<String> = wrong.iter().map(|(k, v)| format!("{k}: {v:?}")).collect();
        assert!(
            said.is_empty(),
            "{} kinds:\n{}",
            said.len(),
            said.join("\n")
        );
    }

    /// Pictures whose joints look like bricks from the street.
    const JOINTS: [&str; 12] = [
        "brick",
        "stone",
        "concrete",
        "rubble",
        "ceramic",
        "cast",
        "painted",
        "granite",
        "travertine",
        "facing",
        "ashlar",
        "limewash",
    ];
    const PLAIN: [&str; 3] = ["smooth", "plaster", "slab"];

    #[test]
    fn garden_walls_are_rendered() {
        use super::ground::{Kind, Look, Piece};
        for i in 0..4 * 3 * 4_u8 {
            let look = Look {
                country: Country::ALL[usize::from(i % 4)],
                level: 1 + i / 4 % 3,
                variant: i / 12,
            };
            for kind in [
                Kind::Wall {
                    long: 20,
                    high: 160,
                },
                Kind::Post { high: 160 },
                Kind::Pier {
                    high: 170,
                    letters: true,
                },
            ] {
                let shape = super::ground::compose(Piece { look, kind });
                for v in &shape.mesh.vertices {
                    let own = crate::material_maps::MATERIALS[usize::from(v.finish[0])];
                    assert!(!JOINTS.contains(&own), "{look:?} {kind:?} has {own}");
                }
            }
        }
    }

    /// Every roof on every wall, with every plan and yard among them.
    fn styles() -> impl Iterator<Item = Style> {
        (0..16).map(|i| Style {
            roof: i % 4,
            walls: i / 4,
            plan: (i + i / 4) % 4,
            yard: (i + i / 4 * 3 + 1) % 4,
            car: (i / 2 + i / 4) % 4,
        })
    }

    /// How far the walls of a house reach, and how high it is.
    fn bulk(b: HomeBlueprint) -> (f32, f32) {
        let shape = compose(b);
        let [x0, z0, x1, z1] = shape.grounds.foot.expect("a home has walls");
        ((x1 - x0) * (z1 - z0), shape.mesh.half[1] * 2.0)
    }

    #[test]
    fn every_level_shows_in_the_size_of_the_house() {
        for country in Country::ALL {
            for (style, size) in styles().flat_map(|s| [(s, [16, 16]), (s, [24, 24])]) {
                for row in [false, true] {
                    let of = |level| {
                        let b = HomeBlueprint {
                            country,
                            level,
                            row,
                            size,
                            style,
                        };
                        let (floor, high) = bulk(b);
                        (b.made().0, floor, high)
                    };
                    let houses: Vec<(Top, f32, f32)> = (1..=5).map(of).collect();
                    for pair in houses.windows(2) {
                        let [(was, floor, high), (top, more, higher)] = [pair[0], pair[1]];
                        // It gets more room, or builds up where there is none beside it.
                        // A new kind of roof can be lower by itself.
                        assert!(
                            more * higher > floor * high * 1.01
                                || higher > high + 1.0
                                || (top != was && more > floor * 1.05)
                                || (row && top != was && more >= floor),
                            "{country:?} {style:?} {size:?} row {row}: {houses:?}"
                        );
                    }
                    let [(_, floor, high), .., (_, more, higher)] = houses[..] else {
                        unreachable!()
                    };
                    assert!(more * higher > floor * high * 1.2, "{houses:?}");
                }
            }
        }
    }

    /// A pair of homes that got better is no row.
    #[test]
    fn a_few_households_keep_a_house_of_their_own() {
        let cell = Cell::new(100, 100).unwrap();
        for (slots, row) in [(1, false), (2, false), (4, false), (6, true), (7, true)] {
            let b = HomeBlueprint::pick(Country::Korea, 5, slots, [16.0, 24.0], cell);
            assert_eq!((b.row, b.level), (row, 5));
        }
    }
}
