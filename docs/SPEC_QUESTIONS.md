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
  (`crates/migrate/src/levels.rs`, `hermite_tangents`.)
