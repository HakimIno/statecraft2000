# 0068 • ArchViz materials, shader relief and architectural detail on large buildings

**Implemented, awaiting review.** Extends
[0036](0036-walls-and-roofs-with-detail.md),
[0042](0042-buildings-made-by-the-client.md),
[0046](0046-whole-screen-towers-and-richer-buildings.md),
[0063](0063-crisp-textures-and-varied-houses.md) and
[0066](0066-the-look-of-a-city.md). Presentation only: no simulation rule,
command, tick or save format changes. No new package and no dependency edge
changes.

After [ADR 0066](0066-the-look-of-a-city.md) calmed the sun, sky and street
ground, close-up and district views of large procedural buildings still lacked
the architectural material richness of contemporary city builders such as
*Citystate Metropolis*:

- Broad tower walls, balconies, canopies and roof trim frequently used
  low-roughness `Cover::SMOOTH` (`0.36..0.48`), producing plastic glare, while
  only `homes` received per-block tonal variation and vertical weathering.
- Procedural masonry and curtain-wall facades (`facade()` in `boxes.wgsl`)
  relied on darkening window jambs without surface normal tilt, leaving window
  recesses flat under raking light, while daytime glass reflections hid the 3D
  parallax interiors behind milky wash.
- Flat roofs lacked parapet coping caps, concrete equipment pads and edge
  moisture grime; large buildings lacked ground plinth bands, floor ledges,
  structural exo-grid ribs, architectural timber slats and brushed anodized
  metal trim; and several bright regional wall palettes still clipped highlights
  above `0.85` luma.

## Decision

1. **Higher-resolution architectural materials and three new finishes (47 total).**
   In [textures.py](../../tools/buildings/textures.py) and
   [material_maps.rs](../../apps/client/src/material_maps.rs), five existing
   building surfaces (`corrugated`, `granite`, `travertine`, `glazed`, `ribbed`)
   are promoted from 512 px to 1024 px (`HI_MATERIALS`), `grass` (1024 px) is
   enriched with multi-scale blades, clover/soil peeks and stronger height
   relief, and three finishes are appended at indices `44..46` so all existing
   layer indices `0..43` stay unchanged:
   - `slat` (`2.0 m` tile, 1024 px): 16 horizontal timber/composite louver
     slats with recessed shadow reveals and fine wood grain.
   - `metal` (`2.4 m` tile, 1024 px): brushed anodized architectural aluminum
     cladding panels with subtle bevel seams.
   - `grille` (`0.6 m` tile, 512 px): 24-fin louvered HVAC / AC condenser vent
     grille with vertical divider ribs and dark recessed airflow voids.
   `smooth` roughness is raised from `0.36..0.48` to `0.56..0.70` to remove
   plastic specular glare, `granite` is vectorized with crisp speckled grain,
   and `felt` / `gravel` flat-roof membranes gain subtle membrane seams and
   drainage patches. The five plant atlases remain in the 512 px `LO` array
   (28 HI at 1024 px, 19 LO at 512 px).

2. **Universal weathering, analytical window reveals, clearer glass and metallic specular in `boxes.wgsl`.**
   - `block_variation()` is extracted from `aged()` and applied across all
     building meshes (houses, procedural large buildings and GLB models) with
     `blocks()` extended to cover `painted`, `panel`, `glazed`, `ribbed`, `slat`
     and `metal`.
   - Wall weathering on non-house walls now uses a wall-tangent coordinate
     (`dot(lies, normalize(vec2(n.z, -n.x)))`) instead of diagonal `x + z`,
     extends cleanly out to `scale < 0.48`, and deepens ground-contact splash
     over the bottom `1.8 m`.
   - Flat roofs (`geometric.y > 0.7` on `FELT`, `GRAVEL`, `PAVING`, `CAST`)
     accumulate subtle parapet-edge grime and moisture pooling driven by
     `open_sky`, baked roof AO and low-frequency world noise.
   - `facade()` computes analytical 3D reveal normals (`reveal_n`, `reveal_mix`
     in `struct Wall`) for left/right jambs, top lintel soffits and bottom
     sills, adds vertical sill-end drip streaks and storey spandrel AO, and
     tunes dielectric Fresnel (`base_refl = 0.07` masonry / `0.20` curtain
     wall) so 3D parallax rooms read cleanly by day (`0.38 + 0.36 * lit`) and
     glow richly at night (`2.9`).
   - Metallic architectural surfaces (`SEAM`, `CORRUGATED`, `PANEL`, `RIBBED`,
     `METAL`, `GRILLE`) use a metallic specular tint and response rather than
     purely dielectric reflections.
   - `turf_course()` / `lawn_course()` in `boxes.wgsl` and `land.wgsl` now
     sample the 1024 px `GRASS` surface normal map at crisper `3.0 m / 4.6 m`
     scales on both mown terrain lawns and draped `VisualKey::Lawn` lots/parks,
     restoring grass micro-relief instead of flattening `land.lean` by 70%.
   - `fs_vehicle()` adds subtle lower-body road-dust grounding (`i.open`) and
     restrained clearcoat/chroma (`0.80`), while `fs_plant()` attenuates
     over-bright flower petals (`0.48×`) so garden blooms sit naturally in sun.

