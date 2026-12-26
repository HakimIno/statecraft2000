//! Which building stands on a site. Choices follow the place and stay the same
//! for ever; a building too much like one nearby gives way to another one.
use super::{
    Blueprint,
    form::Form,
    site::{Purpose, Site},
    style::{self, Offer, Scheme},
};
use crate::{companies::Paint, models::Country};
use game_core::commands::Store;

/// A building on its site, ready to be drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Choice {
    pub blueprint: Blueprint,
    pub paint: Paint,
}

/// Cells along each side of an area that one builder of homes plans whole.
const ESTATE: u32 = 4;
/// Cells along each side of an area where a store of one kind looks the same.
const BLOCK: u32 = 6;
/// How far away two buildings can be seen together, in metres.
const NEAR: f32 = 110.0;
/// Neighbours may be this much alike.
const ALIKE: f32 = 0.42;
const TRIES: u32 = 12;
/// So many jobs around make a place lively. Video walls and buildings that are
/// one screen stand there and nowhere else: a town has one bright heart, which
/// quiet streets around it set off.
pub const LIVELY: u32 = 1000;
/// Cells along each side of a quarter. One in three of a town that a player
/// builds is lively.
const QUARTER: u32 = 12;
/// Storeys come in steps, so that buildings can share meshes. The most of them
/// still stay below what culling allows for.
pub const STOREYS: [u8; 10] = [3, 4, 6, 8, 11, 14, 18, 21, 24, 28];

fn hash(x: u32, z: u32, salt: u32) -> u32 {
    let h =
        x.wrapping_mul(0x9e37_79b9) ^ z.wrapping_mul(0x85eb_ca6b) ^ salt.wrapping_mul(0xc2b2_ae35);
    let h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    let h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^ (h >> 15)
}

fn one<T>(from: &[T], hash: u32) -> &T {
    &from[hash as usize % from.len()]
}

/// How alike two buildings look, from 0 to 1. Outline counts most, then walls
/// and colour, then height and footprint.
pub fn likeness(a: &Choice, b: &Choice) -> f32 {
    let (p, q) = (&a.blueprint, &b.blueprint);
    let same = |yes: bool, weight: f32| if yes { weight } else { 0.0 };
    let share = |a: f32, b: f32| a.min(b) / a.max(b).max(1.0);
    let floors = share(p.floors.into(), q.floors.into());
    let wide = share(p.size[0].into(), q.size[0].into());
    let tone = |c: u32| [c >> 16 & 255, c >> 8 & 255, c & 255].map(|v| v as f32);
    let (c, d) = (tone(a.paint.wall), tone(b.paint.wall));
    let away: f32 = (0..3).map(|i| (c[i] - d[i]).abs()).sum::<f32>() / 765.0;
    same(p.form == q.form, 0.32)
        + same(p.form == q.form && p.version == q.version, 0.08)
        + same(p.skin == q.skin, 0.15)
        + same(p.stuff == q.stuff, 0.07)
        + 0.14 * (1.0 - (away * 5.0).min(1.0))
        + 0.14 * ((floors - 0.5) * 2.0).max(0.0)
        + 0.10 * ((wide - 0.5) * 2.0).max(0.0)
}

