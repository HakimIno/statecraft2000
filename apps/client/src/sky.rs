//! What the sky does over the town: the hour, the season, the weather, and the
//! light that follows from them. Presentation only. The simulation knows dates,
//! but no hours and no weather, and nothing here reaches it.
//!
//! The calendar passes two days in a second, far too fast for a sun. So the hour
//! has a clock of its own, and only the season comes from the date.
use crate::{
    camera::{Vec3, normalize},
    models::Country,
};
use bytemuck::{Pod, Zeroable};
use game_core::{Tick, calendar::Date, grid::Cell};
use simulation::Snapshot;
use std::f32::consts::{PI, TAU};

/// Seconds of play in an hour, by day and by night. A day takes 15 minutes.
const HOUR: [f32; 2] = [45.0, 25.0];
/// Nights are over at the first of these hours and begin at the second.
const NIGHT: [f32; 2] = [5.0, 20.0];
/// The hour at which a game opens.
const OPENING: f64 = 9.0;
/// Hours for which one kind of weather holds, unless the season changes it.
const SPELL: f64 = 2.5;
/// Below this many degrees it snows instead of raining, and snow stays.
const FREEZING: f32 = 1.5;
/// How fast the air follows the weather, per second.
const TURN: f32 = 0.28;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Weather {
    Clear,
    Cloudy,
    Rain,
    Storm,
    Fog,
    Snow,
}

impl Weather {
    pub const ALL: [Self; 6] = [
        Self::Clear,
        Self::Cloudy,
        Self::Rain,
        Self::Storm,
        Self::Fog,
        Self::Snow,
    ];

    /// What `--sky` calls it.
    pub fn named(name: &str) -> Option<Self> {
        let names = ["clear", "cloudy", "rain", "storm", "fog", "snow"];
        let at = names.iter().position(|n| *n == name)?;
        Some(Self::ALL[at])
    }

    fn air(self) -> Air {
        let [cover, rain, snow, storm, fog, wind] = match self {
            Self::Clear => [0.28, 0.0, 0.0, 0.0, 0.0, 0.30],
            Self::Cloudy => [0.74, 0.0, 0.0, 0.0, 0.0, 0.45],
            Self::Rain => [0.94, 0.62, 0.0, 0.0, 0.10, 0.55],
            Self::Storm => [1.0, 1.0, 0.0, 1.0, 0.08, 1.0],
            Self::Fog => [0.36, 0.0, 0.0, 0.0, 1.0, 0.08],
            Self::Snow => [0.90, 0.0, 0.8, 0.0, 0.16, 0.25],
        };
        Air {
            cover,
            rain,
            snow,
            storm,
            fog,
            wind,
        }
    }
}

/// An hour that the player can hold.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Hold {
    Dawn,
    Day,
    Dusk,
    Night,
}

impl Hold {
    pub const ALL: [Self; 4] = [Self::Dawn, Self::Day, Self::Dusk, Self::Night];

    fn hour(self) -> f32 {
        match self {
            Self::Dawn => 6.3,
            Self::Day => 11.0,
            Self::Dusk => 17.7,
            Self::Night => 21.5,
        }
    }
}

/// What the player asked for. `None` leaves it to the clock and the season.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Wish {
    pub hour: Option<Hold>,
    pub weather: Option<Weather>,
}

/// How much of everything is in the air, each from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Air {
    cover: f32,
    rain: f32,
    snow: f32,
    storm: f32,
    fog: f32,
    wind: f32,
}

impl Air {
    /// Go some of the way to another. Nothing falls before clouds have come.
    fn follow(&mut self, to: Self, share: f32) {
        let step = |a: &mut f32, b: f32| *a += (b - *a) * share;
        step(&mut self.cover, to.cover);
        step(&mut self.fog, to.fog);
        step(&mut self.wind, to.wind);
        let ready = smooth(0.55, 0.85, self.cover);
        step(&mut self.rain, to.rain * ready);
        step(&mut self.snow, to.snow * ready);
        step(&mut self.storm, to.storm * ready);
    }
}

/// Degrees over the year, and how likely it is to rain in each month.
struct Climate {
    mean: f32,
    swing: f32,
    rain: [f32; 12],
}

fn climate(country: Country) -> Climate {
    let (mean, swing, rain) = match country {
        Country::China => (13.0, 15.0, [22, 22, 22, 25, 28, 36, 42, 40, 28, 20, 20, 20]),
        Country::Japan => (12.5, 12.5, [25, 25, 30, 32, 34, 44, 40, 34, 42, 34, 26, 22]),
        Country::Korea => (12.0, 14.5, [25, 22, 25, 26, 28, 40, 50, 44, 30, 20, 22, 25]),
        Country::Singapore => (27.5, 0.8, [50, 38, 40, 42, 40, 36, 38, 40, 40, 44, 52, 55]),
    };
    Climate {
        mean,
        swing,
        rain: rain.map(|percent| percent as f32 / 100.0),
    }
}

