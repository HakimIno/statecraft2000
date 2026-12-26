# 0021 • Offline Downtown City assets

**Superseded by [0031](0031-own-building-models.md)**, which draws our own
models. The pack, its converter and the unused valley terrain were
removed on 26 December 2026. They remain in the git history.

The [isometric client](0010-isometric-3d.md) needs reusable geometry without
coupling simulation data to vendor names. Graphics maintains an isolated
source and runtime pack. Use the existing glTF
export as input to preserve the original scene and material data. Store
geometry in GLB 2.0 and share PNGs within the pack. Shipping a model requires
its referenced images. This avoids embedding the same images in many GLBs.

Only the offline tool uses Node.js.
MikkTSpace generates missing tangent frames for consistent normal mapping,
splitting vertices where adjacent triangles disagree. Khronos glTF Validator
checks the result before publication. Both tools are pinned development
dependencies. There is no new Cargo dependency or simulation build step.

Pack IDs are visual names. Their dimensions and availability have no
authority over parcels, capacity, saves or timing. [ADR 0022](0022-building-models.md) adds
mesh loading for two building models. Other structures still use the
[box geometry](../systems/client.md).
