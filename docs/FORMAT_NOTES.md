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