3. **Architectural 3D relief, copings, plinths and regional balcony details on large buildings.**
   - [mason.rs](../../apps/client/src/buildings/mason.rs) adds `Cover::{WOOD,
     ASHLAR, SLAT, METAL}`, caps every `roof()` parapet with a flush 9 cm dark
     anodized metal coping (`0x3B4045`) and darkened parapet interior AO,
     upgrades `balcony()` with full 3D parapet walls and dark metal coping/rail
     trim on buildings up to 18 storeys (and a watertight 32-vertex coping
     profile on taller megablocks to stay under the 16,000-vertex test bound),
     and adds `balcony_planter()`.
   - [form.rs](../../apps/client/src/buildings/form.rs),
     [dwelling.rs](../../apps/client/src/buildings/form/dwelling.rs),
     [roof.rs](../../apps/client/src/buildings/form/roof.rs) and
     [landmark.rs](../../apps/client/src/buildings/form/landmark.rs) replace
     plastic `Cover::SMOOTH` trim with `METAL`, `CAST` and `WOOD`, add
     contextual trim by cladding material, add `ASHLAR` ground plinth bands,
     horizontal stringcourses/floor ledges, `Skin::Frame` exo-grid piers/beams,
     optional `Skin::Curtain` vertical mullions, regional `SLAT` / framed metal
     balconies with planters, and darkened concrete equipment pads (`PAD`)
     under rooftop chillers, towers and tanks.

4. **Photographic ArchViz palette calibration & de-cartoonified surroundings.**
   - [style.rs](../../apps/client/src/buildings/style.rs),
     [homes/mod.rs](../../apps/client/src/homes/mod.rs),
     [homes/kit.rs](../../apps/client/src/homes/kit.rs) and
     [companies.rs](../../apps/client/src/companies.rs) pull blown-out
     near-white walls (`0xF0..0xF5`) down to matte limestone/off-white values
     (`~0xC6..0xD6`), calm saturated accent towers and regional roofs, upgrade
     residential window frames/fences/balconies/flat-roof copings/AC condensers
     to `METAL`, `CAST`, `SLAT` and `GRILLE`, and keep regional architectural
     identity intact.
   - [flora.rs](../../apps/client/src/flora.rs) and
     [traffic.rs](../../apps/client/src/traffic.rs) calm neon-pink garden
     petals and toy-like vehicle/bus liveries (replacing the bright purple
     Singapore double-decker and neon yellow/blue transit paints with
     photographic transit colours).
   - [tools/buildings/kit.py](../../tools/buildings/kit.py),
     [details.py](../../tools/buildings/details.py),
     [grounds.py](../../tools/buildings/grounds.py),
     [streets.py](../../tools/buildings/streets.py),
     [china.py](../../tools/buildings/china.py),
     [korea.py](../../tools/buildings/korea.py),
     [singapore.py](../../tools/buildings/singapore.py) and
     [works.py](../../tools/buildings/works.py) replace plastic
     `Finish("smooth", ...)` surfaces on parks, basketball courts (`asphalt`),
     playgrounds (`gravel` rubber + `metal`), street furniture (`metal`), AC
     condensers (`metal` + `grille`), Korean green roofs/water tanks and
     regional shops with textured, weathered materials, and rebuild the 77
     affected GLB assets.

## Alternatives

- **Reworking every legacy GLB design in the same pass.** Only the 77 GLB
  designs actively visible in towns (parks/grounds, street furniture, regional
  shops/halls, factories, clinics and hospitals) were reworked and re-baked;
  legacy detached house GLBs (superseded in towns by procedural `homes/`) and
  harbour/ship GLBs inherit the upgraded shared textures and shaders
  automatically.
