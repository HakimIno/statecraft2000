# Downtown City assets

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
The current client still draws placeholder geometry. These files do not add
a mesh loader or the author's custom engine shaders.
