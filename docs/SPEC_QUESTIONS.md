# Spec questions for session 1

Format questions that the session 1 documents in `docs/spec/` do not answer
and that the sample files cannot settle. The owner takes them to session 1.
They are never answered from memory of the old code.

Each entry gives the spec section, the question, what the samples show, and
how the code behaves until an answer arrives.

## Q-001: Hermite tangents at the ends of a looped key list (spec 5.10)

Spec 5.10 says a looped list with at least 3 keys "treats key *n*−2 as the
predecessor of key 0 (spacing tₙ − tₙ₋₁) and key 1 as the successor of the
last key (spacing t₁ − t₀)". If *n* is the number of keys, the last key is
*n*−1 and tₙ does not exist; if *n* is the last key's index, key *n*−2 is
two keys before the end.

- Samples: no looped key list occurs in either compiled level, so they
  cannot settle it.
- Until answered: *n* is read as the number of keys. Key *n*−2 (the one
  before the last) comes before key 0, at a distance equal to the gap
  between the last two keys, and key 1 comes after the last key; the first
  and last keys are taken to be the same point of the loop.
  (`crates/migrate/src/animation.rs`, `hermite_tangents`.)

## Q-002: Which way is up for an actor, and at what size is it drawn? (spec 5.8, ENGINE_REQUIREMENTS 6.1)

Spec 5.8 says a root bone's parent transform "is the actor's placement in
the world", but nothing says how the game places an actor: which body axis
points up, and whether the body is scaled. Levels use Y as up (spec 4).

- Samples: posed by its own motions, the character `dema.act` stands along
  **+Z**: feet near Z = 0, head at Z ≈ 58, so about 60 units tall, while
  characters in the levels are 170 units tall (spec 4.1). No sample file
  (levels, `.ini`, `.cfg`) gives an actor a rotation or scale.
- Until answered: `migrate actors` writes the body in the file's own
  coordinates, scaled like levels (1 unit = 1 cm), with no turn or scale
  added. In a Y-up viewer such as Blender the character lies along the
  ground. If the answer is "Z up" or a fixed scale, a node above the
  skeleton can carry it without changing the bones.

## Q-003: Volume steps, cut-off and speed in the positional sound helper (ENGINE_REQUIREMENTS 5.3)

Requirement 5.3 says the volume "is 1 within a minimum distance *m* and falls
by 0.1 for every further *m*, until it is 0 beyond 10 × *m*", and that the
rate "is 1 + speed ÷ 331".

1. Does the volume fall smoothly with distance, or in steps of 0.1 at each
   whole multiple of *m*?
2. Falling by 0.1 per *m* from 1 at *m* leaves 0.1 at 10 *m*, not 0. Does the
   volume jump from 0.1 to 0 just beyond 10 *m*, or should it reach 0 there?
3. Whose speed is it: the sound's own, the listener's, or how fast the two
   come closer? Which sign raises the pitch, and is 331 in metres per second
   or in level units per second?

- Samples: no sample file holds sound positions or speeds; the requirement
  is marked [U].
- Until answered: the volume falls in a straight line, 1 − 0.1 × (*d* − *m*)
  ÷ *m*, so it is 0.1 at 10 *m* and 0 beyond. The game passes the speed in
  metres per second, positive when the sound comes closer, and 331 is taken
  as metres per second (`crates/audio/src/positional.rs`).


## Q-004: How a volume of 0–1 becomes loudness (ENGINE_REQUIREMENTS 5.1, 5.3)

Requirement 5.1 gives volume as a number from 0 to 1, and 5.3 lowers it by
0.1 for every minimum distance *m* beyond the first. It does not say how
that number reaches the speakers.

