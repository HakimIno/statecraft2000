# 0065 • Modular procedural homes, 3D parallax interiors, and organic Lv.1–Lv.3 residential evolution

- **Date:** 2026-12-25
- **Status:** Accepted. [0067](0067-houses-that-stand-on-their-land.md) replaces how yards, slopes and approaches are drawn. [0081](0081-houses-that-people-earn.md) replaces tiers and variants

## Context

Low-density residential neighbourhoods had three structural limits compared with modern city builders such as *Cities: Skylines II* and *Citystate Metropolis*:

1. **Flat glazing and harsh lighting:** Window shaders masked interiors behind an opaque `+0.24` Fresnel sky veil and lacked multi-layer interior parallax, while ambient light lacked warm sunlit ground bounce and countryside grass/turf skewed neon-green.
2. **Fixed single-size residential boxes:** Static 16 × 16 m house models ignored multi-size zoned lots (`16×16`, `16×24`, `24×24`), left side gaps between lots instead of continuous residential street fronts, and did not visibly grow from starter cottages into upscale estates.
3. **Static residential lifecycle:** Once a low-density home was built, it never evolved as surrounding jobs, parks, and clinics raised land value, and upzoning an already-built neighbourhood left old houses frozen unless manually bulldozed.

## Decision

We upgrade both presentation and headless simulation across three decoupled layers while preserving strict simulation authority and determinism:

### 1. Shader & lighting realism (presentation only)
- **`apps/client/src/boxes.wgsl`**: Upgrade `fn room(...)` to multi-layered 3D parallax interiors (hardwood floor + rug, warm textured walls + baseboard, framed back-wall art/credenza, mid-depth furniture/floor-lamp parallax plane, recessed ceiling glow, sheer curtains/blinds, and recessed frame shadows). Replace the opaque Fresnel sky veil in `fn glazing(...)` with physically grounded dielectric Fresnel (`0.055 + 0.88*(1-nv)^4.4`) so interiors read clearly by day and glow warmly at night. Add ground-contact wall darkening, eave crevice AO, and natural multi-scale olive-emerald residential turf (`VisualKey::Lawn`).
- **`apps/client/src/render/light.wgsl`, `land.wgsl`, `post.wgsl`**: Add warm sunlit ground-bounce ambient light on undersides/soffits, deepen multi-bounce GTAO, desaturate dry meadow and lush grass terrain tints, and tighten filmic tone mapping (`bend = 1.36`, photographic saturation `1.03`).

### 2. True modular procedural residential engine (presentation only)
- **`apps/client/src/homes/` (`kit.rs`, `mod.rs`)**: Build low-density residences (`slots <= 7`) procedurally on demand and cache them inside `buildings::Library` via `Key::Home(HomeBlueprint)`.
- **`HomeBlueprint { country, level: 1..=3, row, size: [u8; 2], variant: 0..4 }`**: Adapts massing, yards, driveways, walkways, boundary fences, gate piers, carports, balconies, patios, and pools/koi ponds to the actual lot width and depth (`8×16`, `16×16`, `16×24`, `24×24`) across all four countries (China, Japan, South Korea, Singapore) and three architectural tiers:
  - **Lv.1:** Humble pioneer cottages with simple gable/shed roofs, front walkways, and timber/brick boundary fences.
  - **Lv.2:** Two-storey suburban family homes with recessed windows, balconies/decks, driveways with `Item::Approach` street aprons, carports, and parked vehicle marks.
  - **Lv.3:** Multi-wing affluent villas and courtyard estates with grand entries, pergolas/curved roofs, double driveways, water features, and landscaped gardens.
- **`apps/client/src/scene.rs`**: Built homes (`completed_at > 0`) read their authoritative tier from `StructureState::Completed { level, .. }`; opening towns (`completed_at == Tick::ZERO`) derive visual tier from local land value. Slope-filling `VisualKey::Foundation` stays tucked beneath ground (`y <= 0`) and only emits when terrain relief across the lot exceeds `0.08 m`.

### 3. Headless organic evolution & market redevelopment (`crates/game-core`, `crates/simulation`)
- **Authoritative tier (`Building::level`, `Project::level`, `StructureState::Completed { level, .. }`)**: Stored as `u8` (`1..=3`, serde default `1`) and exposed read-only via `WorldView`.
- **Optional `[housing.evolution]` rules (`EvolutionRules` in `developer.rs`)**:
  - Newly built low-density homes (`slots <= 7`) start at `level_for(value_ppm)` (`1` on pioneer land below `level2_value_ppm`, `2` at `level2_value_ppm`, `3` at `level3_value_ppm`).
  - Monthly (`BUDGET_INTERVAL`, after `advance_budget` and before `post_prices`), `Simulation::advance_evolution` upgrades up to `max_upgrades_per_month` eligible aging homes (`slots <= 7`, `level < 3`, age `>= min_age_ticks * level`) per nation in deterministic `(u64::MAX - value_ppm, z, x)` order, skipping ended or fiscal-crisis nations.
  - **Conserved accounting:** Upgrading transfers material cost (`developer_minor -> supplier_minor` via `sell_material`, recording monthly material usage) and renovation labour (`developer_minor -> households_minor`), adds `bonus_slots_per_level` to `b.slots` and `n.housing_slots`, increments `b.output_minor` (raising monthly property tax base) and `b.materials_consumed`, and emits `Fact::HousingUpgraded`.
- **Market redevelopment (`allow_redevelopment = true`)**:
  - When a residential zone has no vacant lot (e.g., an already-built neighbourhood upzoned from Low to Medium/High, or a built-out high-value Low block), `redevelop_site` selects the highest-land-value aging developer building where `rules.type_at(value, density)` offers at least `2×` the current slots.
  - Profitability is quoted strictly on **net added homes** (`new_slots - old_slots`). Redevelopment refusals never mask `Rejection::NoEligibleSite` when no vacant land remains, preserving honest land-shortage signals for governors and AI.
  - On start, `start_housing` removes the developer's old building, deducts `old_slots` from `housing_slots`, emits `Fact::HousingRedeveloped` before `Fact::HousingStarted`, and commits the new project normally.
- **Scenario & save compatibility**: `content/scenarios/new_city.toml` enables `[housing.evolution]` (`890k` / `1,020k` thresholds) and adds `[2, 2]` (16 × 16 m) starter lots to `[zoning.lots].low`. Checkpoint `RULESET` bumps to `13`. Scenarios without `[housing.evolution]` keep identical behaviour.

## Consequences

- Pioneer cities organically begin with compact Lv.1 starter cottages and visibly transform into Lv.2 family neighbourhoods, Lv.3 courtyard villas, and redeveloped apartment districts as the governor adds jobs, parks, clinics, and higher-density zoning.
- All accounting invariants (cash conservation, material stock conservation, deterministic checkpoint replay, and four-AI 20-year term balance) remain intact.
- Old ruleset-12 saves are cleanly refused at load rather than silently diverging on replay.