impl Climate {
    /// `month` runs from 0 on 1 January to 12.
    fn degrees(&self, month: f32, hour: f32) -> f32 {
        let year = ((month - 6.7) / 12.0 * TAU).cos();
        let day = ((hour - 14.5) / 24.0 * TAU).cos();
        self.mean + self.swing * year + 3.5 * day
    }

    fn rain(&self, month: f32) -> f32 {
        // A month's figure holds in its middle.
        let at = (month - 0.5).rem_euclid(12.0);
        let (i, t) = (at as usize % 12, at.fract());
        self.rain[i] * (1.0 - t) + self.rain[(i + 1) % 12] * t
    }

    /// Whether leaves turn and fall there.
    fn has_seasons(&self) -> bool {
        self.swing > 5.0
    }
}

/// A number from 0 to 1 for each spell and question. The same every time.
fn draw(spell: i64, question: u32) -> f32 {
    let mut h = (spell as u32).wrapping_mul(0x9e37_79b9) ^ question.wrapping_mul(0x85eb_ca6b);
    h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ h >> 12).wrapping_mul(0x297a_2d39);
    (h ^ h >> 15) as f32 / u32::MAX as f32
}

/// What the season brings at an hour since the first midnight.
fn forecast(climate: &Climate, month: f32, hours: f64) -> Weather {
    let spell = ((hours - OPENING) / SPELL).floor() as i64;
    let hour = hours.rem_euclid(24.0) as f32;
    let degrees = climate.degrees(month, hour);
    // Every game opens in fine weather.
    if spell <= 0 {
        return Weather::Clear;
    }
    if draw(spell, 0) < climate.rain(month) {
        return match draw(spell, 1) {
            _ if degrees < FREEZING => Weather::Snow,
            ..0.32 if degrees > 19.0 => Weather::Storm,
            _ => Weather::Rain,
        };
    }
    match draw(spell, 2) {
        ..0.34 if (3.0..8.5).contains(&hour) => Weather::Fog,
        ..0.66 => Weather::Clear,
        _ => Weather::Cloudy,
    }
}

/// Where the town lies and the date there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub country: Country,
    pub tick: Tick,
}

impl Place {
    /// On this land and on the date of the snapshot.
    pub fn at(snapshot: &Snapshot, cell: Cell) -> Self {
        Self {
            country: Country::of(snapshot.map().land(cell).owner),
            tick: snapshot.tick(),
        }
    }

    /// From 0 on 1 January to 12.
    fn month(self) -> f32 {
        let date = Date::of(self.tick);
        f32::from(date.month - 1) + (f32::from(date.day) - 1.0) / 31.0
    }
}

/// What people on the street go by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    /// From 0 to 24.
    pub hour: f32,
    pub degrees: f32,
    /// How hard it rains or snows, from 0 to 1.
    pub falling: f32,
}

impl Moment {
    /// The late morning of [`Look::studio`].
    pub fn studio() -> Self {
        Self {
            hour: 10.5,
            degrees: 18.0,
            falling: 0.0,
        }
    }
}

/// For the interface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Report {
    pub hour: u8,
    pub minute: u8,
    pub weather: Weather,
    /// Whether the sun is down.
    pub night: bool,
    pub degrees: i32,
    pub wish: Wish,
}

pub struct Sky {
    /// Hours since the first midnight.
    hours: f64,
    place: Place,
    wish: Wish,
    weather: Weather,
    air: Air,
    /// How wet the ground is, and how much snow lies on it.
    wet: f32,
    white: f32,
}

impl Sky {
    pub fn new(place: Place) -> Self {
        Self {
            hours: OPENING,
            place,
            wish: Wish::default(),
            weather: Weather::Clear,
            air: Weather::Clear.air(),
            wet: 0.0,
            white: 0.0,
        }
    }

    /// A fine evening, for the start screen. It lasts as long as time stands still.
    pub fn evening(place: Place) -> Self {
        let mut sky = Self::held(place, 16.6, Weather::Clear);
        sky.wish.weather = Some(Weather::Clear);
        sky
    }

    /// One hour and weather that have lasted, for a picture.
    pub fn held(place: Place, hour: f32, weather: Weather) -> Self {
        let mut sky = Self {
            hours: f64::from(hour),
            weather,
            ..Self::new(place)
        };
        sky.settle();
        sky
    }

