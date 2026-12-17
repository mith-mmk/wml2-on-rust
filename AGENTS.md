# Absolute rule for creating temporary/working folders here

Do not create or use any folders other than those starting with `.test*`.

# Image checks

- If you modify the decoder or encoder, verify image display to ensure files remain readable and are not corrupted.
- Run benchmarks to ensure performance has not degraded.

# function tests
- **MUST** Use tests folder.

# Release metadata / version bumps
- Whenever `wml2/Cargo.toml` version (`major.minor.patch`) is bumped, create or update `docs/releases/<version>.md` in the same PR/commit so the `release-metadata` CI job does not fail.
- `.github/scripts/release_notes.py` requires `docs/releases/<version>.md` to have:
  - Exact first line: `# WML2 <version>`
  - Exactly one each of `## Changes`, `## Compatibility`, and `## Pull requests`, each containing at least one `- ...` bullet
  - No placeholder tokens (`TODO`, `TBD`, `PLACEHOLDER`)
- Before pushing a version bump, verify locally with the same commands used by `release-metadata`:
  - `python -B -m unittest discover -s .github/scripts -p 'test_*.py'`
  - `python -B .github/scripts/release_notes.py`
