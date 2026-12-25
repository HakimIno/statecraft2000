# 0063 • Crisp 1024 px materials, real parked cars and varied houses

**Implemented, awaiting review.** Extends
[0031](0031-own-building-models.md), [0032](0032-traffic-of-own-vehicles.md),
[0033](0033-stacked-buildings-and-companies.md) and
[0036](0036-walls-and-roofs-with-detail.md).

Up close in residential neighbourhoods, houses looked repetitive and boxy, baked
512 px wall and roof textures lacked crisp architectural detail, and cars parked
on residential driveways were crude placeholder boxes baked into the building
meshes rather than the client's own vehicle models.

## Decision

1. **Dual-resolution 1024 px + 512 px PBR material arrays, embedded as PNGs.**
   Core architectural, roof, masonry, timber and yard materials (19 of 42) are
   baked at 1024 × 1024 px into a dedicated high-resolution `albedo_ao_hi` /
   `normal_rm_hi` array, while secondary materials and plant atlases remain in
   the 512 × 512 px array. Two residential finishes are appended (`clapboard`
   and `shingle`) so all existing layer indices `0..40` stay unchanged.
   [build.rs](../../apps/client/build.rs) validates PNG headers directly and
   embeds the compressed PNGs; [materials.rs](../../apps/client/src/render/materials.rs)
   decodes them and builds linear-light mip chains in parallel at startup
   (`png` moved from `[build-dependencies]` to `[dependencies]`, with no new
   crates in `Cargo.lock`).
2. **Real vehicle models on residential driveways and carports.**
   `details.car` in [details.py](../../tools/buildings/details.py) no longer
   emits box geometry: it places a `"car"` or `"car small"` mark.
   [scene.rs](../../apps/client/src/scene.rs) reads `Item::Car { compact }`,
   `Item::Tree` and `Item::Person` marks on finished buildings at `Detail::Near`
   and spawns real `Driven` vehicles from [traffic.rs](../../apps/client/src/traffic.rs)
   (`parked` / `parked_compact`), leaving ~18 % of residential driveways
   naturally empty and varying forward/backed-in parking deterministically by cell.
3. **32 detailed four-sided residential designs across all four countries, connected to their streets.**
   Every country now has 6 distinct detached `House` designs and 2 distinct `Row`
   designs (17 new models plus 15 reworked), each finished on all four sides with
   rear decks, fences, gutters, AC condensers, porch/gate lamps, bordered
   driveways and gardens on green lawns (`Model::has_lawn`). Front `driveway` and
   `walkway` helpers emit `"approach WIDTH"` marks (`Item::Approach`), which
   [city.rs](../../apps/client/src/city.rs) (`city::approach`) drapes as
   `VisualKey::Paving` strips over the lawn and under the road surface so every
   house's driveway and front path joins seamlessly to the sidewalk on lanes,
   streets and avenues without exceeding the 16 × 16 m model bounds.
4. **Curated residential builder variety.**
   [companies.rs](../../apps/client/src/companies.rs) pairs two residential
   builders per country, each offering 4–5 distinct `House` designs and both
   `Row` designs with dedicated architectural palettes, eliminating single-model
   neighbourhood cloning while keeping `NEIGHBOURHOOD` grouping intact for
   estates and larger blocks.
5. **Presentation only.** No simulation rule, command, tick or save format
   changes.

## Rejected

- **Upgrading all 42 materials to uncompressed 1024 px raw binaries.** That
  would bloat the client binary and GPU VRAM with large mipmaps for secondary
  surfaces and plant atlases that do not benefit from 1024 px.
- **Negative-scale mesh mirroring in the building shader.** The building
  pipeline uses back-face culling; genuine visual variety comes from distinct
  four-sided architectural models, palettes, parked cars and garden flora.
- **Replacing non-residential building models in the same change.** Keeping the
  first pass scoped to residential houses, row houses, shared textures and
  driveway cars keeps review and visual verification focused.

## Consequences

- `SLOTS` in [material_maps.rs](../../apps/client/src/material_maps.rs) mirrors
  `MATERIAL_SLOT` in [boxes.wgsl](../../apps/client/src/boxes.wgsl); a unit
  test asserts exact equality and that plant atlases stay in the 512 px array.
- Embedded PNG compression keeps the release client binary around 200 MiB even
  with 19 materials at 1024 px and 17 additional GLB models, at the cost of
  parallel PNG decoding during client startup.
- GPU memory for the material arrays increases to hold the 19 high-resolution
  1024 px mip-mapped layers alongside the 23 standard 512 px layers.
- Non-residential models (shops, halls, factories and legacy stacked blocks)
  automatically benefit from the upgraded 1024 px textures and can be reworked
  in a follow-up pass.