    /// Go on as if the weather had lasted.
    fn settle(&mut self) {
        self.air = self.weather.air();
        self.wet = (self.air.rain * 2.0).min(1.0);
        self.white = f32::from(u8::from(self.weather == Weather::Snow));
    }

    pub fn wish(&mut self, wish: Wish) {
        self.wish = wish;
    }

    fn hour(&self) -> f32 {
        self.hours.rem_euclid(24.0) as f32
    }

    fn degrees(&self) -> f32 {
        let c = climate(self.place.country);
        let usual = c.degrees(self.place.month(), self.hour());
        match self.weather {
            // Whoever asks for snow in July gets the cold too.
            Weather::Snow => (usual - 2.0).min(-1.0),
            Weather::Rain | Weather::Storm => (usual - 3.0).max(FREEZING + 1.0),
            Weather::Fog => usual - 1.5,
            _ => usual,
        }
    }

    /// Go on by some seconds of real time. `pace` is the speed of the game, zero
    /// on pause: the hour then stands still, and only a wish still comes true.
    pub fn advance(&mut self, place: Place, seconds: f32, pace: f32) {
        let moved = self.place.country != place.country;
        self.place = place;
        if let Some(hold) = self.wish.hour {
            // By the shorter way round.
            let gap = (hold.hour() - self.hour() + 12.0).rem_euclid(24.0) - 12.0;
            let share = 1.0 - (-1.7 * seconds).exp();
            self.hours += f64::from(if gap.abs() < 0.01 { gap } else { gap * share });
            // Never back to the fine weather that every game opens in.
            if self.hours < OPENING {
                self.hours += 24.0;
            }
        } else {
            let night = !(NIGHT[0]..NIGHT[1]).contains(&self.hour());
            self.hours += f64::from(seconds * pace / HOUR[usize::from(night)]);
        }
        let c = climate(place.country);
        let brought = || forecast(&c, place.month(), self.hours);
        self.weather = self.wish.weather.unwrap_or_else(brought);
        if moved {
            // The view flew to a town with weather of its own.
            self.settle();
        }
        let share = 1.0 - (-TURN * seconds).exp();
        self.air.follow(self.weather.air(), share);
        // What falls stays for a while.
        let falling = self.air.rain;
        self.wet += seconds
            * if falling > 0.05 {
                0.22 * falling
            } else {
                -0.045
            };
        if self.degrees() < FREEZING {
            self.white += seconds * 0.065 * self.air.snow;
        } else if self.white > 0.0 {
            self.white -= seconds * 0.075;
            self.wet += seconds * 0.12;
        }
        self.wet = self.wet.clamp(0.0, 1.0);
        self.white = self.white.clamp(0.0, 1.0);
    }

    pub fn moment(&self) -> Moment {
        Moment {
            hour: self.hour(),
            degrees: self.degrees(),
            falling: self.air.rain.max(0.6 * self.air.snow),
        }
    }

    pub fn report(&self) -> Report {
        let minutes = (self.hours * 60.0).round().rem_euclid(24.0 * 60.0) as u32;
        Report {
            hour: (minutes / 60) as u8,
            // In steps, so that the figure stays calm.
            minute: (minutes % 60 / 10 * 10) as u8,
            weather: self.weather,
            night: aloft(self.hour())[1] < 0.0,
            degrees: self.degrees().round() as i32,
            wish: self.wish,
        }
    }

