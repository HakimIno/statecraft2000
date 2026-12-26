//! The garage of a house that stands by itself: a room of the same render at the side
//! where cars drive in, with a roof that goes with that of the house. Most stand open
//! and show the car. Where the door is shut, a car waits before it.
use super::{
    HomeBlueprint, Volume,
    kit::{HomeKit, Mat, Opening, Out, Side, WallFrame},
    style::{StyleMats, Top},
};
use crate::models::{Coat, Part};

/// Metres from the level of the house to the floor of its garage.
const FLOOR: f32 = 0.05;
/// How high the walls of a garage go that carries no terrace.
const HIGH: f32 = 2.64;
/// The height of the door.
const DOOR: f32 = 2.22;
/// Metres from its back to its front, outside.
const DEEP: f32 = 5.9;
/// Metres that it stands back from the front of the house.
const BACK: f32 = 0.55;
/// Metres that its wall reaches into that of the house.
const INTO: f32 = 0.04;

/// What lies on the walls of a garage.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Cover {
    /// A gable toward the street.
    Gable,
    Slab,
    /// A terrace for the floor above.
    Terrace,
}

impl HomeBlueprint {
    /// Whether the household has a car. One storey on a slim lot has no room for it.
    pub fn has_car(&self) -> bool {
        let least = if self.is_slim() { 2 } else { 1 };
        self.level >= self.style.car_from().max(least)
    }

    /// Two cars side by side.
    fn two_cars(&self) -> bool {
        self.level == 5 && self.size[0] >= 20
    }

    /// Metres that a garage takes beside the house. They stay free without a car, so
    /// that the house keeps its place when its people buy one.
    pub fn garage_room(&self) -> f32 {
        match self.level {
            _ if self.two_cars() => 5.5,
            1 => 3.2,
            2 | 3 => 3.4,
            _ => 3.6,
        }
    }

    /// Whether the door of the garage is shut.
    pub fn shut(&self) -> bool {
        (self.style.walls + self.style.yard).is_multiple_of(3)
    }

    fn cover(&self, top: Top, storeys: u8) -> Cover {
        let pitched = !matches!(top, Top::Flat | Top::Shed);
        match self.style.yard % 2 {
            0 if pitched => Cover::Gable,
            _ if storeys >= 2 && self.level >= 3 => Cover::Terrace,
            _ => Cover::Slab,
        }
    }

    /// Whether one can walk out of an upper room on to the garage.
    pub fn has_terrace(&self, top: Top, storeys: u8) -> bool {
        self.has_car() && self.cover(top, storeys) == Cover::Terrace
    }
}

/// Where a terrace on a garage begins and ends beside a house so deep, from the middle
/// of the house toward the street. It goes no further back than the house.
pub fn terrace(deep: f32) -> [f32; 2] {
    let front = deep * 0.5 - BACK + 0.28;
    [(front - DEEP - 0.36).max(-deep * 0.5), front]
}

/// Where cars drive into a garage.
pub struct Way {
    /// The middle of the drive, and the front of the garage.
    pub at: [f32; 2],
    pub width: f32,
}

