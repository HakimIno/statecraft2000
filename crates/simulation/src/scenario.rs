use crate::{
    Buildings, FOUR_SEAS, MAX_NATIONS, PermitFee, PermitRules, Project, Relief, Riches, Strength,
    budget::{Budget, BudgetRules},
    business::{BusinessRules, Workplace, WorkplaceProject},
    developer::HousingRules,
    land_use::ZoningRules,
    population::{Demography, PopulationRules},
    public_works::{Clinic, PublicProject, PublicWorksRules},
    town::{Town, TownRules},
    world::{Region, WorldMap},
};
use game_core::NationId;
use serde::Deserialize;
use std::{num::NonZeroU32, sync::Arc};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Definition {
    schema_version: u32,
    seed: u64,
    material: Material,
    permit_fee: Option<PermitRules>,
    housing: Option<HousingRules>,
    town: Option<TownRules>,
    founding: Option<crate::FoundingRules>,
    population: Option<PopulationRules>,
    zoning: Option<ZoningRules>,
    budget: Option<BudgetRules>,
    public_works: Option<PublicWorksRules>,
    business: Option<BusinessRules>,
    trade: Option<crate::trade::TradeRules>,
    land_value: Option<crate::LandValueRules>,
    migration: Option<crate::MigrationRules>,
    #[serde(default)]
    milestones: Vec<crate::Milestone>,
    par: Option<crate::score::Par>,
    nations: Vec<Nation>,
    /// Real ground by name, or `own` for a map that comes with the session.
    /// Fixtures give rectangles instead.
    map: Option<String>,
    #[serde(default)]
    regions: Vec<Region>,
    /// How much the land holds, and how evenly.
    #[serde(default)]
    riches: Riches,
}

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Material {
    pub key: String,
    pub price_minor: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stock {
    pub material: String,
    pub units: u32,
}

/// Initialized from opening endowments. Jobs and housing slots are capacities.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Nation {
    #[serde(deserialize_with = "nation_id")]
    pub id: NationId,
    pub governor: Option<NonZeroU32>,
    /// What its land is good for.
    #[serde(default)]
    pub strength: Strength,
    #[serde(skip)]
    pub permit_fee: Option<PermitFee>,
    #[serde(skip)]
    pub administration_minor: u64,
    /// Live housing projects in request order. At most `housing.max_projects`.
    #[serde(skip)]
    pub projects: Vec<Project>,
    #[serde(skip)]
    pub buildings: Buildings,
    pub residents: u32,
    /// Ages 0–17 and 65+. Adults are the rest. Required with `[population]`.
    #[serde(default)]
    pub children: u32,
    #[serde(default)]
    pub seniors: u32,
    /// With `[founding]`, once the governor chose the place.
    #[serde(skip)]
    pub founded: Option<crate::Founding>,
    #[serde(skip)]
    pub demography: Option<Demography>,
    /// When the nation reached each milestone, in scenario order.
    #[serde(skip)]
    pub milestones: Vec<game_core::Tick>,
    /// Scheduled like the permit fee. Present with `[migration]`.
    #[serde(skip)]
    pub relocation_grant: Option<PermitFee>,
    pub households: u32,
    pub workers: u32,
    pub jobs: u32,
    pub housing_slots: u32,
    pub treasury_minor: u64,
    pub developer_minor: u64,
    pub supplier_minor: u64,
    pub households_minor: u64,
    /// Opening balances of the budget's accounts. Required with `[budget]`.
    #[serde(default)]
    pub employers_minor: u64,
    #[serde(default)]
    pub creditors_minor: u64,
    #[serde(skip)]
    pub budget: Option<Budget>,
    #[serde(skip)]
    pub public_projects: Vec<PublicProject>,
    #[serde(skip)]
    pub clinics: Vec<Clinic>,
    /// Live workplace projects in request order. At most `business.max_projects`.
    #[serde(skip)]
    pub business_projects: Vec<WorkplaceProject>,
    /// Built by firms, in completion order. Shared between snapshots.
    #[serde(skip)]
    pub workplaces: std::sync::Arc<Vec<Workplace>>,
    /// Opening structures that are gone.
    #[serde(skip)]
    pub cleared: crate::Cleared,
    pub stock: Stock,
}