    /// The light of this moment. `clock` is in seconds and times the lightning.
    pub fn look(&self, clock: f32) -> Look {
        let hour = self.hour();
        let sun = aloft(hour);
        let elevation = sun[1].asin().to_degrees();
        let tone = Tone::at(elevation);
        let air = self.air;
        // Clouds close to one sheet, which takes the colour and the sun away.
        let sheet = smooth(0.55, 0.92, air.cover);
        let dull = (0.9 * sheet).max(0.5 * air.fog);
        let dim = 1.0 - 0.22 * sheet - 0.34 * air.storm;
        let grey = |c: [f32; 3], by: f32| {
            let l = brightness(c);
            mix(c, [l * 0.94, l * 0.98, l * 1.06], by)
        };
        let day = smooth(-3.0, 8.0, elevation);
        let flash = lightning(clock) * air.storm;
        let lit = |c: [f32; 3], by: f32| [0, 1, 2].map(|i| c[i] + by * flash * BOLT[i]);

        // Snow on the ground throws the light of the sky back.
        let above = scale(
            grey(tone.above, dull),
            dim * (1.04 + self.white * (0.34 + 0.75 * sheet)),
        );
        let below = scale(grey(tone.below, dull), dim);
        let below = [0, 1, 2].map(|i| below[i] + 0.30 * self.white * above[i]);
        // Clouds and fog throw back the light of the town at night.
        let town = (1.0 - day) * (0.25 + 0.75 * sheet.max(air.fog));
        let add = |c: [f32; 3], by: f32| [0, 1, 2].map(|i| c[i] + by * town * TOWN[i]);
        let (above, below) = (add(above, 1.0), add(below, 0.6));
        let (above, below) = (lit(above, 0.55), lit(below, 0.25));
        let horizon = scale(
            grey(tone.horizon, dull),
            dim * (1.0 + 0.3 * self.white * sheet),
        );
        let horizon = add(horizon, 0.8);
        // An overcast sky is about as bright above as at its rim.
        let zenith = mix(grey(tone.zenith, dull), scale(horizon, 0.72), 0.85 * dull);
        let glow = scale(grey(tone.glow, 0.85 * dull), 1.0 - 0.35 * sheet);
        let strength = tone.strength * (1.0 - 0.94 * sheet) * (1.0 - 0.45 * air.fog);
        let bright = tone.strength / NOON.strength;
        let lift =
            |f: fn(f32, f32) -> f32| [0, 1, 2].map(|i| f(tone.light[i] * bright, tone.above[i]));
        let puffs = lift(|sun, sky| 0.95 * sun + 0.55 * sky);
        let puffs = lit(
            scale(grey(puffs, sheet), 1.0 - 0.42 * sheet - 0.25 * air.storm),
            0.9,
        );
        let shade = lift(|_, sky| 1.02 * sky);
        let shade = lit(
            scale(grey(shade, sheet), 1.0 - 0.18 * sheet - 0.35 * air.storm),
            0.5,
        );
        let shade = add(shade, 0.6);

        // One light casts shadows: the sun, or the moon once it is dark. Each
        // has faded before the other takes over.
        let sunny = elevation > MOONLIT;
        let (from, least) = if sunny {
            (sun, 11.0)
        } else {
            (moon(hour), 26.0)
        };
        let light = raised(from, f32::to_radians(least));
        let season = self.place.month();
        let seasons = climate(self.place.country).has_seasons();
        let turning = smooth(8.7, 9.7, season) * (1.0 - smooth(11.2, 11.9, season));
        let bare = smooth(10.6, 11.6, season) + 1.0 - smooth(2.2, 3.4, season);
        // Cherries and magnolias, from late March to the end of April.
        let blossom = smooth(2.5, 2.9, season) * (1.0 - smooth(3.5, 3.9, season));
        let in_season = |v: f32| if seasons { v.clamp(0.0, 1.0) } else { 0.0 };

        // Lamps go on at dusk, and also under a black sky.
        let dark = (1.0 - day)
            .max(0.75 * air.storm * sheet)
            .max(0.45 * air.fog);
        let clear = 1.0 - smooth(0.35, 0.85, air.cover);
        let [homes, work] = windows(hour);
        Look {
            sun: with(light, strength),
            sky: with(above, 0.0),
            ground: with(below, 0.0),
            tone: with(tone.light, sheet),
            zenith: with(zenith, (1.0 - smooth(-12.0, -5.0, elevation)) * clear),
            horizon: with(
                horizon,
                0.016 * air.fog.powi(2) + 0.0009 * air.rain + 0.0022 * air.snow,
            ),
            glow: with(glow, tone.near * (1.0 - 0.75 * dull)),
            disc: with(
                sun,
                smooth(-1.5, 2.0, elevation) * (1.0 - sheet) * (1.0 - 0.8 * air.fog),
            ),
            moon: with(
                moon(hour),
                smooth(2.0, 9.0, -elevation) * (1.0 - 0.96 * sheet),
            ),
            puffs: with(puffs, air.cover),
            shade: with(
                shade,
                1.0 / (1.0 + 2.2 * air.rain + 2.6 * air.snow + 5.0 * air.fog),
            ),
            fall: [self.wet, self.white, air.rain, air.snow],
            // Video walls follow the light around them. By day the sun outshines
            // them, and they come into their own at dusk.
            lamps: [
                dark,
                homes,
                work,
                0.56 - 0.18 * dark.max(1.0 - smooth(-2.0, 24.0, elevation)),
            ],
            season: [
                0.55 + 1.5 * air.wind,
                in_season(turning),
                in_season(bare),
                flash,
            ],
            spring: [blossom, 0.0, 0.0, 0.0],
        }
    }
}

/// Below this many degrees the moon is the light that casts shadows.
const MOONLIT: f32 = -5.0;
/// The light of a town on low clouds.
const TOWN: [f32; 3] = [0.060, 0.050, 0.046];
/// The colour of lightning.
const BOLT: [f32; 3] = [0.80, 0.90, 1.25];

