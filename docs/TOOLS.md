# Tools and example programs

## `migrate`: converting old files

`migrate` converts old game files to the new formats. The original files are never changed. Each
command takes a single file or a whole folder, writes into the folder given with `-o`, and reports
what it converted, with anything that was dropped or approximated.

```sh
cargo run -p migrate -- --help
```

### Textures and images to PNG

```sh
cargo run --release -p migrate -- textures path/to/old/files -o converted
```

It reads texture libraries (`.txl`), native bitmaps, `.bmp` files, and the old editor's `EEGC`,
`WAD2`, `.gfx` and `.pal` files. An `A_NAME.bmp` beside `NAME.bmp` becomes that image's alpha
channel.

### Compiled levels (`.bsp`) to glTF 2.0 (`.glb`)

```sh
cargo run --release -p migrate -- levels path/to/levels -o converted
```

Each level becomes one `.glb` with its geometry and textures, its lights as `KHR_lights_punctual`
point lights, every entity as a node with its key/value pairs in `extras`, and the motions of doors
and lifts as animations. One old unit becomes one centimetre (`--scale` changes this). The baked
lightmaps are not carried over: the new engine rebuilds lighting from the lights.

### Actors (`.act`) to `.glb`

```sh
cargo run --release -p migrate -- actors path/to/actors -o converted
```

Each actor becomes one `.glb` with a skeleton (one node per bone), the body as a skinned mesh with
its textures, and every motion as a named animation. Motion curves are sampled at 30 frames per
second, so Blender and other tools play them as spec 5.10 describes. Actors keep the coordinates
of their files, in which characters stand along +Z (see [SPEC_QUESTIONS.md](SPEC_QUESTIONS.md)
Q-002).

### Editable levels (`.3dt`) to Valve 220 `.map`

```sh
cargo run --release -p migrate -- maps path/to/levels -o converted
```

TrenchBroom and other map editors open the result. Subtract and hollow brushes are carried out,
since a `.map` has neither, and every face keeps its texture alignment. Levels are turned to stand
along +Z as map editors expect, without mirroring. Each `.map` gets a side file, `.extras.json`,
with what a `.map` cannot hold: face and brush properties (sky, light, transparency, detail and so
on), model motions, groups and compiler settings.

To open a converted level in TrenchBroom:

1. Copy `tools/trenchbroom/Exodus3D` into TrenchBroom's `games` folder (on Linux
   `~/.TrenchBroom/games`).
2. Convert the level's texture library into a `textures` folder:
   `migrate textures path/to/gedit.txl -o game/textures` gives `game/textures/gedit/*.png`.
3. In TrenchBroom's preferences, set the game path of Exodus3D to `game`, then open the `.map`.

## The level editor

`cargo run --release -p editor -- [level.map]` opens the level editor, on an empty level or on the
`.map` given with its side file. Any of its four panes can show the Texture View (View menu): a
quick build of the level, textured and lit. It reads a face's texture `name` from `name.png` in the
first folder named `textures` beside the `.map` or beside a folder above it, so a level in
`game/maps` finds the `game/textures` of step 2 above. A texture that is not there shows as a
checker. The command panel on the right has the tabs Template, Textures, Groups, Console, Models and
Sky; they are still empty.

In Selection mode (A), a click in a flat view selects the nearest brush or entity, Ctrl+click adds
or removes it, and a drag selects what lies wholly inside the rectangle. A click in a 3D view
selects the brush, or in face adjustment (Page Down) the face, under the pointer; Shift+click takes
the face's texture. The Edit menu lists the keys: Ctrl+A and Ctrl+D select all and nothing, the
arrow keys step through the brushes, N makes the selected brush the newest, Delete removes the
selection, and Ctrl+Z and Ctrl+Y undo and redo.

With the Move/Rotate tool (M, or the mode bar; M again puts it away), a left drag in a flat view
moves the selection and a right drag turns it about its centre. With one entity selected, the right
drag sets its angle instead, with Shift its arc and with Ctrl its radius. Without a tool, Shift+drag
copies the selection. The drag is drawn while the button is held and becomes one undo step when it
is released, snapped to the grid. X, Y and Z lock an axis, Ctrl+X, Ctrl+C and Ctrl+V cut, copy and
paste, and Rotate 90 in the Brush menu turns the selection a quarter turn about the current view's
axis.

