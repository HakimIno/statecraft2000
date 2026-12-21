# Land value

The [land value module](../../crates/simulation/src/land_value.rs) prices home
lots by location. See [ADR 0026](../adr/0026-land-value.md). It runs only when
the scenario has a `[land_value]` table, which needs `[zoning]` and
`[housing]`. Without one every lot is worth the scenario's price and home sites
rank by distance to the town centre.

| | |
| --- | --- |
| Owner | Simulation, for the derived home-lot ranks. No new saved state. |
| Reads | The nation's opening workplaces, firm workplaces and clinics. |
| Writes | The rank of each eligible home lot in the developer's candidate index. |
| Commands | None. Zoning, roads, workplaces and clinics change it. |
| Facts | None. `Snapshot::land_value(cell)` reports a lot's value and its parts. |
| Cadence | A lot is valued when its candidate entry refreshes, and again when a workplace or clinic completes within reach. The developer reads it at each decision. |
| Invariant | Every home candidate's rank equals its current value. Values stay within 0 and 4,000,000 ppm. |
| Failure | Invalid rules fail at load. |

## Value

A lot's value, in millionths of `expected_per_slot_minor`, is the sum of:

| Part | Rule |
| --- | --- |
| Base | `base_ppm`. |
| Jobs | Every opening or firm job of the lot's nation counts by closeness: fully at the lot, not at all from `jobs_radius_cells`. Weighted jobs up to `jobs_for_full` earn up to `jobs_ppm`, in proportion. |
| Clinic | `clinic_ppm` if a completed clinic stands within `clinic_radius_cells`. |
| Industry | Minus `industry_ppm` if an industrial workplace stands within `industry_radius_cells`. |

Distances are straight lines between cells, in cells. Only the lot's own
nation's structures count.

## Use

The [housing developer](construction.md) multiplies expected proceeds by the
value of the lot it would build on. Home candidates order by value, highest
first, then by distance to the town centre and row-major order. The most
valuable eligible lot is the developer's site, so if it misses the margin every
other lot does too.

The client's lot panel shows a vacant or home-zoned lot's value, its weighted
jobs within reach, and whether a clinic or industry is near. Its
[land value map](client.md) colours all buildable land.
`Snapshot::land_value_field(area)` values a whole rectangle, gathering each
nation's sources within reach once; it equals `land_value` at every cell.
