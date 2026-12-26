use crate::{
    Nation, Simulation, WorldMap,
    construction::HousingPlan,
    households::{MOST_IN_A_HOUSE, TOP_LEVEL},
    land_use::HOMES,
    town::Town,
};
use game_core::grid::{CELLS_PER_SIDE, CellUse, Density};
use game_core::{
    Tick,
    commands::{ActorId, Rejection},
    grid::Cell,
};
use serde::Deserialize;
use std::num::NonZeroU32;

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HousingRules {
    pub slots: u32,
    pub material_units: u32,
    pub workers: u32,
    pub wage_per_worker_minor: u64,
    pub duration_ticks: u64,
    pub cooldown_ticks: u64,
    /// Live projects the developer may hold at once. One by default.
    #[serde(default = "one_project")]
    pub max_projects: u32,
    pub expected_per_slot_minor: u64,
    pub minimum_margin_minor: u64,
    /// Construction takes workers from regular jobs instead of only idle ones.
    #[serde(default)]
    pub hires_from_jobs: bool,
    /// Buildings by the land value of the lot, cheapest land first. Without
    /// any, every lot takes the standard building above.
    #[serde(default)]
    types: Vec<HousingType>,
    /// Optional levels of houses (1 to 5) and redevelopment of older buildings.
    #[serde(default)]
    pub evolution: Option<EvolutionRules>,
    pub developers: Vec<Developer>,
}

/// Houses that their households make better as they earn more, in five levels, and
/// older buildings that make way for larger ones.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvolutionRules {
    /// What a household puts aside for its home each month, in millionths of its pay.
    pub saving_ppm: u64,
    /// The part of the savings that buys material. The rest pays builders.
    pub material_ppm: u64,
    /// What it takes to reach levels 2 to 5, in this order.
    pub steps: [LevelStep; TOP_LEVEL as usize - 1],
    /// The least age in ticks of a building that a larger one replaces.
    pub min_age_ticks: u64,
    /// Allow the developer to replace its own older building when the zone and
    /// land value now call for at least twice as many housing slots.
    #[serde(default)]
    pub allow_redevelopment: bool,
}

/// What a house needs for one level more. All three have to be there.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LevelStep {
    /// What a household earns in a month, after tax.
    pub pay_minor: u64,
    /// What the land is worth, in millionths of the scenario's price.
    pub value_ppm: u64,
    /// What each household has put aside. It is spent on the house.
    pub savings_minor: u64,
}

impl EvolutionRules {
    fn validate(&self) -> Result<(), String> {
        let rise = |of: fn(&LevelStep) -> u64| self.steps.is_sorted_by_key(of);
        let whole = 1..=1_000_000;
        if !whole.contains(&self.saving_ppm)
            || self.material_ppm > 1_000_000
            || self.min_age_ticks == 0
            || self.steps.iter().any(|s| s.savings_minor == 0)
            || !rise(|s| s.pay_minor)
            || !rise(|s| s.value_ppm)
        {
            return Err(
                "housing.evolution: saving_ppm and material_ppm are shares of a \
                 million, min_age_ticks and savings_minor must be positive, and pay_minor \
                 and value_ppm never fall from one step to the next"
                    .into(),
            );
        }
        Ok(())
    }
}

/// One kind of housing. The permit fee, the site risk and the minimum margin
/// are quoted for the standard building and scale with the number of homes.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HousingType {
    /// The zone it goes up in. Without one it goes up in every zone.
    #[serde(default)]
    pub density: Option<Density>,
    /// The least land value, in millionths, that calls for this building.
    pub min_value_ppm: u64,
    pub slots: u32,
    pub material_units: u32,
    pub workers: u32,
    pub duration_ticks: u64,
    pub expected_per_slot_minor: u64,
}

/// The most live projects one developer may hold.
pub const MAX_PROJECTS: u32 = 16;

pub(crate) fn one_project() -> u32 {
    1
}

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Developer {
    pub nation_id: u32,
    pub actor: NonZeroU32,
    #[serde(default)]
    sites: Vec<Site>,
    /// Expands at load to every eligible cell in the rectangle.
    #[serde(default)]
    site_area: Option<SiteArea>,
    #[serde(skip)]
    priority: Vec<usize>,
}

impl HousingRules {
    pub(crate) fn varies(&self) -> bool {
        !self.types.is_empty()
    }

    pub(crate) fn by_density(&self) -> bool {
        self.types.iter().any(|t| t.density.is_some())
    }

    fn standard(&self) -> HousingType {
        HousingType {
            density: None,
            min_value_ppm: 0,
            slots: self.slots,
            material_units: self.material_units,
            workers: self.workers,
            duration_ticks: self.duration_ticks,
            expected_per_slot_minor: self.expected_per_slot_minor,
        }
    }

