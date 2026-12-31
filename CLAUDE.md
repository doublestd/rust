# doublestd (Rust) — Agent Guide

The features you'd expect Rust's standard library to have, but it doesn't (`net`, `env`,
`jsonc`). Zero dependencies. See `README.md` for what each module does.

This file is the single source of truth for coding agents. `AGENTS.md` is a symlink to it;
edit only `CLAUDE.md`.

## Git commit/push policy

Never run `git commit`, `git push` or `gh pr create` unless the user's message explicitly
invokes `/open-pr` or `/auto-commit-and-push` in that same message. Plain-language approval
("commit this", "反映して") is not enough: tell the user which command to invoke. See the
`git-policy` skill.

## Commands

```bash
cargo fmt --all
cargo clippy --all-targets
cargo test --all-targets
cargo doc --no-deps --open
```

CI (`.github/workflows/ci.yml`) runs these with warnings as errors, plus `cargo package` and a
test on the MSRV (1.85, `rust-version` in `Cargo.toml`). On `main`, its `publish` job
publishes to crates.io (trusted publishing) whenever `version` in `Cargo.toml` is not
published yet; see the `release` skill.

## Skills

In `.agents/skills/` (`.claude/skills/` links there):

| Skill | Use for |
| --- | --- |
| `rust` | Coding conventions and the CI checks |
| `new-module` | Adding a std-gap feature |
| `release` | Publishing to crates.io |
| `hush`, `hush-review`, `hush-fix` | Naming and comment style (from `ro80t/hush`) |
| `git-policy`, `open-pr`, `auto-commit-and-push`, `fix-coderabbit` | Git/PR workflow (from `ro80t/github-skills`) |

Skills from `skills-lock.json` are managed by the `skills` CLI: update with
`npx skills update`, never edit them in place. `.github/workflows/skills-update.yml` does this
weekly. `rust`, `new-module` and `release` are local to this repo; edit them directly.

## Rules

- No new dependencies.
- Every public item is documented with an example; `README.md` is the crate root doc, so its
  code blocks are doctests.
- When `std` stabilizes something this crate provides, deprecate ours and point to `std`.
