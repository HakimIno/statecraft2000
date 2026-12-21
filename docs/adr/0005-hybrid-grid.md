# 0005 • Separate map queries from world positions

Accepted in Task 003. Extends [the initial storage choice](0004-rust-baseline.md).

A position snapped to a parcel would constrain vehicle motion and 3D placement.
Use centimetre ground positions and project them onto a fixed grid for land
queries. See [world geometry](../systems/world.md) for dimensions. A renderer
can convert to metres and supply visual heights later. Gameplay queries stay
independent of the camera, meshes and GPU.

Keep chunk data inside simulation. A dense grid provides direct lookup and
bounded storage for a fully claimed map. Sparse layers for fine occupancy can
follow when buildings require them. Store only immutable initial data behind
a shared reference. Introduce separate owned state for changes before gameplay
can modify balances or parcels.

Use Serde derives and the TOML parser in simulation for strict typed loading
under [ADR 0003](0003-content.md). This adds build dependencies but avoids
maintaining a custom parser. Only the host performs file IO. Shared ID and
coordinate types remain dependency-free.