fn weighted(offers: &[&'static Offer], hash: u32) -> &'static Offer {
    let whole: u32 = offers.iter().map(|o| o.weight).sum();
    let mut left = hash % whole.max(1);
    for o in offers {
        if left < o.weight {
            return o;
        }
        left -= o.weight;
    }
    offers[0]
}

/// How high a building is. Its storeys follow how many people a lot holds and
/// how busy the place is, but no tower is a needle.
fn storeys(site: &Site, form: Form, skin_storey: f32, h: u32) -> u8 {
    if site.purpose == Purpose::Shops {
        return floors_of_shops(form, site.ground.size, h);
    }
    let each = site.people as f32 / site.cells.len() as f32;
    let busy = site.around[0] as f32 + 0.5 * site.around[1] as f32;
    let spread = (h % 100) as f32 / 100.0;
    let wanted = match site.purpose {
        // The middle of the town rises above all, with a few peaks.
        Purpose::Work if each >= 100.0 => 10.0 + (busy / 130.0).min(12.0) + 11.0 * spread * spread,
        Purpose::Work => 4.0 + (busy / 260.0).min(5.0) + 8.0 * spread * spread,
        Purpose::Homes if each > 14.0 => 8.0 + 12.0 * spread * spread,
        Purpose::Homes | Purpose::Shops => 4.0 + 4.0 * spread,
    };
    let wanted = match form {
        Form::Crystal | Form::Taper | Form::Twins | Form::Lattice => wanted + 4.0,
        Form::Twist | Form::Beacon | Form::Pagoda | Form::Skydeck => wanted + 8.0,
        Form::Sail | Form::Waist | Form::Portal => wanted + 6.0,
        // A globe on a base of shops, or two high on a mast.
        Form::Orb => [4.0, 24.0][usize::from(busy > 900.0 && spread > 0.4)],
        Form::Capsule => wanted.clamp(6.0, 14.0),
        Form::Mall => 4.0 + 2.0 * spread,
        Form::Court => wanted * 0.6,
        _ => wanted,
    };
    let [w, d] = site.ground.size;
    // Towers on a base are narrower than their site.
    let shaft = match form {
        Form::Podium => [(w * 0.66).min(27.0), d * 0.9],
        Form::Twins => [w * 0.36, d],
        _ => [w, d],
    };
    let side = 0.65 * shaft[0].min(shaft[1]) + 0.35 * shaft[0].max(shaft[1]).min(32.0);
    // A landmark may be a slimmer one.
    let landmark = matches!(
        form,
        Form::Twist | Form::Beacon | Form::Pagoda | Form::Waist | Form::Sail | Form::Orb
    );
    let slim = if landmark { 6.0 } else { 4.0 } + 2.0 * (h >> 8 & 255) as f32 / 255.0;
    let most = (side * slim).min(112.0) / skin_storey;
    let floors = wanted.min(most).max(3.0);
    let off = |s: &&u8| (f32::from(**s) - floors).abs();
    *STOREYS
        .iter()
        .min_by(|a, b| off(a).total_cmp(&off(b)))
        .expect("a step")
}

/// The floors of a shop or a store. People climb a few of them, and more where a
/// store is large enough for escalators.
fn floors_of_shops(form: Form, [w, d]: [f32; 2], h: u32) -> u8 {
    let large = u32::from(w * d > 1_000.0) + u32::from(w * d > 1_900.0);
    let [least, most] = match form {
        Form::Walkup => [4, 8],
        Form::Pencil => [5, 9],
        Form::Showroom => [2, 4],
        Form::Parade => [2, 3],
        Form::Atrium | Form::Mall => [4 + large, 5 + large],
        _ => [4 + large, 6 + large],
    };
    (least + (h >> 4) % (most - least + 1)) as u8
}

fn colours(scheme: &Scheme, h: u32) -> Paint {
    Paint {
        wall: *one(scheme.walls, h),
        // Glass takes the place of roof tiles on these buildings.
        roof: *one(scheme.glass, h >> 8),
        accent: *one(scheme.trims, h >> 16),
        show: (h >> 24) as u8,
    }
}

/// One of the shops that an offer can lead to, from a small one to a large one.
fn shop(country: Country, offer: &Offer, k: usize) -> Choice {
    const SIZES: [[u8; 2]; 7] = [
        [14, 14],
        [22, 22],
        [30, 22],
        [38, 30],
        [46, 38],
        [54, 38],
        [62, 46],
    ];
    let form = offer.form;
    let [w, d] = form.least();
    let fits = |s: &&[u8; 2]| s[0] >= w && s[1] >= d && s[0] <= form.most();
    let fits: Vec<_> = SIZES.iter().filter(fits).collect();
    let size = *fits[(2 * k + form as usize) % fits.len()];
    let h = hash(form as u32, k as u32, 91 + country as u32);
    let scheme = offer.schemes[k % offer.schemes.len()];
    Choice {
        blueprint: Blueprint {
            country,
            form,
            skin: scheme.skin,
            stuff: scheme.stuff,
            size,
            floors: floors_of_shops(form, size.map(f32::from), h),
            version: (k % 4) as u8,
            lively: k == 0,
        },
        paint: colours(scheme, h),
    }
}

/// One of the buildings that an offer can lead to, on a site of a size that
/// suits it. For pictures of every form.
pub fn sample(country: Country, purpose: Purpose, offer: &Offer, k: usize) -> Choice {
    if purpose == Purpose::Shops {
        return shop(country, offer, k);
    }
    let scheme = offer.schemes[k % offer.schemes.len()];
    let [w, d] = offer.form.least();
    let large = [(w + 9).clamp(21, 45), (d + 7).clamp(21, 28)];
    let slim = offer.form == Form::Pencil;
    let h = hash(offer.form as u32, k as u32, 77 + country as u32);
    Choice {
        blueprint: Blueprint {
            country,
            form: offer.form,
            skin: scheme.skin,
            stuff: scheme.stuff,
            size: if k == 0 && !slim { large } else { [w, d] },
            floors: match (offer.form.homes(), offer.from > 0) {
                (true, _) => [18, 11][k % 2],
                (_, true) => [21, 18][k % 2],
                _ => [14, 8][k % 2],
            },
            version: (k % 2) as u8,
            lively: k == 0,
        },
        paint: colours(scheme, h),
    }
}

/// Whether a workplace stands in a lively quarter. A lot that is built on during
/// the game does not know what will stand around it, and it keeps its building
/// for ever, so there the place alone decides.
fn lively(site: &Site) -> bool {
    let (x, z) = site.cells[0].coordinates();
    let chosen = || hash(x / QUARTER, z / QUARTER, 31).is_multiple_of(3);
    site.purpose != Purpose::Homes
        && (site.around[0] >= LIVELY || site.around == [0; 2] && chosen())
}

/// One building for a site. `salt` asks for another one.
fn propose(site: &Site, country: Country, salt: u32) -> Choice {
    let (x, z) = site.cells[0].coordinates();
    let own = |k: u32| hash(x, z, 100 * salt + k);
    // An estate shares its form, walls and colours, and differs in height.
    let estate = |k: u32| hash(x / ESTATE, z / ESTATE, 50 + k + 100 * salt);
    let homes = site.purpose == Purpose::Homes;
    let shared = |k: u32| if homes { estate(k) } else { own(k) };
    let [w, d] = site.ground.size;
    let lively = lively(site);
    let busy = site.around[0] + if homes { site.around[1] / 2 } else { 0 };
    let busy = if lively { busy.max(LIVELY) } else { busy };
    let fits: Vec<&'static Offer> = style::of(country)
        .offers(site.purpose)
        .iter()
        .filter(|o| {
            let [a, b] = o.form.least().map(f32::from);
            // Slim houses stand on slim lots only.
            a <= w && b <= d && o.from <= busy && w <= f32::from(o.form.most())
        })
        .collect();
    let offer = weighted(&fits, shared(1));
    let scheme = *one(offer.schemes, shared(2));
    Choice {
        blueprint: Blueprint {
            country,
            form: offer.form,
            skin: scheme.skin,
            stuff: scheme.stuff,
            size: [w as u8, d as u8],
            floors: storeys(site, offer.form, scheme.skin.storey(), own(3)),
            version: (shared(4) % if site.purpose == Purpose::Shops { 4 } else { 2 }) as u8,
            lively,
        },
        paint: Paint {
            show: own(6) as u8,
            ..colours(scheme, shared(5))
        },
    }
}

/// The buildings on all sites of a chunk, in the order of the sites.
///
/// Each plan is held against what already stands nearby and gives way to
/// another one if both are too much alike. The houses of an estate are planned
/// at once and may match each other, but not the next estate.
pub fn all(sites: &[Site]) -> Vec<Choice> {
    let mut out: Vec<Option<Choice>> = vec![None; sites.len()];
    for first in 0..sites.len() {
        if out[first].is_some() {
            continue;
        }
        let planned: Vec<usize> = match estate(&sites[first]) {
            None => vec![first],
            own => (first..sites.len())
                .filter(|&i| estate(&sites[i]) == own)
                .collect(),
        };
        let country = Country::of(sites[first].owner);
        let plan = |salt| {
            planned
                .iter()
                .map(move |&i| propose(&sites[i], country, salt))
        };
        let cost = |salt| {
            let own = planned.iter().zip(plan(salt));
            own.map(|(&i, c)| crowding(i, &c, sites, &out))
                .fold(0.0, f32::max)
        };
        let mut best = (f32::INFINITY, 0);
        for salt in 0..TRIES {
            let cost = cost(salt);
            if cost < best.0 {
                best = (cost, salt);
            }
            if cost < ALIKE {
                break;
            }
        }
        let choices: Vec<_> = plan(best.1).collect();
        for (&i, choice) in planned.iter().zip(choices) {
            out[i] = Some(choice);
        }
    }
    out.into_iter()
        .map(|c| c.expect("every site has a plan"))
        .collect()
}

/// A building that keeps to its lot, whatever stands around it.
pub fn alone(site: &Site) -> Choice {
    let country = Country::of(site.owner);
    match site.store {
        Some(store) => chosen(site, country, store),
        None => propose(site, country, 0),
    }
}

/// The estate that a house belongs to.
fn estate(site: &Site) -> Option<(u32, u32)> {
    let (x, z) = site.cells[0].coordinates();
    (site.purpose == Purpose::Homes).then_some((x / ESTATE, z / ESTATE))
}

/// How much like its nearest neighbours a building would look. Those farther
/// away count less.
pub fn crowding(at: usize, choice: &Choice, sites: &[Site], placed: &[Option<Choice>]) -> f32 {
    let own = &sites[at];
    let others = sites.iter().zip(placed).enumerate();
    others
        .filter_map(|(i, (site, other))| {
            let [x, z] = [0, 1].map(|a| site.ground.at[a] - own.ground.at[a]);
            let near = 1.0 - x.hypot(z) / NEAR;
            let seen = i != at && near > 0.0;
            let other = other.as_ref().filter(|_| seen)?;
            Some(likeness(choice, other) * (0.55 + 0.45 * near))
        })
        .fold(0.0, f32::max)
}

/// The building that a governor chose, on its ground. It looks the same all over a
/// block of the town, so that it stays as it is while they look for a place.
fn chosen(site: &Site, country: Country, store: Store) -> Choice {
    let (x, z) = site.cells[0].coordinates();
    store_of(country, store, site.ground.size, [x / BLOCK, z / BLOCK])
}

/// A store as its picture on a tile shows it, on a lot of its usual size.
pub fn showpiece(country: Country, store: Store) -> Choice {
    let size = match store {
        Store::Walkup => [14.0, 22.0],
        Store::Showroom => [22.0, 22.0],
        Store::Parade => [38.0, 22.0],
        Store::Terraces => [30.0, 30.0],
        Store::Department => [38.0, 30.0],
        Store::Rotunda => [38.0, 38.0],
        Store::Arcade => [54.0, 38.0],
        Store::Mall => [62.0, 46.0],
    };
    store_of(country, store, size, [7, 3])
}

/// One of the looks of a store. It has its screens wherever it stands, as its picture
/// shows them.
fn store_of(country: Country, store: Store, [w, d]: [f32; 2], [x, z]: [u32; 2]) -> Choice {
    let own = |k: u32| hash(x, z, 70 + 10 * store as u32 + k);
    let offers = style::of(country).offers(Purpose::Shops).iter();
    let least = |o: &&Offer| o.form.least().map(f32::from);
    // A sharp bend may leave less ground than the form wants, so it gets the largest one
    // that has room.
    let fits = offers.filter(|o| least(o)[0] <= w && least(o)[1] <= d);
    let offer = fits.max_by(|a, b| {
        let rank = |o: &&Offer| (o.form == Form::of(store), least(o)[0] * least(o)[1]);
        rank(a).partial_cmp(&rank(b)).expect("finite sizes")
    });
    let offer = offer.expect("a slim house has room on every lot");
    let form = offer.form;
    let scheme = *one(offer.schemes, own(1));
    Choice {
        blueprint: Blueprint {
            country,
            form,
            skin: scheme.skin,
            stuff: scheme.stuff,
            size: [w as u8, d as u8],
            floors: floors_of_shops(form, [w, d], own(2)),
            version: (own(3) % 4) as u8,
            lively: true,
        },
        paint: colours(scheme, own(4)),
    }
}

/// The same building on less ground, once others have built around it.
pub fn smaller(choice: Choice, size: [f32; 2]) -> Choice {
    let mut b = choice.blueprint;
    b.size = size.map(|s| s as u8);
    let [w, d] = b.form.least();
    if b.size[0] < w || b.size[1] < d {
        b.form = if b.form.homes() {
            Form::Plate
        } else {
            Form::Slab
        };
    }
    let most = size[0].min(size[1]) * 5.4 / b.skin.storey();
    b.floors = b.floors.min(most as u8);
    Choice {
        blueprint: b,
        ..choice
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{buildings::site, roads::Roads};
    use game_core::grid::CHUNK_COUNT;
    use simulation::Simulation;
    use std::collections::BTreeSet;

    fn town() -> Vec<Vec<Site>> {
        let sim = Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
        let snapshot = sim.snapshot();
        let mut roads = Roads::default();
        roads.refresh(&snapshot);
        let chunks = (0..CHUNK_COUNT).map(|c| site::of(&snapshot, &roads, c, roads.beside(c)));
        chunks.filter(|sites| !sites.is_empty()).collect()
    }

    #[test]
    fn every_country_builds_every_store_and_never_beyond_its_ground() {
        for number in 1..=4 {
            let country = Country::of(game_core::NationId::new(number).unwrap());
            for store in Store::ALL {
                let own = Form::of(store);
                assert_eq!(showpiece(country, store).blueprint.form, own);
                let sides = [62.0, 54.0, 46.0, 38.0, 30.0, 22.0, 14.0];
                for size in sides.iter().flat_map(|&w| sides.map(|d| [w, d])) {
                    let fits = |form: Form| {
                        let [w, d] = form.least().map(f32::from);
                        w <= size[0] && d <= size[1]
                    };
                    for place in [[0, 0], [71, 35], [4, 135]] {
                        let b = store_of(country, store, size, place).blueprint;
                        assert!(fits(b.form), "{b:?}");
                        assert_eq!(b.form == own, fits(own), "{store:?} {b:?}");
                        assert!(b.lively, "it has the screens of its picture");
                    }
                }
            }
        }
    }

    #[test]
    fn a_place_always_gets_the_same_buildings() {
        for sites in town() {
            assert_eq!(all(&sites), all(&sites));
        }
    }

    #[test]
    fn neighbours_differ_but_the_houses_of_an_estate_match() {
        let (mut held, mut alike, mut estates, mut forms) = (0, 0, 0, BTreeSet::new());
        for sites in town() {
            let choices = all(&sites);
            for (i, a) in choices.iter().enumerate() {
                forms.insert((a.blueprint.country, a.blueprint.form));
                for (k, b) in choices.iter().enumerate().skip(i + 1) {
                    let [x, z] = [0, 1].map(|n| sites[i].ground.at[n] - sites[k].ground.at[n]);
                    if x.hypot(z) > 40.0 {
                        continue;
                    }
                    let one = estate(&sites[i]).is_some() && estate(&sites[i]) == estate(&sites[k]);
                    if one && sites[i].owner == sites[k].owner {
                        estates += 1;
                        assert_eq!(a.blueprint.version, b.blueprint.version);
                        continue;
                    }
                    held += 1;
                    let twins = a.blueprint == b.blueprint && a.paint.wall == b.paint.wall;
                    assert!(!twins, "twins stand side by side: {a:?}");
                    let same = likeness(a, b);
                    let both = [i, k].map(|n| sites[n].purpose);
                    if both == [Purpose::Homes; 2] {
                        // Quarters of flats keep to a few kinds.
                        alike += usize::from(same > 0.7);
                    } else {
                        assert!(same < 0.7, "{same}: {a:?} {b:?}");
                    }
                }
            }
        }
        assert!(held > 500 && estates > 100, "{held} {estates}");
        assert!(alike * 40 < held, "{alike} of {held} neighbours look alike");
        assert!(forms.len() >= 30, "{forms:?}");
    }

    #[test]
    fn towns_have_buildings_that_are_one_screen() {
        let mut found = std::collections::BTreeMap::new();
        for choice in town().iter().flat_map(|sites| all(sites)) {
            let b = choice.blueprint;
            let screen = matches!(b.form, Form::Beacon | Form::Orb);
            *found.entry(b.country).or_insert(0) += u32::from(screen);
        }
        assert!(
            found.len() == 4 && found.values().all(|n| *n > 0),
            "{found:?}"
        );
        // They stay landmarks.
        assert!(found.values().all(|n| *n <= 20), "{found:?}");
    }

    #[test]
    fn likeness_runs_from_nothing_to_the_same() {
        let sites = town().concat();
        let choices = all(&sites[..40]);
        for a in &choices {
            assert!((likeness(a, a) - 1.0).abs() < 1e-4);
            for b in &choices {
                assert_eq!(likeness(a, b), likeness(b, a));
                assert!((0.0..=1.0001).contains(&likeness(a, b)));
            }
        }
    }

    #[test]
    fn a_smaller_site_gets_a_building_that_fits() {
        for sites in town() {
            for choice in all(&sites) {
                let b = smaller(choice, [14.0, 14.0]).blueprint;
                let least = b.form.least();
                assert!(least[0] <= 14 && least[1] <= 14, "{b:?}");
                assert!((1..=choice.blueprint.floors).contains(&b.floors));
                assert_eq!(b.form.homes(), choice.blueprint.form.homes());
            }
        }
    }
}
