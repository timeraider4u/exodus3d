# Notes for coding agents

Follow the rules in [`docs/CONTRIBUTING.md`](docs/CONTRIBUTING.md). The rule on magic numbers is
also there; it is repeated below because no tool checks it.

## No magic numbers

Rust's version of C's `#define` or Java's `static final` is `const`:

```rust
/// Bytes of a texture's zero-padded name (spec 4.11).
const TEXTURE_NAME_LEN: usize = 32;
```

- Give a number a named `const` with a doc comment when it is used in more
  than one place, or when its meaning is not obvious where it stands: a
  file-format version, a record or header size, an offset, a tuning value, a
  limit, a starting capacity.
- When a value can be worked out from other constants, write it that way
  (`const SIZE: u32 = COLUMNS * CELL;`) instead of typing the result.
- Define a constant once, in the module that owns the fact, and import it
  elsewhere; `pub(crate)` is enough for sharing inside a crate.
- In `legacy-formats`, a format fact cites its source in the doc comment
  (`spec 4.11`, `FN-001`), as everywhere else in that crate.
- These may stay literal: `0`, `1`, `2` and `0.5` in arithmetic, array lengths
  such as `[f32; 3]`, three corners per triangle, four bytes per RGBA pixel,
  textbook formulas (Hermite weights, quaternion maths), a field of a
  `Default` impl whose name says what it is, and data in tests and in the
  test writers in `crates/legacy-formats/src/writers` (they stay independent
  of the parsers on purpose, so that tests compare two readings of the spec).
- Clippy has no lint for this; check new code by hand before committing.

## Pull requests and commits

- The first line of a pull request description names the plan's work item it belongs to in full:
  the phase, stage, milestone and work package or step, with their numbers and names, as the
  planning documents give them.
- A commit message may carry the same line as the first line of its body. Its subject line stays
  plain words and never names a work item.