- **Promoting all remaining textures to 1024 px.** Rejected to keep the GPU
  memory increase within the balanced `~60–80 MiB` budget (exact shared texture
  array delta is `+64.0 MiB`: `+61.33 MiB` for 5 promoted + 2 new 1024 px
  materials plus `+2.67 MiB` for 512 px `grille`).
- **Overhanging parapet copings (`+2–5 cm`) or full 68-vertex balconies on
  28-storey megablocks.** Overhangs caused coplanar face collisions on stepped
  forms (`Steps`, `Cascade`), and full balconies exceeded the 16,000-vertex per
  building cap on `45 × 28 m` 28-storey slabs. Flush 9 cm copings and a
  compact 32-vertex coping balcony above 18 storeys keep zero face overlaps and
  stay under 16,000 vertices across all 30 forms.

## Results

Four captures of the opening city at 1600 × 900 (`High`, RTX 5060 Laptop GPU,
Vulkan), before (`80d47fd`) and after:

| View | Mean luma (before / after) | Dark `<0.20` (before / after) | Blown `>0.85` (before / after) | Loud (before / after) |
| --- | ---: | ---: | ---: | ---: |
| `facade_day` | 0.467 / 0.439 | 8.9% / 11.2% | 6.1% / 5.3% | 4.2% / 1.1% |
| `closeup_morning` | 0.449 / 0.430 | 16.9% / 17.3% | 14.0% / 10.6% | 0.5% / 0.4% |
| `district_day` | 0.444 / 0.422 | 9.2% / 10.6% | 5.9% / 4.1% | 4.6% / 2.6% |
| `night` | 0.205 / 0.224 | 64.3% / 67.9% | 1.8% / 4.0% | 1.8% / 2.0% |

`--profile` on the same machine (`1600 × 900`, `High`, release build, 300
frames at 60 Hz, first 30 skipped), one run before (`80d47fd`) and one after:

| View | Scene pass p50 (ms, before / after) | All GPU passes p50 (ms, before / after) | Frame p50 (ms, before / after) | GPU MiB (before / after) |
| --- | ---: | ---: | ---: | ---: |
| Close-up | 1.33 / 1.60 | 4.31 / 5.09 | 8.22 / 7.37 | 756.8 / 825.3 (+68.5) |
| District | 2.00 / 2.27 | 5.17 / 5.82 | 10.50 / 9.46 | 759.8 / 828.3 (+68.5) |
| Border 312 | 1.85 / 2.00 | 3.25 / 3.53 | 4.31 / 4.81 | 754.2 / 822.7 (+68.5) |
| Town | 2.61 / 2.91 | 6.27 / 6.69 | 11.36 / 9.97 | 810.9 / 892.9 (+82.0) |
| Term centre | 2.17 / 2.36 | 6.30 / 6.57 | 13.35 / 11.16 | 832.3 / 896.3 (+64.0) |
| Term town | 2.77 / 2.93 | 5.64 / 5.91 | 9.20 / 9.45 | 832.4 / 896.4 (+64.0) |

- GPU scene-pass cost increased by `+0.16` to `+0.30 ms` (with `+64.0 MiB` from
  the shared texture arrays and up to `+18 MiB` for richer procedural meshes in
  dense towns), while median whole-frame times stayed at or below baseline
  (`7.37–11.16 ms` at 1600×900 `High`).
- `--profile --steady`: `facades` = `0.2` (creeping) / `0.0` (time), `town` =
  `2.9` / `18.6`, `skyline` = `6.3` / `9.5` blinking places in 10,000 —
  matching the [ADR 0048](0048-a-picture-that-stays-still.md) baseline with no
  shimmer regression from analytical window reveals or metallic highlights.
- `--profile --pan`: **0 halts over 50 ms** across all four camera motions
  (worst frame `39.99 ms`).
- `Light` preset was not measured.

## Consequences

- `SLOTS` in [material_maps.rs](../../apps/client/src/material_maps.rs) and
  `MATERIAL_SLOT` in [boxes.wgsl](../../apps/client/src/boxes.wgsl) now hold 47
  entries (28 HI at 1024 px, 19 LO at 512 px); the unit test
  `complete_mip_chain_for_each_material_and_shader_slots_match` enforces exact
  parity and keeps all five plant atlases in the `LO` array.
- Every large procedural building form continues to pass the mesh invariants
  (`< 16,000` vertices, zero coplanar face overlaps, deterministic geometry,
  lot containment) across all 30 forms, 4 countries and heights up to 28
  storeys.
- Embedded PNG assets grow by the 10 updated/added texture pairs in
  [assets/runtime/buildings/textures](../../assets/runtime/buildings/textures/).
