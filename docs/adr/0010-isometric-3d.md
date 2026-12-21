# 0010 • Isometric view of a 3D city

The fixed orthographic camera is superseded by
[0023](0023-perspective-camera.md). The 3D city and the presentation
boundary still hold.

Accepted direction for Task 007. Render buildings as three-dimensional
geometry through an orthographic camera. The intended look is semi-realistic
modern industry and housing in 2000–2020. Use a fixed oblique angle for the
first review. Camera values and art treatments in the [brief](../PHASE_7.md)
are starting points for that review.

Orthographic framing keeps distant and nearby parcels at the same scale.
Geometry gives roofs, facades and scaffolds consistent lighting and depth.
The cost is managing mesh detail, occlusion and picking. Test the nearest
visible structure before picking land beneath it.

Retain the [hybrid grid](0005-hybrid-grid.md), [world queries](0009-indexed-housing.md)
and [authority boundary](../contracts/EVENTS.md). A change to a camera,
material or model must never alter a footprint, simulation tick or save.
No package changes here. Record concrete dependency choices before adding
the client.
