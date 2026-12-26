//! What stands in a shopping street, from a slim house of shops to a store that fills
//! its block. Boards hang in columns that begin and end at the same heights. Only
//! large stores carry screens, two at most, and always at their front corner.
use super::{DARK, DECK, GRAVEL, GREY, PALE, TURF, WHITE, Work};
use crate::{
    buildings::{
        mason::{Cover, Piece, Side},
        outline::{self, Outline, Point},
        skin::Skin,
    },
    models::Country,
};

/// What boards hang on, and frames.
const BLACK: Cover = Cover::METAL.colour(0x16181B);
const WARM: Cover = Cover::SLAT.colour(0x8A5F3E);
/// Metres between two boards.
const GAP: f32 = 0.26;
/// How far boards lie before what they hang on.
const LIES: f32 = 0.05;
/// Height of a floor of a store.
const FLOOR: f32 = 4.6;

/// Boards of one kind above each other. The number tells how many.
#[derive(Clone, Copy, Debug)]
enum Column {
    Marks(u32),
    Posters(u32),
    Words(u32),
}
use Column::{Marks, Posters, Words};

impl Column {
    /// How many there are, and the width over the height of each.
    const fn shape(self) -> (u32, f32) {
        match self {
            Marks(n) => (n, 1.0),
            Posters(n) => (n, 2.0 / 3.0),
            Words(n) => (n, 1.0 / 3.0),
        }
    }

    /// The height and width of one board in a field so many metres high.
    fn board(self, high: f32) -> [f32; 2] {
        let (count, shape) = self.shape();
        let each = (high - GAP * (count + 1) as f32) / count as f32;
        [each, each * shape]
    }
}

/// Metres along an outline to one of its corners.
fn before(o: &[Point], corner: usize) -> f32 {
    (0..corner).map(|i| outline::length(o[i], o[i + 1])).sum()
}

