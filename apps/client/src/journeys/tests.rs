use super::*;
use crate::{
    calls::Gate,
    roads::{Flow, Roads, lights::AMBER},
};
use std::{collections::HashSet, sync::LazyLock};

/// The played map.
pub static TOWN: LazyLock<Arc<Town>> = LazyLock::new(|| {
    let snapshot = simulation::Simulation::from_toml(simulation::TERM_SCENARIO, None)
        .unwrap()
        .snapshot();
    let mut roads = Roads::default();
    roads.refresh(&snapshot);
    Arc::new(Town::of(&snapshot, &roads))
});

fn city(country: Country) -> City {
    let mut city = City::default();
    city.hear(country, &TOWN);
    city
}

/// Look at something in all towns at once.
fn everywhere(look: impl Fn(Country) + Sync) {
    std::thread::scope(|scope| {
        for country in Country::ALL {
            let look = &look;
            scope.spawn(move || look(country));
        }
    });
}

/// Let a town go on from an hour for so many seconds of play, and look at each step.
fn play(city: &mut City, from: f32, seconds: f64, mut look: impl FnMut(&City, f64)) {
    let steps = (seconds / f64::from(STEP)) as u32;
    for k in 0..=steps {
        // In the middle of a step, or it depends on how numbers are rounded.
        let clock = 1_000.1 + f64::from(k) * f64::from(STEP);
        city.go_until(clock, (from + k as f32 * STEP / HOUR) % 24.0, &[]);
        look(city, city.moment(city.tick));
    }
}

/// Everyone who is on the road and can be seen.
fn seen(city: &City) -> Vec<(u32, Driven)> {
    let map = &city.streets.map;
    let all = city.streets.cars();
    all.filter_map(|(id, car)| Some((id, car.seen(map, 0.0)?)))
        .collect()
}

/// Four points along the middle of a vehicle.
fn spine(d: &Driven) -> [V2; 4] {
    let long = half(d.vehicle) - 0.9;
    [-1.0, -0.34, 0.34, 1.0].map(|k| {
        [
            d.position[0] + d.forward[0] * long * k,
            d.position[2] + d.forward[2] * long * k,
        ]
    })
}

fn far(a: V2, b: V2) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn at(d: &Driven) -> V2 {
    [d.position[0], d.position[2]]
}

#[test]
fn nobody_runs_into_anyone_jumps_or_drives_on_at_red() {
    everywhere(|country| {
        let mut own = city(country);
        let mut before: HashMap<u32, Driven> = HashMap::new();
        let mut places: HashMap<u32, (u32, f32)> = HashMap::new();
        let (mut looks, mut turned, mut lights) = (0, 0, 0);
        play(&mut own, 7.8, 60.0, |own, now| {
            // Whoever gives up fades, and does not count.
            let mut all = seen(own);
            all.retain(|(_, d)| d.size > 0.95);
            looks += all.len();
            for (k, (id, a)) in all.iter().enumerate() {
                for (other, b) in &all[k + 1..] {
                    if far(at(a), at(b)) > 14.0 {
                        continue;
                    }
                    let near = spine(a)
                        .into_iter()
                        .flat_map(|p| spine(b).map(|q| far(p, q)));
                    let near = near.fold(f32::MAX, f32::min);
                    let who = (a.vehicle, b.vehicle, a.position);
                    assert!(
                        near > 1.45,
                        "{country:?} {now}: {id} {other} {near} {who:?}"
                    );
                }
            }
            for (id, a) in &all {
                let Some(b) = before.get(id).filter(|b| b.livery == a.livery) else {
                    continue;
                };
                let step = far(at(a), at(b));
                let turn = a.forward[0] * b.forward[0] + a.forward[2] * b.forward[2];
                let who = (a.vehicle, a.position);
                assert!(
                    step < 3.6 && turn > 0.8,
                    "{now}: {id} {step} {turn} {who:?}"
                );
                turned += u32::from(turn < 0.9995);
            }
            before = all.into_iter().collect();
            let mut now_at = HashMap::new();
            for (id, car) in own.streets.cars() {
                let Some((way, along, _)) = car.place() else {
                    continue;
                };
                if car.left() < 9.0 {
                    // It turns into a lot before the junction.
                    continue;
                }
                let front = along + half(car.who.0);
                let flow = &own.streets.map.way(way).flow;
                for joint in &flow.joints {
                    let line = joint.along - joint.mouths[0] - joint.line + 0.6;
                    let was = places.get(&id).filter(|p| p.0 == way).map(|p| p.1);
                    if let (Some(light), Some(was)) = (joint.light, was)
                        && was < line
                        && front >= line
                    {
                        lights += 1;
                        let since = light.since(now);
                        assert!(since < AMBER + 3.5, "{country:?} {now}: {id} {since}");
                    }
                }
                now_at.insert(id, (way, front));
            }
            places = now_at;
        });
        assert!(
            looks > 9_000 && turned > 900,
            "{country:?} {looks} {turned}"
        );
        assert!(lights > 20, "{country:?}: {lights} went on at a light");
    });
}