/// How much of the sky a flash fills now, from 0 to 1.
fn lightning(clock: f32) -> f32 {
    let turn = clock / 5.5;
    let own = turn.floor() as i64;
    // Two in three turns bring one, somewhere in the turn, and it flickers.
    if draw(own, 7) > 0.66 {
        return 0.0;
    }
    let since = (turn.fract() - 0.75 * draw(own, 8)) * 5.5;
    let pulse = |from: f32, fade: f32| {
        let t = since - from;
        if t < 0.0 { 0.0 } else { (-t * fade).exp() }
    };
    (pulse(0.0, 16.0) * 0.7 + pulse(0.16, 7.0)).min(1.0)
}

/// How many homes and offices have light in their windows.
fn windows(hour: f32) -> [f32; 2] {
    const HOMES: [u8; 24] = [
        14, 8, 5, 4, 5, 12, 26, 30, 22, 16, 14, 14, 16, 16, 16, 18, 24, 36, 52, 64, 68, 62, 46, 27,
    ];
    const WORK: [u8; 24] = [
        9, 7, 6, 6, 7, 10, 18, 36, 58, 66, 68, 68, 64, 68, 68, 68, 66, 64, 58, 46, 34, 25, 18, 12,
    ];
    let (i, t) = (hour as usize % 24, hour.fract());
    let at =
        |of: [u8; 24]| (f32::from(of[i]) * (1.0 - t) + f32::from(of[(i + 1) % 24]) * t) / 100.0;
    [at(HOMES), at(WORK)]
}

/// How high the sun climbs: as if the town lay so many degrees north. A sun that
/// stays under 45 degrees gives every wall and every tree a long shadow.
const NORTH: f32 = 50.0;
/// The sun is so many degrees ahead of the compass. The game opens with a view
/// from the southeast, and in the morning the sun would stand right behind it,
/// where all shadows hide behind the buildings that cast them. Now it comes from
/// the side, and in the evening from ahead.
const AHEAD: f32 = 25.0;

/// Where the sun stands at an hour, X east, Y up and Z south. It takes the same
/// way all year: with a year in three minutes its shadows would dance.
fn aloft(hour: f32) -> Vec3 {
    let (lat, tilt) = (NORTH.to_radians(), 4.0_f32.to_radians());
    let turn = (hour - 12.0) / 12.0 * PI;
    let [x, y, z] = [
        -tilt.cos() * turn.sin(),
        lat.sin() * tilt.sin() + lat.cos() * tilt.cos() * turn.cos(),
        lat.sin() * tilt.cos() * turn.cos() - lat.cos() * tilt.sin(),
    ];
    let (s, c) = AHEAD.to_radians().sin_cos();
    [x * c - z * s, y, z * c + x * s]
}

/// The moon is always full and takes the sun's way half a day later.
fn moon(hour: f32) -> Vec3 {
    raised(aloft(hour + 12.0), 0.10)
}

/// The same way, but at least so high. Long shadows would leave the maps.
fn raised(v: Vec3, least: f32) -> Vec3 {
    let y = v[1].max(least.sin());
    let flat = v[0].hypot(v[2]).max(1e-4);
    let across = (1.0 - y * y).sqrt() / flat;
    normalize([v[0] * across, y, v[2] * across])
}

