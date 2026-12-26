//! The kinds of building and how each is put together. A form keeps to one main
//! wall and one second material, so every building reads as one design.
mod dwelling;
mod gear;
mod landmark;
mod roof;
mod store;

use super::{
    Blueprint,
    mason::{Cover, Mason, Piece, level},
    outline::{self, Outline, Point, centre},
    skin::Skin,
};
use crate::{
    camera::Vec3,
    models::{Country, Mark, ModelMesh},
};
use game_core::commands::Store;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Form {
    /// One clear volume on a high hall.
    Slab,
    /// A tower on a wide base of shops.
    Podium,
    /// Tiers that step back, with terraces between.
    Steps,
    /// Two wings around a corner, one of them a tower.
    Ell,
    /// Three wings around a court.
    Court,
    /// Two towers on one base, joined by a bridge.
    Twins,
    /// Glass whose corners fold as it rises, with a slanting top.
    Crystal,
    /// Blocks with open gardens on columns between them.
    Garden,
    /// Rounded, and narrower toward the top.
    Taper,
    /// Every floor turned a little from the one below.
    Twist,
    /// Boxes set on each other, each moved a little.
    Stack,
    /// Glass behind a lattice of large braces.
    Lattice,
    /// A slim house of shops with an upright sign.
    Pencil,
    /// A department store with a rounded corner.
    Mall,
    /// A long house of flats with several stairs.
    Plate,
    /// A tower of flats with four wings.
    Point,
    /// Flats behind balconies that run all around.
    Terrace,
    /// A tower that is one screen from its hall to its roof.
    Beacon,
    /// A globe that is a screen, or two of them on a mast.
    Orb,
    /// Tiers that open toward their tops, under a stepped spire.
    Pagoda,
    /// Two legs that join into one tower.
    Portal,
    /// Three towers under one long garden in the sky.
    Skydeck,
    /// Small rooms with round windows on tall shafts.
    Capsule,
    /// Upright on one side, a curve on the other.
    Sail,
    /// Round with a slim waist, in a net of tubes.
    Waist,
    /// Round, with a garden that winds up around it.
    Swirl,
    /// Flats behind balconies that swell and shrink like waves.
    Wave,
    /// Blocks of flats that slide over each other.
    Shift,
    /// Two slim houses of flats with a stair of glass between.
    Duo,
    /// Flats in terraces that step down to one side.
    Cascade,
    /// A store that fills its block, with a field of boards toward the street.
    Store,
    /// A store with a round corner and a drum on its roof.
    Drum,
    /// Two wings of a store around a hall of glass.
    Atrium,
    /// Boxes that slide over each other, with gardens between them.
    Boxes,
    /// A front of glass in a deep frame.
    Showroom,
    /// Low houses in a row over one line of shops.
    Parade,
    /// A slim house with a shop on every floor.
    Walkup,
}

impl Form {
    /// The least width and depth in metres that it needs to look right.
    pub const fn least(self) -> [u8; 2] {
        match self {
            Self::Twins => [45, 14],
            Self::Court => [30, 21],
            Self::Ell => [30, 21],
            Self::Podium | Self::Garden => [30, 14],
            Self::Steps | Self::Lattice => [17, 21],
            Self::Terrace => [17, 14],
            Self::Portal => [30, 14],
            Self::Skydeck => [45, 14],
            Self::Beacon | Self::Waist | Self::Pagoda => [17, 14],
            Self::Orb | Self::Swirl => [21, 21],
            Self::Sail | Self::Duo | Self::Cascade => [21, 14],
            Self::Wave => [17, 14],
            Self::Mall | Self::Store | Self::Drum | Self::Atrium => [30, 22],
            Self::Boxes => [22, 22],
            _ => [14, 14],
        }
    }

    /// What a store looks like that a governor chose.
    pub const fn of(store: Store) -> Self {
        match store {
            Store::Walkup => Self::Walkup,
            Store::Showroom => Self::Showroom,
            Store::Parade => Self::Parade,
            Store::Terraces => Self::Boxes,
            Store::Department => Self::Store,
            Store::Rotunda => Self::Drum,
            Store::Arcade => Self::Atrium,
            Store::Mall => Self::Mall,
        }
    }

    /// The most width in metres that still suits it.
    pub const fn most(self) -> u8 {
        match self {
            Self::Pencil | Self::Walkup => 22,
            Self::Showroom => 30,
            Self::Parade => 46,
            _ => u8::MAX,
        }
    }

    /// Whether it was made to be a store.
    const fn sells(self) -> bool {
        matches!(
            self,
            Self::Store
                | Self::Drum
                | Self::Atrium
                | Self::Boxes
                | Self::Mall
                | Self::Showroom
                | Self::Parade
                | Self::Walkup
        )
    }

    pub const fn homes(self) -> bool {
        matches!(
            self,
            Self::Plate
                | Self::Point
                | Self::Terrace
                | Self::Wave
                | Self::Shift
                | Self::Duo
                | Self::Cascade
        )
    }
}

/// What the walls are made of.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Stuff {
    Metal,
    Stone,
    Concrete,
    Brick,
    Tile,
    Render,
    /// Polished slabs with crystals in them.
    Granite,
    /// Pale slabs in layers.
    Travertine,
    /// Upright bars of glazed clay.
    Glazed,
    /// Metal in upright folds.
    Ribbed,
}

impl Stuff {
    const fn cover(self) -> Cover {
        match self {
            Self::Metal => Cover::PANEL,
            Self::Stone => Cover::STONE,
            Self::Concrete => Cover::CAST,
            Self::Brick => Cover::BRICK,
            Self::Tile => Cover::CERAMIC,
            Self::Render => Cover::PAINTED,
            Self::Granite => Cover::GRANITE,
            Self::Travertine => Cover::TRAVERTINE,
            Self::Glazed => Cover::GLAZED,
            Self::Ribbed => Cover::RIBBED,
        }
        .wall()
    }
}

const GOLD: Cover = Cover::SMOOTH.lamp(0xFFC46B);
const WHITE: Cover = Cover::SMOOTH.lamp(0xFFF1DC);
const DARK: Cover = Cover::METAL.colour(0x2A2E32);
const GREY: Cover = Cover::CAST.colour(0x7B8083);
const PALE: Cover = Cover::CAST.colour(0xB8B4AB);
const GRAVEL: Cover = Cover::GRAVEL.colour(0x96958F);
const DECK: Cover = Cover::PAVING.colour(0xA6A196);
const TURF: Cover = Cover::GRASS.colour(0x526A3D);

struct Work<'a> {
    m: Mason,
    b: &'a Blueprint,
    w: f32,
    d: f32,
    /// Walls with the main skin.
    face: Cover,
    /// Bare walls.
    wall: Cover,
    /// Fins, frames and belts.
    trim: Cover,
    seed: u32,
}

/// How many corners the mesh of a building may have.
const CORNERS: usize = 16_000;

/// The mesh of a building and where its trees stand.
pub fn build(b: &Blueprint) -> (ModelMesh, Vec<Mark>) {
    let worn = drawn(b, Mason::default());
    // The few largest give up their worn edges before anything else.
    if worn.corners() < CORNERS {
        worn.finish()
    } else {
        drawn(b, Mason::sharp()).finish()
    }
}