fn nation_id<'de, D: serde::Deserializer<'de>>(input: D) -> Result<NationId, D::Error> {
    NationId::new(u32::deserialize(input)?)
        .ok_or_else(|| serde::de::Error::custom("nations.id must be positive"))
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Scenario {
    pub map: WorldMap,
    /// The ground under it. Rectangles lie on the first map.
    pub relief: Arc<Relief>,
    /// The map was made for this session, so a save must hold it.
    pub own_map: bool,
    pub riches: Riches,
    pub material: Material,
    pub permit_fee: Option<PermitRules>,
    pub housing: Option<HousingRules>,
    /// Opening structures by nation slot. Immutable after load.
    pub towns: Vec<Town>,
    /// Towns that governors found themselves, instead of opening ones.
    pub founding: Option<crate::FoundingRules>,
    pub population: Option<PopulationRules>,
    /// Roads and zones at tick zero, and their costs.
    pub zoning: Option<ZoningRules>,
    pub budget: Option<BudgetRules>,
    pub public_works: Option<PublicWorksRules>,
    pub business: Option<BusinessRules>,
    pub trade: Option<crate::trade::TradeRules>,
    pub land_value: Option<crate::LandValueRules>,
    pub migration: Option<crate::MigrationRules>,
    pub milestones: Vec<crate::Milestone>,
    /// What scores half of the points, in place of each nation's opening.
    pub par: Option<crate::score::Par>,
    /// Score and milestone baselines by nation slot, set once at load.
    pub opening: Vec<crate::score::Opening>,
}

impl Scenario {
    pub fn load(input: &str, own: Option<Arc<Relief>>) -> Result<(Self, Vec<Nation>, u64), String> {
        let mut def: Definition = toml::from_str(input).map_err(|err| err.to_string())?;
        if def.schema_version != 1 {
            return Err(format!("unsupported schema_version {}", def.schema_version));
        }
        if def.material.key.trim().is_empty() || def.material.price_minor == 0 {
            return Err("material: expected a key and positive price_minor".into());
        }
        if !(1..=MAX_NATIONS).contains(&def.nations.len()) {
            return Err(format!("nations: expected 1 to {MAX_NATIONS}"));
        }
        def.nations.sort_by_key(|nation| nation.id);
        if let Some(rules) = &def.permit_fee {
            rules.validate()?;
        }
        for i in 0..def.nations.len() {
            let governor = def.nations[i].governor;
            if governor.is_some() != def.permit_fee.is_some() {
                return Err(
                    "permit_fee and governor grants must be supplied together for all nations"
                        .into(),
                );
            }
            if governor.is_some() && def.nations[..i].iter().any(|n| n.governor == governor) {
                return Err("nations.governor: duplicate actor".into());
            }
            def.nations[i].permit_fee = def.permit_fee.as_ref().map(PermitFee::initial);
        }
        let mut total_money = 0_u64;
        for (i, n) in def.nations.iter().enumerate() {
            let id = n.id.get();
            if i > 0 && def.nations[i - 1].id == n.id {
                return Err(format!("nations.id: duplicate nation {id}"));
            }
            if n.workers > n.residents
                || n.households > n.residents
                || (n.residents == 0) != (n.households == 0)
            {
                return Err(format!(
                    "nation {id}: invalid residents, households or workers"
                ));
            }
            if n.stock.material != def.material.key {
                return Err(format!(
                    "nation {id}: unknown stock.material {}",
                    n.stock.material
                ));
            }
            def.material
                .price_minor
                .checked_mul(u64::from(n.stock.units))
                .ok_or_else(|| format!("nation {id}: stock value overflow"))?;
            for balance in [
                n.treasury_minor,
                n.developer_minor,
                n.supplier_minor,
                n.households_minor,
                n.employers_minor,
                n.creditors_minor,
            ] {
                total_money = total_money
                    .checked_add(balance)
                    .ok_or_else(|| format!("nation {id}: opening balance total overflow"))?;
            }
        }
        let ids: Vec<NationId> = def.nations.iter().map(|n| n.id).collect();
        let own_map = def.map.as_deref() == Some("own");
        if own_map != own.is_some() {
            return Err("map: `own` and a map that comes with the session go together".into());
        }
        let relief = match (&own, &def.map) {
            (Some(own), _) => own.clone(),
            (None, Some(name)) => {
                Relief::named(name).ok_or_else(|| format!("map: unknown {name}"))?
            }
            (None, None) => FOUR_SEAS.clone(),
        };
        let map = match &def.map {
            Some(_) if !def.regions.is_empty() => {
                return Err("map: a named map has its own borders, so give no regions".into());
            }
            Some(_) => WorldMap::of(ids, &relief)?,
            None => WorldMap::load(ids, &def.regions)?,
        };
        let zoning = def.zoning.as_ref();
        let (towns, roads) =
            TownRules::build(def.town.as_mut(), &def.nations, &map, |nation, cell| {
                zoning.is_some_and(|z| z.zones_at_opening(nation, cell))
            })?;
        if let Some(population) = &mut def.population {
            population.validate(&mut def.nations)?;
        } else if def.nations.iter().any(|n| n.children > 0 || n.seniors > 0) {
            return Err("nations: children and seniors require a [population] table".into());
        }
        if let Some(budget) = &def.budget {
            budget.validate()?;
            for n in &mut def.nations {
                n.budget = Some(Budget::opening(budget, n));
            }
        } else if def
            .nations
            .iter()
            .any(|n| n.employers_minor > 0 || n.creditors_minor > 0)
        {
            return Err(
                "nations: employers_minor and creditors_minor require a [budget] table".into(),
            );
        }
        if let Some(founding) = &def.founding {
            if def.zoning.is_none() || def.town.is_some() {
                return Err("founding requires [zoning] and no [town]".into());
            }
            founding.validate()?;
        }
        if let Some(zoning) = &mut def.zoning {
            zoning.validate(&map, &towns, roads, def.founding.is_some())?;
        }
        // Costs are bounded at the highest price the rules allow.
        let mut price = def.material.price_minor;
        if let Some(trade) = &def.trade {
            if def.business.is_none() {
                return Err("trade requires [business]".into());
            }
            trade.validate(price)?;
            for n in &mut def.nations {
                if let Some(b) = &mut n.budget {
                    b.posted_price_minor = Some(price);
                }
            }
            price = trade.max_price_minor;
        }
        if let Some(works) = &def.public_works {
            if def.zoning.is_none() || def.budget.is_none() {
                return Err("public_works requires [zoning] and [budget]".into());
            }
            let upkeep = def.budget.as_ref().and_then(|b| b.bridge_upkeep_minor);
            if works.bridges.is_some() != upkeep.is_some() {
                return Err(
                    "public_works.bridges and budget.bridge_upkeep_minor go together".into(),
                );
            }
            if !works.stores.is_empty() && def.business.is_none() {
                return Err("public_works.stores requires [business]".into());
            }
            works.validate(price)?;
        }
        if let Some(business) = &def.business {
            if def.zoning.is_none() || def.budget.is_none() || def.permit_fee.is_none() {
                return Err("business requires [zoning], [budget] and [permit_fee]".into());
            }
            let housing: Vec<_> = def
                .housing
                .iter()
                .flat_map(|h| h.developers.iter().map(|d| d.actor))
                .collect();
            business.validate(&def.nations, &housing, price)?;
        }
        if let Some(value) = &def.land_value {
            if def.zoning.is_none() || def.housing.is_none() {
                return Err("land_value requires [zoning] and [housing]".into());
            }
            value.validate()?;
        } else if def.housing.as_ref().is_some_and(HousingRules::varies) {
            return Err("housing.types require [land_value]".into());
        }
        if let Some(housing) = &mut def.housing {
            housing.validate(&def.nations, &map, &towns, price)?;
            if def.zoning.is_some() && housing.lists_sites() {
                return Err(
                    "housing: a scenario with [zoning] cannot list sites or site areas".into(),
                );
            }
        }
        if let Some(migration) = &def.migration {
            if def.population.is_none() || def.budget.is_none() {
                return Err("migration requires [population] and [budget]".into());
            }
            migration.validate()?;
            for n in &mut def.nations {
                n.relocation_grant = Some(PermitFee::initial(&migration.grant));
            }
        }
        if let Some(par) = &def.par {
            if def.budget.is_none() {
                return Err("par requires [budget]".into());
            }
            par.validate()?;
        }
        let scenario = Self {
            map,
            relief,
            own_map,
            riches: def.riches,
            material: def.material,
            permit_fee: def.permit_fee,
            housing: def.housing,
            towns,
            founding: def.founding,
            population: def.population,
            zoning: def.zoning,
            budget: def.budget,
            public_works: def.public_works,
            business: def.business,
            trade: def.trade,
            land_value: def.land_value,
            migration: def.migration,
            milestones: def.milestones,
            par: def.par,
            opening: Default::default(),
        };
        scenario.validate_milestones(&def.nations)?;
        Ok((scenario, def.nations, def.seed))
    }
}
