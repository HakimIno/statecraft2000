# 0023 • Perspective orbit camera, haze and ambient traffic

**Proposed** for step 16 of the [first complete game](../FIRST_GAME.md)
(art and feel). Supersedes the fixed orthographic camera of
[0010](0010-isometric-3d.md). Its 3D city and the presentation boundary
still hold. No new dependency, package or dependency edge. The simulation
is unchanged.

## Context

Playtesting found that the client read as a map tool, not a game. The view
was orthographic at one fixed angle. Near and far parcels had the same size.
The player could not rotate, tilt toward the horizon or see the sky. Nothing
moved unless the simulation changed. City builders the player compared it
with let the camera orbit and drop to street level. They show the
surroundings fading into the distance, and the streets are alive.

## Decision

**Camera.** A perspective camera with a 40° vertical field of view orbits a
focus on the ground ([camera.rs](../../apps/client/src/camera.rs)). The zoom is
still the half height of the view at the focus, so `--zoom`, the scale
thresholds and metres per pixel at the focus keep their meaning. Zooming in
lowers the elevation from 60° at the widest view to 16° at the closest. The
player adds a tilt and rotates freely. Elevation stays between 6° and 84°.
The eye stays a few metres above the ground and the buildings. It tilts up
first, then backs away.

**Easing.** Commands move a goal pose. Each frame the drawn pose eases toward
it, and the focus follows the ground. A drag moves both poses, so the ground
stays under the pointer. Captures and tests jump to the goal.

**Controls.** WASD or the arrows move, Q and E rotate, Page Up and Page Down
tilt, and + and - or the wheel zoom. A left drag pans. A middle or right drag
rotates and tilts. The pointer at a window edge scrolls, except over the
panel. Keys use physical positions, so they work under any keyboard layout,
including Thai.

**Depth.** Reversed depth with an infinite far plane keeps precision from
0.5 m to the far edge of the map. The sun's shadow pass keeps ordinary
depth.

**Culling and detail.** Each chunk's bounds run from its lowest to its
highest ground plus 135 m. A chunk is drawn when the bounds meet the view
frustum and lie within the view distance: four times the eye distance, and
at least 12 km. Detail is chosen per chunk, using the metres per pixel at the
nearest point of the chunk that could be in view. That point is never closer
than its drop below the eye along the steepest ray. Near detail and trees use
the old thresholds of 0.4 and 2.5 m per pixel, so the focus looks as before.

**Sky and haze.** A full-screen pass draws a sky that is warmer toward the
sun. Below the horizon it draws muted country around the map. The fragment
shaders fade colour into the horizon with distance. The fade is complete
before the view distance. Shading detail such as facade windows, water
ripples and grass grain follows the scale at each fragment.

**Ambient life.** ([0032](0032-traffic-of-own-vehicles.md) replaces the cars.) At near detail every road cell carries slots for two cars
and, on straight roads, two walkers. They keep to the right. A presentation
clock moves them along conveyor lanes shared by every cell on the same line,
so they cross cells without a seam. The shader paints each car and walker
from its place in the stream, drapes it on the terrain and gives it a shadow.
The gap between cars and walkers narrows with the number of structures in
the chunk. Trees sway, and the river flows. The clock runs on the start
screen and in unpaused play, and stops on pause. Captures keep it at zero.

## Consequences

- The view looks like a 3D city builder at every scale, from street level
  to the whole valley.
- Any face of a building can turn toward the camera. Scaffold still stands on
  the south and east faces only. The [building models](0022-building-models.md)
  keep their glazed fronts toward a road, which faced the old camera. Their
  side and back walls carry a quiet grid of windows, so no face is blank.
- Traffic is cosmetic. It reflects aggregate activity, as the
  [vision](../VISION.md) allows, but no car is a simulated trip. Cars pass
  through each other at crossings.
- Raymarching replaces bisection for picking. Rays that meet the sky select
  nothing.
- A view toward the horizon from street level draws more chunks than the old
  ground footprint did. Detail per chunk and haze keep the cost near the old
  district view.

## Rejected

- **A game engine.** It would replace a working renderer and its tests for
  looks that the current pipeline can reach.
- **Simulated vehicles.** Trips are not modelled, and vehicles would add
  state that the client must never own.
- **Sound in this step.** An audio crate needs ALSA headers that the
  reference machine lacks. Sound needs its own decision.

## Tests

- Projection and picking agree. Perspective shrinks distant ground. Points
  behind the eye do not project.
- Zoom keeps the point under the cursor fixed once the camera arrives. Pan
  keeps the dragged ground under the pointer on slopes.
- Rotation keeps the focus centred. Tilt respects the elevation limits.
  Easing stops at the goal.
- The sky has no ground. The overview fits the whole map inside the view and
  the depth range.
- The frustum culls by chunk. A view toward the horizon simplifies with
  distance and stays within the haze. The overview draws all 625 chunks
  without trees.
- The eye rises over a building in its way.
- Every mover key resolves to a material whatever its lane and gap.