fn drawn(b: &Blueprint, m: Mason) -> Mason {
    let mut work = Work::new(b, m);
    match b.form {
        Form::Slab => work.slab(),
        Form::Podium => work.podium(),
        Form::Steps => work.steps(),
        Form::Ell => work.ell(),
        Form::Court => work.court(),
        Form::Twins => work.twins(),
        Form::Crystal => work.crystal(),
        Form::Garden => work.garden(),
        Form::Taper => work.taper(),
        Form::Twist => work.twist(),
        Form::Stack => work.stack(),
        Form::Lattice => work.lattice(),
        Form::Pencil => work.pencil(),
        Form::Mall => work.mall(),
        Form::Plate => work.plate(),
        Form::Point => work.point(),
        Form::Terrace => work.terrace(),
        Form::Beacon => work.beacon(),
        Form::Orb => work.orb(),
        Form::Pagoda => work.pagoda(),
        Form::Portal => work.portal(),
        Form::Skydeck => work.skydeck(),
        Form::Capsule => work.capsule(),
        Form::Sail => work.sail(),
        Form::Waist => work.waist(),
        Form::Swirl => work.swirl(),
        Form::Wave => work.wave(),
        Form::Shift => work.shift(),
        Form::Duo => work.duo(),
        Form::Cascade => work.cascade(),
        Form::Store => work.store(),
        Form::Drum => work.drum(),
        Form::Atrium => work.atrium(),
        Form::Boxes => work.boxes(),
        Form::Showroom => work.showroom(),
        Form::Parade => work.parade(),
        Form::Walkup => work.walkup(),
    }
    work.m
}

impl<'a> Work<'a> {
    fn new(b: &'a Blueprint, m: Mason) -> Self {
        let [w, d] = b.size.map(f32::from);
        let wall = b.stuff.cover();
        let trim = match b.stuff {
            Stuff::Metal | Stuff::Ribbed | Stuff::Glazed => Cover::METAL.accent(),
            _ => Cover::CAST.accent(),
        };
        Self {
            m,
            b,
            w,
            d,
            face: wall.skin(b.skin),
            wall,
            trim,
            seed: b.seed(),
        }
    }
}

