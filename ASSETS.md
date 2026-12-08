# Asset provenance

This project ships only assets that can be redistributed.

| Asset | Source | License / status |
| --- | --- | --- |
| Code | Written for this project | MIT, see `LICENSE` |
| Platforms, exit portals, effects, UI frames | Drawn at runtime from rectangles, lines, triangles and circles in `src/platforms.rs`, `src/portals.rs` and `src/main.rs` | Original |
| Room backdrops (`assets/backgrounds/*.png`) | Derived from seven painted battle backgrounds supplied by the project owner, pixelised and colour-graded by `scripts/build_backgrounds.py` | Supplied by the project owner for this project |
| Character, enemy and weapon sprites (`assets/sprites/*.png`) | Derived from three concept sheets supplied by the project owner, cropped, background-keyed and downscaled by `scripts/build_sprites.py` | Supplied by the project owner for this project |
| Shelter vendor sprites (`assets/sprites/npc_*.png`) | Drawn from the project's own Q-version rig by `scripts/gen_vendors.py` | Original |
| UI glyph atlas (`assets/fonts/ui_atlas.png`) | Rendered from GNU Unifont 16.0.04 by `scripts/gen_font_atlas.py` | SIL Open Font License 1.1, see `assets/fonts/OFL.txt` |
| Store icon, cover, screenshots | Captured from the running game with `--capture` plus the store art scripts | Original |
| Gizlet Sans font | Used only if provided by the Gizlet OS runtime via `GIZLET_FONT_DIR` | Runtime asset, not bundled |

Notes:

- The reference sheets themselves are not redistributed; only the derived sprites and room backdrops
  the game needs are embedded, cut and graded from the owner's own concept art.
- The glyph atlas stores bitmap glyphs, which the OFL permits inside bundled applications; the
  license text ships next to it in `assets/fonts/OFL.txt`.
- Animation is generated at runtime by `src/anim.rs`, which slices the embedded sprites and steps
  the slices on a frame grid. No extra animation frames are stored or required.
- Room weather layers (rain, rubble, embers, fog, lightning, data motes, dust) are drawn at runtime
  by `src/backgrounds.rs`, so the animated part of a room costs no extra art.
- Room platforms are drawn at runtime by `src/platforms.rs`. Each of the seven painted rooms owns one
  material (neon steel, crystal, slag, bone, rusted steel, data, concrete) and each platform picks a
  shape from that material, so the same room never repeats the same silhouette.
- The exit of a room is drawn at runtime by `src/portals.rs`, one architectural format per room
  (rolling shutter, crystal fissure, blast iris, tomb arch, container door, data vortex, turnstile).
- No audio assets are included. No third-party sprites, maps or music are bundled.