fn smooth(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

fn scale(a: [f32; 3], by: f32) -> [f32; 3] {
    a.map(|v| v * by)
}

fn brightness([r, g, b]: [f32; 3]) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn with([x, y, z]: [f32; 3], w: f32) -> [f32; 4] {
    [x, y, z, w]
}

/// The colours of a clear sky while the sun is so many degrees high.
#[derive(Clone, Copy)]
struct Tone {
    elevation: f32,
    zenith: [f32; 3],
    /// Away from the sun, and toward it.
    horizon: [f32; 3],
    glow: [f32; 3],
    /// How much of the horizon glows.
    near: f32,
    /// Light from the whole sky and from the ground.
    above: [f32; 3],
    below: [f32; 3],
    /// Straight from the sun or the moon.
    light: [f32; 3],
    strength: f32,
}

/// The light in which all models were made. Pictures for the interface keep it.
const NOON: Tone = Tone {
    elevation: 46.0,
    zenith: [0.085, 0.215, 0.52],
    horizon: [0.52, 0.66, 0.84],
    glow: [0.95, 0.86, 0.72],
    near: 0.5,
    above: [0.52, 0.62, 0.78],
    below: [0.40, 0.365, 0.31],
    light: [1.0, 0.915, 0.79],
    strength: 2.15,
};

const TONES: [Tone; 8] = [
    Tone {
        elevation: -13.0,
        zenith: [0.0040, 0.0085, 0.026],
        horizon: [0.020, 0.028, 0.055],
        glow: [0.024, 0.030, 0.056],
        near: 0.3,
        above: [0.034, 0.050, 0.098],
        below: [0.026, 0.028, 0.042],
        light: [0.60, 0.75, 1.0],
        strength: 0.14,
    },
    Tone {
        elevation: -7.0,
        zenith: [0.013, 0.033, 0.105],
        horizon: [0.070, 0.100, 0.200],
        glow: [0.34, 0.17, 0.16],
        near: 0.7,
        above: [0.080, 0.110, 0.215],
        below: [0.052, 0.056, 0.088],
        light: [0.60, 0.75, 1.0],
        strength: 0.05,
    },
    Tone {
        elevation: MOONLIT,
        zenith: [0.022, 0.050, 0.145],
        horizon: [0.085, 0.120, 0.250],
        glow: [0.62, 0.27, 0.18],
        near: 0.85,
        above: [0.100, 0.145, 0.290],
        below: [0.060, 0.068, 0.105],
        light: [0.75, 0.70, 0.85],
        strength: 0.0,
    },
    Tone {
        elevation: -1.0,
        zenith: [0.036, 0.083, 0.235],
        horizon: [0.185, 0.225, 0.390],
        glow: [1.05, 0.44, 0.20],
        near: 0.95,
        above: [0.185, 0.230, 0.390],
        below: [0.125, 0.112, 0.130],
        light: [1.0, 0.40, 0.16],
        strength: 0.10,
    },
    Tone {
        elevation: 4.0,
        zenith: [0.060, 0.135, 0.345],
        horizon: [0.33, 0.38, 0.53],
        glow: [1.40, 0.72, 0.32],
        near: 0.95,
        above: [0.250, 0.300, 0.460],
        below: [0.205, 0.160, 0.135],
        light: [1.0, 0.57, 0.28],
        strength: 2.35,
    },
    Tone {
        elevation: 12.0,
        zenith: [0.082, 0.180, 0.43],
        horizon: [0.45, 0.54, 0.68],
        glow: [1.25, 0.88, 0.54],
        near: 0.8,
        above: [0.330, 0.390, 0.520],
        below: [0.270, 0.225, 0.175],
        light: [1.0, 0.70, 0.43],
        strength: 2.75,
    },
    Tone {
        elevation: 26.0,
        zenith: [0.085, 0.205, 0.49],
        horizon: [0.52, 0.63, 0.78],
        glow: [1.02, 0.87, 0.67],
        near: 0.6,
        above: [0.350, 0.425, 0.560],
        below: [0.280, 0.245, 0.200],
        light: [1.0, 0.83, 0.62],
        strength: 2.70,
    },
    Tone {
        elevation: 46.0,
        above: [0.375, 0.460, 0.600],
        below: [0.295, 0.262, 0.215],
        light: [1.0, 0.885, 0.735],
        strength: 2.60,
        ..NOON
    },
];

impl Tone {
    fn at(elevation: f32) -> Self {
        let next = TONES.partition_point(|t| t.elevation < elevation);
        let (Some(b), Some(a)) = (TONES.get(next), TONES.get(next.wrapping_sub(1))) else {
            return TONES[next.min(TONES.len() - 1)];
        };
        let t = (elevation - a.elevation) / (b.elevation - a.elevation);
        let one = |a: f32, b: f32| a + (b - a) * t;
        Self {
            elevation,
            zenith: mix(a.zenith, b.zenith, t),
            horizon: mix(a.horizon, b.horizon, t),
            glow: mix(a.glow, b.glow, t),
            near: one(a.near, b.near),
            above: mix(a.above, b.above, t),
            below: mix(a.below, b.below, t),
            light: mix(a.light, b.light, t),
            strength: one(a.strength, b.strength),
        }
    }
}

/// What the shaders know of the sky. Matches `Look` in `globals.wgsl`, which
/// tells what each fourth number means.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Look {
    pub sun: [f32; 4],
    pub sky: [f32; 4],
    pub ground: [f32; 4],
    pub tone: [f32; 4],
    pub zenith: [f32; 4],
    pub horizon: [f32; 4],
    pub glow: [f32; 4],
    pub disc: [f32; 4],
    pub moon: [f32; 4],
    pub puffs: [f32; 4],
    pub shade: [f32; 4],
    pub fall: [f32; 4],
    pub lamps: [f32; 4],
    pub season: [f32; 4],
    pub spring: [f32; 4],
}

