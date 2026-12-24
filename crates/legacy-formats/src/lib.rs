//! Parsers for old game files, producing plain Rust data.
//!
//! Only the `migrate` tool may depend on this crate: the engine never reads
//! old formats.
//!
//! Every input is untrusted. Parsers check every length and offset, return
//! [`ParseError`] instead of panicking, and never read outside the input.
//! Each format fact in a parser cites its source: a section of
//! `docs/spec/FORMAT_SPEC.md` (written `spec 3.2`) or an entry in
//! `docs/FORMAT_NOTES.md` (written `FN-001`).

#![cfg_attr(
    not(test),
    deny(
        clippy::indexing_slicing,
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::arithmetic_side_effects
    )
)]

mod error;
mod reader;

pub use error::{ParseError, ParseResult};
pub use reader::ByteReader;
