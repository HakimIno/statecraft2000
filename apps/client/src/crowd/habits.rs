//! When the people of each country are out, and who they are. The hour, the warmth
//! and the rain change both. Presentation only: nothing here knows a resident.
use crate::{
    models::{Country, Pose},
    people::Person,
    sky::Moment,
    traffic::smooth,
};

/// The most people on a sidewalk, against those of a usual late morning.
pub const MOST: f32 = 2.8;

/// From 0 below one value to 1 above another.
fn ramp(from: f32, to: f32, v: f32) -> f32 {
    smooth((v - from) / (to - from))
}

/// 1 between two hours and 0 away from them. Nobody looks at the minute. Hours after
/// midnight belong to the evening before, so they go on after 24.
fn during(hour: f32, from: f32, to: f32) -> f32 {
    let hour = if hour < 4.0 { hour + 24.0 } else { hour };
    ramp(from - 0.25, from + 0.25, hour) * (1.0 - ramp(to - 0.25, to + 0.25, hour))
}

impl Country {
    /// People on the sidewalks at each full hour, in percent of a usual late morning.
    fn rhythm(self) -> [u16; 24] {
        match self {
            // Up early and out again after dinner.
            Self::China => [
                6, 4, 3, 3, 6, 30, 85, 170, 220, 120, 100, 110, 150, 110, 90, 95, 120, 190, 220,
                190, 175, 110, 45, 15,
            ],
            // Everyone to work at once, and home as late as the last train.
            Self::Japan => [
                15, 5, 3, 3, 4, 10, 45, 170, 270, 140, 100, 105, 150, 110, 95, 100, 120, 170, 230,
                200, 160, 130, 90, 45,
            ],
            // Out for lunch together, and out late.
            Self::Korea => [
                50, 28, 12, 6, 5, 10, 30, 110, 230, 150, 100, 115, 200, 130, 100, 105, 120, 160,
                230, 200, 180, 165, 125, 85,
            ],
            // Inside in the heat of the afternoon, out in the cool of the evening.
            Self::Singapore => [
                18, 8, 4, 3, 4, 14, 60, 160, 220, 130, 105, 110, 180, 115, 70, 65, 90, 150, 230,
                215, 180, 135, 70, 35,
            ],
        }
    }

    /// People on the sidewalks now, against a usual late morning: from 0 to [`MOST`].
    pub fn bustle(self, now: &Moment) -> f32 {
        let hours = self.rhythm();
        let (h, t) = (now.hour as usize % 24, now.hour.fract());
        let usual = f32::from(hours[h]) * (1.0 - t) + f32::from(hours[(h + 1) % 24]) * t;
        let rain = 1.0 - 0.6 * now.falling;
        let frost = 1.0 - 0.25 * (1.0 - ramp(-8.0, 2.0, now.degrees));
        (usual / 100.0 * rain * frost).min(MOST)
    }