#[test]
fn people_drive_away_in_the_morning_and_stand_at_home_at_night() {
    everywhere(|country| {
        let mut own = city(country);
        // Of those who go to work by car.
        let home = |own: &City| {
            let all = own.owners.iter().filter(|o| o.day.iter().any(|o| o.works));
            let home = all.clone().filter(|o| o.spot == Spot::Home).count();
            home as f32 / all.count() as f32
        };
        let shares = [3.5, 12.0, 23.7].map(|hour| {
            own.fresh = true;
            own.go_until(500.1, hour, &[]);
            home(&own)
        });
        let [night, noon, late] = shares;
        assert!(
            night == 1.0 && noon < 0.25 && late > 0.85,
            "{country:?} {shares:?}"
        );
        // And without a new beginning, from the first who leave on.
        own.fresh = true;
        own.go_until(1_000.1 - f64::from(STEP), 5.5, &[]);
        assert!(home(&own) > 0.98);
        play(&mut own, 5.5, 120.0, |_, _| {});
        let after = home(&own);
        assert!(after < 0.6, "{country:?} {after}");
        let there = own
            .owners
            .iter()
            .filter(|o| matches!(o.spot, Spot::Away(_)));
        assert!(there.count() > 5, "{country:?}: some are at work already");
    });
}

#[test]
fn a_town_goes_on_the_same_way_twice() {
    let country = Country::Japan;
    let run = || {
        let mut own = city(country);
        play(&mut own, 17.0, 20.0, |_, _| {});
        seen(&own)
    };
    let [a, b] = [run(), run()];
    assert!(a.len() > 60 && a == b);
}

#[test]
fn everyone_drives_on_when_a_road_is_built_or_torn_down() {
    let country = Country::China;
    let mut own = city(country);
    play(&mut own, 8.0, 10.0, |_, _| {});
    let before = seen(&own);
    // One road goes, and the others are the same ones in new hands.
    let gone = own.streets.map.ways.iter().map(|w| w.flow.clone());
    let gone = gone.min_by(|a, b| a.length.total_cmp(&b.length)).unwrap();
    let flows = TOWN.flows.iter().filter(|f| f.name != gone.name);
    let town = Town {
        flows: flows.map(|f| Arc::new(Flow::clone(f))).collect(),
        places: TOWN.places.clone(),
    };
    own.hear(country, &town);
    let after = seen(&own);
    let same = |a: &Driven| after.iter().any(|(_, b)| a == b);
    let kept = before.iter().filter(|(_, a)| same(a)).count();
    assert!(kept * 10 > before.len() * 9, "{kept} of {}", before.len());
    let on = own.jobs.iter().flatten().count();
    assert_eq!(on, own.streets.count(), "everyone has something to do");
    play(&mut own, 8.3, 5.0, |_, _| {});
    // Whoever loses their home has no car either.
    let empty = Town {
        flows: town.flows.clone(),
        places: Vec::new(),
    };
    own.hear(country, &empty);
    assert!(own.owners.is_empty());
    let left = own.jobs.iter().flatten();
    assert_eq!(left.filter(|j| matches!(j, Job::Own(..))).count(), 0);
    play(&mut own, 8.5, 5.0, |_, _| {});
}

