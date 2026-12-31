---
name: release
description: Release a new doublestd version to crates.io. Use when the user says "release", "publish", "bump the version" or "cut 0.x.y".
---

# Releasing doublestd

Committing and pushing follow the `git-policy` skill: only via `/open-pr` or
`/auto-commit-and-push`. Merging a version bump to `main` publishes it irreversibly; confirm
the version with the user first.

1. Pick the version by semver (pre-1.0: a breaking change bumps the minor). Removing an item
   that `std` has since stabilized is breaking; deprecate it first in a minor release.
2. Set `version` in `Cargo.toml`, then `cargo check` so `Cargo.lock` updates.
3. Run the checks in the `rust` skill, then `cargo publish --dry-run`.
4. Open a PR with the bump. Once it is merged, the `publish` job in `.github/workflows/ci.yml`
   sees the version is not on crates.io, publishes it via trusted publishing, and creates the
   `v<version>` tag and GitHub release. Don't run `cargo publish` by hand.
