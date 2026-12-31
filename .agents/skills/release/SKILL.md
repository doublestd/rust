---
name: release
description: Release a new doublestd version to crates.io. Use when the user says "release", "publish", "bump the version" or "cut 0.x.y".
---

# Releasing doublestd

Committing and pushing follow the `git-policy` skill: only via `/open-pr` or
`/auto-commit-and-push`. `cargo publish` and pushing a tag are irreversible; confirm the
version with the user before running them.

1. Pick the version by semver (pre-1.0: a breaking change bumps the minor). Removing an item
   that `std` has since stabilized is breaking; deprecate it first in a minor release.
2. Set `version` in `Cargo.toml`, then `cargo check` so `Cargo.lock` updates.
3. Run the checks in the `rust` skill, then `cargo publish --dry-run`.
4. After the version change is merged to `main`:
   ```bash
   git tag v<version> && git push origin v<version>
   cargo publish
   gh release create v<version> --generate-notes
   ```