#[test]
fn whoever_sets_out_gets_there_without_a_gap() {
    everywhere(|country| {
        let mut own = city(country);
        let count = own.places.len() as u32;
        let (mut found, mut asked) = (0, 0);
        for k in 0..16 {
            let [from, to] = [k * 37 % count, (k * 101 + 13) % count];
            asked += 1;
            let who = traffic::own(country, Reason::Own, u64::from(k));
            let goal = To::Lot(to, None);
            let Some(car) = own.travel(who, From::Lot(from, None), goal, u64::from(k)) else {
                continue;
            };
            found += 1;
            let long = car.left();
            // Alone in the whole town.
            own.streets.clear();
            let id = own.streets.add(car);
            let on = |own: &City| own.streets.car(id).unwrap().spot(&own.streets.map);
            let within = |place: u32, spot| {
                let lot = own.places[place as usize].lot;
                let [u, v] = lot.within(spot);
                u.abs() < lot.size[0] * 0.5 + 1.0 && v.abs() < lot.size[1] * 0.5 + 1.0
            };
            let mut last = on(&own);
            assert!(within(from, last), "it comes out of its lot");
            let mut steps = 0;
            loop {
                steps += 1;
                let news = own.streets.step(f64::from(steps) * f64::from(STEP));
                let spot = on(&own);
                let step = far(spot, last);
                assert!(step < 3.6, "{country:?} {from}: {step} at {spot:?}");
                last = spot;
                if let Some(&(_, news)) = news.first() {
                    assert_eq!(news, News::There);
                    break;
                }
                // Some of the lights are red.
                let most = (long / 4.0 + 200.0) / STEP;
                assert!(
                    (steps as f32) < most,
                    "{country:?} {from} to {to}: {long} m"
                );
            }
            assert!(within(to, last), "{country:?}: it ends on the lot {to}");
        }
        // Some lots lie too near to a junction to get into, or out of.
        assert!(found * 10 >= asked * 7, "{country:?} {found} of {asked}");
    });
}

#[test]
fn whoever_calls_at_a_harbour_is_at_the_gate_in_time() {
    let country = Country::Korea;
    let nation = TOWN.places.iter().find(|p| p.country() == country);
    let nation = nation.unwrap().nation;
    let gate = Gate {
        nation,
        depth: 80,
        side: Side::Town,
    };
    // Two ways of the town lead to a harbour now, and out of it.
    let ways = TOWN.flows.iter().filter(|f| f.country == country);
    let mut ways: Vec<_> = ways.map(|f| Flow::clone(f)).collect();
    ways.sort_by(|a, b| {
        (a.length - 500.0)
            .abs()
            .total_cmp(&(b.length - 500.0).abs())
    });
    for (way, leaves) in ways.iter_mut().zip([false, true]) {
        way.port = Some(Port { gate, leaves });
    }
    let town = Town {
        flows: ways.into_iter().map(Arc::new).collect(),
        places: TOWN.places.clone(),
    };
    let mut own = City::default();
    own.hear(country, &town);
    let [into, out] = [false, true].map(|leaves| {
        let own = own.gates.iter().find(|g| g.1.leaves == leaves);
        own.unwrap().0
    });
    let long = own.streets.map.way(into).long();
    let mut before: HashSet<u32> = HashSet::new();
    let (mut passed, mut left) = (Vec::new(), 0);
    play(&mut own, 5.0, 90.0, |own, now| {
        let harbour = |id: &u32| own.jobs[*id as usize] == Some(Job::Harbour);
        let near = own.streets.cars().filter(|(id, _)| harbour(id));
        let near: Vec<_> = near.filter_map(|(id, c)| Some((id, c.place()?))).collect();
        let there: HashSet<u32> = near
            .iter()
            .filter(|(_, p)| p.0 == into && p.1 > long - 9.0)
            .map(|p| p.0)
            .collect();
        passed.extend(before.difference(&there).map(|_| now));
        before = there;
        left += near.iter().filter(|(_, p)| p.0 == out && p.1 < 1.5).count();
    });
    // The last step before one passes shows it at the gate.
    let mut all = due(1_090.0, 88.0);
    all.retain(|(number, _)| gate.caller(*number).is_some());
    let on_time = |pass: &f64| passed.iter().any(|now| (now - pass).abs() < 0.5);
    let late = all.iter().filter(|(_, pass)| !on_time(pass)).count();
    assert!(all.len() > 3 && late == 0, "{late} of {all:?} {passed:?}");
    assert!(left > 3, "and others come out");
}