    /// The building that a lot of this value calls for in a zone. `None` where
    /// the land is worth too little for any that the zone allows.
    pub(crate) fn type_at(&self, value_ppm: u64, zone: Density) -> Option<HousingType> {
        if self.types.is_empty() {
            return Some(self.standard());
        }
        let fits = |t: &&HousingType| t.density.is_none_or(|d| d == zone);
        let mut dearest_first = self.types.iter().rev().filter(fits);
        dearest_first
            .find(|t| t.min_value_ppm <= value_ppm)
            .copied()
    }

    /// An amount quoted for the standard building, for one with `slots` homes.
    pub(crate) fn share(&self, amount_minor: u64, slots: u32) -> u64 {
        let scaled = u128::from(amount_minor) * u128::from(slots) / u128::from(self.slots);
        scaled.min(u64::MAX.into()) as u64
    }

    pub(crate) fn lists_sites(&self) -> bool {
        self.developers
            .iter()
            .any(|d| !d.sites.is_empty() || d.site_area.is_some())
    }
}

impl Developer {
    pub(super) fn ranked_site(&self, rank: usize) -> Option<&Site> {
        self.priority.get(rank).map(|&index| &self.sites[index])
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Site {
    pub cell: Cell,
    pub risk_minor: u64,
    /// Area sites rank by distance to the town centre. Listed sites rank 0.
    #[serde(skip)]
    rank: u32,
}

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct SiteArea {
    min: [u32; 2],
    end: [u32; 2],
    risk_minor: u64,
}

impl SiteArea {
    /// Owned, buildable cells that are not opening lots, district gaps or listed
    /// sites, nearest the town centre first, then row-major.
    fn expand(
        &self,
        n: &Nation,
        map: &WorldMap,
        town: &Town,
        listed: &[Site],
    ) -> Result<Vec<Site>, String> {
        let [x0, z0] = self.min;
        let [x1, z1] = self.end;
        if x0 >= x1 || z0 >= z1 || x1 > CELLS_PER_SIDE || z1 > CELLS_PER_SIDE {
            return Err("invalid site_area min/end cell bounds".into());
        }
        let (cx, cz) = if town.is_empty() {
            (u64::from(x0 + x1) / 2, u64::from(z0 + z1) / 2)
        } else {
            town.centre()
        };
        let listed: std::collections::BTreeSet<_> =
            listed.iter().map(|s| s.cell.coordinates()).collect();
        let mut cells: Vec<_> = (z0..z1)
            .flat_map(|z| (x0..x1).map(move |x| (x, z)))
            .filter(|xz| !listed.contains(xz))
            .map(|(x, z)| Cell::new(x, z).expect("validated area"))
            .filter(|&c| {
                map.land(c)
                    == crate::Land {
                        owner: n.id,
                        buildable: true,
                    }
            })
            .filter(|&c| town.at(c).is_none() && !town.is_street(c))
            .collect();
        cells.sort_by_key(|c| {
            let (x, z) = c.coordinates();
            let d = u64::from(x).abs_diff(cx).pow(2) + u64::from(z).abs_diff(cz).pow(2);
            (d, z, x)
        });
        Ok(cells
            .into_iter()
            .enumerate()
            .map(|(rank, cell)| Site {
                cell,
                risk_minor: self.risk_minor,
                rank: rank as u32,
            })
            .collect())
    }
}

impl HousingRules {
    pub fn validate(
        &mut self,
        nations: &[Nation],
        map: &WorldMap,
        towns: &[Town],
        price: u64,
    ) -> Result<(), String> {
        if self.slots == 0
            || self.material_units == 0
            || self.workers == 0
            || self.wage_per_worker_minor == 0
            || self.duration_ticks == 0
            || self.cooldown_ticks == 0
            || self.expected_per_slot_minor == 0
            || self.minimum_margin_minor == 0
        {
            return Err("housing: quantities, terms and periods must be positive".into());
        }
        if self.developers.len() != nations.len() {
            return Err("housing.developers: one per nation".into());
        }
        if !(1..=MAX_PROJECTS).contains(&self.max_projects) {
            return Err(format!("housing.max_projects must be 1 to {MAX_PROJECTS}"));
        }
        if let Some(ev) = &self.evolution {
            ev.validate()?;
        }
        if self.types.iter().any(|t| {
            t.slots == 0
                || t.material_units == 0
                || t.workers == 0
                || t.duration_ticks == 0
                || t.expected_per_slot_minor == 0
        }) || self.types.first().is_some_and(|t| t.min_value_ppm != 0)
            || !self
                .types
                .is_sorted_by(|a, b| (a.density, a.min_value_ppm) < (b.density, b.min_value_ppm))
        {
            return Err(
                "housing.types: quantities must be positive and land values rise from 0, \
                 within each density from low to high"
                    .into(),
            );
        }
        if self.by_density() && self.types.iter().any(|t| t.density.is_none()) {
            return Err("housing.types: give every type a density or none".into());
        }
        for t in self.types.iter().copied().chain([self.standard()]) {
            let wages = self.wage_per_worker_minor.checked_mul(t.workers.into());
            let materials = price.checked_mul(t.material_units.into());
            if wages
                .zip(materials)
                .and_then(|(w, m)| w.checked_add(m))
                .is_none()
                || t.expected_per_slot_minor
                    .checked_mul(t.slots.into())
                    .is_none()
            {
                return Err("housing: cost or expected proceeds overflow".into());
            }
        }
        self.developers.sort_by_key(|d| d.nation_id);
        for (i, d) in self.developers.iter().enumerate() {
            let n = &nations[i];
            if d.nation_id == 0 {
                return Err("housing.nation_id must be positive".into());
            }
            if d.nation_id != n.id.get() || n.permit_fee.is_none() {
                return Err(
                    "housing: missing or duplicate nation grant or missing fee policy".into(),
                );
            }
            if nations.iter().any(|other| other.governor == Some(d.actor))
                || self.developers[..i]
                    .iter()
                    .any(|other| other.actor == d.actor)
            {
                return Err("housing: duplicate developer or governor actor".into());
            }
            let mut seen = std::collections::BTreeSet::new();
            for site in &d.sites {
                if map.land(site.cell).owner != n.id || !seen.insert(site.cell.coordinates()) {
                    return Err(format!(
                        "housing.developers[{i}]: foreign or duplicate site"
                    ));
                }
                if towns[i].at(site.cell).is_some() {
                    return Err(format!(
                        "housing.developers[{i}]: site is an opening building lot"
                    ));
                }
            }
        }
        // Listed sites rank by risk and coordinates as under the v1 rules.
        // Land eligibility is immutable. Validate the entire grant before filtering.
        for (i, developer) in self.developers.iter_mut().enumerate() {
            developer.sites.retain(|site| map.land(site.cell).buildable);
            if let Some(area) = &developer.site_area {
                let more = area
                    .expand(&nations[i], map, &towns[i], &developer.sites)
                    .map_err(|e| format!("housing.developers[{i}]: {e}"))?;
                developer.sites.extend(more);
            }
            developer.priority = (0..developer.sites.len()).collect();
            developer.priority.sort_unstable_by_key(|&index| {
                let site = &developer.sites[index];
                let (x, z) = site.cell.coordinates();
                (site.risk_minor, site.rank, z, x)
            });
        }
        Ok(())
    }
}

#[derive(Debug, Eq, PartialEq, Clone, Copy, serde::Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum DeveloperDecision {
    Wait(Rejection),
    Propose {
        cell: Cell,
        margin_minor: u64,
        execute_at: Tick,
    },
}

/// Whether a building may go for a new one: only for apartments, and only for at least
/// twice as many homes. Nobody tears a house down for a row of them. It gets better.
pub(crate) fn makes_way(old_slots: u32, new_slots: u32) -> bool {
    new_slots > MOST_IN_A_HOUSE && new_slots >= old_slots.saturating_mul(2)
}

impl Simulation {
    /// The best lot for homes in one zone.
    pub(super) fn zoned_site(&self, i: usize, zone: CellUse) -> Option<Site> {
        let risk_minor = self.scenario.zoning.as_ref()?.risk_minor;
        let cell = self.first_home(i, zone)?;
        Some(Site {
            cell,
            risk_minor,
            rank: 0,
        })
    }