1. Is the volume an amplitude factor (0.5 = half the signal, about −6 dB), or
   is it spread over a decibel range (for example 0 = −100 dB, 1 = 0 dB, as
   DirectSound's attenuation runs), so that each step of 0.1 is the same
   number of decibels?
2. If a decibel range, which one?

- Samples: none; sounds are played by the game, and no sample records a
  volume.
- Why it matters: as an amplitude, 5.3 fades very gently. At 0.77 a sound is
  only about 2 dB quieter, so a door 10 m away with *m* = 3 m sounded as if it
  were near (owner's hand test, 2026-12-25). On a decibel scale the same
  formula fades much faster.
- Until answered: volume is an amplitude factor (`crates/audio/src/mixer.rs`,
  20 × log10 of the volume), and the level walker uses *m* = 1 m for door
  sounds, so they are silent beyond 10 m.

## Q-005: The "light" value of a light entity that has none (spec 4.17, 7.2)

Spec 4.17 lists "light" (intensity) as a key of light entities, but not what
the compiler uses when an entity leaves it out. The table of built-in classes
in spec 7.2 gives "light 150" as the editor's default for "light" and
"spotlight", marked [U defaults]. Separately, 300 is the usual light of a
face that is a light source (spec 4.7, 6.6a), which is a different value.

1. Is 150 the value the compiler uses for a light entity without a "light"
   key, or only the value the editor puts into a new entity?
2. Is the default the same for "spotlight"?

- Samples: not checked. A sample entity that carries its own "light" value
  does not settle the default.
- Why it matters: the converter sets the glTF light's range from this value
  (range = light × scale), and its intensity from the square of the range.
  So 300 instead of 150 gives twice the range and four times the intensity.
- Until answered: a light entity without a valid "light" value (missing,
  not a number, or not above 0) gets 300 (`DEFAULT_LIGHT` in
  `crates/migrate/src/levels/entities.rs`). The value used is kept in the
  light's `extras`.

## Q-006: What the Camera entity's three angles mean (spec 7.2, EDITOR_WORKFLOWS 1.3)

Spec 7.2 gives the built-in class "Camera" an `origin` and `angles` (point,
default "180 0 0"), and EDITOR_WORKFLOWS 1.3 says the 3D view's camera is
saved in the level as that entity. Neither says what the three numbers are.

1. Which angle is which: pitch, yaw and roll, or another order?
2. Are they degrees, and about which axes of the old editor (Y up)? Which
   way does a positive value turn?
3. Which view direction does the default "180 0 0" stand for?

- Samples: both levels have one Camera, `Camera1`, with `origin` "0 0 0" and
  the default angles (FN-010), so no moved camera can be compared.
- Why it matters: a level saved by the old editor with a moved camera opens
  looking the wrong way if the reading differs.
- Until answered: the editor reads and writes `angles` as pitch, yaw and
  roll in degrees in the map's axes (Z up), yaw anticlockwise from X seen
  from above, pitch positive looking up, roll 0; the untouched default at
  the origin counts as no camera (FN-010, `crates/editor/src/view/saved.rs`).

## Q-007: Which brush a click in a flat view selects (EDITOR_WORKFLOWS 1.4, gap 6)

EDITOR_WORKFLOWS 1.4 says a click in a flat view "selects the nearest brush
or entity under the pointer". Gap 6 says pointer behaviour was never
verified, because none of the tools was run.

1. How is "nearest" measured: to the brush's edges, its centre, or its box?
   When brushes overlap in the view, such as a small brush inside a large
   one, which one does a click select?
2. Must the pointer be inside a brush's outline, or does a click just
   outside its edge still select it? How many pixels away, if so?
3. Does an entity win over a brush when both are under the pointer, or only
   when it is nearer?

- Samples: no help; they hold levels, not pointer behaviour.
- Why it matters: designers used to the old editor expect a click to pick
  the same brush as before.
- Until answered: a brush counts when the pointer lies inside its outline or
  within 6 points of one of its edges. The one with the nearest edge wins,
  so a small brush inside a large one can be picked. An entity counts within
  6 points or its pick radius of 8 units, and wins when it is nearer
  (`crates/editor/src/pick.rs`).

## Q-008: Where a Scale or Shear drag takes hold of the box (EDITOR_WORKFLOWS 1.2, gap 6)

EDITOR_WORKFLOWS 1.2 says the side a Scale drag moves "depends on where the
drag starts in relation to the selection's box (inside an edge band = that
side, a corner region = two sides)", and that for Shear "only the edges work
as handles; the corners do nothing". Gap 6 says pointer behaviour was never
verified.

1. How wide is an edge band, in pixels or in units? Does it grow or shrink
   with the zoom?
2. Does the band lie only inside the box, or also just outside its edge?
3. What happens in a box thinner than two bands, where the bands of
   opposite sides overlap?
4. What does a drag that starts in the middle of the box, or outside it,
   do with the Scale or Shear tool?

- Samples: no help; they hold levels, not pointer behaviour.
- Why it matters: designers used to the old editor expect a drag to take
  hold of the same side as before.
- Until answered: a band is 8 points wide on screen at any zoom, and lies on
  both sides of the edge, inside and outside the box. Where two bands of
  opposite sides overlap, the nearer side wins. A drag in the middle of the
  box or away from it does nothing (`crates/editor/src/handles.rs`).

## Q-009: What a Scale drag does when a side reaches the opposite side (EDITOR_WORKFLOWS 1.5)

EDITOR_WORKFLOWS 1.5 says "a scaled side snaps to the nearest grid line",
but not what happens when the drag takes a side onto or past the opposite
side of the box.

1. Does the side stop, and if so where: on the opposite side, or a grid
   step short of it?
2. Or does the selection turn inside out, mirrored, as the pointer goes on?

- Samples: no help.
- Why it matters: a box scaled flat has no volume, and a mirrored brush
  must keep its faces pointing out.
- Until answered: a moved side stops one grid line short of the opposite
  side, so that the box keeps a size of at least one grid step and never
  mirrors. The `Scale` command refuses a box that would be flat or inside
  out (`crates/editor/src/handles.rs`, `scaled`).

## Q-010: Whether a Shear snaps, and by how much (EDITOR_WORKFLOWS 1.5, 1.6)

EDITOR_WORKFLOWS 1.5 says a scaled side snaps when the button is released,
and 1.6 says moving snaps the selection's box, but neither says anything
about shearing.

1. Does a shear snap at all?
2. If so, what snaps: the distance the moving edge slides, the corners of
   the slanted box, or the slant's angle?

- Samples: no help; the levels hold brushes, not how they were made.
- Why it matters: without snapping, a sheared brush gets corners off the
  grid, which are hard to line up with other brushes.
- Until answered: the moving edge slides by whole grid steps, or by whole
  units with Snap To Grid off, as 1.6 rounds positions. The opposite edge
  stays in place, so the corners of a box that started on the grid stay on
  it (`crates/editor/src/handles.rs`, `slant`).

## Q-011: What a double click in face adjustment opens (EDITOR_WORKFLOWS 1.5, 1.8)

EDITOR_WORKFLOWS 1.5 says Brush Attributes opens from the Brush menu or by
a double click. 1.8 lists Face Attributes but names no way to open it, and
neither section says what a double click does when faces, not brushes, are
being adjusted.

1. Does a double click on a selected face open Face Attributes, Brush
   Attributes for its brush, or nothing?
2. Where was Face Attributes opened in the old editor: a menu, a button on
   a tab, a key?

- Samples: no help.
- Why it matters: a double click that opens a dialog also catches two
  quick clicks on a face, which otherwise select it twice.
- Until answered: in face adjustment, a double click on a selected face
  opens Face Attributes, and in brush adjustment one on a selected brush
  opens Brush Attributes. Face Attributes is also in the Brush menu
  (`crates/editor/src/editor/attributes.rs`, `open_attributes`).

## Q-012: The unit of the sky's rotation speed (EDITOR_WORKFLOWS 1.9, FORMAT_SPEC 6.10)

EDITOR_WORKFLOWS 1.9 says the Sky tab sets "a rotation speed in degrees
per second". FORMAT_SPEC 6.10 says the level file stores "the speed in
degrees per minute (since 1.26)", and is marked as checked against files.

1. Which unit does the Sky tab show: the one the file stores, or does it
   convert?
2. Which unit does the engine turn the sky by?

- Samples: not checked; the example in 6.10 stores 5, which reads as slow
  in either unit.
- Why it matters: a speed read in the wrong unit turns the sky 60 times
  too fast or too slow.
- Until answered: the Sky tab follows 6.10, says "degrees per minute" and
  stores the value as typed (`crates/editor/src/editor/panels.rs`,
  `SPEED_LABEL`).
