# Format notes from sample files

This session's own observations from the sample files in the hand-off folder.
The session 1 spec in `docs/spec/` is never edited here: corrections to it
come from session 1 as a new version.

Each note gives an ID (`FN-001`, ...) that code comments can cite, the spec
section it relates to, the files observed, and what was seen. Code comments
cite either a spec section (`spec 3.2`) or a note (`FN-001`).

Notes, newest last:

## FN-001: colour byte order in `EEGC` palettes

- **Spec:** 7.8 (old texture library), listed as a gap in 7.11.
- **Files:** `samples/editor/gedit.txl` (`EEGC`, 36 entries).
- **Observation (2026-12-24):** the mean value of each palette byte over all
  pixels of an entry, by entry name:
  - `blue` (16×16): bytes 0, 1, 2 = 243, 17, 5;
  - `green` (16×16): 2, 233, 10;
  - `watercryR`: 5, 2, 156; `watercryG`: 2, 130, 11; `watercryB`: 156, 57, 5;
  - `watercryY` (yellow): 1, 109, 158.
  The fourth byte is 0 in every entry. The names match only if byte 0 is
  blue, byte 1 green and byte 2 red.
- **Conclusion:** each palette entry is stored **B, G, R, 0**, like pixel
  format 13 in spec 3.3.

## FN-002: row order in `EEGC` textures

- **Spec:** 7.8, where the row order is marked unverified.
- **Files:** `samples/editor/gedit.txl` and `samples/gtest/levels/gedit.txl`
  (`VF00`, rows top to bottom by spec 3.2).
- **Observation (2026-12-24):** `greylines` (64×64) is in both libraries with
  different palettes. Comparing the colours pixel by pixel, the mean absolute
  channel difference is 5.5 with the rows in stored order, and 46.0 with the
  `EEGC` rows flipped.
- **Conclusion:** `EEGC` rows are stored **top to bottom**, like native
  bitmaps.

## FN-003: moving models have no clusters, stored as first cluster −1

Spec 4.15 gives a model's first cluster and cluster count but does not say
what a model without clusters stores. In both sample levels every model
other than the world stores first cluster −1 and cluster count 0 (16 of 16
in `genvs.bsp`, 24 of 24 in `genvs2.bsp`); the world stores (0, 1510) and
(0, 1449). Readers accept −1 with count 0 as "no clusters".

Evidence: an observation script, written from spec 4.2 and 4.15, that reads
the models chunk of both samples.

## FN-004: actor texture coordinate v = 0 is the top row of the bitmap

Spec 5.4 and 5.13 leave open which bitmap row v = 0 refers to. With the
bitmaps decoded top row first (spec 3.4 rows reversed from the file's
bottom-up order), the stored (u, v) used unchanged as glTF texture
coordinates (origin at the top left) puts `dema.act`'s face, the cut-out
in its suit and the stripes on its legs exactly on the body; with v
flipped they land on the wrong parts. The other nine actors look right
the same way. So v = 0 is the top row, v = 1 the bottom row.

Evidence: Blender renders of the converted `dema.act` with v as stored and
with v flipped, compared by eye.

## FN-005: actor bone attachments are rotations, and normals follow their vertex's bone

Spec 5.8 gives the attachment layout but not its kind. In all 10 sample
actors (139 bones) every attachment's 3 × 3 part is a rotation: rows of
unit length at right angles (largest error 4·10⁻⁷) and determinant +1. In
every triangle corner of the samples the normal's bone equals the vertex's
bone. `migrate actors` relies on both, so that a bone is a glTF node with
rotation and translation and a vertex has a single joint; an attachment
that is not a rotation is replaced by the nearest rotation, with a warning.

Evidence: an observation script, written from spec 5.4 and 5.8, that reads
every bone and triangle of the 10 sample actors.

## FN-006: model brushes are stored where the motion has them at `CurrentKeyTime`

Spec 6.8 says a model's `Transform` is its current placement, and spec 6.15
(unverified) that model geometry is compiled at motion time 0. In the
samples, two models have a `CurrentKeyTime` other than 0: "elevator" in
`genvs.3dt` (2 s) and "lift4" in `genvs2.3dt` (5.1 s). Their brushes in the
`.3dt` are offset from the compiled geometry by exactly the motion's
translation at that time: (0, 612, 164) and (0, 3040, 0). Their `Transform`
translation equals the compiled "%Model%" origin, so the transform holds the
time-0 placement while the brushes follow the editor's current key time. The
other 73 models have `CurrentKeyTime` 0 and match without a move.
`migrate maps` moves such brushes back by the translation at the current
time minus the translation at time 0; a motion that also turns is left as
stored, with a warning (no sample has one).

Evidence: an observation script that compares each model's brush bounds in
the `.3dt` with the compiled model bounds and evaluates the motion
(spec 5.10) at `CurrentKeyTime`.

## FN-007: faces made by subtract brushes show the cutter's textures

Spec 6.6 gives the subtract rule (unverified) but not which texture the
carved surfaces get. Converting both sample levels with the rule and giving
carved faces the cutting brush's face, then testing every drawn face of the
compiled level of the same name (spec 6.15) against the converted brushes:

| | `genvs` | `genvs2` |
|---|---|---|
| Compiled faces | 6 040 | 5 589 |
| On a converted face, same texture and texture coordinates | 5 924 | 5 478 |
| … of these on a carved face, with the cutter's texture | 2 734 | 2 228 |
| Back side of a converted face (the compiler draws both sides of see-through and empty brushes) | 58 | 81 |
| Texture of a touching coplanar face | 4 | 5 |
| Carved face with another texture | 21 | 18 |
| Texture coordinates of another coplanar face, or a shift difference (spec 6.15 reports 2) | 12 | 2 |
| No converted face | 21 | 5 |

The remaining faces cluster in a few places, where the compiled level has
planes that no brush of the `.3dt` has: the compiled files were built from
an earlier state of the levels (spec 6.15 sees the same for entities), and
some faces lie on slightly non-flat faces (spec 6.17). Nothing in them
points to a different rule.

Evidence: an observation script that reads the written `.map` with its own
parser, rebuilds each brush from its planes, and checks each compiled face's
centre, normal, texture and texture coordinates (spec 4.7, 6.6a).

## FN-008: the sample sounds are plain PCM `.wav` files

- **Spec:** none. ENGINE_REQUIREMENTS 5.1 asks for loaded sounds but names no
  file format; `.wav` (RIFF WAVE) is a public standard format, not a
  Genesis3D one.
- **Files:** the 22 files in `samples/gtest/wav/` and `samples/editor/Whoosh.wav`.
- **Observation (2026-12-25):** every file is uncompressed PCM (format code 1)
  with a 16-byte `fmt ` chunk and one `data` chunk, and its RIFF size matches
  the file length. 19 are 16-bit mono at 22 050 Hz, `die.wav` is 16-bit
  stereo at 22 050 Hz, `PickupHealth.wav` is 8-bit mono at 22 050 Hz, and
  `KeyPress.wav` and `Whoosh.wav` are 8-bit mono at 11 025 Hz.
  `loopbzzt.wav` and `onebzzt.wav` end with an 88-byte `LIST` chunk after
  the data. The frame counts of the `audio` crate's decoder match Python's
  `wave` module for all 23 files.
- **Conclusion:** the engine reads `.wav` directly, with no conversion step.
  The decoder reads 8-bit unsigned and 16-, 24- and 32-bit signed PCM,
  32-bit floats and the extensible header, mono or stereo, and skips other
  chunks.


## FN-009: the compiled levels draw door brushes and leave out faces that look out of the level

- **Spec:** 4.10 calls the Area content "not visible"; 6.5 lists the Area
  brush flag; FN-007 found that the compiler draws both sides of
  see-through and empty brushes. Nothing says which faces the compiler
  leaves out besides those inside other brushes.
- **Files:** `genvs.3dt` and `genvs2.3dt`, converted by `migrate maps` and
  built by the `brush` crate's build example; `genvs.bsp` and `genvs2.bsp`,
  converted by `migrate levels`.
- **Observation (2026-12-29):**
  - All brushes with the Area flag (5 in `genvs`, 14 in `genvs2`) belong
    to moving models such as doors and also have Solid (0x8001); the
    compiled levels draw their faces. Brushes with Hint alone (0x4000) are
    not drawn.
  - With every face that no other solid brush covers, the build drew about
    twice the compiled area (16 379 m² against 8 044 m² in `genvs`). The
    extra faces look out of the rooms: into the space around the level, or
    into sealed pockets between brushes. Leaving out each face side whose
    front is space no entity reaches (found by a flood over cubes of 16
    units in `genvs` and 32 in `genvs2`), 98.6% and 99.6% of the compiled
    area lies on a built face with the same plane and texture, and 94.0%
    and 98.0% of the built area lies on a compiled face.
  - Of the two sides of an empty brush, only those facing reachable space
    are compiled: the lava surface in `genvs2` is drawn from above only
    (372 m² compiled, against 757 m² for both sides).
  - Most of the built area left over looks into gaps narrower than a cube,
    such as a gap of about 7 units between floor brushes in `genvs`, where
    the flood cannot tell; the build keeps those faces. Leaving them out
    too loses visible faces (97.7% and 99.1% of the compiled area found).
- **Conclusion:** the build draws brushes with Solid, Window or Empty unless
  they have Clip, Hint or Subtract, whatever their Area flag, and leaves out
  face sides that look into space no entity reaches when some entity sits
  in enclosed space. Texture coordinates were not compared here: they
  follow from the converted faces, which FN-007 checked.

## FN-010: the sample levels' Camera entities were never moved, so this editor defines their angles

- **Spec:** 7.2 (built-in class "Camera": `origin` and `angles`, default
  "180 0 0") and EDITOR_WORKFLOWS 1.3 (the 3D view's camera is saved in the
  level). Neither says what the three angles mean or in which order.
- **Files:** `genvs.3dt` and `genvs2.3dt`, converted by `migrate maps`.
- **Observation (2027-01-01):** each level has one Camera entity, the last
  one, named `Camera1`, with `origin` "0 0 0" and `angles` "180 0 0": the
  class's default, at the origin. Nothing in the samples shows a camera
  that was moved.
- **Conclusion:** this editor reads and writes `angles` as pitch, yaw and
  roll in degrees, in the map's axes (Z up): yaw anticlockwise from X seen
  from above, pitch positive looking up, roll always 0. A Camera at the
  origin with the default angles counts as no saved camera, and the 3D view
  takes in the whole level instead. Saving updates the first Camera entity,
  or adds one at the end. Levels saved by the old editor with a moved
  camera may open looking the wrong way. The question is Q-006 in
  `docs/SPEC_QUESTIONS.md`.