    /// The best already-built developer lot in `zone` that can be redeveloped
    /// into apartments with at least twice as many homes.
    pub(super) fn redevelop_site(&self, i: usize, zone: CellUse, at: Tick) -> Option<Site> {
        let rules = self.scenario.housing.as_ref()?;
        let ev = rules.evolution.filter(|e| e.allow_redevelopment)?;
        let risk_minor = self.scenario.zoning.as_ref()?.risk_minor;
        let density = crate::land_use::density_in(zone)?;
        let n = &self.nations[i];
        let mut best: Option<((u64, u32, u32), Cell)> = None;
        for b in n.buildings.iter() {
            if self.land_use.at(b.cell) != zone || !self.land_use.reachable(b.cell) {
                continue;
            }
            if at.get().saturating_sub(b.completed_at.get()) < ev.min_age_ticks {
                continue;
            }
            let lv = self.scenario.land_value(i, n, &self.land_use, b.cell);
            let Some(next) = rules.type_at(lv.value_ppm, density) else {
                continue;
            };
            if !makes_way(b.slots, next.slots) {
                continue;
            }
            let (x, z) = b.cell.coordinates();
            let key = (u64::MAX - lv.value_ppm, z, x);
            if best.is_none_or(|(cur, _)| key < cur) {
                best = Some((key, b.cell));
            }
        }
        best.map(|(_, cell)| Site {
            cell,
            risk_minor,
            rank: 0,
        })
    }