impl Work<'_> {
    /// A stable choice between `0` and `n - 1`.
    fn pick(&self, salt: u32, n: u32) -> u32 {
        let h = self.seed.wrapping_add(salt.wrapping_mul(0x9e37_79b9));
        let h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
        (h ^ h >> 13) % n
    }

    fn floors(&self) -> f32 {
        f32::from(self.b.floors)
    }

    /// Metres from floor to floor.
    fn storey(&self) -> f32 {
        self.b.skin.storey()
    }

    fn green(&self) -> bool {
        self.b.country == Country::Singapore || self.pick(90, 4) == 0
    }

    /// Several floors behind the main skin, with real 3D architectural relief
    /// (exo-frames, pilasters, floor ledges and cornices) so walls cast crisp shadows.
    fn body(&mut self, o: &[Point], y: f32, floors: f32) -> f32 {
        let floors = floors.round().max(1.0);
        let top = y + floors * self.storey();
        self.m.volume(o, y, top);
        self.m.wall(o, y, top, self.face);
        match self.b.skin {
            Skin::Fins => self.m.fins(o, [y, top], 3.0, 0.5, self.trim),
            Skin::Ribbon => {
                for k in 0..floors as u32 {
                    let at = y + k as f32 * self.storey();
                    self.m.belt(o, 0.32, at - 0.32, at + 0.95, self.wall);
                }
            }
            Skin::Frame => {
                // Deep 3D structural exo-grid: proud vertical piers + horizontal beams.
                let clear = !matches!(self.b.form, Form::Garden | Form::Pencil | Form::Lattice);
                if clear && self.m.corners() < 11_000 {
                    self.m.fins(o, [y, top], 6.0, 0.38, self.trim);
                    let steps = (floors / 2.0).floor() as u32;
                    for k in 1..=steps {
                        let at = y + (2 * k) as f32 * self.storey();
                        if at < top - 0.5 && self.m.corners() < 12_000 {
                            self.m.belt(o, 0.32, at - 0.18, at + 0.16, self.trim);
                        }
                    }
                }
                self.m.belt(o, 0.34, top - 0.45, top, self.trim);
            }
            Skin::Curtain => {
                let clear = !matches!(self.b.form, Form::Garden | Form::Pencil | Form::Lattice);
                if clear && self.pick(88, 2) == 0 && self.m.corners() < 10_500 {
                    self.m.fins(o, [y, top], 6.0, 0.20, self.trim);
                }
            }
            Skin::Stone | Skin::Loft | Skin::Arch => {
                let clear = !matches!(self.b.form, Form::Garden | Form::Pencil);
                if clear && floors >= 6.0 && self.m.corners() < 11_500 {
                    let mid = y + (floors * 0.5).floor() * self.storey();
                    self.m.belt(o, 0.22, mid - 0.16, mid + 0.14, self.trim);
                }
                self.m.belt(o, 0.34, top - 0.48, top, self.trim);
            }
            Skin::Slots | Skin::Stagger => {
                let clear = !matches!(self.b.form, Form::Garden | Form::Pencil);
                if clear && floors >= 6.0 && self.m.corners() < 11_000 {
                    for k in (3..floors as u32).step_by(3) {
                        let at = y + k as f32 * self.storey();
                        if at < top - 0.8 && self.m.corners() < 12_000 {
                            self.m.belt(o, 0.18, at - 0.12, at + 0.10, PALE);
                        }
                    }
                }
                self.m.belt(o, 0.28, top - 0.45, top, self.wall);
            }
            Skin::Homes => {
                let clear = !matches!(self.b.form, Form::Garden | Form::Pencil);
                if clear && floors >= 6.0 && self.m.corners() < 10_500 {
                    for k in (3..floors as u32).step_by(3) {
                        let at = y + k as f32 * self.storey();
                        if at < top - 0.8 && self.m.corners() < 11_800 {
                            self.m.belt(o, 0.16, at - 0.10, at + 0.10, PALE);
                        }
                    }
                }
            }
            _ => {}
        }
        top
    }

    /// A grounded architectural stone/concrete base plinth anchoring walls to sidewalks.
    fn plinth(&mut self, o: &[Point], high: f32) {
        let base = Cover::ASHLAR.colour(0x5B5E61).open(205);
        self.m.belt(o, 0.07, 0.0, high, base);
    }

    /// The high glass hall that a tower stands on, behind columns if there is
    /// room. Returns its height.
    fn hall(&mut self, o: &[Point], y: f32) -> f32 {
        let glass = self.trim.skin(Skin::Lobby).open(150);
        let top = y + 7.0;
        if outline::area(o) < 300.0 {
            self.m.wall(o, y, top, glass.open(255));
            self.m.belt(o, 0.5, top - 0.7, top, self.trim);
            return top;
        }
        let inner = outline::grown(o, -2.4);
        self.m.wall(&inner, y, top, glass);
        if y == 0.0 {
            self.plinth(&inner, 0.22);
        }
        self.m.sheet(o, top, false, PALE.open(130));
        let under = outline::grown(o, -1.0);
        let whole: f32 = perimeter(&under);
        let count = (whole / 8.0).round();
        for k in 0..count as u32 {
            let (at, _) = Mason::spot(&under, k as f32 * whole / count);
            self.m.column(at, y, top, 0.95, self.wall.open(190));
        }
        // A thin line of light where the tower begins.
        self.m.belt(o, 0.12, top, top + 0.16, WHITE);
        top
    }

    /// Floors of shops with lines of light, and a video wall around a corner.
    /// Returns the height of the terrace.
    fn base(&mut self, o: &[Point], floors: u32, show: bool) -> f32 {
        let shops = self.wall.skin(Skin::Shops);
        self.m.volume(o, 0.0, 5.0 * floors as f32);
        self.m.wall(o, 0.0, 5.0, shops);
        self.plinth(o, 0.22);
        self.m.belt(o, 0.62, 4.87, 5.05, self.trim);
        self.m.belt(o, 0.67, 4.91, 4.99, GOLD);
        self.shopfront(o, 5.0);
        if self.b.country != Country::Singapore {
            self.blades(o, 5.35, 1.02, [0.95, 2.85]);
        }
        let mut y = 5.0;
        let band = self.pick(40, 3);
        for k in 0..floors.saturating_sub(1) {
            let top = y + 5.0;
            // In Korea every floor of a shopping street has boards of its own.
            if self.b.country == Country::Korea && band > 0 && !show {
                self.m.wall(o, y, top, shops);
                self.m.belt(o, 0.3, top - 0.13, top, self.wall);
                y = top;
                continue;
            }
            match band {
                // Ribbons of metal, each a little farther out.
                0 => {
                    self.m.wall(o, y, top, self.trim.skin(Skin::Curtain));
                    let out = 0.45 + 0.35 * (k % 2) as f32;
                    self.m.belt(o, out, top - 1.7, top, self.wall);
                    self.m.belt(o, out + 0.05, top - 1.62, top - 1.5, GOLD);
                }
                1 => {
                    self.m.wall(o, y, top, self.trim.skin(Skin::Fins));
                    self.m.fins(o, [y, top], 1.5, 0.45, self.wall);
                    self.m.belt(o, 0.55, top - 0.35, top, self.wall);
                }
                _ => {
                    self.m.wall(o, y, top, self.wall.skin(Skin::Stone));
                    self.m.belt(o, 0.3, top - 0.5, top, self.wall);
                    self.m.belt(o, 0.34, top - 0.62, top - 0.44, GOLD);
                }
            }
            y = top;
        }
        if show && self.b.lively && y > 9.0 {
            // One screen in a frame, at the right end of the front. It covers the ribbons
            // behind it.
            let ([from, to], _) = front(o);
            let wide = ((y - 7.0).min(9.0) * 16.0 / 9.0).min((to - from) * 0.6);
            let end = to - 1.0;
            let top = y - 0.9;
            let y = [top - wide * 9.0 / 16.0, top];
            self.m
                .show(o, [end - wide, end], y, 1.05, Piece::Wide(4), true);
        }
        y
    }

    /// The terrace on a base, around what stands on it.
    fn terrace_on(&mut self, o: &[Point], y: f32, above: &[Outline]) {
        let floor = if self.green() { TURF } else { DECK };
        self.m.roof(o, y, 1.1, floor, self.trim);
        self.m.garden(o, y + 0.05, self.seed ^ 7, above);
    }

    fn slab(&mut self) {
        let radius = [0.0, 0.0, 2.6, 5.0][self.pick(1, 4) as usize];
        let deep = self.d.min(self.w.max(20.0) * 0.95);
        let o = outline::round(self.w - 1.4, deep - 1.4, radius);
        let y = self.hall(&o, 0.0);
        let floors = self.floors();
        let top = if floors > 14.0 {
            // A dark floor of machines breaks a tall shaft in two.
            let y = self.body(&o, y, (floors * 0.55).round());
            let small = outline::grown(&o, -0.5);
            self.m
                .wall(&small, y, y + 4.0, DARK.accent().skin(Skin::Louvre));
            self.m.sheet(&small, y + 4.0, false, DARK);
            self.m.sheet(&o, y, true, GREY);
            self.body(&o, y + 4.0, (floors * 0.45).round())
        } else {
            self.body(&o, y, floors)
        };
        // A tall video wall under the roof, on glass and frames only.
        let glass = matches!(self.b.skin, Skin::Curtain | Skin::Fins | Skin::Frame);
        if self.b.lively && glass && floors >= 8.0 && self.pick(50, 3) < 2 {
            let ([from, to], _) = front(&o);
            let wide = ((to - from) * 0.66).min(12.0);
            let middle = (from + to) * 0.5;
            let reach = [middle - wide * 0.5, middle + wide * 0.5];
            let high = top - 1.6;
            self.m
                .screen(&o, reach, [high - wide * 16.0 / 9.0, high], 0.7);
        }
        self.crown(&o, top);
    }

    fn podium(&mut self) {
        let floors = self.floors();
        let base = 3 + self.pick(2, 2);
        let radius = [2.0, 5.0, 7.0][self.pick(3, 3) as usize];
        let o = outline::round(self.w - 2.2, self.d - 2.2, radius);
        let y = self.base(&o, base, true);
        // The tower stands back from the street and to one side.
        let (w, d) = (
            (self.w * 0.66).clamp(13.0, 27.0),
            (self.d * 0.74).clamp(12.0, 24.0),
        );
        let aside = (self.w - w - 5.0).max(0.0) * 0.5;
        let aside = if self.pick(4, 2) == 0 { -aside } else { aside };
        let soft = [[0.3; 4], [5.0, 0.3, 5.0, 0.3], [4.0; 4]][self.pick(5, 3) as usize];
        let tower = outline::soft(w, d, soft, 5);
        let tower = outline::moved(&tower, aside, -(self.d - d - 4.0).max(0.0) * 0.5);
        self.terrace_on(&o, y, std::slice::from_ref(&tower));
        self.m.wall(
            &outline::grown(&tower, -0.8),
            y,
            y + 4.0,
            self.trim.skin(Skin::Lobby),
        );
        self.m.sheet(&tower, y + 4.0, false, PALE.open(140));
        let top = self.body(&tower, y + 4.0, (floors - base as f32).max(4.0));
        self.crown(&tower, top);
    }

    fn steps(&mut self) {
        let floors = self.floors();
        let (w, d) = (self.w - 1.4, self.d - 1.4);
        let left = self.pick(6, 2) == 0;
        let mut o = outline::rect(w, d);
        let mut y = self.hall(&o, 0.0);
        let shares = [[0.34, 0.36, 0.30], [0.5, 0.28, 0.22], [0.22, 0.33, 0.45]];
        let shares = shares[self.pick(7, 3) as usize];
        let (mut wide, mut deep) = (w, d);
        for (k, share) in shares.into_iter().enumerate() {
            y = self.body(&o, y, (floors * share).max(2.0));
            if k == 2 {
                break;
            }
            let (old_w, old_d) = (wide, deep);
            wide = (wide * 0.80).max(11.0);
            deep = (deep * if k == 0 { 0.80 } else { 0.88 }).max(11.0);
            let [cx, cz] = centre(&o);
            // Behind the rail of the terrace, also where the two walls align.
            let x = ((old_w - wide) * 0.5 - 0.4) * if left { 1.0 } else { -1.0 };
            let z = cz - (old_d - deep) * 0.5 + 0.4;
            let next = outline::moved(&outline::rect(wide, deep), cx + x, z);
            self.terrace_on(&o, y, std::slice::from_ref(&next));
            o = next;
        }
        self.crown(&o, y);
    }

    fn ell(&mut self) {
        let (w, d, floors) = (self.w - 1.4, self.d - 1.4, self.floors());
        let right = self.pick(8, 2) == 0;
        let wing = (w * 0.46).clamp(11.0, 19.0);
        let deep = (d * 0.52).clamp(11.0, 18.0);
        let o = outline::ell(w, d, wing, deep, right);
        let y = self.base(&o, 2, false);
        let low = self.body(&o, y, (floors * 0.42).max(2.0));
        let side = if right { 1.0 } else { -1.0 };
        let tower = outline::rect(wing - 1.24, d - 2.24);
        let tower = outline::moved(&tower, side * ((w - wing) * 0.5), 0.0);
        self.terrace_on(&o, low, std::slice::from_ref(&tower));
        let top = self.body(&tower, low, floors * 0.58);
        self.crown(&tower, top);
    }

    fn court(&mut self) {
        let (w, d, floors) = (self.w - 1.4, self.d - 1.4, self.floors().min(14.0));
        let wing = (w * 0.28).clamp(7.5, 13.0);
        let deep = (d * 0.42).clamp(8.0, 13.0);
        let o = outline::horseshoe(w, d, wing, deep);
        let y = self.base(&o, 2, w > 34.0);
        let top = self.body(&o, y, floors - 2.0);
        // One wing carries a pavilion.
        let hut = outline::moved(&outline::rect(wing * 0.62, d * 0.4), (w - wing) * 0.5, 0.0);
        self.terrace_on(&o, top, std::slice::from_ref(&hut));
        self.m
            .wall(&hut, top, top + 3.6, self.trim.skin(Skin::Louvre));
        self.m.sheet(&hut, top + 3.6, true, GRAVEL);
        let yard = [0.0, 0.1, -d * 0.5 + (d - deep) * 0.5];
        for k in [-1.0, 1.0] {
            let at = [(w * 0.5 - wing) * 0.45 * k, 0.1, yard[2]];
            self.m.hedge(at, [1.6, 0.3, 1.6], 0.0, 0);
            self.m.tree(at, 6.0, 2.2);
        }
    }

    fn twins(&mut self) {
        let floors = self.floors();
        let o = outline::round(self.w - 2.0, self.d - 2.0, 4.0);
        let base = 3;
        let y = self.base(&o, base, true);
        let w = (self.w * 0.34).clamp(12.0, 17.0);
        let d = (self.d * 0.76).clamp(12.0, 20.0);
        let soft = [[0.3; 4], [3.5, 0.3, 3.5, 0.3]][self.pick(9, 2) as usize];
        let gap = (self.w - 2.0 * w) * 0.5 - 1.5;
        let first = self.pick(10, 2) as f32;
        let floors = (floors - base as f32).max(6.0);
        let towers = [0, 1].map(|k| {
            let turned = [soft, [soft[1], soft[0], soft[3], soft[2]]][k];
            let side = [-1.0, 1.0][k] * (gap * 0.5 + w * 0.5);
            outline::moved(&outline::soft(w, d, turned, 5), side, -1.0)
        });
        self.terrace_on(&o, y, &towers);
        let mut bridge = f32::INFINITY;
        for (k, tower) in towers.iter().enumerate() {
            let share = if k as f32 == first { 1.0 } else { 0.78 };
            let top = self.body(tower, y, floors * share);
            bridge = bridge.min(top);
            self.crown(tower, top);
        }
        // The bridge hangs at two thirds of the lower tower.
        let at = y + ((bridge - y) * 0.66 / self.storey()).round() * self.storey();
        let link = outline::moved(&outline::rect(gap + 1.0, 6.5), 0.0, -1.0);
        self.m
            .wall(&link, at, at + 6.0, self.trim.skin(Skin::Curtain));
        self.m.sheet(&link, at, false, PALE);
        self.m.roof(&link, at + 6.0, 0.9, DECK, self.trim);
        self.m.belt(&link, 0.2, at - 0.1, at + 0.1, GOLD);
    }

    fn crystal(&mut self) {
        let (w, d) = (self.w - 1.6, self.d - 1.6);
        let d = d.min(w * 1.1);
        let high = self.floors() * self.storey();
        let cut = w.min(d) * 0.34;
        let a = [cut, 0.4, cut, 0.4];
        let b = [0.4, cut, 0.4, cut];
        let (low, high_cut) = if self.pick(11, 2) == 0 {
            (a, b)
        } else {
            (b, a)
        };
        let foot = outline::soft(w, d, low, 1);
        let y = self.hall(&foot, 0.0);
        let top = outline::scaled(&outline::soft(w, d, high_cut, 1), 0.86, 0.86);
        // The slant rises toward the back, away from the street.
        let slant = w.min(d) * 0.5;
        let lean = if self.pick(12, 2) == 0 { 0.5 } else { -0.5 };
        let ring: Vec<Vec3> = top
            .iter()
            .map(|&[x, z]| [x, y + high - slant * (0.5 + z / d + lean * x / w), z])
            .collect();
        self.m.loft(&foot, &level(&foot, y), &ring, self.face);
        self.m.volume(
            &outline::scaled(&foot, 0.92, 0.92),
            0.0,
            y + high - slant * 0.5,
        );
        self.m.lid(&top, &ring, true, self.trim.skin(Skin::Curtain));
        // Thin edges catch the light along the folds.
        for i in 0..foot.len() {
            let [x, z] = foot[i];
            let long = x.hypot(z);
            let out = [x / long, 0.0, z / long];
            let from = [x, y, z];
            self.m.beam(from, ring[i], 0.22, out, self.trim);
            self.m.beam(
                ring[i],
                ring[(i + 1) % ring.len()],
                0.25,
                [0.0, 1.0, 0.0],
                self.trim,
            );
        }
    }

    fn garden(&mut self) {
        let floors = self.floors();
        let (w, d) = (self.w - 2.4, self.d - 2.4);
        let o = outline::round(w, d, 3.0);
        let mut y = self.base(&o, 2, false);
        self.terrace_on(&o, y, &[outline::rect(w * 0.4, d * 0.4)]);
        let parts = if floors > 16.0 { 3 } else { 2 };
        // Its base and its open floors count as storeys as well.
        let left = floors - 2.5 - 2.1 * parts as f32;
        let each = (left / parts as f32).round().max(3.0);
        let mut plan = o;
        for k in 0..parts {
            // An open floor of trees under every part.
            let side = if (k + self.pick(13, 2)).is_multiple_of(2) {
                1.0
            } else {
                -1.0
            };
            let wide = w * [0.84, 0.72, 0.62][k as usize];
            let deep = d * [0.80, 0.80, 0.74][k as usize];
            let next = outline::round(wide, deep, 1.6);
            let next = outline::moved(&next, side * (w - wide) * 0.36, -(d - deep) * 0.3);
            let open = 7.5;
            let whole = perimeter(&next);
            let count = (whole / 9.0).round();
            let inner = outline::grown(&next, -1.0);
            for c in 0..count as u32 {
                let (at, _) = Mason::spot(&inner, (c as f32 + 0.3) * perimeter(&inner) / count);
                self.m.column(at, y, y + open, 0.9, PALE);
            }
            let core = outline::scaled(&outline::rect(wide, deep), 0.36, 0.42);
            let [cx, cz] = centre(&next);
            let core = outline::moved(&core, cx, cz);
            self.m.wall(&core, y, y + open, self.wall.open(150));
            if k > 0 {
                self.m.sheet(&plan, y + 0.06, true, TURF);
                self.m
                    .garden(&plan, y + 0.06, self.seed ^ k, std::slice::from_ref(&core));
            }
            // Beds hang over the edge of the floor above.
            self.m.sheet(&next, y + open, false, PALE.open(150));
            self.m.belt(&next, 0.7, y + open, y + open + 0.8, self.wall);
            let edge = outline::grown(&next, 0.45);
            for c in 0..(whole / 3.4) as u32 {
                if self.pick(200 + c + 40 * k, 4) == 0 {
                    continue;
                }
                let (at, out) = Mason::spot(&edge, c as f32 * 3.4 + 1.77);
                let turn = out[0].atan2(out[1]);
                let place = [at[0], y + open + 0.35, at[1]];
                let other = (c % 3) as f32 * 0.022;
                let half = [1.58 + other, 0.42 - other, 0.41 - other];
                self.m.hedge(place, half, turn, c);
            }
            y = self.body(&next, y + open + 0.8, each);
            plan = next;
        }
        self.m.roof(&plan, y, 1.2, TURF, self.trim);
        self.m.garden(&plan, y + 0.05, self.seed ^ 31, &[]);
        self.machines(&outline::grown(&plan, -3.0), y);
    }

    fn twist(&mut self) {
        // It turns inside a circle that touches the edge of the site.
        let circle = self.w.min(self.d) * 0.5 - 0.6;
        let soft = circle * 0.22;
        let side = 2.0 * ((circle - soft) * std::f32::consts::FRAC_1_SQRT_2 + soft);
        let plan = outline::round(side, side, soft);
        let y = self.hall(&plan, 0.0);
        let floors = u32::from(self.b.floors);
        let whole = [1.05, 1.6][self.pick(60, 2) as usize];
        let whole = if self.pick(61, 2) == 0 { whole } else { -whole };
        // Slow at the foot and under the roof, and slimmer toward the top.
        let ring = |k: u32| {
            let t = k as f32 / floors as f32;
            let size = 1.0 - 0.16 * t * t;
            let now = outline::scaled(&plan, size, size);
            outline::turned(&now, whole * t * t * (3.0 - 2.0 * t))
        };
        let storey = self.storey();
        let at = |k: u32| y + k as f32 * storey;
        let top = at(floors);
        self.m.volume(&outline::scaled(&plan, 0.88, 0.88), 0.0, top);
        // Two of its edges carry a line of light all the way up.
        let corner = |o: &[Point], y: f32, i: usize| {
            let [x, z] = o[i];
            [x * 1.012, y, z * 1.012]
        };
        let edges = [plan.len() / 8, plan.len() / 8 + plan.len() / 2];
        let mut last = ring(0);
        for k in 1..=floors {
            let now = ring(k);
            let (low, high) = (level(&last, at(k - 1)), level(&now, at(k)));
            self.m.loft(&plan, &low, &high, self.face);
            for i in edges {
                let [x, _, z] = low[i];
                let long = x.hypot(z);
                let (a, b) = (corner(&last, at(k - 1), i), corner(&now, at(k), i));
                self.m.beam(a, b, 0.3, [x / long, 0.0, z / long], GOLD);
            }
            last = now;
        }
        self.crown(&last, top);
    }

    fn taper(&mut self) {
        let (w, d) = (self.w - 1.6, self.d - 1.6);
        let d = d.min(w * 1.15);
        let high = self.floors() * self.storey();
        let round = 3.0 + self.pick(14, 3) as f32 * 1.6;
        let plan = outline::round(w, d, round.min(w.min(d) * 0.45));
        let y = self.hall(&plan, 0.0);
        // Fuller in the middle, or slim from the start.
        let full = self.pick(15, 2) == 0;
        let size = |t: f32| match full {
            true => 0.88 + 0.12 * (t * std::f32::consts::PI * 0.9 + 0.35).sin(),
            false => 1.0 - 0.30 * t * t,
        };
        self.m
            .volume(&outline::scaled(&plan, 0.9, 0.9), 0.0, y + high);
        let steps = 10;
        let mut last = level(&outline::scaled(&plan, size(0.0), size(0.0)), y);
        if full {
            let lip = outline::scaled(&plan, size(0.0), size(0.0));
            self.m.belt(&lip, 0.6, y + 0.24, y + 0.7, self.trim);
        }
        for k in 1..=steps {
            let t = k as f32 / steps as f32;
            let floors = (self.floors() / steps as f32 * k as f32).round();
            if y + floors * self.storey() < last[0][1] + 0.1 {
                continue;
            }
            let now = outline::scaled(&plan, size(t), size(t));
            let ring = level(&now, y + floors * self.storey());
            self.m.loft(&plan, &last, &ring, self.face);
            last = ring;
        }
        // Upright ribs follow the curve.
        let count = plan.len();
        for i in (0..count).step_by(3) {
            let [x, z] = plan[i];
            let long = x.hypot(z);
            let out = [x / long, 0.0, z / long];
            let at = |k: usize| {
                let t = k as f32 / 5.0;
                [x * size(t), y + high * t, z * size(t)]
            };
            for k in 0..5 {
                self.m.beam(at(k), at(k + 1), 0.4, out, self.trim);
            }
        }
        let top = outline::scaled(&plan, size(1.0), size(1.0));
        self.crown(&top, y + high);
    }

    fn stack(&mut self) {
        let floors = self.floors();
        let (w, d) = (self.w - 5.0, self.d - 4.0);
        let d = d.min(w * 1.3).max(10.0);
        let foot = outline::rect(w - 1.5, d - 1.5);
        // The first box floats on a line of light.
        let mut y = self.hall(&foot, 0.0) + 0.26;
        self.m
            .wall(&outline::grown(&foot, -0.3), y - 0.26, y, WHITE);
        let parts = if floors > 18.0 { 4 } else { 3 };
        let mut top = foot;
        for k in 0..parts {
            let far = 1.0 + self.pick(50, 2) as f32;
            let to = |salt: u32, room: f32| (self.pick(salt + k, 3) as f32 - 1.0) * room;
            let o = outline::moved(&outline::rect(w, d), to(60, far), to(70, 1.2));
            self.m.sheet(&o, y, false, PALE.open(150));
            y = self.body(&o, y, floors / parts as f32);
            self.m
                .sheet(&o, y, true, if self.green() { TURF } else { GRAVEL });
            top = o;
            if k + 1 < parts {
                // A dark gap makes the next box float.
                let core = outline::grown(&top, -2.2);
                self.m.wall(
                    &core,
                    y,
                    y + 2.6,
                    DARK.accent().skin(Skin::Louvre).open(140),
                );
                y += 2.6;
            }
        }
        self.crown(&top, y);
    }

    fn lattice(&mut self) {
        let (w, d) = (self.w - 2.4, self.d - 2.4);
        let d = d.min(w * 1.1);
        let o = outline::round(w, d, 1.2);
        let y = self.hall(&o, 0.0);
        let top = self.body(&o, y, self.floors());
        let corners = outline::rect(w + 0.3, d + 0.3);
        let turns = ((top - y) / (w.max(d) * 0.72)).round().max(2.0);
        let rise = (top - y) / turns;
        for i in 0..4 {
            let (a, b) = (corners[i], corners[(i + 1) % 4]);
            let [x, z] = outline::outward(&corners, i);
            let out = [x, 0.0, z];
            let middle = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
            for k in 0..turns as u32 {
                let (p, q) = (y + k as f32 * rise, y + (k as f32 + 1.0) * rise);
                let (p, q) = if k % 2 == 0 { (p, q) } else { (q, p) };
                for (e, end) in [a, b].into_iter().enumerate() {
                    let (from, to) = ([middle[0], p, middle[1]], [end[0], q, end[1]]);
                    // No two that meet are as thick as each other.
                    let wide = 0.72 + 0.02 * (2 * (k % 2) + e as u32) as f32;
                    self.m.beam(from, to, wide, out, self.wall);
                }
                let line = y + (k as f32 + 1.0) * rise;
                let (from, to) = ([a[0], line, a[1]], [b[0], line, b[1]]);
                self.m.beam(from, to, 0.55, out, self.wall);
            }
        }
        self.crown(&o, top);
    }

    fn pencil(&mut self) {
        let (w, d) = (self.w - 1.0, self.d - 1.0);
        let o = outline::rect(w, d);
        self.m.wall(&o, 0.0, 4.6, self.wall.skin(Skin::Shops));
        self.m.belt(&o, 0.6, 4.3, 4.7, self.trim);
        let floors = self.floors().min(14.0);
        let top = self.body(&o, 4.6, floors);
        // Signs for every floor stand out of one corner.
        let side = if self.pick(16, 2) == 0 { 1.0 } else { -1.0 };
        let x = side * (w * 0.5 - 0.9);
        let z = d * 0.5 + 0.80;
        let end = (top - 1.5).min(4.6 + 9.0 * self.storey());
        let mut at = 6.2;
        while at + 2.9 < end {
            let word = self.pick(210, 40) + at as u32 / 3;
            self.m
                .blade([x, at, z - 0.45], [0.0, 1.0], [0.97, 2.85], word);
            at += 3.0;
        }
        self.shopfront(&o, 4.6);
        if self.b.lively && w > 13.0 {
            // A printed board over the roof, held up from behind.
            let foot = top + 1.8;
            let board = outline::moved(&outline::rect(w * 0.8, 0.6), 0.0, d * 0.5 - 1.6);
            self.m.wall(&board, foot, foot + w * 0.45, DARK);
            let y = [foot + 0.35, foot + 0.35 + (w * 0.8 - 0.2) * 9.0 / 16.0];
            let reach = [0.1, w * 0.8 - 0.1];
            self.m.show(&board, reach, y, 0.3, Piece::Wide(5), false);
            for k in [-0.3, 0.0, 0.3] {
                let at = [k * w, d * 0.5 - 2.6];
                self.m.column(at, top, foot + w * 0.35, 0.25, GREY);
            }
        }
        self.m.roof(&o, top, 1.2, GRAVEL, self.wall);
        self.machines(
            &outline::moved(&outline::rect(w * 0.7, d * 0.5), 0.0, -d * 0.16),
            top,
        );
    }

    /// Balconies on one side of an outline, one for every flat, floor by floor.
    fn balconies(&mut self, a: Point, b: Point, y: f32, floors: u32, deep: f32) {
        let country = self.b.country;
        let (rail, framed) = match (country, self.pick(33, 4)) {
            (Country::Singapore, 0 | 1) => (Cover::SLAT.colour(0x7A5A40), false),
            (Country::Singapore, 2) => (Cover::SLAT.colour(0x466163), false),
            (Country::Japan, 0 | 1) => (PALE, true),
            (Country::Japan, 2) => (Cover::SLAT.colour(0x6D5645), false),
            (_, 0) => (Cover::SLAT.colour(0x4A6365), false),
            (_, 1) => (Cover::SLAT.colour(0x7B5D45), false),
            (_, 2) => (self.trim, false),
            _ => (PALE, true),
        };
        let own = (a[0] * 7.0 + a[1] * 13.0).round() as i32 as u32;
        let long = outline::length(a, b);
        let out = outline::outward(&[a, b], 0);
        let glass = self.trim.skin(Skin::Doors);
        // Whole columns of them are closed in Korea, and one here and there in China.
        let column = country == Country::Korea && self.pick(own ^ 0x51, 5) > 1;
        let green_rate = match country {
            Country::Singapore => 55,
            Country::China => 30,
            Country::Japan => 22,
            Country::Korea => 18,
        };
        let detailed_balcony = self.b.floors <= 18 && self.w < 36.0;
        for k in 0..floors {
            let y = y + k as f32 * 3.0;
            let luck = self.pick(own.wrapping_mul(31) ^ ((k + 1) * 977), 100);
            if column || country == Country::China && luck < 30 {
                self.m
                    .oriel([a, b], y, deep, k + 1 == floors, [PALE, glass]);
                continue;
            }
            let full = detailed_balcony && self.m.corners() < 11_000;
            self.m.balcony([a, b], y, deep, [PALE, rail], framed, full);
            // Balcony planter boxes with lush shrubs soften concrete edges.
            let flora_luck = self.pick(own.wrapping_mul(53) ^ ((k + 7) * 419), 100);
            let planter_cap = if detailed_balcony { 10_000 } else { 5_500 };
            if flora_luck < green_rate && long > 2.2 && self.m.corners() < planter_cap {
                let t = 0.25 + 0.5 * (flora_luck % 5) as f32 / 4.0;
                self.m.balcony_planter(a, b, y, deep, t, own ^ k);
            }
            // Bedding airs over the rail.
            let airs = match country {
                Country::Japan => 22,
                Country::China => 42,
                _ => 12,
            };
            if luck < airs && self.m.corners() < 12_800 {
                let t = 0.24 + 0.5 * (luck % 7) as f32 / 7.0;
                let wide = (long * 0.4).clamp(0.7, 1.3);
                let place = |c: usize| a[c] + (b[c] - a[c]) * t + out[c] * (deep + 0.035);
                let tone = [0xD5D0C6, 0xB4C0CA, 0xC7ABA1, 0xD0C3A2][(luck / 7 % 4) as usize];
                let at = [place(0), y + 0.34, place(1)];
                self.m
                    .cloth(at, out, [wide, 0.72], Cover::SMOOTH.colour(tone));
            }
        }
    }

    /// Air conditioners between the windows of flats, floor above floor, on the walls
    /// that `bare` picks.
    fn coolers(&mut self, o: &[Point], y: f32, floors: u32, bare: impl Fn(Point, Point) -> bool) {
        // How many of ten columns and of ten flats have one.
        let [columns, flats] = match self.b.country {
            Country::China => [9, 8],
            Country::Korea => [4, 7],
            Country::Singapore => [6, 8],
            Country::Japan => [3, 9],
        };
        if self.b.skin != Skin::Homes {
            return;
        }
        let bay = Skin::Homes.layout().bay;
        for i in 0..o.len() {
            let (a, b) = (o[i], o[(i + 1) % o.len()]);
            let long = outline::length(a, b);
            if long < 2.0 * bay || !bare(a, b) {
                continue;
            }
            let out = outline::outward(o, i);
            let bays = (long / bay).round() as u32;
            for j in 1..bays {
                let own = i as u32 * 64 + j;
                if self.pick(own ^ 0x2300, 10) >= columns {
                    continue;
                }
                let t = j as f32 / bays as f32;
                let [x, z] = [0, 1].map(|c| a[c] + (b[c] - a[c]) * t);
                for k in 0..floors {
                    let some = self.pick(own * 101 + k * 7, 10) < flats;
                    if some && self.m.corners() < 13_200 {
                        let at = [x, y + k as f32 * 3.0 + 0.42, z];
                        self.m.cooler(at, out, Cover::METAL.colour(0xBFC0B9));
                    }
                }
            }
        }
    }

    /// What shops hang over their windows: canvas in the colours of the country, and
    /// here and there a flat canopy. `high` is how high their floor is.
    fn shopfront(&mut self, o: &[Point], high: f32) {
        let tones: &[[u32; 2]] = match self.b.country {
            Country::China => &[
                [0x9E2A22, 0x9E2A22],
                [0x2C5A45, 0x2C5A45],
                [0xA8792F, 0xA8792F],
                [0x274A78, 0xE6E2D8],
            ],
            Country::Japan => &[
                [0x23405F, 0x23405F],
                [0x6E3A2B, 0x6E3A2B],
                [0x3E5B45, 0xE8E3D6],
                [0xB7382C, 0xEDE8DC],
                [0xD8CFBB, 0xD8CFBB],
            ],
            Country::Korea => &[
                [0x2F6B52, 0x2F6B52],
                [0x2E5FA0, 0xE9E7E0],
                [0xC7452F, 0xC7452F],
                [0x54585C, 0x54585C],
            ],
            Country::Singapore => &[
                [0x1F7A6D, 0xEFECE2],
                [0xC2552E, 0xC2552E],
                [0x3F6F4A, 0x3F6F4A],
                [0xD9A23B, 0xEFECE2],
            ],
        };
        let bay = Skin::Shops.layout().bay;
        // Just above the glass and below the boards.
        let y = high * 0.782;
        for i in 0..o.len() {
            let (a, b) = (o[i], o[(i + 1) % o.len()]);
            let (long, out) = (outline::length(a, b), outline::outward(o, i));
            if long < 3.4 || out[1] < -0.5 {
                continue;
            }
            let bays = (long / bay).round().max(1.0) as u32;
            for k in 0..bays {
                let own = i as u32 * 32 + k;
                let [s, t] = [0.05, 0.95].map(|t| (k as f32 + t) / bays as f32);
                let at = |t: f32| [0, 1].map(|c| a[c] + (b[c] - a[c]) * t);
                let ends = [at(s), at(t)];
                match self.pick(own ^ 0x1700, 10) {
                    0..5 => {
                        let tones = tones[self.pick(own ^ 0x1800, tones.len() as u32) as usize];
                        self.m.awning(ends, y, [1.15, 0.52], tones);
                    }
                    5..7 => {
                        let [x, z] = at((s + t) * 0.5);
                        let half = [outline::length(ends[0], ends[1]) * 0.5, 0.06, 0.55];
                        let turn = f32::atan2(out[0], out[1]);
                        let at = [x + out[0] * 0.56, y + 0.02, z + out[1] * 0.56];
                        self.m.block(at, half, turn, true, DARK);
                    }
                    _ => {}
                }
            }
        }
    }

    /// Upright boards between the shops of the street side, `out` metres before the
    /// wall.
    fn blades(&mut self, o: &[Point], y: f32, out: f32, size: Point) {
        let share = match self.b.country {
            Country::Japan => 8,
            Country::Korea => 7,
            Country::China => 4,
            Country::Singapore => 3,
        };
        let bay = Skin::Shops.layout().bay;
        for i in 0..o.len() {
            let (a, b) = (o[i], o[(i + 1) % o.len()]);
            let (long, way) = (outline::length(a, b), outline::outward(o, i));
            if long < 3.4 || way[1] < 0.9 {
                continue;
            }
            let bays = (long / bay).round().max(1.0) as u32;
            for k in 0..=bays {
                let own = i as u32 * 32 + k;
                if self.pick(own ^ 0x1900, 10) >= share {
                    continue;
                }
                // A little inside its ends.
                let t = (k as f32 / bays as f32).clamp(0.5 / long, 1.0 - 0.5 / long);
                let [x, z] = [0, 1].map(|c| a[c] + (b[c] - a[c]) * t + way[c] * out);
                self.m
                    .blade([x, y, z], way, size, self.pick(0x2000, 40) + k);
            }
        }
    }

    /// The ground floor of a house of flats. Returns its height.
    fn doorstep(&mut self, o: &[Point]) -> f32 {
        // Shops line the street in towns, and a quiet hall stands elsewhere.
        if self.b.version.is_multiple_of(3) {
            self.m.wall(o, 0.0, 4.6, self.trim.skin(Skin::Shops));
            self.plinth(o, 0.22);
            self.m.belt(o, 0.35, 4.44, 4.545, self.trim);
            self.shopfront(o, 4.6);
            self.blades(o, 1.95 + 0.5, 0.30, [0.58, 1.72]);
        } else {
            self.m
                .wall(o, 0.0, 4.6, Cover::ASHLAR.accent().skin(Skin::Slots));
            self.plinth(o, 0.62);
            self.m.belt(o, 0.35, 4.15, 4.52, PALE);
        }
        4.6
    }

    /// Walls of flats: living rooms behind glass where balconies hang, and
    /// upright fields in the second colour where the wall steps back.
    fn flats(&mut self, o: &[Point], y: f32, glazed: impl Fn(Point, Point) -> bool) -> f32 {
        let top = y + self.floors() * self.storey();
        self.m.volume(o, 0.0, top);
        let second = self.b.stuff.cover().accent().skin(Skin::Slots);
        let rooms = self.wall.skin(Skin::Doors);
        let low = level(o, y);
        let high = level(o, top);
        for i in 0..o.len() {
            let j = (i + 1) % o.len();
            let long = outline::length(o[i], o[j]);
            let cover = match () {
                _ if glazed(o[i], o[j]) => rooms,
                // Short returns and the backs of notches.
                _ if long < 3.2 => second,
                _ => self.face,
            };
            self.m
                .side([o[i], o[j]], [low[i], low[j], high[j], high[i]], cover);
        }
        top
    }

    fn plate(&mut self) {
        let (w, d) = (self.w - 0.8, (self.d - 3.2).clamp(10.5, 14.5));
        let stairs = (w / 14.0).round().max(1.0) as usize;
        let back = 1.3;
        let o = outline::flats(w, d, stairs, back);
        let y = self.doorstep(&o);
        let floors = u32::from(self.b.floors);
        let front = d * 0.5 - back;
        let glazed = |a: Point, b: Point| {
            let long = outline::length(a, b);
            a[1] == b[1] && long > 3.2 && (a[1].abs() - front).abs() < 0.1
        };
        let top = self.flats(&o, y, glazed);
        // Balconies fill the deep bays between the upright frames.
        for i in 0..o.len() {
            let (a, b) = (o[i], o[(i + 1) % o.len()]);
            if glazed(a, b) {
                let deep = if a[1] > 0.0 { back + 0.7 } else { back };
                self.balconies(a, b, y, floors, deep);
            }
        }
        self.coolers(&o, y, floors, |a, b| !glazed(a, b));
        self.attic(&o, top);
    }

    fn point(&mut self) {
        let (w, d) = ((self.w - 2.8).min(27.0), (self.d - 3.2).min(24.0));
        let notch = (w.min(d) * 0.22).clamp(2.4, 5.5);
        let o = outline::cross(w, d, notch);
        let y = self.doorstep(&o);
        let floors = u32::from(self.b.floors);
        let glazed = |a: Point, b: Point| a[1] == b[1] && (a[1].abs() - d * 0.5).abs() < 0.1;
        let top = self.flats(&o, y, glazed);
        // Upright walls frame the balconies and run up past the roof.
        for x in [-(w * 0.5 - notch), 0.0, w * 0.5 - notch] {
            for z in [-1.0, 1.0] {
                let at = [x, (y + top + 1.6) * 0.5, z * (d * 0.5 + 0.55)];
                self.m.block(
                    at,
                    [0.16, (top + 1.6 - y) * 0.5, 0.75],
                    0.0,
                    false,
                    self.wall,
                );
            }
        }
        let arm = (d * 0.5 - notch) * 0.7;
        for side in [-1.0, 1.0] {
            let front = [0.2, w * 0.5 - notch - 0.2].map(|x: f32| side * x);
            let front = [front[0].min(front[1]), front[0].max(front[1])];
            self.balconies([front[0], d * 0.5], [front[1], d * 0.5], y, floors, 1.4);
            self.balconies([front[1], -d * 0.5], [front[0], -d * 0.5], y, floors, 1.4);
            let (a, b) = ([side * w * 0.5, side * arm], [side * w * 0.5, -side * arm]);
            self.balconies(a, b, y, floors, 1.2);
        }
        let sides = |a: Point, b: Point| a[0] == b[0] && a[0].abs() < w * 0.5 - 0.1;
        self.coolers(&o, y, floors, sides);
        self.attic(&o, top);
    }

    fn terrace(&mut self) {
        let deep = 1.5;
        let (w, d) = (self.w - 2.0 * deep - 0.4, self.d - 2.0 * deep - 0.4);
        let d = d.min(w.max(17.0));
        let radius = [0.6, 3.2, 5.0][self.pick(19, 3) as usize];
        let o = outline::round(w, d, radius);
        let y = self.doorstep(&o);
        let floors = u32::from(self.b.floors);
        let top = y + floors as f32 * 3.0;
        self.m.wall(&o, y, top, self.face);
        self.m.volume(&o, 0.0, top);
        let planted = self.green();
        let rail = match self.pick(21, 3) {
            0 => Cover::SLAT.colour(0x7A5A40),
            1 => Cover::SLAT.colour(0x486264),
            _ => self.wall,
        };
        let cap = Cover::METAL.colour(0x32363B);
        for k in 0..floors {
            let at = y + k as f32 * 3.0;
            // Every other floor reaches out less, in a slow wave.
            let wave = 0.22 * ((k as f32 * 0.55).sin() + 1.0);
            let out = deep - wave;
            self.m.belt(&o, out, at - 0.2, at + 0.04, PALE);
            let line = outline::grown(&o, out - 0.05);
            self.m.wall(&line, at + 0.04, at + 0.90, rail);
            self.m.wall(&line, at + 0.90, at + 0.98, cap);
            if planted && k % 2 == 0 {
                let whole = perimeter(&line);
                let count = (whole / 7.0) as u32;
                for c in 0..count {
                    if self.pick(300 + c * 31 + k, 3) == 0 {
                        continue;
                    }
                    let (p, way) = Mason::spot(&line, (c as f32 + 0.5) * whole / count as f32);
                    let turn = way[0].atan2(way[1]);
                    self.m
                        .hedge([p[0], at + 0.6, p[1]], [1.5, 0.36, 0.3], turn, c + k);
                }
            }
        }
        self.m.belt(&o, deep, top - 0.2, top + 0.04, PALE);
        let small = outline::grown(&o, -1.6);
        self.m
            .roof(&o, top, 1.1, if planted { TURF } else { DECK }, self.wall);
        self.m.wall(&small, top, top + 4.0, self.face);
        self.m.sheet(&small, top + 4.0, true, GRAVEL);
        self.m.belt(&small, 1.1, top + 3.9, top + 4.2, PALE);
        if self.w > 24.0 && self.pick(22, 2) == 0 {
            let pool = outline::moved(&outline::rect(self.w * 0.3, 2.2), 0.0, d * 0.5 - 2.6);
            self.m.pool(&pool, top + 0.05);
        }
        self.machines(&outline::grown(&small, -1.0), top + 4.0);
    }
}

