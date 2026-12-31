---
name: new-module
description: Add a new std-gap feature (module or function) to doublestd. Use when the user asks to add something std "should have", e.g. "add base64", "add a jsonc function".
---

# Adding a feature to doublestd

doublestd only takes things you'd expect `std` to have but it doesn't, or nightly-only `std`
APIs. Before adding, check:

1. Is it already stable in `std` at our MSRV? Then don't add it.
2. Is it nightly-only in `std`? Match its name, signature and semantics exactly, so switching to
   `std` later is a rename. Link the tracking issue in the doc comment.
3. Does it need a dependency? Then it doesn't belong here.

## Steps

1. `src/<name>.rs` with a `//!` module doc: what gap it fills, a runnable example.
2. `pub mod <name>;` in `src/lib.rs` (alphabetical).
3. Every `pub` item gets a `///` doc with an example; `unsafe fn` gets `# Safety`, fallible
   functions get `# Errors`.
4. Tests in `#[cfg(test)] mod tests`: edge cases and the error paths, not only the happy path.
5. `README.md`: a row in the table at the top, a `## <name>` section, and a docs.rs link
   reference at the bottom.
6. Add a fitting keyword/category to `Cargo.toml` only if the limit (5 keywords) allows.
7. Run the checks in the `rust` skill.