#[test]
fn a_car_is_at_home_or_on_the_road_but_never_both() {
    let mut all = Journeys::default();
    let country = Country::Singapore;
    // The bays of all houses, each with a car.
    let houses = TOWN
        .places
        .iter()
        .filter(|p| p.country() == country && p.is_house());
    let stands = |place: &Place| {
        let [x, z] = place
            .lot
            .place([place.aside, place.lot.size[1] * 0.5 - 4.0]);
        let inward = place.inward();
        let y = terrain::height(x, z) + ROAD_TOP;
        Driven {
            position: [x, y, z],
            forward: [inward[0], 0.0, inward[1]],
            ..traffic::stand(
                traffic::family(country, 5),
                [[x + 1.0, y, z], [x - 1.0, y, z]],
                true,
                1.0,
            )
        }
    };
    let cars: Vec<Driven> = houses.map(stands).collect();
    assert!(cars.len() > 50);
    all.hour = 3.5;
    all.hear(&TOWN, &[], (&cars, &[]));
    all.go_on(100.1, &[]);
    assert!(
        all.parked().count() * 50 > cars.len() * 49,
        "all are asleep"
    );
    all.hour = 10.5;
    all.cut();
    all.go_on(100.1, &[]);
    let home = all.parked().count();
    assert!(home + 10 < cars.len(), "{home} of {}", cars.len());
    // Nobody stands at home whose car is elsewhere.
    let city = &all.cities[Country::ALL.iter().position(|c| *c == country).unwrap()];
    let bays = city.owners.iter().filter(|o| o.bay.is_some());
    let at_home = bays.clone().filter(|o| o.spot == Spot::Home).count();
    let known = all.parked.iter().filter(|p| p.1.is_some()).count();
    assert_eq!((home, known), (at_home + cars.len() - known, bays.count()));
    // A picture of something else shows its own cars and nobody on the road.
    all.hear(&Arc::default(), &[], (&cars[..3], &[]));
    assert_eq!(all.parked().count(), 3);
    assert!(all.driving(100.1, |_| true).is_empty());
    all.hear(&TOWN, &[], (&cars, &[]));
    assert_eq!(all.parked().count(), home, "the town is as it was");
}

#[test]
fn a_day_has_its_outings_one_after_another() {
    let mut works = 0;
    for own in 0..4_000 {
        let day = day(scramble(own));
        works += u32::from(day.iter().any(|o| o.works));
        let mut last = 5.3;
        for Outing {
            hours: [from, to], ..
        } in day
        {
            assert!(last < from && from + 1.0 < to && to < 23.5, "{from} {to}");
            last = to;
        }
    }
    assert!((2_300..2_500).contains(&works));
}

