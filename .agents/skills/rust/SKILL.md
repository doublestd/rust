---
name: rust
description: Build, lint and test conventions for the doublestd crate. Use before changing any Rust code here, and to run the same checks CI runs.
---

# Rust in doublestd

## Checks (same as `.github/workflows/ci.yml`)

```bash
cargo fmt --all --check
RUSTFLAGS="-D warnings" cargo clippy --all-targets
cargo test --all-targets
cargo test --doc
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
cargo package --locked
```

MSRV is `rust-version` in `Cargo.toml` (1.85). CI also runs `cargo test` on it, so don't use an
API stabilized after that. If MSRV changes, update the `toolchain:` in the `msrv` job too.

## Rules

- **No dependencies.** `[dependencies]` stays empty; the crate exists to fill `std` gaps with
  `std` alone. Dev-dependencies need a strong reason.
- Lints: `missing_docs` and `clippy::pedantic` warn, and CI turns warnings into errors. Fix the
  code; `#[allow]` only with a one-line reason.
- Edition 2024: `std::env::set_var` is `unsafe`. Public `unsafe fn` needs a `# Safety` section.
- `README.md` is the crate root doc (`#![doc = include_str!("../README.md")]`), so its code blocks
  are doctests. Use `no_run` for anything touching files or the network.
- Errors are concrete types (`struct`/`enum` with `Display` + `std::error::Error`), not
  `Box<dyn Error>` or strings. Positions in errors are 1-based line/column.
- Unit tests live in `#[cfg(test)] mod tests` at the bottom of the module.
