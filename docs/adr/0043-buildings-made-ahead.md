# 0043 • Buildings made ahead of the view

**Implemented, awaiting review.** Builds on
[0042](0042-buildings-made-by-the-client.md). There the frame that first showed a
place made its buildings and sent them to the graphics card. The game halted for
80 to 160 ms when the camera reached a town. See the
[measurements](../systems/client.md#a-moving-camera).

No package or dependency edge changes, and nothing in the simulation, in saves or in
the protocol.

## Decision

1. **One thread works out the large buildings of the whole map**, nearest chunk first, when
   the window opens and again for the chunks that a change of roads touches. It runs the same code
   as the frame on a copy of the snapshot, so a place looks the same whoever came first.
2. **The frame never waits for the thread.** What is not ready yet it makes itself, as
   before. If the thread stops, the game goes on with the old halts.
3. **Finished meshes go to the card a few at a time**, about 256 KiB in a frame, before the scene
   shows them. Half of the 40 pages stay free for what the scene does show.
4. **Captures and tests start no thread.** They make what they show.
5. **Draw calls stay as they are.** The step was planned next, and measuring spoke against it.
   See below.
6. **The openness pass reads a plain copy of the depth.** It read the depth at 4× MSAA about
   fifty times for each pixel. One pass now copies the one sample that it uses, in metres. The
   picture is the same to the last bit.

## Rejected

- **Fewer draw calls.** In the term town, recording and finishing 673 calls takes 1.1 ms of the
  29 ms of a frame. Leaving out every made building and its shadow brings the calls down to 28 and gives
  back 3 to 4 ms, with their pixels and corners. Joining the levels of detail of each mesh saved 6 to 9% of
  the calls and no time.
- **`multi_draw_indexed_indirect`.** In wgpu 30 the Metal backend loops over the draws one by
  one, so the card gets as many as before.
- **All processors in the background.** The whole map takes one thread 0.35 s. The others
  draw the game.
- **Showing the old or an empty place until the thread is done.** Buildings would pop up, and a click
  could miss what is about to stand there.
- **Openness at half size**, as at `Light`. It saved about 1.3 ms in the two views tried and changes the
  picture.

## Consequences

- In the first seconds after the window opens a jump to another town can still halt. The shapes of the
  opening map take 0.35 s to make and about 160 frames to send.
- A new road in view still makes the frame work out the chunks around it. That was not measured.
- The card holds the shapes of the whole opening map, about 54 MiB in 12 pages. In play that is up
  to 46 MiB more than before.
- While a building site grew, the client made its whole chunk again with streets, gardens and
  trees. That was another halt. Since then a chunk is kept in
  [four parts](../systems/client.md#drawing-a-frame), and a storey more makes only its buildings again.