impl Work<'_> {
    /// How many boards hang in the streets of a country, from 1 to 3.
    fn loud(&self) -> u32 {
        match self.b.country {
            Country::Japan | Country::Korea => 3,
            Country::China => 2,
            Country::Singapore => 1,
        }
    }

    /// Glass or any other cover on a plate before a side.
    fn pane(&mut self, side: Side, u: Point, y: Point, out: f32, c: Cover) {
        let corners = [(u[0], y[0]), (u[1], y[0]), (u[1], y[1]), (u[0], y[1])];
        let corners = corners.map(|(u, y)| side.at(u, y, out));
        let ends = [corners[0], corners[1]].map(|p| [p[0], p[2]]);
        self.m.side(ends, corners, c);
    }

    /// A black field with columns of boards, as many of them as have room. `to` tells
    /// where in its reach it hangs: 0 at the left end, 1 at the right one.
    fn boards(
        &mut self,
        side: Side,
        reach: Point,
        y: Point,
        out: f32,
        columns: &[Column],
        to: f32,
    ) -> Option<Point> {
        let high = y[1] - y[0];
        let room = reach[1] - reach[0];
        let mut whole = GAP;
        let mut taken = Vec::new();
        for &c in columns {
            let [each, wide] = c.board(high);
            if each > 0.5 && whole + wide + GAP <= room {
                whole += wide + GAP;
                taken.push(c);
            }
        }
        if taken.is_empty() {
            return None;
        }
        let start = reach[0] + (room - whole) * to;
        self.m
            .case(side, [start, start + whole], y, [0.0, out], BLACK);
        let (mut at, mut seen) = (start + GAP, [0; 3]);
        for c in taken {
            let ([each, wide], (count, _)) = (c.board(high), c.shape());
            for k in 0..count {
                let top = y[1] - GAP - k as f32 * (each + GAP);
                let (u, y) = ([at, at + wide], [top - each, top]);
                let mut next = |kind: usize| {
                    seen[kind] += 1;
                    seen[kind] - 1
                };
                let piece = match c {
                    Marks(_) => Piece::Mark(next(0)),
                    Posters(_) => Piece::Poster(next(1)),
                    Words(_) => {
                        let word = self.pick(310, 40) + next(2);
                        self.m.words(side, u, y, out + LIES, word);
                        continue;
                    }
                };
                self.m.print(side, u, y, out + LIES, piece);
            }
            at += wide + GAP;
        }
        Some([start, start + whole])
    }

    /// One large picture in a black frame: a screen in a lively quarter, if it is the
    /// place for one, and a poster under lamps anywhere else.
    fn picture(&mut self, o: &[Point], reach: Point, y: Point, piece: Piece, screen: bool) {
        let shines = screen && self.b.lively;
        self.m.show(o, reach, y, 0.62, piece, shines);
    }

    /// The ground floor of a store: shops between piers, each with one board over its
    /// glass, below a thin edge. Returns its height.
    fn arcade(&mut self, o: &[Point], high: f32, pier: Cover) -> f32 {
        self.m.wall(o, 0.0, high, self.trim.skin(Skin::Shops));
        self.plinth(o, 0.22);
        let bay = Skin::Shops.layout().bay;
        for side in Side::all(o) {
            if side.long < 3.4 {
                continue;
            }
            let bays = (side.long / bay).round().max(1.0);
            for k in 0..=bays as u32 {
                let u = side.long * k as f32 / bays;
                // Piers at the corners meet without lying in each other.
                let u = [(u - 0.30).max(0.0), (u + 0.30).min(side.long)];
                self.m.case(side, u, [0.0, high - 0.16], [0.0, 0.26], pier);
            }
        }
        self.m.belt(o, 0.62, high - 0.16, high + 0.12, self.trim);
        high
    }

    /// A thin roof over the doors, `u` along a side.
    fn canopy(&mut self, side: Side, u: Point, y: f32, deep: f32) {
        self.m.case(side, u, [y, y + 0.22], [0.0, deep], DARK);
        let light = [u[0] + 0.3, u[1] - 0.3];
        let at = |u: f32, e: f32| side.at(u, y - 0.012, e);
        let lamp = WHITE.open(140);
        let [a, b] = light;
        let (near, far) = (deep - 0.55, deep - 0.35);
        self.m
            .quad([at(a, near), at(b, near), at(b, far), at(a, far)], lamp);
    }

    /// The upper floors of a store. Ribs stand before bare walls, or the walls have the
    /// windows of their scheme.
    fn dressed(&mut self, o: &[Point], y: f32, top: f32) {
        self.m.volume(o, 0.0, top);
        if self.b.skin == Skin::Fins {
            self.m.wall(o, y, top, self.wall);
            let each = [2.4, 1.6, 3.2][self.pick(301, 3) as usize];
            self.m
                .fins(o, [y + 0.02, top - 0.62], each, 0.30, self.wall);
            self.m.belt(o, 0.38, top - 0.60, top, self.wall);
            return;
        }
        let floors = ((top - y) / self.storey()).round().max(1.0);
        self.m.wall(o, y, top, self.face);
        match self.b.skin {
            Skin::Ribbon => {
                for k in 0..floors as u32 {
                    let at = y + k as f32 * (top - y) / floors;
                    self.m.belt(o, 0.34, at + 0.02, at + 1.15, self.wall);
                }
            }
            Skin::Curtain | Skin::Display => {
                self.m.fins(o, [y + 0.02, top - 0.52], 4.0, 0.22, self.trim);
            }
            _ => {}
        }
        self.m.belt(o, 0.40, top - 0.50, top, self.trim);
    }

    /// What stands on the roof of a store: a box set back from the street, or a garden.
    fn attic_box(&mut self, o: &[Point], y: f32) {
        let [w, d] = [0, 1].map(|a| {
            let all = o.iter().map(|p| p[a]);
            all.clone().fold(f32::MIN, f32::max) - all.fold(f32::MAX, f32::min)
        });
        let aside = [-0.10, 0.0, 0.10][self.pick(302, 3) as usize] * w;
        let hut = outline::moved(&outline::rect(w * 0.62, d * 0.52), aside, -d * 0.16);
        let high = 4.2 + 0.6 * self.pick(303, 3) as f32;
        let planted = self.green();
        let floor = if planted { TURF } else { self.floor() };
        self.m.roof(o, y, 1.2, floor, self.wall);
        if planted {
            self.m
                .garden(o, y + 0.05, self.seed ^ 11, std::slice::from_ref(&hut));
        }
        self.m.volume(&hut, y, y + high);
        if self.pick(304, 3) == 0 {
            let glass = self.trim.skin(Skin::Display);
            self.m.wall(&hut, y, y + high, glass);
        } else {
            self.m.wall(&hut, y, y + high, self.wall);
            let blades = [y + 0.2, y + high - 0.2];
            self.m.fins(&hut, blades, 1.2, 0.24, self.wall);
        }
        self.m.roof(&hut, y + high, 0.7, GRAVEL, self.wall);
        self.gear(&outline::grown(&hut, -0.4), y + high, &mut Vec::new());
    }

    /// A band of words around the front and the sides, over the shops.
    fn ribbon(&mut self, o: &[Point], y: Point) {
        self.m.belt(o, 0.46, y[0], y[1], BLACK);
        for side in Side::all(o) {
            if side.long > 6.0 && side.out[1] > -0.5 {
                let inside = [0.3, side.long - 0.3];
                let y = [y[0] + 0.08, y[1] - 0.08];
                self.m.print(side, inside, y, 0.46 + LIES, Piece::Ribbon);
            }
        }
    }

    /// A box that fills its block: ribs or windows on its walls, a black field of boards
    /// toward the street, and a stair of glass at one end.
    pub(super) fn store(&mut self) {
        let floors = self.floors().clamp(3.0, 8.0);
        let (w, d) = (self.w - 2.6, self.d - 2.6);
        let o = outline::rect(w, d);
        let mut y = self.arcade(&o, 5.4, self.wall);
        let words = self.loud() > 1 && self.b.version.is_multiple_of(2);
        if words {
            self.ribbon(&o, [y + 0.12, y + 1.62]);
            y += 1.62;
        }
        let top = y + (floors - 1.0) * FLOOR;
        self.dressed(&o, y, top);
        let front = Side::of(&o, 0);
        // The stair stands at the end that the boards leave free.
        let right = self.pick(305, 2) == 0;
        let stair = (w * 0.16).clamp(4.2, 7.0);
        let u = if right {
            [w - stair - 0.9, w - 0.9]
        } else {
            [0.9, 0.9 + stair]
        };
        self.stairwell(front, u, [y + 0.3, top - 1.1]);
        let reach = if right {
            [1.1, u[0] - 1.0]
        } else {
            [u[1] + 1.0, w - 1.1]
        };
        let field = [y + 1.0, top - 1.5];
        let screen = w > 30.0;
        let first = match (screen && self.b.lively, right) {
            // A screen at the front corner, away from the stair, and boards beside it.
            (true, _) => {
                let high = (field[1] - field[0] - 0.7).min(9.0);
                let wide = (high * 16.0 / 9.0).min((reach[1] - reach[0]) * 0.52);
                let high = wide * 9.0 / 16.0;
                let from = if right {
                    reach[0] + 0.35
                } else {
                    reach[1] - 0.35 - wide
                };
                let y = [field[1] - 0.35 - high, field[1] - 0.35];
                self.picture(&o, [from, from + wide], y, Piece::Wide(0), true);
                if right {
                    [from + wide + 1.1, reach[1]]
                } else {
                    [reach[0], from - 1.1]
                }
            }
            _ => reach,
        };
        let rows = ((field[1] - field[0]) / 2.3).round().clamp(3.0, 7.0) as u32;
        let columns: &[Column] = match (self.loud(), self.b.version / 2 % 2) {
            (3, 0) => &[
                Marks(rows),
                Marks(rows),
                Marks(rows),
                Words(1),
                Posters(1),
                Posters(1),
                Words(1),
                Posters(1),
                Marks(rows),
            ],
            (3, _) => &[
                Posters(1),
                Marks(rows),
                Marks(rows),
                Posters(2),
                Posters(2),
                Words(2),
                Posters(1),
                Marks(rows),
                Marks(rows),
            ],
            (2, 0) => &[Posters(1), Posters(1), Marks(rows), Marks(rows), Posters(1)],
            (2, _) => &[Posters(2), Posters(2), Posters(2), Words(1), Posters(2)],
            (_, 0) => &[Marks(rows), Posters(1)],
            _ => &[Posters(2), Posters(2)],
        };
        let to = if right { 0.0 } else { 1.0 };
        self.boards(front, first, field, 0.44, columns, to);
        // The sides stay calm but for one large poster near the street.
        for (i, near) in [(1, true), (3, false)] {
            let side = Side::of(&o, i);
            let high = (top - y - 3.0).min(12.0);
            let wide = high * 2.0 / 3.0;
            if side.long < wide + 6.0 || self.pick(306 + i as u32, 3) == 0 {
                continue;
            }
            let from = if near { 2.2 } else { side.long - 2.2 - wide };
            let middle = (y + top) * 0.5;
            let y = [middle - high * 0.5, middle + high * 0.5];
            let start = before(&o, i) + from;
            let piece = Piece::Poster(3 + i as u32);
            self.picture(&o, [start, start + wide], y, piece, false);
        }
        self.canopy(front, [w * 0.5 - 4.6, w * 0.5 + 4.6], 3.9, 1.25);
        self.attic_box(&o, top);
    }

    /// Floors of a stair behind glass, in a frame that stands out of the wall.
    fn stairwell(&mut self, side: Side, [a, b]: Point, [y0, y1]: Point) {
        let glass = self.trim.skin(Skin::Display);
        self.m.case(side, [a, b], [y0, y1], [0.0, 0.52], self.trim);
        let inside = [a + 0.35, b - 0.35];
        self.pane(side, inside, [y0 + 0.35, y1 - 0.35], 0.58, glass);
    }

    /// A store with one round corner behind close blades, and a drum with its mark on
    /// the roof above it.
    pub(super) fn drum(&mut self) {
        let floors = self.floors().clamp(4.0, 9.0);
        let (w, d) = (self.w - 2.8, self.d - 2.8);
        let r = (w.min(d) * 0.38).clamp(5.0, 13.0);
        let right = self.pick(311, 2) == 0;
        let corners = if right {
            [0.0, r, 0.0, 0.0]
        } else {
            [r, 0.0, 0.0, 0.0]
        };
        let o = outline::soft(w, d, corners, 9);
        let y = self.arcade(&o, 5.4, self.wall);
        let top = y + (floors - 1.0) * FLOOR;
        self.m.volume(&o, 0.0, top);
        // A row of openings under the edge of the roof, over closed or bladed walls.
        let open = top - 4.4;
        let round = r * std::f32::consts::FRAC_PI_2;
        match self.b.skin {
            Skin::Fins => {
                self.m.wall(&o, y, open, DARK.accent().skin(Skin::Curtain));
                let each = [1.0, 1.35, 1.8][self.pick(312, 3) as usize];
                self.m
                    .fins(&o, [y + 0.60, open - 0.02], each, 0.40, self.wall);
                self.m.belt(&o, 0.52, y + 0.14, y + 0.62, self.wall);
            }
            _ => {
                self.m.wall(&o, y, open, self.face);
                let floors = ((open - y) / self.storey()).round();
                for k in 1..floors as u32 {
                    let at = y + k as f32 * (open - y) / floors;
                    self.m.belt(&o, 0.42, at - 0.55, at + 0.45, self.wall);
                }
            }
        }
        self.m.belt(&o, 0.54, open, open + 0.55, self.wall);
        self.m
            .wall(&o, open + 0.55, top - 1.1, self.trim.skin(Skin::Display));
        self.m
            .fins(&o, [open + 0.55, top - 1.1], 2.6, 0.42, self.wall);
        self.m.belt(&o, 0.66, top - 1.1, top, self.wall);
        // Pictures on the round corner and beside it.
        // A round corner before it takes nine sides.
        let side = if right { 0 } else { 9 };
        let front = Side::of(&o, side);
        let arc = if right { front.long } else { 0.0 };
        let wide = (round * 0.96).min((open - y - 3.0) * 16.0 / 9.0);
        let high = wide * 9.0 / 16.0;
        let middle = arc + round * 0.5;
        let low = y + 1.5;
        self.picture(
            &o,
            [middle - wide * 0.5, middle + wide * 0.5],
            [low, low + high],
            Piece::Wide(1),
            true,
        );
        let start = before(&o, side);
        let field = [y + 1.4, open - 0.9];
        let tall = (field[1] - field[0]).min(11.0);
        let poster = tall * 2.0 / 3.0;
        let room = front.long;
        if room > poster + 3.0 {
            let from = if right { room - poster - 1.6 } else { 1.6 };
            let y = [field[1] - tall, field[1]];
            let reach = [start + from, start + from + poster];
            self.picture(&o, reach, y, Piece::Poster(2), w > 36.0);
            let left = if right {
                [1.0, from - 1.3]
            } else {
                [from + poster + 1.3, room - 1.0]
            };
            let columns: &[Column] = match (self.loud(), self.b.version / 2 % 2) {
                (3, 0) => &[Posters(2), Posters(2), Posters(2), Words(1), Words(1)],
                (3, _) => &[Marks(4), Marks(4), Marks(4), Posters(2), Posters(2)],
                (2, _) => &[Posters(2), Posters(2), Posters(2)],
                _ => &[Marks(4), Marks(4)],
            };
            let to = if right { 0.0 } else { 1.0 };
            if left[1] - left[0] > 3.0 {
                self.boards(front, left, y, 0.60, columns, to);
            }
        }
        // The drum turns its marks to every side, on a dark band over a floor of glass.
        let at = [if right { 1.0 } else { -1.0 } * (w * 0.5 - r), d * 0.5 - r];
        let ring = |r: f32| {
            let ring = outline::oval(2.0 * r, 2.0 * r, 1.0, 14);
            outline::moved(&ring, at[0], at[1])
        };
        let wide = (r * 0.66).clamp(3.6, 6.4);
        let body = ring(wide - 0.5);
        let floor = if self.green() { TURF } else { self.floor() };
        self.m.roof(&o, top, 1.1, floor, self.wall);
        self.m
            .wall(&body, top, top + 2.6, self.trim.skin(Skin::Lobby));
        let crown = ring(wide);
        let high = 2.0 * std::f32::consts::PI * wide / 14.0;
        let over = top + 2.6 + high + 0.5;
        self.m.volume(&crown, top, over);
        self.m.sheet(&crown, top + 2.6, false, PALE.open(130));
        self.m.wall(&crown, top + 2.6, over, BLACK);
        self.m.belt(&crown, 0.14, top + 2.62, top + 2.80, WHITE);
        for (k, side) in Side::all(&crown).enumerate() {
            let half = side.long * 0.5 - 0.10;
            let u = [side.long * 0.5 - half, side.long * 0.5 + half];
            let middle = (top + 2.85 + over) * 0.5;
            let y = [middle - half, middle + half];
            self.m
                .print(side, u, y, LIES, Piece::Mark(7 * (k as u32 % 2)));
        }
        self.m.roof(&crown, over, 0.6, GRAVEL, self.trim);
        self.gear(&crown, over, &mut Vec::new());
        // The stair comes up behind the drum, on the other side.
        let stair = [-at[0].signum() * w * 0.12, -d * 0.24];
        self.house(stair, top, [2.4, 1.6, 2.8]);
        let mut taken = vec![[stair, [3.2, 2.6]], [at, [wide + 1.0; 2]]];
        self.gear(&o, top, &mut taken);
        self.canopy(front, [room * 0.5 - 3.4, room * 0.5 + 3.4], 3.9, 1.3);
    }

    /// Two wings of closed walls with a hall of glass between them.
    pub(super) fn atrium(&mut self) {
        let floors = self.floors().clamp(3.0, 7.0);
        let (w, d) = (self.w - 2.6, self.d - 2.6);
        let hall = (w * 0.32).clamp(8.0, 18.0);
        let share = [0.5, 0.36, 0.64][self.pick(321, 3) as usize];
        let wide = [share, 1.0 - share].map(|s| (w - hall) * s);
        let back = 2.4;
        let low = self.pick(322, 2) as usize;
        let x = [-w * 0.5 + wide[0] * 0.5, w * 0.5 - wide[1] * 0.5];
        let hall_x = (x[0] + wide[0] * 0.5 + x[1] - wide[1] * 0.5) * 0.5;
        let ground = 5.4;
        for (k, (wide, x)) in wide.into_iter().zip(x).enumerate() {
            let o = outline::moved(&outline::rect(wide, d), x, 0.0);
            let y = self.arcade(&o, ground, self.wall);
            let own = floors - if k == low { 1.0 } else { 0.0 };
            let top = y + (own - 1.0).max(1.0) * FLOOR;
            self.dressed(&o, y, top);
            let front = Side::of(&o, 0);
            let field = [y + 1.3, top - 1.6];
            let columns: &[Column] = match (self.loud(), k) {
                (3, 0) => &[Posters(1), Words(1), Marks(5), Marks(5)],
                (3, _) => &[Marks(5), Marks(5), Words(1), Posters(1)],
                (_, 0) => &[Posters(1)],
                _ => &[Marks(5), Posters(2)],
            };
            self.boards(front, [0.9, wide - 0.9], field, 0.46, columns, 0.5);
            let floor = if self.green() { TURF } else { self.floor() };
            self.m.roof(&o, top, 1.1, floor, self.trim);
            if self.green() {
                self.m.garden(&o, top + 0.05, self.seed ^ 3 ^ k as u32, &[]);
            }
            let inner = outline::grown(&o, -1.6);
            if outline::area(&inner) > 40.0 {
                self.machines(&inner, top);
            }
        }
        // The hall ends a little below the lower wing.
        let top = ground + (floors - 2.0).max(1.0) * FLOOR - 0.6;
        let o = outline::moved(&outline::rect(hall - 0.02, d - 2.0 * back), hall_x, 0.0);
        self.m.volume(&o, 0.0, top);
        let glass = self.trim.skin(Skin::Display);
        for i in [0, 2] {
            let side = Side::of(&o, i);
            self.pane(side, [0.0, side.long], [0.0, top], 0.0, glass);
        }
        // A roof of glass over it.
        let eaves = outline::grown(&o, -0.05);
        self.m.sheet(&eaves, top, true, GREY);
        self.lantern(&outline::grown(&o, -0.4), top + 0.1, hall * 0.22);
        let front = Side::of(&o, 0);
        // The way in, below a deep roof that carries the marks of the house.
        self.m.case(
            front,
            [0.01, hall - 0.03],
            [4.5, 6.5],
            [0.0, back + 0.55],
            BLACK,
        );
        let count = ((hall - 1.0) / 1.9).floor().max(1.0);
        for k in 0..count as u32 {
            let u = hall * 0.5 + (k as f32 - (count - 1.0) * 0.5) * 1.9;
            let y = [4.75, 6.25];
            let piece = Piece::Mark(4 + k);
            self.m
                .print(front, [u - 0.75, u + 0.75], y, back + 0.55 + LIES, piece);
        }
        let wide = (hall - 2.0).min((top - 9.0).max(0.0) * 16.0 / 9.0);
        if wide > 5.0 {
            let high = wide * 9.0 / 16.0;
            let y = [top - 1.4 - high, top - 1.4];
            let reach = [hall * 0.5 - wide * 0.5, hall * 0.5 + wide * 0.5];
            self.picture(&o, reach, y, Piece::Wide(2), true);
        }
    }

    /// The largest store. Its floors turn round corners, in bands that swing in and out
    /// or behind close ribs. A portal of glass leads in, the boards of its shops hang
    /// beside it, and a long skylight runs over the hall.
    pub(super) fn mall(&mut self) {
        let floors = self.floors().clamp(3.0, 7.0);
        let (w, d) = (self.w - 3.8, self.d - 3.8);
        let r = (w.min(d) * 0.28).clamp(3.0, 11.0);
        const STEPS: usize = 7;
        let o = outline::soft(w, d, [r, r, 0.0, 0.0], STEPS);
        let y = self.arcade(&o, 5.4, self.wall);
        let top = y + (floors - 1.0) * FLOOR;
        self.m.volume(&o, 0.0, top);
        let glass = self.trim.skin(Skin::Display);
        if self.b.version.is_multiple_of(2) {
            self.m.wall(&o, y, top, glass);
            for k in 0..floors as u32 - 1 {
                let at = y + k as f32 * FLOOR;
                let (out, high) = [(0.45, 2.9), (1.15, 2.2), (0.70, 2.6)][k as usize % 3];
                self.m.belt(&o, out, at + 0.12, at + high, self.wall);
                // A thin line of light under every band.
                self.m
                    .belt(&o, out - 0.12, at + 0.02, at + 0.24, PALE.open(150));
            }
        } else {
            // One floor of windows, and ribs before the closed walls over it.
            let open = y + FLOOR;
            self.m.wall(&o, y, open, glass);
            self.m.belt(&o, 0.62, open - 0.55, open + 0.05, self.wall);
            self.m
                .wall(&o, open, top, DARK.accent().skin(Skin::Curtain));
            let each = [1.2, 1.6, 2.0][self.pick(401, 3) as usize];
            self.m
                .fins(&o, [open + 0.05, top - 0.72], each, 0.55, self.wall);
        }
        self.m.belt(&o, 0.80, top - 0.75, top, self.wall);
        self.way_in(&o, STEPS, y, top);
        self.mall_roof(&o, [w, d], top);
    }

    /// The way into a mall: a frame that stands out of the front from the ground to over
    /// the roof, all glass inside, with one large picture over the doors. The marks of
    /// the shops hang on a black field to one side of it.
    fn way_in(&mut self, o: &[Point], side: usize, y: f32, top: f32) {
        const DEEP: f32 = 1.55;
        // It reaches back over the edge of the roof.
        const BACK: f32 = -0.42;
        let front = Side::of(o, side);
        let long = front.long;
        let wide = (long * 0.36).clamp(9.0, 17.0);
        let right = self.pick(402, 2) == 0;
        // Off the middle, so that the boards have a wall of their own.
        let from = (long - wide) * if right { 0.68 } else { 0.32 };
        let high = top + 1.9;
        let frame = if self.pick(403, 3) == 0 {
            BLACK
        } else {
            self.wall
        };
        self.m.case(
            front,
            [from, from + wide],
            [0.06, high],
            [BACK, DEEP],
            frame,
        );
        let back = [from + wide, from].map(|u| side_at(front, u, BACK));
        self.m.quad(
            [
                [back[0][0], top, back[0][1]],
                [back[1][0], top, back[1][1]],
                [back[1][0], high, back[1][1]],
                [back[0][0], high, back[0][1]],
            ],
            frame,
        );
        let inside = [from + 0.6, from + wide - 0.6];
        let glass = self.trim.skin(Skin::Display);
        self.pane(front, inside, [0.0, high - 0.7], DEEP + 0.03, glass);
        // The marks of the house over the doors, below the picture.
        let band = [4.5, 6.3];
        self.m.case(front, inside, band, [DEEP, DEEP + 0.42], BLACK);
        let count = ((inside[1] - inside[0] - 0.6) / 1.95).floor().max(1.0);
        let middle = (inside[0] + inside[1]) * 0.5;
        for k in 0..count as u32 {
            let u = middle + (k as f32 - (count - 1.0) * 0.5) * 1.95;
            let u = [u - 0.76, u + 0.76];
            let y = [band[0] + 0.14, band[1] - 0.14];
            let out = DEEP + 0.42 + LIES;
            self.m.print(front, u, y, out, Piece::Mark(2 + k));
        }
        let field = [7.4, high - 1.7];
        let screen = (inside[1] - inside[0] - 1.4).min((field[1] - field[0]) * 16.0 / 9.0);
        if screen > 5.0 {
            let start = before(o, side) + middle;
            let reach = [start - screen * 0.5, start + screen * 0.5];
            let y = [field[1] - screen * 9.0 / 16.0, field[1]];
            self.m
                .show(o, reach, y, DEEP + 0.34, Piece::Wide(0), self.b.lively);
        }
        // The boards take the wider part of the front.
        let reach = if right {
            [0.6, from - 1.2]
        } else {
            [from + wide + 1.2, long - 0.6]
        };
        let field = [y + 1.2, top - 1.4];
        let rows = ((field[1] - field[0]) / 2.6).round().clamp(3.0, 7.0) as u32;
        let columns: &[Column] = match (self.loud(), self.b.version / 2 % 2) {
            (3, 0) => &[
                Posters(1),
                Marks(rows),
                Marks(rows),
                Words(1),
                Posters(1),
                Marks(rows),
            ],
            (3, _) => &[Marks(rows), Marks(rows), Posters(1), Posters(2), Posters(2)],
            (2, _) => &[Posters(1), Marks(rows), Marks(rows), Posters(1)],
            _ => &[Posters(1), Marks(rows)],
        };
        let to = if right { 1.0 } else { 0.0 };
        self.boards(front, reach, field, 1.32, columns, to);
        self.canopy(front, [from - 1.2, from + wide + 1.2], 3.85, 2.9);
    }

    /// A garden along the edge of a wide roof, a skylight over the hall and a closed box,
    /// as large as a cinema, behind it.
    fn mall_roof(&mut self, o: &[Point], [w, d]: Point, top: f32) {
        let hut = outline::moved(&outline::rect(w * 0.56, d * 0.30), -w * 0.08, -d * 0.27);
        let light = outline::moved(&outline::rect(w * 0.64, d * 0.15), 0.0, d * 0.10);
        let floor = if self.pick(404, 3) == 0 { DECK } else { TURF };
        self.m.roof(o, top, 1.2, floor, self.wall);
        self.m
            .garden(o, top + 0.05, self.seed ^ 17, &[hut.clone(), light.clone()]);
        self.m.wall(&light, top, top + 0.7, self.wall);
        self.lantern(&light, top + 0.7, d * 0.06);
        let high = top + 5.6 + 0.8 * self.pick(405, 3) as f32;
        self.m.volume(&hut, top, high);
        self.m.wall(&hut, top, high, self.wall);
        self.m
            .fins(&hut, [top + 0.3, high - 0.3], 1.5, 0.26, self.wall);
        self.m.roof(&hut, high, 0.8, GRAVEL, self.wall);
        self.gear(&outline::grown(&hut, -0.4), high, &mut Vec::new());
    }

    /// Boxes of different walls that slide over each other, with gardens on what they
    /// leave open, and a black tower of marks at the corner.
    pub(super) fn boxes(&mut self) {
        let floors = self.floors().clamp(3.0, 8.0);
        let (w, d) = (self.w - 2.6, self.d - 2.6);
        let parts = if floors > 5.0 { 3 } else { 2 };
        let right = self.pick(331, 2) == 0;
        let way = if right { 1.0 } else { -1.0 };
        let first = outline::rect(w, d);
        let mut y = self.arcade(&first, 5.4, self.trim);
        self.m.volume(&first, 0.0, y);
        let mut last = first;
        let each = ((floors - 1.0) / parts as f32).max(1.0).round();
        for k in 0..parts {
            let (wide, deep) = [(0.86, 0.90), (0.78, 0.72), (0.62, 0.66)][k as usize];
            let (wide, deep) = (w * wide, d * deep);
            // Each keeps to the other end than the one below it.
            let side = if k % 2 == 0 { way } else { -way };
            let reach = [w - wide, d - deep].map(|r| r * 0.5);
            let ahead = [1.0, -0.4, 0.3][k as usize];
            // The lowest one hangs a little over the shops on two sides.
            let over = if k == 0 { 0.35 } else { 0.0 };
            let next = outline::moved(
                &outline::rect(wide, deep),
                side * (reach[0] + over),
                ahead * reach[1] + over,
            );
            self.shelf(&last, y, &next, k);
            let top = y + 0.5 + each * FLOOR;
            self.m.volume(&next, y, top);
            self.m.sheet(&next, y + 0.5, false, PALE.open(140));
            match (k + self.b.version as u32 % 2) % 3 {
                0 => {
                    self.m
                        .wall(&next, y + 0.5, top, self.trim.skin(Skin::Display));
                    self.m
                        .fins(&next, [y + 1.1, top - 0.6], 2.0, 0.28, self.wall);
                }
                1 => {
                    self.m.wall(&next, y + 0.5, top, self.face);
                }
                _ => {
                    self.m.wall(&next, y + 0.5, top, WARM);
                    self.m.fins(&next, [y + 1.1, top - 0.6], 0.8, 0.16, WARM);
                }
            }
            self.m.belt(&next, 0.36, y + 0.5, y + 1.1, self.wall);
            self.m.belt(&next, 0.36, top - 0.6, top, self.wall);
            // Every box shows one thing.
            let front = Side::of(&next, 0);
            let field = [y + 1.7, top - 1.1];
            if k == 0 && field[1] - field[0] > 5.0 {
                let high = (field[1] - field[0] - 0.7).min(9.0);
                let wide_ = high * 16.0 / 9.0;
                if wide_ < front.long * 0.62 {
                    let from = if right { 1.6 } else { front.long - 1.6 - wide_ };
                    let y = [field[0] + 0.3, field[0] + 0.3 + high];
                    self.picture(&next, [from, from + wide_], y, Piece::Wide(3), true);
                }
            } else if self.loud() > 1 {
                let columns = [Posters(1), Posters(1), Words(1)];
                let to = if right { 1.0 } else { 0.0 };
                let reach = [1.4, front.long - 1.4];
                self.boards(
                    front,
                    reach,
                    field,
                    0.46,
                    &columns[..self.loud() as usize],
                    to,
                );
            }
            y = top;
            last = next;
        }
        let floor = if self.green() { TURF } else { self.floor() };
        self.m.roof(&last, y, 1.0, floor, self.wall);
        self.machines(&outline::grown(&last, -1.2), y);
        // The tower of marks.
        let high = (y * 0.92).min(26.0);
        let at = [-way * (w * 0.5 - 1.43), d * 0.5 + 0.15];
        let plan = outline::moved(&outline::rect(2.5, 1.7), at[0], at[1]);
        self.m.wall(&plan, 0.0, high, BLACK);
        self.m.sheet(&plan, high, true, BLACK);
        let count = ((high - 3.4) / 2.2).floor() as u32;
        for (i, size) in [(0, 1.0), (1, 0.72), (3, 0.72)] {
            let side = Side::of(&plan, i);
            for k in 0..count {
                let middle = high - 1.4 - 2.2 * k as f32;
                let u = [side.long * 0.5 - size, side.long * 0.5 + size];
                let y = [middle - size, middle + size];
                self.m.print(side, u, y, LIES, Piece::Mark(11 + 5 * k));
            }
        }
    }

    /// A roof that the next box leaves partly open: a terrace behind a rail.
    fn shelf(&mut self, o: &[Point], y: f32, above: &Outline, k: u32) {
        let planted = self.b.country == Country::Singapore || self.pick(340 + k, 3) > 0;
        let floor = if planted { TURF } else { DECK };
        self.m.roof(o, y, 1.0, floor, self.trim);
        if planted {
            self.m
                .garden(o, y + 0.05, self.seed ^ 5 ^ k, std::slice::from_ref(above));
        }
        // What the box stands on.
        let foot = outline::grown(above, -0.6);
        self.m.wall(&foot, y + 0.05, y + 0.5, DARK.open(120));
    }

    /// A front of glass in a deep frame.
    pub(super) fn showroom(&mut self) {
        let floors = self.floors().clamp(2.0, 5.0);
        let (w, d) = (self.w - 1.6, self.d - 1.6);
        let deep = 1.3;
        let o = outline::moved(&outline::rect(w, d - deep), 0.0, -deep * 0.5);
        let storey = 4.4;
        let top = floors * storey + 0.6;
        self.m.volume(&o, 0.0, top);
        let glass = self.trim.skin(Skin::Display);
        let frame = if self.pick(351, 2) == 0 {
            self.wall
        } else {
            BLACK
        };
        let front = Side::of(&o, 0);
        let edge = 0.55;
        let light = [edge, w - edge];
        // What hangs between the ends of the frame does not touch them.
        let between = [edge + 0.01, w - edge - 0.01];
        self.pane(front, light, [0.0, top - 0.9], 0.0, glass);
        self.backs(&o, top);
        // The frame reaches past the glass on both sides and over it.
        self.m
            .case(front, [0.0, edge], [0.0, top], [0.0, deep], frame);
        self.m
            .case(front, [w - edge, w], [0.0, top], [0.0, deep], frame);
        self.m
            .case(front, between, [top - 0.9, top], [0.0, deep], frame);
        // Floors show as thin lines before the glass.
        for k in 1..floors as u32 {
            let at = k as f32 * storey;
            self.m.case(
                front,
                between,
                [at - 0.16, at + 0.16],
                [0.0, 0.34],
                self.trim,
            );
        }
        self.canopy(front, between, 3.2, 1.1);
        let kind = self.pick(352, 3);
        let first = storey + 0.45;
        match kind {
            // One mark as high as a floor.
            0 => {
                let half = ((top - 0.9 - first) * 0.5 - 0.2).min(w * 0.28).min(3.0);
                let middle = [w * [0.5, 0.30, 0.70][self.pick(353, 3) as usize], 0.0];
                let y = (first + top - 0.9) * 0.5;
                let u = [middle[0] - half, middle[0] + half];
                let y = [y - half, y + half];
                self.m.case(front, u, y, [0.36, 0.72], BLACK);
                let small = half - 0.14;
                let (u, y) = (
                    [middle[0] - small, middle[0] + small],
                    [(y[0] + y[1]) * 0.5 - small, (y[0] + y[1]) * 0.5 + small],
                );
                self.m.print(front, u, y, 0.72 + LIES, Piece::Mark(0));
            }
            // Posters behind the glass of the upper floors.
            1 => {
                let y = [first + 0.1, top - 1.2];
                let columns = [Posters(1), Posters(1), Posters(1), Posters(1)];
                let count = 1 + self.loud() as usize;
                let reach = [edge + 0.5, w - edge - 0.5];
                self.boards(front, reach, y, 0.60, &columns[..count], 0.5);
            }
            // A slim black field at one end.
            _ => {
                let to = self.pick(354, 2) as f32;
                let y = [first + 0.1, top - 1.2];
                let rows = ((y[1] - y[0]) / 1.6).round().max(2.0) as u32;
                let columns = [Marks(rows), Words(1)];
                let reach = [edge + 0.4, w - edge - 0.4];
                self.boards(front, reach, y, 0.60, &columns, to);
            }
        }
        self.flat_top(&o, top, frame);
    }

    /// The sides and the back of a small house: rooms behind windows, and what fronts
    /// hide, such as pipes, coolers and a stair of steel. Here and there one side is
    /// closed and carries one large picture.
    fn backs(&mut self, o: &[Point], top: f32) {
        const GROUND: f32 = 4.4;
        let skins = [Skin::Slots, Skin::Stone, Skin::Loft, Skin::Stagger];
        let skin = skins[self.pick(360, 4) as usize];
        let rooms = self.wall.skin(skin);
        let closed = [1, 3][self.pick(361, 2) as usize];
        let shows = self.pick(362, 6) < self.loud() && top > 13.0;
        let rows = ((top - GROUND) / 3.8).round().max(1.0);
        let storey = (top - GROUND) / rows;
        for i in 1..o.len() {
            let side = Side::of(o, i);
            // A shop at the corner has a window to this side as well.
            let shop = if i == 2 {
                0.0
            } else {
                4.6_f32.min(side.long * 0.5)
            };
            let (glass, rest) = if i == 1 {
                ([0.0, shop], [shop, side.long])
            } else {
                ([side.long - shop, side.long], [0.0, side.long - shop])
            };
            if shop > 0.0 {
                let shops = self.trim.skin(Skin::Shops);
                self.pane(side, glass, [0.0, GROUND], 0.0, shops);
            }
            self.pane(side, rest, [0.0, GROUND], 0.0, self.wall);
            let whole = [0.0, side.long];
            let line = [GROUND - 0.14, GROUND + 0.10];
            self.m.case(side, whole, line, [0.0, 0.14], self.trim);
            if shows && i == closed {
                self.pane(side, whole, [GROUND, top], 0.0, self.wall);
                let wide = (side.long - 2.2).min((top - GROUND - 1.8) / 1.5).min(9.0);
                let from = if i == 1 { 1.1 } else { side.long - 1.1 - wide };
                let start = before(o, i) + from;
                let y = [top - 0.9 - wide * 1.5, top - 0.9];
                self.m
                    .show(o, [start, start + wide], y, 0.30, Piece::Poster(4), false);
                continue;
            }
            self.pane(side, whole, [GROUND, top], 0.0, rooms);
            let stair = i == 2 && side.long > 9.0 && top > 14.0 && self.pick(363, 3) > 0;
            if stair {
                self.steel_stair(side, side.long - 6.0, GROUND + 0.12, rows as u32, storey);
            }
            self.pipes(side, i as u32, [GROUND, top], stair);
            // Coolers hang between the windows, floor above floor.
            let bays = (side.long / skin.layout().bay).round() as u32;
            for bay in 1..bays {
                let u = side.long * bay as f32 / bays as f32;
                let own = i as u32 * 16 + bay;
                if self.pick(own ^ 0x2400, 10) > 3 || stair && u > side.long - 7.0 {
                    continue;
                }
                for k in 0..rows as u32 {
                    if self.pick(own * 31 + k, 4) > 0 {
                        let at = side.at(u, GROUND + 0.4 + k as f32 * storey, 0.0);
                        let c = Cover::METAL.colour(0xBFC0B9);
                        self.m.cooler(at, side.out, c);
                    }
                }
            }
        }
    }

    /// A pipe for the rain at one end of a side, and at the back the duct of a kitchen.
    fn pipes(&mut self, side: Side, own: u32, [low, top]: Point, stair: bool) {
        self.m.case(
            side,
            [0.22, 0.36],
            [0.2, low - 0.16],
            [0.0, 0.13],
            self.trim,
        );
        self.m.case(
            side,
            [0.22, 0.36],
            [low + 0.12, top],
            [0.0, 0.13],
            self.trim,
        );
        if own == 2 && self.pick(364, 3) > 0 {
            let from = if stair { 0.9 } else { side.long * 0.5 - 0.35 };
            let steel = Cover::METAL.colour(0xA7ACAE);
            let u = [from, from + 0.7];
            self.m
                .case(side, u, [low + 0.4, top + 1.5], [0.06, 0.62], steel);
        }
    }

    /// A stair of steel behind a house: a deck with a rail at every floor, and a
    /// flight from each to the next.
    fn steel_stair(&mut self, side: Side, u: f32, y: f32, floors: u32, storey: f32) {
        const DEEP: f32 = 1.35;
        let steel = Cover::METAL.colour(0x5F676C);
        let whole = [u, u + 5.0];
        for k in 0..floors {
            let low = y + k as f32 * storey;
            self.m
                .case(side, whole, [low - 0.12, low], [0.0, DEEP], steel);
            for rail in [0.50, 0.98] {
                let y = [low + rail, low + rail + 0.06];
                self.m.case(side, whole, y, [DEEP - 0.05, DEEP], steel);
            }
            if k + 1 == floors {
                continue;
            }
            // Flights go up to the right and to the left by turns.
            let high = low + storey - 0.12;
            let ends = [u + 0.9, u + 4.1];
            let up = if k % 2 == 0 { [low, high] } else { [high, low] };
            let at = |k: usize, y: f32, out: f32| side.at(ends[k], up[k] + y, out);
            let (back, front) = (0.45, 1.15);
            for quad in [
                [
                    at(0, 0.0, front),
                    at(1, 0.0, front),
                    at(1, 0.0, back),
                    at(0, 0.0, back),
                ],
                [
                    at(0, -0.1, back),
                    at(1, -0.1, back),
                    at(1, -0.1, front),
                    at(0, -0.1, front),
                ],
                [
                    at(0, -0.2, front),
                    at(1, -0.2, front),
                    at(1, 0.1, front),
                    at(0, 0.1, front),
                ],
            ] {
                self.m.quad(quad, steel);
            }
        }
        // Posts hold the decks at both ends.
        let top = y + (floors as f32 - 1.0) * storey + 1.0;
        for at in [u + 0.06, u + 4.94] {
            let post = [at - 0.06, at + 0.06];
            self.m
                .case(side, post, [0.0, top], [DEEP, DEEP + 0.10], steel);
        }
    }

    /// The roof of a small house of shops.
    fn flat_top(&mut self, o: &[Point], y: f32, edge: Cover) {
        let floor = self.floor();
        self.m.roof(o, y, 0.9, floor, edge);
        let inner = outline::grown(o, -0.9);
        if outline::area(&inner) > 60.0 {
            self.machines(&inner, y);
        }
    }

    /// Two or three floors in a row along the street, each house a little different
    /// from the next, over one line of shops.
    pub(super) fn parade(&mut self) {
        let floors = self.floors().clamp(2.0, 4.0);
        let (w, d) = (self.w - 1.6, self.d - 2.4);
        let ground = 4.7;
        let whole = outline::moved(&outline::rect(w, d), 0.0, 0.2);
        self.arcade(&whole, ground, self.wall);
        self.m.volume(&whole, 0.0, ground);
        let front = Side::of(&whole, 0);
        self.canopy(front, [0.4, w - 0.4], 3.45, 1.0);
        let count = (w / 13.0).round().clamp(1.0, 4.0);
        let each = w / count;
        self.m.sheet(&whole, ground + 0.1, true, GREY);
        for k in 0..count as u32 {
            let own = self.pick(370 + k, 4);
            let x = -w * 0.5 + (k as f32 + 0.5) * each;
            let (ahead, less) = ([0.0, 0.9, 0.0, 0.5][own as usize], own % 2);
            let floors = (floors - 1.0 - less as f32 * f32::from(floors > 2.5)).max(1.0);
            let storey = 3.9;
            let plan = outline::rect(each - 0.06, d - ahead);
            let plan = outline::moved(&plan, x, 0.2 - ahead * 0.5);
            let top = ground + 0.1 + floors * storey;
            self.m.volume(&plan, ground, top);
            // The scheme, its second colour and glass take turns.
            let front = Side::of(&plan, 0);
            match (k + self.b.version as u32) % 3 {
                0 => self.m.wall(&plan, ground + 0.1, top, self.face),
                1 => {
                    let second = self.b.stuff.cover().accent();
                    self.m
                        .wall(&plan, ground + 0.1, top, second.skin(Skin::Slots));
                }
                _ => {
                    self.m.wall(&plan, ground + 0.1, top, self.wall);
                    let u = [0.7, front.long - 0.7];
                    let y = [ground + 0.75, top - 0.75];
                    self.m.case(front, u, y, [0.0, 0.30], self.trim);
                    let inside = ([u[0] + 0.25, u[1] - 0.25], [y[0] + 0.25, y[1] - 0.25]);
                    let glass = self.trim.skin(Skin::Display);
                    self.pane(front, inside.0, inside.1, 0.35, glass);
                }
            }
            // One board on every house, all at the same height.
            if self.pick(380 + k, 4) < self.loud() {
                let y = [ground + 0.80, ground + 0.1 + storey - 0.35];
                let columns = [Marks(1), Words(1)];
                let to = [0.0, 1.0][self.pick(385, 2) as usize];
                let reach = [0.8, front.long - 0.8];
                let pick = self.pick(386 + k, 2) as usize;
                self.boards(front, reach, y, 0.52, &columns[pick..=pick], to);
            }
            let floor = self.floor();
            self.m.roof(&plan, top, 0.8, floor, self.trim);
            let inner = outline::grown(&plan, -0.9);
            if outline::area(&inner) > 60.0 {
                self.machines(&inner, top);
            }
        }
    }

    /// A slim house with a shop on every floor. Their boards stand above each other on
    /// one black strip.
    pub(super) fn walkup(&mut self) {
        let floors = self.floors().clamp(3.0, 9.0);
        let (w, d) = (self.w - 1.4, self.d - 2.2);
        let o = outline::moved(&outline::rect(w, d), 0.0, 0.0);
        let ground = 4.7;
        let storey = 3.7;
        let top = ground + (floors - 1.0) * storey;
        self.m.volume(&o, 0.0, top);
        let front = Side::of(&o, 0);
        let shops = self.trim.skin(Skin::Shops);
        self.pane(front, [0.0, w], [0.0, ground], 0.0, shops);
        self.backs(&o, top);
        self.canopy(front, [0.3, w - 0.3], 3.45, 0.95);
        // The strip of boards takes one end, a frame of the wall the rest.
        let right = self.pick(391, 2) == 0;
        let strip = 1.9;
        let u = if right { [w - strip, w] } else { [0.0, strip] };
        self.m
            .case(front, u, [ground + 0.02, top + 0.9], [0.0, 0.75], BLACK);
        let half = 0.78;
        let middle = (u[0] + u[1]) * 0.5;
        for k in 0..floors as u32 - 1 {
            let y = ground + (k as f32 + 0.5) * storey + 0.1;
            let piece = Piece::Mark(3 + 7 * k);
            self.m.print(
                front,
                [middle - half, middle + half],
                [y - half, y + half],
                0.75 + LIES,
                piece,
            );
        }
        let rest = if right { [0.0, w - strip] } else { [strip, w] };
        // Lines end just before the strip.
        let line = if right {
            [0.0, w - strip - 0.01]
        } else {
            [strip + 0.01, w]
        };
        let kind = self.pick(392, 3);
        match kind {
            // Glass from side to side, a line at every floor.
            0 => {
                let glass = self.trim.skin(Skin::Display);
                self.pane(front, rest, [ground, top], 0.0, glass);
                for k in 0..=floors as u32 - 1 {
                    let at = ground + k as f32 * storey;
                    let deep = 0.42 + 0.02 * (k % 2) as f32;
                    self.m
                        .case(front, line, [at - 0.22, at + 0.22], [0.0, deep], self.wall);
                }
            }
            // The windows of the scheme.
            1 => {
                self.pane(front, rest, [ground, top], 0.0, self.face);
                self.m.case(
                    front,
                    line,
                    [ground - 0.2, ground + 0.2],
                    [0.0, 0.40],
                    self.wall,
                );
                self.m
                    .case(front, line, [top - 0.4, top], [0.0, 0.36], self.trim);
            }
            // One window over all floors in a deep frame.
            _ => {
                self.pane(front, rest, [ground, top], 0.0, self.wall);
                let glass = self.trim.skin(Skin::Display);
                let u = [rest[0] + 0.7, rest[1] - 0.7];
                let y = [ground + 0.6, top - 0.7];
                self.m.case(front, u, y, [0.0, 0.55], self.trim);
                let inside = ([u[0] + 0.3, u[1] - 0.3], [y[0] + 0.3, y[1] - 0.3]);
                self.pane(front, inside.0, inside.1, 0.60, glass);
            }
        }
        self.flat_top(&o, top, self.wall);
        // A board over the roof, where signs climb on each other.
        if self.loud() > 1 && floors > 4.0 && self.pick(393, 3) > 0 {
            let y = [
                top + 1.5,
                top + 1.5 + (rest[1] - rest[0] - 1.0) * 9.0 / 16.0,
            ];
            let u = [rest[0] + 0.5, rest[1] - 0.5];
            self.m.case(front, u, y, [-0.55, -0.25], BLACK);
            let inside = ([u[0] + 0.2, u[1] - 0.2], [y[0] + 0.12, y[1] - 0.12]);
            self.m
                .print(front, inside.0, inside.1, -0.25 + LIES, Piece::Wide(1));
            let back = [side_at(front, u[1], -0.55), side_at(front, u[0], -0.55)];
            let corners = [
                [back[0][0], y[0], back[0][1]],
                [back[1][0], y[0], back[1][1]],
                [back[1][0], y[1], back[1][1]],
                [back[0][0], y[1], back[0][1]],
            ];
            self.m.quad(corners, BLACK);
            for t in [0.2, 0.5, 0.8] {
                let at = side_at(front, u[0] + (u[1] - u[0]) * t, -0.95);
                self.m.column(at, top, y[1] - 0.5, 0.18, GREY);
            }
        }
    }
}

fn side_at(side: Side, u: f32, out: f32) -> Point {
    let [x, _, z] = side.at(u, 0.0, out);
    [x, z]
}