The Scale tool (L) and the Shear tool (R) work on the handles of the selection's box in a flat view:
a drag that starts within 8 points of a side takes hold of that side, and one in a corner of two.
The pointer shows which way a held side moves. Scale moves the sides it holds, and each moved side
snaps to the nearest grid line. Shear slides the edge it holds along itself while the opposite edge
stays; a shear moves by whole grid steps, and the corners do nothing. The Options menu switches Snap
To Grid on and off. Grid Settings there sets the grid step (1 to 32 units), the rotation snap (15 to
90 degrees, or a typed value) and whether rotations snap.

Brush Attributes in the Brush menu, or a double click on a selected brush, sets the brushes' name,
type (Solid, Clip, Empty, Window, Hint or Cut), options (Hollow with its wall thickness, Wavy,
Detail, Area, Flocking, Sheet) and the content names the entity definitions give. Face Attributes,
or a double click on a selected face in face adjustment, sets the faces' flags, light, texture
offset, draw scale, lightmap scale, angle, mip-map bias, reflectivity and transparency, flips the
texture, and Defaults gives the values of a new face. In brush adjustment, Face Attributes works on
every face of the selected brushes. A dialog starts from the first brush's or face's values, and
only what is changed there goes to all of them; where they differ, a check box shows as neither on
nor off. Enter is OK and Escape is Cancel, and each dialog's first field has the keyboard focus, so
Tab and Space reach the rest. Reset Brush (Reset Face in face adjustment) restores the default
texture mapping, Texture Scale sets one draw scale for the faces, Scale World grows or shrinks the
whole level by a factor, and Show Brush centres the views on the selection. Each is one undo step.

The Textures tab lists the PNGs of the level's textures folder, the one the Texture View reads, by
the names faces give them (`set/rock` for `set/rock.png`), each with a small preview. The filter
field, which has the focus when the tab opens, keeps the names that hold its text; Enter there
chooses the first of them. A click on a name makes it the current texture, with a large preview,
and Apply gives it to the selected faces, or to every face of the selected brushes. Use Name takes
the typed name, for a level without a textures folder, and Refresh lists the folder again. The
Sky tab sets each side's switch and texture (its "use" button takes the current texture), the
rotation axis, the speed in degrees per minute and the texture scale; Apply Sky, or Enter in one of
its fields, sends them as one undo step, and Revert goes back to the level's sky. While a text
field has the focus, the editor's shortcut keys leave the typing alone.

## Example programs

Each engine crate has a small program that tries it out on converted files. `<folder>` is the
folder the files are loaded from; the `.glb` and `.wav` names are relative to it.

| Command | What it does |
|---|---|
| `cargo run -p scene --example inspect -- <folder> <file.glb>...` | Prints the scene data it reads from each file |
| `cargo run -p render --example snapshot -- <folder> <level.glb> [actor.glb] <out>` | Renders a level to PNG files |
| `cargo run --release -p physics --example walkcheck -- <folder> <level.glb>` | Walks a character through a level and reports |
| `cargo run --release -p audio --example soundcheck -- <folder> [file.wav]` | Decodes every sound in a folder and plays one |
| `cargo run --release -p runtime --example flythrough -- <folder> <level.glb>` | Flies through a level in a window |
| `cargo run --release -p brush --example roundtrip -- <level.map>...` | Reads each `.map` with its side file and checks that writing them again changes nothing |
| `cargo run --release -p edit --example reopen -- <level.map>...` | Opens each `.map` with its side file as an editor document, checks that saving changes nothing, and that moving everything and undoing it does not either |
| `cargo run --release -p brush --example build -- <level.map> <textures> <out.glb>` | Builds a `.map` (and its side file) into a level the engine plays, with a leak check; textures are read as `<textures>/<name>.png`, as `migrate textures` writes them |
| `cargo run --release -p walk -- <folder> <level.glb> [actor.glb] [sound.wav]` | Walks through a level with collision, doors and lifts, an actor and a sound |

## The example game

```sh
cargo run --release -p arena                    # play it
cargo run -p arena --bin make-assets            # remake examples/arena/assets after changing their code
```

The game loads its files from `examples/arena/assets`; they are listed in
[`examples/arena/ASSETS.md`](../examples/arena/ASSETS.md). For the browser build see
[BUILDING.md](BUILDING.md#in-a-web-browser).

## Scripts

| Script | What it does |
|---|---|
| `scripts/ci.sh` | Every check of continuous integration |
| `scripts/web-build.sh` | Builds the example game for browsers into `target/web/arena` |
| `scripts/fuzz.sh [seconds]` | Runs every fuzz target (nightly Rust and cargo-fuzz) |
| `scripts/sample-run.sh [samples] [out]` | Converts the original sample files, for [METRICS.md](METRICS.md) |
| `scripts/metrics.sh` | Prints the figures of [METRICS.md](METRICS.md), including the browser download; builds the release programs and the web build first |
