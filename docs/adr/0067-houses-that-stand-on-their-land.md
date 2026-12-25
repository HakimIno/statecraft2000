# 0067 • Houses that stand on their land

- **Date:** 2026-12-25
- **Status:** Implemented, awaiting review

Changes the presentation of [0065](0065-modular-homes-and-organic-evolution.md) and the
leaves of [0045](0045-plants-of-our-own.md). No new package, no dependency edge and no rule
of the game changes.

## Context

Small homes looked like toys, and nobody could walk into them. Measured over the 1,243
small homes of the played term:

- A house and its yard were one mesh, which stood on one level. Where the ground of a lot
  differed by more than 8 cm, a grey slab filled the whole lot up to its highest point.
  That was so for 774 homes (62%). Drives and paths ended at the edge of the slab.
- In rows, the path led to a window, a car stood before the door and the door had no steps.
- Every part of a wall began its texture anew, so courses of brick broke at each window.
- Bright orange render, white corner stones and thick white lintels on every house.
- Leaves were as large as a hand is on a doll: needles of a pine had merged into plates, and
  solid balls stood inside the crowns.

## Decision

1. **A house and its yard are separate.** `homes::compose` makes the mesh of the house and a
   list of what is around it ([ground.rs](../../apps/client/src/homes/ground.rs)): lengths of
   wall, gates, carport, pond, paved ways and entries. Pieces are shapes of their own in
   `buildings::Library`, shared by all homes that look alike.
2. **[place.rs](../../apps/client/src/homes/place.rs) puts both on the land.** The house is level,
   no higher than its doors and the ground below it ask for. Everything else stands on the
   ground where it is, so walls step down a hill and cars tilt. A door above the ground gets
   as many steps of 17 cm as it needs, and a garage a ramp. The plinth reaches 1.2 m down. A
   base below it shows only where the ground falls further.
3. **Every door has a way to the street,** and no car stands on it.
4. **Textures are laid by place,** measured from the middle of the lot, so courses run on
   around windows, corners and gables.
5. **Walls have the colour of their material.** Bricks take one of a few burnt colours of the
   country, and render is pale. The edge of a roof is dark, sills are thin, and a belt shows
   only where two materials meet. A terrace has one wall.
6. **Gardens fill the room that is left:** one to three trees where there is most of it, and
   shrubs along walls. More for a better house.
7. **Leaves are smaller and crowns are open.** Only clipped plants keep a solid heart.

## Consequences

- No slab lies in a yard any more. In the middle of the played town the scene holds 39,100
  parts instead of 29,300. Making it again takes 2.8 ms at the median, as before (2.9 ms),
  and the graphics card needs no longer.
- Trees have fewer triangles: zelkova 1,632 instead of 2,538, camphor 1,682 instead of 2,678.
- Land may rise by one metre in five on a lot. Fences then have high steps, and a garage
  ramp can be steeper than a real one.
- Designs from glTF files still stand on a pad of their own.