#[test]
fn a_town_without_houses_has_only_those_who_call_at_its_harbour() {
    use game_core::commands::{ActorId, Command, Request};
    let mut game = simulation::Simulation::from_toml(simulation::NEW_CITY_SCENARIO, None).unwrap();
    let start = game.snapshot();
    for &nation in start.nations() {
        let at = start.promising_site(nation).unwrap();
        let governor = ActorId(start.nation(nation).unwrap().governor.unwrap());
        let request = Request {
            sequence: game.next_sequence(governor).unwrap(),
            execute_at: start.tick().next().unwrap(),
            command: Command::FoundTown { nation, at },
        };
        game.submit(governor, request).unwrap();
    }
    game.step().unwrap();
    let snapshot = game.snapshot();
    let mut roads = Roads::default();
    roads.refresh(&snapshot);
    let town = Town::of(&snapshot, &roads);
    assert!(town.places.is_empty() && !town.flows.is_empty());
    everywhere(|country| {
        let mut own = City::default();
        own.hear(country, &town);
        let gates = own
            .gates
            .iter()
            .filter(|(_, port)| port.gate.side == Side::Town);
        let ways: Vec<_> = gates
            .map(|&(way, port)| (port.leaves, way, port.gate))
            .collect();
        assert_eq!(ways.len(), 2, "{country:?}: one way in and one out");
        let mut passed: HashMap<u32, f64> = HashMap::new();
        play(&mut own, 10.0, 80.0, |own, now| {
            assert!(own.jobs.iter().flatten().all(|job| *job == Job::Harbour));
            for (id, car) in own.streets.cars() {
                let Some((way, at, _)) = car.place() else {
                    continue;
                };
                let into = ways.iter().any(|w| !w.0 && w.1 == way);
                if into && at > own.streets.map.way(way).long() - 9.0 {
                    passed.insert(id, now);
                }
            }
        });
        let mut all = due(1_078.0, 50.0);
        all.retain(|(number, _)| ways[0].2.caller(*number).is_some());
        assert!(all.len() > 1);
        assert!(!passed.is_empty(), "{country:?}: {all:?}");
    });
}

#[test]
fn whoever_leaves_a_garage_keeps_to_the_drive_and_the_floor() {
    use crate::{camera::Camera, land::LandCache, models::Catalog, scene};
    let game = simulation::Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
    let (snapshot, catalog) = (game.snapshot(), Catalog::load().unwrap());
    everywhere(|country| {
        let own = |p: &&Place| p.country() == country && p.is_house();
        let [x, z] = TOWN.places.iter().find(own).unwrap().lot.at;
        let camera = Camera::new(terrain::point(x, z), 90.0, 1600, 900);
        let params = scene::ViewParams::from_camera(&camera);
        let mut land = LandCache::default();
        let shown = scene::build_with(&snapshot, &mut land, &params, None, Some(&catalog));
        let mut all = Journeys::default();
        all.hear(&TOWN, &[], (&shown.parked, &shown.near));
        let mut cities = all.cities.iter();
        let city = cities.find(|c| c.country == Some(country)).unwrap();
        let (mut garages, mut shut_in, mut ways) = (0, 0, 0);
        for owner in &city.owners {
            let Some(bay) = owner.bay else { continue };
            garages += u32::from(bay.level);
            let lot = city.places[owner.home as usize].lot;
            let long = half(owner.who.0);
            let doors = city.doors(owner.home, Some(bay), long, true);
            shut_in += u32::from(doors.is_empty());
            for (_, door) in doors {
                ways += 1;
                for k in 0..=60 {
                    let gone = door.line.long() * k as f32 / 60.0;
                    let ([x, y, z], way) = (door.line.at(gone), door.line.way(gone));
                    for [ahead, aside] in [[1.0, 0.9], [1.0, -0.9], [-1.0, 0.9], [-1.0, -0.9]] {
                        let corner = [
                            x + way[0] * long * ahead - way[1] * aside,
                            z + way[1] * long * ahead + way[0] * aside,
                        ];
                        if lot.within(corner)[1] > lot.size[1] * 0.5 {
                            continue;
                        }
                        let [u, v] = [corner[0] - bay.at[0], corner[1] - bay.at[2]];
                        let off = (u * bay.inward[1] - v * bay.inward[0]).abs();
                        assert!(
                            off < 1.5,
                            "{country:?} {off} beside the drive at {corner:?}"
                        );
                    }
                    let inside = far([x, z], [bay.at[0], bay.at[2]]) < 2.7;
                    if bay.level && inside {
                        assert!((y - bay.at[1]).abs() < 0.02, "{country:?} {y} {bay:?}");
                    }
                }
            }
        }
        let who = (garages, shut_in, ways);
        assert!(garages > 20 && ways > 40, "{country:?} {who:?}");
        assert!(shut_in * 12 < garages, "{country:?} {who:?}");
    });
}