    /// Of the best lots of each zone, one where the fewest homes of its kind are
    /// going up, so that every zone fills. A zone that cannot be built on holds
    /// up no other. When a zone has no vacant lot left (for instance after
    /// upzoning an existing neighbourhood), an eligible older lot may redevelop.
    fn plan_on_zones(&self, i: usize, at: Tick) -> Result<HousingPlan, Rejection> {
        let live = |own| {
            let projects = self.nations[i].projects.iter();
            projects.filter(|p| self.land_use.at(p.cell) == own).count()
        };
        let mut sites: Vec<_> = HOMES
            .into_iter()
            .filter_map(|zone| {
                if let Some(site) = self.zoned_site(i, zone) {
                    Some((live(zone), false, zone, site))
                } else {
                    let site = self.redevelop_site(i, zone, at)?;
                    Some((live(zone), true, zone, site))
                }
            })
            .collect();
        sites.sort_by_key(|&(live, redev, _, _)| (live, redev));
        let mut refused = None;
        for &(_, redev, _, ref site) in &sites {
            match self.housing_plan(i, at, Some(site)) {
                Ok(plan) => return Ok(plan),
                // A redevelopment site that is not yet profitable must never
                // mask a lack of vacant land (`NoEligibleSite`) from governors.
                Err(why) if !redev => refused = refused.or(Some(why)),
                Err(_) => {}
            }
        }
        // If a zone had a vacant site that could not be built (e.g. cheap
        // outskirts), still allow a profitable redevelopment on a dearer lot.
        for &(_, redev, zone, ref chosen) in &sites {
            if !redev
                && let Some(alt) = self
                    .redevelop_site(i, zone, at)
                    .filter(|s| s.cell != chosen.cell)
                && let Ok(plan) = self.housing_plan(i, at, Some(&alt))
            {
                return Ok(plan);
            }
        }
        match refused {
            Some(why) => Err(why),
            None => self.housing_plan(i, at, None),
        }
    }

    /// The next listed site that is not built, in a scenario without zones.
    /// Completed sites are skipped once.
    pub(super) fn listed_site(&mut self, i: usize) -> Option<Site> {
        let rules = self.scenario.housing.as_ref()?;
        let dev = &rules.developers[i];
        let nation = &self.nations[i];
        let cursor = &mut self.site_cursors[i];
        while dev
            .ranked_site(*cursor)
            .is_some_and(|s| nation.buildings.at(s.cell).is_some())
        {
            *cursor += 1;
        }
        dev.ranked_site(*cursor).copied()
    }

    pub(super) fn decide_housing(&mut self) {
        let Some(at) = self.tick.next() else { return };
        for i in 0..self.nations.len() {
            let Some(rules) = &self.scenario.housing else {
                return;
            };
            let actor = ActorId(rules.developers[i].actor);
            if self.nations[i].term_ended() {
                self.decisions[i] = Some(DeveloperDecision::Wait(Rejection::TermEnded));
                continue;
            }
            let mut quote = if self.scenario.zoning.is_some() {
                self.plan_on_zones(i, at)
            } else {
                let site = self.listed_site(i);
                self.housing_plan(i, at, site.as_ref())
            };
            let nation = &self.nations[i];
            let dev = &self
                .scenario
                .housing
                .as_ref()
                .expect("checked above")
                .developers[i];
            // A deadline overflow is checked after margin. Even the best site
            // cannot start, but v1 records the last eligible site's refusal.
            if self.scenario.zoning.is_none() && matches!(quote, Err(Rejection::Overflow)) {
                let last = dev
                    .sites
                    .iter()
                    .rfind(|s| nation.buildings.at(s.cell).is_none());
                quote = self.housing_plan(i, at, last);
            }
            let decision = quote.and_then(|plan| {
                let cell = plan.cell;
                let nation = self.nations[i].id;
                self.queue_command(
                    actor,
                    at,
                    game_core::commands::Command::ProposeHousing { nation, cell },
                )?;
                Ok(DeveloperDecision::Propose {
                    cell,
                    margin_minor: plan.margin_minor,
                    execute_at: at,
                })
            });
            self.decisions[i] = Some(decision.unwrap_or_else(DeveloperDecision::Wait));
        }
    }
}