impl Look {
    /// The late morning in which all models were made: for pictures of the
    /// interface, and for captures and measurements that ask for no other hour.
    pub fn studio() -> Self {
        let sun = normalize(crate::scene::SUN);
        Self {
            sun: with(sun, NOON.strength),
            sky: with(NOON.above, 0.0),
            ground: with(NOON.below, 0.0),
            tone: with(NOON.light, 0.0),
            zenith: with(NOON.zenith, 0.0),
            horizon: with(NOON.horizon, 0.0),
            glow: with(NOON.glow, NOON.near),
            disc: with(sun, 1.0),
            moon: [0.0, 1.0, 0.0, 0.0],
            puffs: [1.30, 1.25, 1.16, 0.355],
            shade: [0.60, 0.67, 0.77, 1.0],
            fall: [0.0; 4],
            lamps: [0.0, 0.2, 0.68, 1.0],
            season: [1.0, 0.0, 0.0, 0.0],
            spring: [1.0, 0.0, 0.0, 0.0],
        }
    }

    /// Toward the light that casts shadows.
    pub fn toward(&self) -> Vec3 {
        [self.sun[0], self.sun[1], self.sun[2]]
    }

    /// Whether street lamps and headlights are on.
    pub fn dark(&self) -> bool {
        self.lamps[0] > 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(country: Country, tick: u64) -> Place {
        Place {
            country,
            tick: Tick::ZERO.checked_add(tick).unwrap(),
        }
    }

    /// Ticks from the first day to the middle of a month in 2001.
    fn month(number: u64) -> u64 {
        (366 + (number - 1) * 30 + 15) * 10
    }

    fn at(hour: f32, weather: Weather) -> Look {
        Sky::held(place(Country::China, 0), hour, weather).look(0.0)
    }

    #[test]
    fn the_sun_rises_in_the_east_and_sets_in_the_west() {
        assert!(aloft(7.0)[0] > 0.5 && aloft(17.0)[0] < -0.5);
        assert!(aloft(12.0)[2] > 0.3 && aloft(12.0)[1] > 0.6);
        // Low enough for shadows at noon, too.
        assert!(aloft(12.0)[1].asin().to_degrees() < 45.0);
        assert!(aloft(0.0)[1] < -0.5);
        let up = |h: f32| aloft(h)[1] > 0.0;
        assert!(!up(5.5) && up(6.0) && up(18.0) && !up(18.5));
        for quarter in 0..96 {
            let v = aloft(quarter as f32 / 4.0);
            assert!((crate::camera::dot(v, v) - 1.0).abs() < 1e-5);
        }
    }

    #[test]
    fn light_changes_without_a_jump_all_day_and_never_grazes_the_ground() {
        for weather in Weather::ALL {
            let mut before = at(0.0, weather);
            for step in 1..=24 * 60 {
                let now = at(step as f32 / 60.0, weather);
                let pairs =
                    |l: &Look| -> Vec<f32> { bytemuck::cast_slice::<Look, f32>(&[*l]).to_vec() };
                // The first three numbers are the way to the sun or the moon.
                // It may jump while neither shines.
                let still = now.sun[3] < 0.02 && before.sun[3] < 0.02;
                let from = if still { 3 } else { 0 };
                for (i, (a, b)) in pairs(&before)
                    .iter()
                    .zip(pairs(&now))
                    .enumerate()
                    .skip(from)
                {
                    assert!(
                        (a - b).abs() < 0.12,
                        "{weather:?} {step} min, number {i}: {a} {b}"
                    );
                    assert!(b.is_finite());
                }
                assert!(now.sun[1] > 0.18, "{step}");
                before = now;
            }
        }
    }

    #[test]
    fn nights_are_dark_and_lit_and_days_are_neither() {
        let (noon, midnight) = (at(12.0, Weather::Clear), at(0.0, Weather::Clear));
        assert!(noon.sun[3] > 10.0 * midnight.sun[3] && midnight.sun[3] > 0.1);
        assert!(!noon.dark() && midnight.lamps[0] == 1.0);
        assert!(midnight.zenith[3] > 0.9 && noon.zenith[3] == 0.0, "stars");
        assert!(
            at(12.0, Weather::Storm).dark(),
            "lamps burn under a black sky"
        );
        assert!(at(20.0, Weather::Clear).lamps[1] > at(3.0, Weather::Clear).lamps[1]);
        // Clouds take the shadows away, not all of the light.
        let dull = at(12.0, Weather::Rain);
        assert!(dull.sun[3] < 0.3 && dull.sky[0] > 0.3);
    }

    #[test]
    fn a_day_takes_a_quarter_of_an_hour_and_stands_still_on_pause() {
        let home = place(Country::China, 0);
        let mut sky = Sky::new(home);
        let start = sky.hours;
        for _ in 0..60 * 15 * 10 {
            sky.advance(home, 0.1, 1.0);
        }
        assert!((sky.hours - start - 24.0).abs() < 0.1, "{}", sky.hours);
        let paused = sky.hours;
        sky.advance(home, 30.0, 0.0);
        assert_eq!(sky.hours, paused);
    }

    #[test]
    fn a_wish_comes_true_on_pause_too_and_ends_when_taken_back() {
        let home = place(Country::China, month(7));
        let mut sky = Sky::new(home);
        sky.wish(Wish {
            hour: Some(Hold::Night),
            weather: Some(Weather::Snow),
        });
        for _ in 0..600 {
            sky.advance(home, 0.05, 0.0);
        }
        let shown = sky.report();
        assert_eq!((shown.hour, shown.minute), (21, 30));
        assert!(shown.night && shown.degrees < 0, "{shown:?}");
        assert!(sky.white > 0.5 && sky.air.snow > 0.7);
        let held = sky.hours;
        sky.wish(Wish::default());
        for _ in 0..900 {
            sky.advance(home, 0.05, 1.0);
        }
        assert!(
            sky.report().degrees > 10 && sky.white == 0.0,
            "July is back"
        );
        assert!(sky.hours > held + 1.0, "and time goes on");
    }

    #[test]
    fn weather_follows_the_season_and_the_country() {
        let year = |country, number| {
            let c = climate(country);
            let month = place(country, month(number)).month();
            let hours = (0..2_000).map(|i| OPENING + f64::from(i) * SPELL);
            let all: Vec<Weather> = hours.map(|h| forecast(&c, month, h)).collect();
            move |kind: Weather| all.iter().filter(|w| **w == kind).count()
        };
        for country in [Country::China, Country::Japan, Country::Korea] {
            assert!(year(country, 1)(Weather::Snow) > 150, "{country:?}");
            assert_eq!(year(country, 7)(Weather::Snow), 0);
            assert!(year(country, 7)(Weather::Storm) > 100);
        }
        for number in 1..=12 {
            let own = year(Country::Singapore, number);
            assert_eq!(own(Weather::Snow), 0);
            assert!(own(Weather::Rain) > 300 && own(Weather::Clear) > 300);
        }
        let opening = forecast(&climate(Country::China), 0.0, OPENING);
        assert_eq!(opening, Weather::Clear);
    }

    #[test]
    fn snow_lies_until_it_thaws_and_streets_dry_after_rain() {
        let winter = place(Country::China, month(1));
        let mut sky = Sky::held(winter, 12.0, Weather::Snow);
        sky.wish.weather = Some(Weather::Clear);
        for _ in 0..200 {
            sky.advance(winter, 0.05, 0.0);
        }
        assert!(
            sky.air.snow < 0.1 && sky.white == 1.0,
            "it stays in the cold"
        );
        let spring = place(Country::China, month(4));
        for _ in 0..300 {
            sky.advance(spring, 0.05, 0.0);
        }
        assert!(sky.white == 0.0 && sky.wet > 0.5, "and thaws");
        for _ in 0..600 {
            sky.advance(spring, 0.05, 0.0);
        }
        assert_eq!(sky.wet, 0.0);
    }

    #[test]
    fn another_country_has_weather_of_its_own_at_once() {
        let mut sky = Sky::held(place(Country::Korea, month(1)), 12.0, Weather::Snow);
        sky.advance(place(Country::Singapore, month(1)), 0.02, 1.0);
        assert!(sky.white == 0.0 && sky.report().degrees > 20);
    }

    #[test]
    fn rain_waits_for_the_clouds() {
        let summer = place(Country::Japan, month(6));
        let mut sky = Sky::held(summer, 12.0, Weather::Clear);
        sky.wish.weather = Some(Weather::Rain);
        while sky.air.rain < 0.1 {
            sky.advance(summer, 0.05, 1.0);
        }
        assert!(sky.air.cover > 0.6);
    }

    #[test]
    fn lightning_is_short_and_comes_back() {
        let flashes: Vec<f32> = (0..6_000).map(|i| lightning(i as f32 / 60.0)).collect();
        let bright = flashes.iter().filter(|f| **f > 0.3).count();
        assert!((100..1_500).contains(&bright), "{bright}");
        let starts = flashes.windows(2).filter(|w| w[1] - w[0] > 0.3).count();
        assert!(starts >= 8, "{starts}");
        assert_eq!(at(12.0, Weather::Rain).season[3], 0.0);
    }
}
