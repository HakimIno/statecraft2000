# Client assets

## Downtown City assets

Graphics owns the [Quaternius Downtown City MegaKit](https://quaternius.com/packs/downtowncitymegakit.html)
Standard export. Its [original license](source/quaternius/downtown-city-megakit-standard/License_Standard.txt)
is CC0 1.0. The [packaging decision](../docs/adr/0021-downtown-assets.md)
covers the offline tools and the boundary with gameplay.

- [source/quaternius/downtown-city-megakit-standard](source/quaternius/downtown-city-megakit-standard/)
  contains the Standard glTF export, its BIN and PNG files, the license
  and three reference images. Unity and Unreal exports and the vendor's
  separate texture library are excluded. Keep all files referenced by the
  glTF export together when updating the source.
- [runtime/downtown-city](runtime/downtown-city/) is the generated distribution.
  Copy the whole directory together. Each GLB contains its geometry and
  references shared PNGs relative to its own directory. There are no external
  BIN files or dependencies on the source directory.
- [manifest.json](runtime/downtown-city/manifest.json) maps a visual ID to its
  pack-relative path, original filename and triangle count. Resolve each GLB's
  image paths relative to the GLB and cache by normalized path.

| Folder | Contents | Models |
| --- | --- | ---: |
| buildings | Complete buildings | 3 |
| modules | Facades, roofs, trim, doors, stairs and other parts | 106 |
| roads | Streets and junctions | 14 |
| sidewalks | Pavement sections | 8 |
| decals | Road markings | 17 |
| props | Street furniture and equipment | 5 |

## Rebuild and verify

Run from the repository root with Node.js 22 and npm.

```sh
npm ci --prefix tools/assets --ignore-scripts
npm run build --prefix tools/assets
npm test --prefix tools/assets
```

The [converter](../tools/assets/downtown.cjs) reads the single-mesh glTF
exports in `Exports/glTF (Godot)`. It keeps the original coordinates, pivots,
materials, UVs and vertex colors and generates tangents for normal maps.
The build validates all models before writing changed files. The test
regenerates the pack in memory, validates it with Khronos glTF Validator and
checks all installed bytes. Unexpected GLBs or PNGs are reported for review.
Make edits in the source workflow and rebuild. Runtime edits can be overwritten.

## First client trial

Use [building_small_1.glb](runtime/downtown-city/buildings/building_small_1.glb)
to test a 16 m parcel. Align its ground bounds to the parcel center before
placing it. The small and medium examples fit individually. The large
example spans about 20.64 × 16.65 m. Its placement needs a separate decision.
The client embeds `building_small_1` and `building_medium_2_001` for
finished homes and reads their geometry only, without textures
([ADR 0022](../docs/adr/0022-building-models.md)). It does not use the
author's custom engine shaders.

## Interface font

The client embeds Google Sans from [runtime/fonts](runtime/fonts/), copied
unchanged from the [Google Fonts
repository](https://github.com/google/fonts/tree/main/ofl/googlesans). One
variable file holds weights from 400 to 700, a text and a display cut, and
Latin and Thai glyphs.

It is under the [SIL Open Font License 1.1](runtime/fonts/OFL.txt).
Keep that file beside the font. "Google Sans" is a trademark of Google: the
[notice](runtime/fonts/TRADEMARKS.md) lets us name the font, but not use the
name in a product name or suggest a link with Google.

## Valley terrain

Graphics owns the [runtime height grid](runtime/terrain/valley.r16).
The client embeds it at build time. The file holds 1,001 × 1,001 unsigned
little-endian 16-bit heights in decimetres. Rows run north to south and
columns west to east, 16 m apart. A clean checkout needs only the runtime grid.

The [offline baker](../tools/assets/terrain.cjs) reads a local 1,001 × 1,001
grid in whole metres at `assets/source/heightmaps/chiang-mai/chiang-mai.r16`.
Run `node tools/assets/terrain.cjs` from the repository root with that input.
It adjusts height and grade, forms river valleys and levels the four town sites.
The result represents a fictional region.

The study interpolates [Mapzen Terrain Tiles](https://registry.opendata.aws/terrain-tiles/)
accessed 21 December 2026, tiles [N18E098](https://s3.amazonaws.com/elevation-tiles-prod/skadi/N18/N18E098.hgt.gz)
and [N18E099](https://s3.amazonaws.com/elevation-tiles-prod/skadi/N18/N18E099.hgt.gz)
around 18.797° N, 98.946° E. SRTM and GMTED2010 data courtesy of the U.S.
Geological Survey. ETOPO1 by NOAA. See [terrain attribution](https://github.com/tilezen/joerd/blob/master/docs/attribution.md)
for the terrain data sources, separate from the Downtown City license.
