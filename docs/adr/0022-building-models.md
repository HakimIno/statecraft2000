# 0022 • Building models in the client

The models, materials and distant blocks below are superseded by
[0031](0031-own-building-models.md). Loading, facing and batching still hold.

**Proposed** for step 16A of the [first complete game](../FIRST_GAME.md)
(art and feel). Extends [0011](0011-client-dependencies.md) and
[0021](0021-downtown-assets.md). Adds one external crate to `apps/client` and
no dependency edge between workspace packages. The simulation is unchanged.

## Context

Finished homes are drawn as detailed boxes. The [Downtown City
pack](0021-downtown-assets.md) holds validated GLB buildings, but the client had
no mesh loader. Two models fit a 16 m lot: `building_small_1` (12.3 × 14.5 m,
17 m tall) and `building_medium_2_001` (15.1 × 13.1 m, 25 m tall). The large
model is 20.6 m wide and does not fit.

Each model has about 13 PBR materials with 2048² base colour, normal and ORM
images. Uploading them would take about 250 MB of GPU memory before
mipmaps, against the 48 MB the whole scene uses now. At the isometric
camera's 0.03–0.4 m per pixel near detail, those textures would add little.

## Decision

- Read GLB **geometry only** with the `gltf` crate (1.4, default features off,
  `utils` and `names` on). It reads the GLB container, accessors and material
  names. It brings `gltf-json`, `serde_json` and `byteorder`, but no image
  codec. Texture loading (`import`) stays off.
- Embed the two GLBs in the client binary like the valley terrain, and parse
  them once into a `Catalog`. If a model fails to load, the client warns and
  draws boxes as before.
- Map each glTF material name to a flat colour and a shading class: wall,
  plain or glass. Walls take the same per-building tint as distant blocks, so
  colour holds across detail levels. Interior walls, floors and fake interiors
  sit behind glass that is drawn opaque, so they are dropped. An unknown
  material draws in the magenta fallback colour.
- Build the additional home and workplace designs, and the factory, clinic and
  hospital, from local geometry once in the same catalog.
  Reuse the loader's centring, material classes, bounds and instancing path.
  This adds silhouettes without extra files, dependencies or per-tick mesh work.
- Choose homes by visual height band and a stable cell hash, and workplaces
  by height band and sector. A clinic and a hospital each have one design.
  Keep the glazed fronts toward the camera. Prefer
  a road on the south, then one on the east, else use a stable hash.
  Centre the model's bounds in the lot on a plinth that fills the slope.
- Draw models only at near detail, with one instanced draw and one shadow
  caster per occupied model batch. At far detail a building is one block with the model's
  bounds, so height and footprint do not jump at the switch. The factory and
  the clinic are two blocks, a low body and a chimney or sign tower, since one
  block as tall as the chimney would read as an apartment tower.
- Give factories, clinics and hospitals a painted class that keeps its own
  colour on every lot, so players can find them among tinted homes and shops.

Model, facing and dimensions are visual keys. They never feed back into a
footprint, capacity, pick result, tick or save. Picking still resolves to the
parcel and uses the model's bounds.

## Rejected

- **A hand-written GLB reader.** Small, but it would duplicate accessor,
  stride and sparse handling that `gltf` already validates.
- **Full PBR textures now.** Too much memory and start-up decoding for the
  current camera range. Revisit with mipmapped, compressed and atlased
  textures and a profile, if street-scale views need them.
- **Modular facades from the pack's modules.** Taller variety without
  stretching, but a kit layout system is a larger step. The additional
  designs use self-contained geometry.

## Consequences

The imported designs draw about 17,600 or 24,200 triangles per home.
Generated designs share a single mesh per style across parcels. Shadows add the same again. The profile in the
[client notes](../systems/client.md#validation-and-profile) must be repeated
before acceptance. `--no-assets` still draws every model with the fallback
colour.
