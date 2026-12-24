# 0057 • A website beside the game

**Implemented, awaiting review.** Adds a package. Changes no crate, no dependency edge and nothing in the game.

The project owner wants a site in the manner of the page of Cities: Skylines II, where players read how the game
works, and where the owner keeps what should get better. They asked for Vite, because it is light.

## Decision

1. **The site lies in [`site/`](../../site/README.md)**, outside the Cargo workspace. The game does not know it.
2. **Every page is finished HTML.** Vite takes the pages from [`pages.js`](../../site/src/pages.js), which writes
   them from Markdown in `site/content/`. There is no framework, no server and no database. Scripts only move the hour
   of the first picture, turn the gallery and filter the points.
3. **A point to improve is a file**, so it has a history in git and a session can add one. A point marked
   `private` shows only while the site runs on the owner's machine, and a build leaves it out.
4. **Every picture comes from the game.** [`pictures.sh`](../../site/tools/pictures.sh) takes them again with one call.
5. **The site tells, it does not rule.** The notes under `docs/` stay the authority. A page of the site follows
   them when a rule changes.

## Packages

- `vite` serves and builds, as the owner asked.
- `marked` turns Markdown into HTML. It has no dependencies of its own. Writing tables and lists by hand would
  make the content harder to keep.

Both work only while the site is made. Nothing of them reaches a reader.

## Rejected

- **Forms where visitors send reports.** They need a server, moderation and a place for personal data. That is a
  decision of its own.
- **Making the pages from `docs/`.** Those notes are in English and speak to whoever changes the code.

## Consequences

- The pictures add 11.5 MB to the repository.
- The site can fall behind the game. A change that players notice should touch its page, its point and `updates.md`.