fn perimeter(o: &[Point]) -> f32 {
    (0..o.len())
        .map(|i| outline::length(o[i], o[(i + 1) % o.len()]))
        .sum()
}

/// Where the longest side toward the street begins and ends along an outline,
/// and the whole length of the outline.
fn front(o: &[Point]) -> ([f32; 2], f32) {
    let mut at = 0.0;
    let mut best = ([0.0; 2], 0.0);
    for i in 0..o.len() {
        let long = outline::length(o[i], o[(i + 1) % o.len()]);
        if outline::outward(o, i)[1] > 0.99 && long > best.1 {
            best = ([at, at + long], long);
        }
        at += long;
    }
    (best.0, at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        buildings::{Shape, choice::STOREYS, site::Purpose, style},
        models::ModelVertex,
        overlaps,
        scene::CULL_MARGIN,
    };
    use std::collections::BTreeSet;

    /// Every form that a country builds, in its walls, on the smallest site it
    /// takes and on the largest, low and high.
    fn all() -> BTreeSet<Blueprint> {
        let mut out = BTreeSet::new();
        let highest = *STOREYS.last().unwrap();
        for country in [
            Country::China,
            Country::Japan,
            Country::Korea,
            Country::Singapore,
        ] {
            let style = style::of(country);
            let offers = [Purpose::Work, Purpose::Shops, Purpose::Homes].map(|p| style.offers(p));
            for offer in offers.into_iter().flatten() {
                let form = offer.form;
                let large = if form == Form::Pencil {
                    [21, 28]
                } else {
                    [45, 28]
                };
                for scheme in offer.schemes {
                    for (size, floors) in [(form.least(), 3), (form.least(), 18), (large, highest)]
                    {
                        for version in 0..2 {
                            out.insert(Blueprint {
                                country,
                                form,
                                skin: scheme.skin,
                                stuff: scheme.stuff,
                                size,
                                floors,
                                version,
                                lively: version == 0,
                            });
                        }
                    }
                }
            }
        }
        out
    }

    #[test]
    fn every_form_stands_whole_on_its_ground() {
        let mut forms = BTreeSet::new();
        for b in all() {
            forms.insert(b.form);
            let Shape { mesh, .. } = Shape::new(&b);
            let corners = &mesh.vertices;
            assert!(corners.len() < CORNERS, "{b:?} has {}", corners.len());
            // Culling looks no higher above the ground.
            let high = mesh.rise + mesh.half[1];
            assert!(high < CULL_MARGIN, "{b:?} is {high} m high");
            // Balconies and roofs may reach a little over the edge.
            let reach = b.size.map(|s| f32::from(s) * 0.5 + 1.3);
            for ModelVertex { position: p, .. } in corners {
                assert!(p.iter().all(|v| v.is_finite()), "{b:?}");
                let inside = p[0].abs() <= reach[0] && p[2].abs() <= reach[1];
                assert!(inside, "{b:?} reaches {p:?}");
            }
            assert!(mesh.indices.iter().all(|&i| usize::from(i) < corners.len()));
            assert_eq!(mesh.indices.len() % 3, 0);
            assert!(mesh.parts.is_sorted_by(|a, b| a >= b), "{b:?}");
            // From afar its blocks stand inside the same box.
            assert!(!mesh.far.is_empty(), "{b:?} vanishes from afar");
            for block in &mesh.far {
                for (a, reach) in [(0, reach[0]), (2, reach[1])] {
                    let edge = block.center[a].abs() + block.half[a];
                    assert!(edge <= reach + 0.1, "{b:?} {block:?}");
                }
                let top = block.center[1] + block.half[1];
                assert!(top <= mesh.half[1] * 2.0 + 0.5, "{b:?} {block:?}");
            }
        }
        assert_eq!(forms.len(), 37, "some form is never built");
    }

    /// Two faces in one place blink as the camera moves.
    #[test]
    fn no_two_faces_lie_in_one_place() {
        let all: Vec<Blueprint> = all().into_iter().collect();
        let hands = std::thread::available_parallelism().map_or(4, |n| n.get());
        let found: Vec<String> = std::thread::scope(|scope| {
            let parts = all.chunks(all.len().div_ceil(hands)).map(|part| {
                scope.spawn(move || {
                    let mut out = Vec::new();
                    for b in part {
                        let mesh = Shape::new(b).mesh;
                        for o in overlaps::find(&mesh.vertices, &mesh.indices) {
                            let [p, q] = o.triangles.map(|t| {
                                let v = &mesh.vertices[usize::from(mesh.indices[3 * t])];
                                format!("{:?}/{:?}", v.color, v.finish)
                            });
                            out.push(format!(
                                "{:?} {:?} v{} {:?} fl{} | {:.2} m2 at {:.2?} facing {:.1?} | {p} {q}",
                                b.form, b.country, b.version, b.size, b.floors, o.area,
                                [o.at[0], o.at[1] + mesh.rise, o.at[2]], o.normal
                            ));
                        }
                    }
                    out
                })
            });
            let parts: Vec<_> = parts.collect();
            parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
        });
        assert!(
            found.is_empty(),
            "{} faces, such as {}",
            found.len(),
            found[0]
        );
    }

    #[test]
    fn a_blueprint_always_gives_the_same_mesh() {
        for b in all().into_iter().step_by(7) {
            let [one, two] = [0, 1].map(|_| Shape::new(&b));
            let bytes = |s: &Shape| bytemuck::cast_slice::<_, u8>(&s.mesh.vertices).to_vec();
            assert!(bytes(&one) == bytes(&two), "{b:?}");
            assert_eq!(one.mesh.indices, two.mesh.indices);
        }
    }
}
