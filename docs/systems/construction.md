# Private housing

## Employment and investment

[Population](population.md) keeps a live project's reserved workers first,
then fills regular jobs from the remaining workers. The remainder is
available. A project needs that many available workers, or with
`hires_from_jobs` any workers not already on construction. Unmet households equal
households minus completed slots, floored at zero. These counts reflect each
commit immediately and are read at every economic evaluation.

With a `[[housing.types]]` list the site's [land value](land-value.md) picks
the building: the last type whose minimum the value reaches. Types may have a `density`. Then only
those of the zone's density count, and a lot worth less than all of them waits as
`LandTooCheap` ([ADR 0049](../adr/0049-zones-beside-roads-and-a-city-from-nothing.md)). The type sets the homes,
material, crew, duration and expected proceeds per home of that project. The
`[housing]` keys describe the standard building. The permit fee, the site's risk
and the minimum margin are quoted for it and scale with the number of homes, so
a pair of houses pays a tenth of the fee of 20 apartments. Without the list
every project is the standard building. `Snapshot::housing_at(cell)` reports
what a lot calls for now, if anything. A project keeps the type it started with
([ADR 0029](../adr/0029-drawn-towns.md)).

Every 20 ticks a [developer](../../crates/simulation/src/developer.rs) compares
its permitted sites with waiting. It may hold up to `max_projects` live
projects, one by default, and proposes at most one per evaluation
([ADR 0024](../adr/0024-growth-loop.md)). Expected proceeds equal the smaller of
demand and new slots times the configured proceeds per slot. Demand is unmet
households, plus [latent households](population.md#interaction-with-housing)
when population dynamics are on, less slots under construction.
`Snapshot::demand` publishes the same figure. With a `[land_value]` table,
expected proceeds are scaled by the site's [land value](land-value.md).
Subtract material cost, wages, the active permit fee and the site's risk
allowance. Require at least the configured minimum margin. Choose the best
eligible margin and break ties by lowest Z then X. Risk and expected proceeds
are estimates. Neither posts a transfer. The cooldown sets the earliest next
start relative to the last completion.

Only risk varies by site in v1. Within a nation the highest feasible margin
therefore belongs to the lowest-risk vacant buildable site. After validating
all grants, rank those sites by risk, Z and X. A `site_area` adds every
eligible cell of its rectangle, except opening lots and gaps between town
blocks, ranked by distance to the town centre after listed sites of the same
risk. Advance a cursor past completed
cells only. Never skip a site for a temporary fee, shortage or cooldown.
Demand is checked before the site, so `NoEligibleSite` means unmet demand
without land.
When deadline arithmetic overflows, preserve v1's last applicable refusal
in authored order. [ADR 0009](../adr/0009-indexed-housing.md) lists changes
that would invalidate this optimization.

The last evaluation is visible through `Snapshot::developer_decision`. A
proposal goes through [command validation](../contracts/COMMANDS.md) on the
next tick. Recompute costs and eligibility at that tick. A failed proposal
leaves all inputs available for later evaluation.

## Approval and completion

[Construction](../../crates/simulation/src/construction.rs) checks exclusivity,
[land](world.md), capacity bounds, labor, timing and investment conditions.
[Economy](../../crates/simulation/src/economy.rs) checks funding and applies
the [accounting contract](../contracts/STATE_OWNERSHIP.md). Only a complete
commit can emit `HousingStarted`. A grant alone never reserves a site.

Each live project holds its inputs until its due tick. Due projects of all
nations settle in request ID order after commands and before economic decisions. A single
`HousingCompleted` fact identifies the site and settlement. The new building
records actual output at material plus labor cost. Its permit fee is a transfer
to government. The building adds capacity once and keeps its site occupied.
No new residents, rent, sale proceeds or recurring payroll are generated.

[Town plan tests](../../crates/simulation/tests/town_plans.rs) check the size of
projects by land value.

The [scenario tests](../../crates/simulation/tests/housing.rs) compare two
runs, reconcile every tick and verify that stale quotes, ineligible land,
missing inputs and duplicate occupation cannot produce free buildings.

## Organic evolution and redevelopment

With an optional `[housing.evolution]` table
([ADR 0065](../adr/0065-modular-homes-and-organic-evolution.md)), low-density
homes (`slots <= 7`) carry an authoritative tier (`level` in `1..=3`), exposed
read-only through `StructureState::Completed`.

- **Starting tier:** New low-density projects start at Lv.1 below
  `level2_value_ppm`, Lv.2 at `level2_value_ppm`, and Lv.3 at
  `level3_value_ppm`.
- **Monthly upgrades (`advance_evolution`):** At `BUDGET_INTERVAL` (after
  `advance_budget`, before `post_prices`), each active nation outside fiscal
  crisis upgrades up to `max_upgrades_per_month` aging homes (`level < 3`,
  age at least `min_age_ticks * level`) whose land value reaches the next tier,
  ordered deterministically by `(u64::MAX - value_ppm, z, x)`. Each upgrade
  buys `upgrade_material_units` domestically (`developer_minor -> supplier_minor`
  via `sell_material`), pays `upgrade_cost_minor` (`developer_minor ->
  households_minor`), adds `bonus_slots_per_level` slots, raises `output_minor`
  (increasing the property-tax base), and emits `Fact::HousingUpgraded`.
- **Market redevelopment (`allow_redevelopment = true`):** When a residential
  zone has no vacant lot—or its vacant lot is refused while an older built lot
  is dearer—`redevelop_site` selects the highest-value aging developer building
  where `type_at(value, density)` provides at least twice its current slots.
  Margins are quoted on net added slots (`new_slots - old_slots`), and
  unprofitable redevelopment never masks `Rejection::NoEligibleSite`. Starting
  redevelopment removes the developer's old building, deducts `old_slots`, and
  emits `Fact::HousingRedeveloped` before `Fact::HousingStarted`.

[Evolution tests](../../crates/simulation/tests/evolution.rs) verify Lv.1→Lv.2→Lv.3
upgrades, exact cash conservation, upzoned redevelopment, deterministic
checkpoint roundtrips, and invalid configuration rejection.
