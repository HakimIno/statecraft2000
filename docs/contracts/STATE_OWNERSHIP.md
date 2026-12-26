# State ownership

Simulation owns the session. Each row identifies the sole writer within it.
Names denote logical modules until extraction. Read across rows through explicit
inputs. Commands, receipts and facts follow [commands](COMMANDS.md) and
[events](EVENTS.md). Cadences refer to [tick order](SIMULATION_ORDER.md).

| Owner and writes | Reads | Input → output | Cadence | Invariant and failure |
| --- | --- | --- | --- | --- |
| Session — tick, seed streams, stable ID counters, actor grants, queue and receipt history | Validated scenario, host identity, domain checks | Requests → outcomes, ordered views | Every tick | Unique IDs and one execution per request. Refuse unknown actors, stale ticks and overflow. |
| World — nation identities, territory, parcel rules, immutable opening structures, where each town was founded, roads, painted zones and the lots of buildings, completed buildings, occupied-cell index and housing capacity | Scenario, active project, completion proof | Internal occupy → parcel state for project facts. Governor founding, road and zone commands → `TownFounded`, `RoadBuilt`, `RoadRemoved` and `ZoneChanged` | On commit | One record per occupied cell. Each live project is the sole reservation of its cell. Roads only on vacant owned land or over water between two shores of it, and connected to the nation's network. One town for a nation. Reject overlap and mismatched rights. |
| Nature — nothing: what the land holds is [worked out](../systems/resources.md) from the relief, the borders and the seed | Relief, territory, seed, registry of goods | None → levels, deposits and shares of nations | Once, when a view first asks | The same for a seed on every machine. Never saved. |
| Policy — active rate, pending terms, activation tick, cooldown, for the permit fee and the relocation grant | Grants, policy definition, treasury affordability | Change fee or grant → scheduled and activated | Command and due tick | One pending change per nation. Reject invalid terms or timing. |
| Economy — treasury and private accounts, employers (commerce), supplier (industry) and creditors, production and material use, posted prices, imports and exports, tax rates, debt, crisis count and term end, material stocks, project escrow, ledger, activity totals | Approved plans, labor progress, locked costs, employment, occupancy, road cells | Internal postings → transfers and consumption. Governor tax and debt commands → scheduled rates, loans and repayments | On commit, tick start and budget month | Checked nonnegative balances and equal debits and credits. The map total never changes. Reject uncovered costs. |
| Population — cohorts, labor assignments, worker reservations, derived demand, moves between nations, milestones reached | Job slots, occupied parcels and building definitions | Internal assignment or release → employment and demand changes | On reservation or release, economy and population steps | Workers assigned once, employed ≤ eligible ≤ residents. Refuse excess reservations. |
| Construction — housing projects, locked requirements, progress, completion status; the public projects of each crew, clinics and hospitals; business projects and workplaces, with the stores that a governor placed | Parcel reservation, escrow, workforce, elapsed ticks | Propose housing, propose workplace, build road, build service and build store → started and completed | Command and every tick | No early or duplicate completion. At most eight public orders per crew. At most `max_projects` housing and business projects each. Block progress if required backing is missing and report the invariant failure. |
| Households — level of each house, and the people, work, pay and savings of each developer building | Homes, workers, jobs, workplaces, wages and tax posted in the month, land value, material stock | None → better houses, with the material sold through economy | Monthly, after the budget | Pay adds up to wages that were paid. An upgrade adds no homes. What is missing leaves the house as it is. |
| Developer decisions — ranked sites, derived cursor, zoned candidate index and prior choice | Grant, demand, land, roads and zones, completed buildings, policy, cost, risk and capital | No external command → housing proposal or abstention | Rank at load, re-check affected cells on map commands and project starts and home lots near a completed workplace or clinic, evaluate every 20 ticks | No direct spending or placement. Skip only permanently occupied cells. Break ties by Z then X. With zoning, only reachable residential cells, ordered by [land value](../systems/land-value.md) when configured. |

## Accounting for one building

1. Scenario opening balances and stocks are explicit endowments. Give each
   nation distinct accounts. The treasury is an economy account. A developer
   references its account and never holds a second cash balance.
2. On approval, pay the permit fee to the treasury and material price to the
   supplier. Move supplier stock and the wage budget into project escrow.
   Reserve available workers and one parcel in the same commit.
3. Count work only while backed by reserved labor and inputs. On completion
   consume the locked materials, pay escrowed wages to households, release
   workers and convert the reservation into one building. Record wages and
   construction output once. No implicit loans or recurring free production.
4. Derive capacity from completed housing in household slots. Unmet demand is
   the positive difference between households and slots. Completion creates
   no residents. Refresh affected employment and capacity views on commit.

See [private housing](../systems/construction.md). Later infrastructure, politics, diplomacy and
military systems need their own rows before introduction. They request financial
postings through economy and territory changes through world.