/// Builds the garage at the east side of a house, or with `sign` below zero at the west.
/// The first upper floor of the house is at `floor`.
pub fn attach(
    k: &mut HomeKit,
    b: &HomeBlueprint,
    (top, m): (Top, &StyleMats),
    house: Volume,
    (sign, storeys, floor): (f32, u8, f32),
) -> Way {
    let w = b.garage_room();
    let ([hx, hz], [hw, hd]) = (house.at, house.size);
    let front = hz + hd * 0.5 - BACK;
    let x = hx + sign * (hw * 0.5 + w * 0.5 - INTO);
    let z = front - DEEP * 0.5;
    let wall = m.wall_lower;
    let cover = b.cover(top, storeys);
    // One steps out level on a terrace.
    let high = if cover == Cover::Terrace {
        floor - 0.18
    } else {
        HIGH
    };

    k.box_part(
        x,
        z,
        w + 0.08,
        DEEP + 0.08,
        -super::kit::DEEP,
        FLOOR,
        m.plinth,
        Some(m.plinth),
    );
    k.grounds
        .stand_on([x - w * 0.5, z - DEEP * 0.5, x + w * 0.5, front]);
    k.under_roof(match cover {
        Cover::Gable => Top::Front.eaves(high),
        _ => [high; 4],
    });
    let side = |side| WallFrame::of(x, z, w, DEEP, side);
    let (outer, inner) = if sign > 0.0 {
        (Side::Right, Side::Left)
    } else {
        (Side::Left, Side::Right)
    };
    let half = w * 0.5 - 0.10;
    k.claim(
        Out::Room,
        &side(Side::Front),
        [-half, half],
        [0.0, high],
        [-DEEP, 0.0],
    );
    let doors: &[f32] = if b.two_cars() { &[-0.25, 0.25] } else { &[0.0] };
    let wide = w / doors.len() as f32 - 0.55;
    let shut = |i: usize| b.shut() && i == 0;
    let openings: Vec<Opening> = doors
        .iter()
        .enumerate()
        .map(|(i, &aside)| {
            let u = aside * w;
            if shut(i) {
                Opening::garage(u, FLOOR, wide, DOOR, m.gate, m.eave)
            } else {
                let deep = DEEP - 0.25;
                Opening::bay(u, FLOOR, [wide, DOOR], deep, m.gate, m.eave)
            }
        })
        .collect();
    k.facade(&side(Side::Front), FLOOR, high, wall, &openings);
    k.facade(&side(Side::Back), FLOOR, high, wall, &[]);
    k.facade(&side(inner), FLOOR, high, wall, &[]);
    let vent = Opening::window(0.0, FLOOR + 1.45, 1.1, 0.55, m.frame);
    k.facade(&side(outer), FLOOR, high, wall, &[vent]);

    for (i, &aside) in doors.iter().enumerate() {
        let at = x + aside * w;
        let compact = b.level <= 2 || i > 0;
        if shut(i) {
            k.car_mark([at, front + 3.0], compact);
        } else {
            // Its nose is just inside, where one sees it from above.
            k.car_inside([at, front - 2.75], FLOOR + 0.01, compact);
        }
    }

    match cover {
        Cover::Gable => {
            // The eaves of a low house are just above it.
            let rise = if storeys == 1 {
                w * 0.19
            } else {
                (w * 0.29).clamp(0.85, 1.25)
            };
            k.claim_gable(&side(Side::Front), 0.0, w, [high, rise], [-DEEP, 0.30]);
            k.gable_roof(
                x, z, w, DEEP, high, rise, m.roof, wall, m.eave, false, 0.22, 0.30,
            );
        }
        cover => {
            let deck = if cover == Cover::Terrace {
                k.deck_wood()[0]
            } else {
                Mat::SLAB.rgb(0x77746D)
            };
            // It hangs over at the street and at the side, not into the house.
            let (x, z) = (x + sign * 0.10, z + 0.10);
            let (w, d) = (w + 0.20, DEEP + 0.36);
            k.box_part(x, z, w, d, high - 0.02, high + 0.18, m.eave, Some(deck));
            if cover == Cover::Terrace {
                let own = WallFrame::of(hx, hz, hw, hd, outer);
                let ends = terrace(hd);
                let middle = -sign * (ends[0] + ends[1]) * 0.5;
                let size = [ends[1] - ends[0], w - INTO];
                k.railing(&own, [middle, high + 0.18], size, m.frame, b.level >= 4);
            } else {
                k.belt(x, z, w - 0.02, d - 0.02, high + 0.21, 0.08, 0.0, m.eave);
                k.box_part(
                    x,
                    z,
                    w - 0.24,
                    d - 0.24,
                    high + 0.18,
                    high + 0.255,
                    m.eave,
                    Some(deck),
                );
            }
            k.far_block(
                x,
                z,
                w * 0.95,
                d * 0.95,
                high,
                high + 0.2,
                Part::Roof,
                Coat::Roof,
            );
        }
    }
    k.far_block(
        x,
        z,
        w * 0.94,
        DEEP * 0.94,
        0.0,
        high,
        Part::Wall,
        Coat::Wall,
    );
    k.garage([x, front], w - 0.5, FLOOR);
    Way {
        at: [x, front],
        width: w - 0.3,
    }
}