    /// Who lives here, and how often one sees them on the street.
    fn people(self) -> &'static [(Person, u8)] {
        use Person::*;
        match self {
            Self::China => &[
                (Student, 9),
                (Clerk, 6),
                (Casual, 13),
                (Engineer, 10),
                (Puffer, 7),
                (Builder, 5),
                (Grandfather, 7),
                (Dress, 8),
                (Manager, 7),
                (Trench, 4),
                (Jumper, 7),
                (Runner, 5),
                (Gardener, 5),
                (Grandmother, 8),
                (Schoolgirl, 4),
                (Schoolboy, 4),
            ],
            Self::Japan => &[
                (Student, 7),
                (Clerk, 16),
                (Casual, 8),
                (Engineer, 5),
                (Puffer, 4),
                (Builder, 3),
                (Grandfather, 7),
                (Dress, 7),
                (Manager, 9),
                (Trench, 8),
                (Jumper, 9),
                (Runner, 4),
                (Gardener, 3),
                (Grandmother, 7),
                (Schoolgirl, 5),
                (Schoolboy, 5),
            ],
            Self::Korea => &[
                (Student, 12),
                (Clerk, 8),
                (Casual, 10),
                (Engineer, 9),
                (Puffer, 9),
                (Builder, 3),
                (Grandfather, 4),
                (Dress, 9),
                (Manager, 8),
                (Trench, 9),
                (Jumper, 12),
                (Runner, 4),
                (Gardener, 2),
                (Grandmother, 6),
                (Schoolgirl, 4),
                (Schoolboy, 4),
            ],
            // Never cold enough for a quilted jacket or a coat.
            Self::Singapore => &[
                (Student, 7),
                (Clerk, 5),
                (Casual, 18),
                (Engineer, 14),
                (Builder, 6),
                (Grandfather, 5),
                (Dress, 14),
                (Manager, 9),
                (Jumper, 4),
                (Runner, 8),
                (Gardener, 5),
                (Grandmother, 5),
                (Schoolgirl, 5),
                (Schoolboy, 5),
            ],
        }
    }

    /// Someone on the street now, by a number of their own.
    pub fn passer(self, now: &Moment, own: u64) -> Person {
        self.one_of(now, own, |_| true)
    }

    /// The same among some only.
    pub fn one_of(self, now: &Moment, own: u64, fits: impl Fn(Person) -> bool) -> Person {
        let weight = |&(person, share): &(Person, u8)| {
            let there = f32::from(u8::from(fits(person)));
            there * f32::from(share) * person.hours(self, now.hour) * person.wears(now.degrees)
        };
        let all = self.people();
        let total: f32 = all.iter().map(weight).sum();
        let mut pick = (own >> 40) as f32 / (1 << 24) as f32 * total;
        for one in all {
            pick -= weight(one);
            if pick < 0.0 {
                return one.0;
            }
        }
        // Rounding left nobody. T-shirts are always about.
        Person::Casual
    }

    /// The share of places of a kind that someone has taken now.
    pub fn stays(self, pose: Pose, now: &Moment) -> f32 {
        let h = now.hour;
        let dry = 1.0 - now.falling;
        // Builders begin early and eat at noon.
        let shift = dry * (during(h, 7.25, 11.75) + during(h, 13.0, 17.5));
        let usual = self.bustle(now).min(1.0);
        match (pose, self) {
            (Pose::Stand, _) => usual,
            // Nobody sits down in the rain or the cold, nor in the heat of a noon in
            // Singapore.
            (Pose::Sit, _) => {
                let mild =
                    ramp(1.0, 13.0, now.degrees) * (1.0 - 0.5 * ramp(29.0, 34.0, now.degrees));
                0.75 * dry * usual * mild * during(h, 7.0, 21.5)
            }
            // Until the last bus.
            (Pose::Wait, _) => (0.62 * self.bustle(now)).min(1.0) * during(h, 5.25, 24.0),
            (Pose::Talk(talk), _) if talk.works => shift + 0.6 * dry * during(h, 11.75, 13.0),
            (Pose::Talk(_), _) => {
                0.8 * dry
                    * usual
                    * (0.4 + 0.6 * ramp(-4.0, 8.0, now.degrees))
                    * during(h, 6.5, 23.0)
            }
            // While the shops are open.
            (Pose::Browse, _) => (0.5 * self.bustle(now)).min(1.0) * during(h, 9.75, 21.5),
            (Pose::Sweep, _) => {
                dry * (during(h, 5.0, 8.75)
                    + 0.3 * during(h, 8.75, 11.5)
                    + 0.2 * during(h, 14.0, 17.0))
            }
            (Pose::Hammer | Pose::Watch, _) => shift,
            // Before breakfast, and on the squares of China after dinner.
            (Pose::Dance, Self::China) => {
                dry * (0.1 * during(h, 9.0, 18.0) + during(h, 6.0, 8.5) + during(h, 18.5, 21.5))
            }
            (Pose::Dance, _) => dry * (0.6 * during(h, 6.0, 9.0) + 0.5 * during(h, 16.0, 19.5)),
            (Pose::Play, _) => dry * (0.35 * during(h, 9.5, 15.0) + during(h, 15.0, 19.0)),
        }
        .min(1.0)
    }
}

impl Person {
    /// How often someone like this is out at an hour, against others.
    fn hours(self, country: Country, hour: f32) -> f32 {
        let at = |from, to| during(hour, from, to);
        match self {
            Self::Schoolgirl | Self::Schoolboy => {
                // Lessons go on after school in South Korea.
                let late = if country == Country::Korea {
                    22.0
                } else {
                    19.5
                };
                3.2 * at(7.0, 8.3)
                    + 0.1 * at(8.3, 15.0)
                    + 2.6 * at(15.0, 17.5)
                    + 0.7 * at(17.5, late)
            }
            Self::Clerk | Self::Manager => {
                let late = if country == Country::Japan { 1.6 } else { 0.4 };
                1.8 * at(6.5, 9.3)
                    + 0.6 * at(9.3, 11.8)
                    + 1.5 * at(11.8, 13.2)
                    + 0.6 * at(13.2, 17.5)
                    + 1.8 * at(17.5, 20.0)
                    + late * at(20.0, 25.0)
            }
            Self::Runner => 2.6 * at(5.0, 7.5) + 0.4 * at(7.5, 18.0) + 1.6 * at(18.0, 21.5),
            Self::Grandfather | Self::Grandmother | Self::Gardener => {
                let dance = if country == Country::China { 1.4 } else { 0.4 };
                2.4 * at(4.5, 7.5) + 1.2 * at(7.5, 17.5) + dance * at(17.5, 21.5)
            }
            Self::Builder => {
                2.2 * at(5.5, 7.8)
                    + 0.5 * at(7.8, 11.5)
                    + 1.4 * at(11.5, 13.0)
                    + 0.5 * at(13.0, 16.5)
                    + 1.8 * at(16.5, 18.5)
            }
            Self::Student => 1.0 + 0.7 * at(16.0, 25.0),
            _ => 1.0,
        }
    }

