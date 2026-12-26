# Assets of the arena game

The game loads every asset from the files in `assets/`, through the
engine, as it would load a converted level. The files are made by code in
`src/make/` and written by the crate's own program:

```text
cargo run -p arena --bin make-assets
```

Run it after changing that code and commit the new files; the test
`the_committed_assets_are_up_to_date` fails until the files match the code.
Nothing comes from GTest, Genesis3D or any other game. All of it is under
the repository's MIT licence.

| File | Made by | What it is |
| --- | --- | --- |
| `level.glb` | `src/make/level/` | The test level: a hall with four pillars and a dais, a sliding door, a taller room with a ledge and a lift. Boxes, lights and entities placed by hand in `layout.rs`; textures embedded as PNG |
| `level.glb`, floor texture | `src/make/level/textures.rs`, `floor` | Grey stone tiles with dark joints, drawn from a pattern and noise |
| `level.glb`, wall texture | `src/make/level/textures.rs`, `wall` | Red-brown bricks in a running bond |
| `level.glb`, ceiling texture | `src/make/level/textures.rs`, `ceiling` | Dark panels with light seams |
| `level.glb`, door texture | `src/make/level/textures.rs`, `door` | Yellow and black warning stripes in a frame |
| `level.glb`, metal texture | `src/make/level/textures.rs`, `metal` | A steel plate with raised dots (lift, dais, ledge) |
| `crystal.glb` | `src/make/crystal.rs` | An eight-sided double pyramid with a glowing material |
| `door.wav` | `src/make/sounds.rs`, `door` | A 70 Hz buzzing hum with hiss, 1 s |
| `lift.wav` | `src/make/sounds.rs`, `lift` | A hum rising from 50 to 80 Hz, 1.6 s |
| `crystal.wav` | `src/make/sounds.rs`, `crystal` | Two decaying bell tones a fifth apart |
| `fanfare.wav` | `src/make/sounds.rs`, `fanfare` | A rising major arpeggio of four notes |

The text overlay uses the engine's built-in bitmap font (`render`, from the
public-domain `font8x8` crate).
