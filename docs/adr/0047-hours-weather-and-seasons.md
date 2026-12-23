# 0047 • Hours, weather and seasons over the town

**Implemented, awaiting review.** Extends the light of [0034](0034-frame-and-culling.md) and the
sky of [0023](0023-perspective-camera.md), and changes how the plants of
[0045](0045-plants-of-our-own.md) look over the year. It was always the same late morning. The
project owner asked for weather and a time of day like in real life, fast, beautiful and
shown neatly.

No package or dependency edge changes, and nothing in the simulation, in saves or in
the protocol.

## Decision

1. **The hour has a clock of its own.** The calendar passes two days in a second, so a sun that
   followed it would flicker. A day over the town takes 15 minutes at 1×, runs with the speed of
   the game and stops on pause. Only the season comes from the date.
2. **Weather is presentation.** [sky.rs](../../apps/client/src/sky.rs) works it out from the
   country, the month and the number of the spell, the same every time. It reads the snapshot's
   date and owner of the land, and writes nothing. No gameplay depends on it. If weather should
   ever cost a nation something, it needs an owner in the simulation and a decision of its own.
3. **One value describes a moment.** `Look` holds what the shaders know of the sky: sun or
   moon, light from above and below, clouds, haze, rain, snow, lamps and season. Everything
   in it eases over, so no hour and no weather jumps.
4. **One light casts shadows**: the sun, or the moon once it is dark. Each has faded before the
   other takes over, so the shadow passes stay as they were. The light never comes from
   lower than 11°, since shadows would reach out of their squares.
5. **Lamps shine through a map seen from above.** Each street lamp, headlight and video wall is a
   soft pool drawn into two squares around the view. A lit point reads the map once, however many
   lamps burn. By day the pass does not run.
6. **Windows light up in the shader**, from the building's place, the storey and the hour. Homes are
   lit in the evening, offices by day. No instance changes.
7. **Rain and snow are placed by the vertex shader** from the number of a drop and the clock. Nothing is sent
   but how many fall. Wet ground, puddles and lying snow are part of the materials.
8. **Trees follow the season where there is one.** Cherries and magnolias blossom in April, leaves turn in October,
   each kind in its own colour, and branches are bare in winter. Singapore stays green.
9. **The player sees the hour, the weather and the degrees, and may hold them.** Whoever wants to build by
   daylight can. The choice says that it changes the view and not the game, and ends with the game.

## Rejected

- **The hour from the tick.** Ten ticks are a day: a day and a night in half a second.
- **A light for each lamp** in the shader or with shadows of its own. A dense town has hundreds in view.
- **Lamplight in screen space.** Lamps outside the picture would stop shining into it.
- **Particles moved by the processor.** They would have to be sent for each frame.
- **Weather in the simulation.** Nothing in the game needs it yet.

## Consequences

- Lamplight falls on what is near the ground only, and passes through walls.
- Rain falls through roofs and bridges, since drops do not know what is above them.
- Captures and profiles without `--sky` keep the late morning, so they compare with older ones.
- Trees that shed their leaves are green there, and no longer golden or red.
- See the [measurements](../systems/client.md#hours-and-weather-measured).

## Tests

The [sky tests](../../apps/client/src/sky.rs) check that light changes without a jump all day, that nights
are dark and lit, that the weather fits the season and the country, that rain waits for clouds, that
snow lies and thaws, and that a wish comes true and ends. Tests of [lamps](../../apps/client/src/render/lamps.rs),
[rain](../../apps/client/src/render/fall.rs) and [traffic](../../apps/client/src/render/traffic.rs) check what is
drawn, and the [interface tests](../../apps/client/src/ui/tests.rs) hold and let go of every hour and weather, at every
window size and in both languages.