    /// How often one dresses like this at so many degrees, against others.
    fn wears(self, degrees: f32) -> f32 {
        let above = |from, to| ramp(from, to, degrees);
        match self {
            Self::Puffer => 4.5 * (1.0 - above(2.0, 14.0)),
            Self::Trench => 1.6 * above(-6.0, 5.0) * (1.0 - above(14.0, 21.0)),
            Self::Jumper => 1.0 - 0.85 * above(20.0, 27.0),
            Self::Student => 1.0 - 0.6 * above(23.0, 29.0),
            Self::Clerk | Self::Grandfather => 1.0 - 0.45 * above(24.0, 30.0),
            Self::Casual => 0.06 + 1.1 * above(9.0, 19.0),
            Self::Dress => 0.04 + 1.4 * above(12.0, 23.0),
            Self::Gardener => 0.06 + above(10.0, 20.0),
            Self::Runner => 0.3 + 0.7 * above(0.0, 12.0),
            _ => 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::traffic::scramble;
    use std::collections::HashMap;

    fn at(hour: f32, degrees: f32) -> Moment {
        Moment {
            hour,
            degrees,
            falling: 0.0,
        }
    }

    /// The share of each kind among many who pass, in percent.
    fn passers(country: Country, now: &Moment) -> HashMap<Person, f32> {
        const ALL: u64 = 20_000;
        let mut out = HashMap::new();
        for own in 0..ALL {
            *out.entry(country.passer(now, scramble(own))).or_default() += 100.0 / ALL as f32;
        }
        out
    }

    fn of(all: &HashMap<Person, f32>, who: &[Person]) -> f32 {
        who.iter().filter_map(|p| all.get(p)).sum()
    }

    #[test]
    fn streets_fill_in_the_morning_and_empty_at_night() {
        for country in Country::ALL {
            let bustle = |hour: f32| country.bustle(&at(hour, 20.0));
            assert!((0.95..1.2).contains(&bustle(10.5)), "{country:?}");
            assert!(bustle(8.0) > 2.0 && bustle(18.0) > 2.0, "{country:?}");
            assert!(bustle(3.0) < 0.1, "{country:?}");
            for quarter in 0..96 {
                let hour = quarter as f32 / 4.0;
                let (a, b) = (bustle(hour), bustle((hour + 0.25) % 24.0));
                assert!((0.0..=MOST).contains(&a), "{country:?} {hour}");
                assert!((a - b).abs() < 0.4, "{country:?} jumps at {hour}");
            }
        }
        // Each keeps hours of its own.
        let bustle = |c: Country, hour: f32| c.bustle(&at(hour, 25.0));
        use Country::*;
        for other in [China, Japan, Singapore] {
            assert!(bustle(Korea, 0.5) > 2.0 * bustle(other, 0.5));
        }
        for other in [Japan, Korea, Singapore] {
            assert!(bustle(China, 6.0) > 1.3 * bustle(other, 6.0));
            assert!(bustle(Japan, 8.0) > 1.15 * bustle(China, 8.0));
        }
        assert!(bustle(Singapore, 15.0) < 0.75 * bustle(Japan, 15.0));
    }

    #[test]
    fn rain_and_frost_keep_people_inside() {
        for country in Country::ALL {
            let dry = at(12.0, 15.0);
            let wet = Moment {
                falling: 1.0,
                ..dry
            };
            assert!(country.bustle(&wet) < 0.5 * country.bustle(&dry));
            assert!(country.bustle(&at(12.0, -10.0)) < country.bustle(&dry));
            for pose in [
                Pose::Dance,
                Pose::Play,
                Pose::Sit,
                Pose::Sweep,
                Pose::Hammer,
            ] {
                assert_eq!(country.stays(pose, &wet), 0.0, "{pose:?}");
            }
            // The bus still comes.
            assert!(country.stays(Pose::Wait, &wet) > 0.1);
            assert!(country.stays(Pose::Sit, &at(12.0, -10.0)) < 0.05);
        }
    }

    #[test]
    fn who_is_out_follows_the_country_the_hour_and_the_warmth() {
        use Country::*;
        use Person::*;
        let office = [Clerk, Manager];
        let children = [Schoolgirl, Schoolboy];
        let old = [Grandfather, Grandmother];
        for country in Country::ALL {
            let who = |hour| passers(country, &at(hour, 20.0));
            assert!(
                of(&who(8.0), &office) > of(&who(15.0), &office),
                "{country:?}"
            );
            assert!(of(&who(16.0), &children) > 8.0, "{country:?}");
            assert!(of(&who(11.0), &children) < 2.0, "{country:?}");
            assert_eq!(of(&who(2.0), &children), 0.0, "{country:?}");
            assert!(of(&who(6.0), &old) > of(&who(13.0), &old), "{country:?}");
        }
        let morning = |country| passers(country, &at(8.0, 16.0));
        assert!(of(&morning(Japan), &[Clerk]) > 1.6 * of(&morning(China), &[Clerk]));
        let winter = passers(Korea, &at(12.0, -5.0));
        assert!(of(&winter, &[Puffer]) > 25.0, "{winter:?}");
        assert!(of(&winter, &[Casual, Dress, Gardener]) < 5.0, "{winter:?}");
        let summer = passers(Korea, &at(12.0, 28.0));
        assert_eq!(of(&summer, &[Puffer, Trench]), 0.0);
        // Not even a cold day brings coats to Singapore.
        let cold = passers(Singapore, &at(12.0, 5.0));
        assert_eq!(of(&cold, &[Puffer, Trench]), 0.0);
        // Late in the evening, clerks of Japan are still on their way home.
        let late = |country| of(&passers(country, &at(22.0, 18.0)), &[Clerk]);
        assert!(late(Japan) > 3.0 * late(Korea));
    }

    #[test]
    fn everyone_who_stays_has_hours_of_their_own() {
        let talk = |works| {
            Pose::Talk(crate::models::Talk {
                group: 1,
                one: 0,
                of: 2,
                works,
            })
        };
        let all = [
            Pose::Stand,
            Pose::Dance,
            Pose::Play,
            Pose::Sit,
            talk(false),
            talk(true),
            Pose::Browse,
            Pose::Wait,
            Pose::Sweep,
            Pose::Hammer,
            Pose::Watch,
        ];
        for country in Country::ALL {
            let level = |pose, hour| country.stays(pose, &at(hour, 20.0));
            for pose in all {
                for quarter in 0..96 {
                    let level = level(pose, quarter as f32 / 4.0);
                    assert!((0.0..=1.0).contains(&level), "{pose:?} {level}");
                }
                assert!(level(pose, 3.0) < 0.1, "{pose:?} at night");
            }
            // Builders eat at noon, together.
            assert!(level(Pose::Hammer, 10.0) > 0.9 && level(Pose::Hammer, 12.4) < 0.1);
            assert!(level(talk(true), 12.4) > 0.4);
            // Streets are swept before the shops open.
            assert!(level(Pose::Sweep, 7.0) > 0.9 && level(Pose::Browse, 7.0) == 0.0);
            assert!(level(Pose::Browse, 18.0) > 0.8 && level(Pose::Sweep, 18.0) == 0.0);
            assert!(level(Pose::Wait, 8.0) > 0.9 && level(Pose::Sit, 13.0) > 0.4);
        }
    }

    #[test]
    fn squares_dance_after_dinner_in_china_alone() {
        let evening = at(20.0, 20.0);
        assert!(Country::China.stays(Pose::Dance, &evening) > 0.9);
        for other in [Country::Japan, Country::Korea, Country::Singapore] {
            assert!(other.stays(Pose::Dance, &evening) < 0.1);
        }
        for country in Country::ALL {
            for pose in [Pose::Stand, Pose::Dance, Pose::Play] {
                assert!(country.stays(pose, &at(3.0, 15.0)) < 0.1);
                let all_day = (0..24).map(|h| country.stays(pose, &at(h as f32, 15.0)));
                assert!(all_day.into_iter().all(|s| (0.0..=1.0).contains(&s)));
            }
            // As full as ever on the morning of all captures.
            assert_eq!(country.stays(Pose::Stand, &Moment::studio()), 1.0);
        }
    }
}
