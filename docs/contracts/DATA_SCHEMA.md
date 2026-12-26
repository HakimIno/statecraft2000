# Data and compatibility

[ADR 0003](../adr/0003-content.md) selects TOML for authored definitions. This
document distinguishes the current file format from future boundary requirements.

## Scenario version 1

See [four_nations.toml](../../content/scenarios/four_nations.toml) for all
required keys. Unknown fields fail decoding. Map geometry and tick rate are fixed
for this version. The host can override the seed before initialization.

The optional `[permit_fee]` table and per-nation `governor` grants must appear
together. Without either, older scenarios load without policy authority.
Governors are unique positive 32-bit actor IDs. The initial rate is within
inclusive, distinct minimum and maximum bounds. Administration cost, delay
and cooldown are positive. The administration account starts at zero and
pending state is simulation-owned.

The optional `[housing]` section enables [private housing](../systems/construction.md).
It requires the fee policy and one distinct developer actor per nation, separate
from governor IDs. Each developer lists its optioned cells and per-site risk
allowances. Site coordinates must be unique within the list and inside the
assigned territory. Lists may be empty. Check buildability at proposal time.
Project quantities, duration, cooldown, wage, expected proceeds per slot and
minimum margin are positive. Reject overflowing costs or gross estimates.

In `[housing]`, the optional `[[housing.types]]` list gives the buildings that
[land value](../systems/construction.md#employment-and-investment) calls for. It
needs `[land_value]`. Each entry has `min_value_ppm`, `slots`, `material_units`,
`workers`, `duration_ticks` and `expected_per_slot_minor`. The first minimum is
zero and they rise along the list. Either every entry or none has a `density` of `low`,
`medium` or `high`. Then they are listed in that order and minimums rise within each. Quantities are positive and their products
must not overflow.

The optional `[town]` table places the [opening city](../systems/world.md#opening-city),
from either districts or plans.

`[[town.plans]]` gives one drawn plan per nation: `nation_id`, `streets` and
`places`. A street is a list of `[x, z]` corner cells on the nation's buildable
land, with at most 4,096 street cells per nation. A place has a `centre`, `homes`
as `[households, buildings]` and `works` as `[jobs, buildings]`, each with
positive sizes listed largest first. The first place is the town and its centre is the
nation's. All places together must hold exactly the nation's `housing_slots` and
`jobs` and fit beside the streets.

A block grid sets positive `home_slots`, `workplace_jobs` and `block_cells`, and one
`[[town.districts]]` rectangle per nation. Each nation's `housing_slots` and
`jobs` must be multiples of the unit sizes, and its district must hold that
many owned, buildable lots. A developer site cannot be an opening lot.
Without the table, capacities are totals with no structures.

The optional `[population]` table enables [monthly demography and
migration](../systems/population.md). Its yearly rates are parts per million,
each at most 1,000,000. A cohort's deaths and ageing together stay within that
bound. `migrant_household` has at least one adult. Each nation then lists
`children` and `seniors`, which must leave adults for at least its workers.
Without the table, those keys must be absent or zero. `newcomers`, zero by default, is how many
households may look for work at once.

In `[housing]`, a developer may give a `site_area` of `min`, `end` and
`risk_minor` instead of, or besides, `sites`. Optional `hires_from_jobs`
lets construction draw workers from regular jobs. Optional `[housing.evolution]`
gives houses [levels 1 to 5](../systems/construction.md#houses-that-get-better-and-redevelopment). Without
`[budget]` nobody is paid and they stay at level 1. It has `saving_ppm` and `material_ppm`, positive `min_age_ticks` for redevelopment, optional
`allow_redevelopment` (false by default) and four `steps` with `pay_minor`, `value_ppm` and `savings_minor`.

The optional `[budget]` table enables the [monthly money cycle](../systems/budget.md).
It gives `wage_minor`, optional `office_wage_minor` (at least `wage_minor`), `rent_per_slot_minor`, `consumption_ppm` (monthly),
`road_upkeep_minor` for `lane`, `street` and `avenue`, optional
`bridge_upkeep_minor` for the same, yearly `interest_ppm`, `debt_base_minor`,
`debt_revenue_multiple`, a positive `crisis_months`, and `income_tax` and
`property_tax` with `initial_ppm`, `min_ppm`, `max_ppm`,
`administration_minor`, `delay_ticks` and `cooldown_ticks` under the permit fee
rules. Rates are at most 1,000,000. Each nation then may give
`employers_minor` and `creditors_minor`. Without the table they must be absent
or zero. Every opening balance counts toward the overflow-checked map total.

The optional `[public_works]` table needs `[zoning]` and `[budget]`. It
gives:

- a positive `workers` for each crew
- `roads` with `material_units`, `wage_minor` and `ticks` per cell for each of `lane`,
  `street` and `avenue`
- optional `bridges` of the same form. It needs `bridge_upkeep_minor` in `[budget]`,
  and the other way round. Without them no road crosses water
- `clinic` with `material_units`, `wage_minor`, `duration_ticks`,
  `capacity`, monthly `staff_minor` and `death_reduction_ppm` at most
  1,000,000

- optional `hospital` with the clinic's keys except `death_reduction_ppm`
- optional `stores`, a table for any of `walkup`, `showroom`, `parade`, `terraces`, `department`, `rotunda`, `arcade` and `mall`:
  `lot` as `[wide, deep]` in squares of 8 m, `jobs`, `material_units`, `wage_minor`, `duration_ticks`, and `milestones`, zero by default,
  the number that a nation has to reach first, or all of them where there are fewer. They need `[business]`

All quantities are positive. The largest road's cost and duration, and a
clinic's, hospital's or store's cost, must not overflow at the material price. See
[public works](../systems/public-works.md).

The optional `[migration]` table needs `[population]` and `[budget]`. It gives
`relocation_ppm` and `service_ppm` at most 1,000,000, a positive
`abroad_lead_ppm` and `grant_months`, and `grant` with `initial_minor`,
`min_minor`, `max_minor`, `administration_minor`, `delay_ticks` and
`cooldown_ticks` under the permit fee rules. The optional `[[milestones]]` list
needs `[population]`. Each of at most eight has a `name`, either a `residents_ppm`
above 1,000,000 or a count of `residents` above every opening, the same key for all and rising along
the list, and optionally `unlocks` with `medium_homes`, `high_homes`, `offices`,
`hospital` or `relocation_grant`. Each unlock appears once and its rules must
exist. See [goals and migration](../systems/goals.md).

The optional `[par]` table needs `[budget]`. It gives positive `homes`, `jobs`, `income_minor` for each
household and `finances_minor`, which score half of the [points](../systems/game-frame.md).

The optional `[business]` table needs `[zoning]`, `[budget]` and
`[permit_fee]`. It gives positive `units_per_worker`, `target_cover_months`
and `cooldown_ticks`, `sales_cover_ppm` at most 1,000,000, and `commerce`
and `industry` rules. Each set of rules has positive `jobs`, `material_units`,
`workers`, `wage_per_worker_minor`, `duration_ticks`,
`expected_per_job_minor` and `minimum_margin_minor`, whose products must not
overflow. Optional `offices` rules of the same form apply to land for offices. `vacancy_jobs`, zero by
default, is the least that `vacancy_ppm` allows. Optional `stores` has `lots`, sizes as in `[zoning.lots]`, a positive
`residents_per_job`, optional `shops_stay_ticks`, without which no shop makes way, and `terms` of the same form as `commerce` with more jobs. `[[business.developers]]` lists one `nation_id` and `actor` per
nation in nation order. Actors must differ from governors and housing
developers. `[[zoning.commercial]]` and `[[zoning.industrial]]` rectangles
follow the residential form. See [firms](../systems/business.md).

The optional `[trade]` table needs `[business]`. It gives `price_step_ppm`
from 1 to 1,000,000, `min_price_minor` and `max_price_minor` around the
material price, with a positive minimum, and `reserve_months`. Rule costs are
then bounded at the maximum price. See [prices and trade](../systems/business.md#prices-and-trade).

The optional `[founding]` table needs `[zoning]` and no `[town]`: each governor
[founds a town](../systems/founding.md) by the sea, so each nation needs a low coast. It gives `exit_cells`, from
6 to 32, how far the first road from the harbour reaches into the land.

The optional `[land_value]` table needs `[zoning]` and `[housing]`. It gives
`base_ppm`, `jobs_ppm`, `clinic_ppm` and `industry_ppm`; `jobs_radius_cells`,
`clinic_radius_cells` and `industry_radius_cells` from 1 to 120; and a
positive `jobs_for_full`. `water_ppm` and `water_radius_cells`, from 1 to 80, are optional and come together. So are `park_ppm`, `park_radius_cells`, from 1 to 40, and `park_squares`. `jobs_full_ppm`, zero by default, is at most
1,000,000. Base plus all bonuses is at most 4,000,000, and the
industry penalty at most the base. See [land value](../systems/land-value.md).

The optional `[zoning]` table enables [roads and zones](../systems/land-use.md).
It needs a `[town]` with streets for every nation and forbids developer
`sites` and `site_area`. `road_cell_minor` is positive and `zone_minor` may be zero;
`risk_minor` applies to every zoned parcel. Each `[[zoning.residential]]`
entry gives a `nation_id` and an end-exclusive `min`/`end` rectangle wholly
on that nation's land. Drawn streets or town gaps become road; the rectangles become
residential except where road runs.
`[zoning.lots]` is optional. For `low`, `medium`, `high`, `mixed`, `commercial`, `offices` and `industrial` it lists
the sizes of lots as `[wide, deep]` in squares of 8 m, `wide` along the road. A size listed twice comes twice as often.
A zone without a list has lots of `[2, 2]`.

- Supply one to four nations with unique positive 32-bit IDs. Input order is immaterial.
  `strength` is optional: `mixed`, the default, `mines`, `farms`, `fishing` or `woods`.
  Residents, households, eligible workers, jobs, housing slots and stock units
  are unsigned 32-bit counts. Households and workers cannot exceed residents.
  Only an empty population can have zero households.
- Specify one material with a nonempty key and positive unit price. Each
  supplier's stock must refer to it. Treasury, developer, supplier and aggregate
  household balances are endowments in minor units. The opening cash total
  and each stock valuation must fit unsigned 64-bit arithmetic.
- `map` gives every cell its owner and ground. `four_seas` is the map in the program. `own` stands for one that
  the host supplies with the scenario, as a [made map](../systems/worldgen.md) or from a save; one without the other is an
  error. Without `map`, `[[regions]]` must cover the world. Giving both, or an unknown name, is an error.
- `riches` is optional: `natural`, the default, `balanced`, `uneven`, `scarce` or `plenty`. With `strength` it
  decides [what the land holds](../systems/resources.md#riches-and-strengths).
- Each region assigns an owner and buildability to a rectangle of cells.
  Coordinates are [x, z] with inclusive min and exclusive end.
  See [world invariants](../systems/world.md).

## Goods and survey, version 1

[`content/resources.toml`](../../content/resources.toml) is shared by all scenarios and built into the program. A
reader accepts `schema_version = 1` only. An unknown field is an error.

- `[[resources]]` is a good: `id` from 1 on, which never changes and is never given again, `key`, `category` (`raw`, `fuel`,
  `material`, `provision` or `goods`), `unit` (`cubic_metre` or `tonne`), `value_minor` above zero and `renewable`.
- `[survey]` has `cell_metres`, the side of a square: a multiple of 16 that divides 16,000.
- `[[survey.minerals]]` names a `resource` that does not renew itself. `relief_m` has four rising heights: how much the ground
  must rise and fall around a place for the first chance, for the best, until where it stays best, and from where there is none.
  `count` is the most deposits on the map, `apart_m` the least distance between them, `radius_m` their smallest
  and largest size, and `units_per_cell` what a square holds where it is richest.

[How the survey uses them](../systems/resources.md).

## Target boundaries

| Boundary | Required information |
| --- | --- |
| Scenario | Schema version, seed, schedule, four distinct nation IDs, actor grants, territories, parcels, cohorts, accounts and initial stocks |
| Resources and housing | Stable definition keys, integer units, material quantities and prices, labor requirements, duration in ticks, eligible land and housing slots |
| Policy and developer tuning | Fee bounds, administrative cost, activation delay, cooldown, expected return inputs, risk and minimum margin |
| Runtime | Stable instance IDs, definition references, checked money in minor units, quantities in named units, integer ticks. Display names and ECS handles are never persistent identities. |
| Save | Save version, compatible definition set identity, schedule, completed tick, seed and generator state, ID counters, authoritative domain state, grants, pending requests, sequence history and simulated decision memory |
| Network, future | Protocol version, session and request identity, tick, authorized payload, baseline tick for changes |

Validate definitions before starting a session. Reject duplicate or missing IDs,
unknown references, overlapping land claims, impossible cohort totals, invalid
units, overflow, negative inputs and zero durations or periods. Report the file,
key and reason. Validate all derived bounds needed to initialize the world.
Introduce fields with their consuming system. Keep tuning in content.

Follow the [version 1 save contract](../systems/persistence.md).
Save only at completed tick boundaries. Decode into isolated state, check schema,
content identity, references, reservations, escrow and all ownership invariants,
then replace the session atomically. Rebuild derived views. Reject incompatible
or corrupt input without disturbing the running session. Never persist GPU
handles, sockets or live authentication credentials. Require a separate decision
for migrations and wire or storage encoding.
