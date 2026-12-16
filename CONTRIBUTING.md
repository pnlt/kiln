# Contributing to Kiln

Keep the main workflow short. Find a project, choose an engine when needed, launch.

Run `nix develop` for the pinned Linux toolchain or install the [source build dependencies](docs/installation.md#from-source).

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo run --locked
```

With an installed UE5 build at `~/Engines/Unreal`, run `cargo test --locked -- --include-ignored` to exercise local Blueprint and C++ templates. The test creates temporary projects and checks duplicate names and path traversal.

When changing discovery or engine matching, add a local test with a minimal project descriptor. For UI changes, include a screenshot, display protocol, scaling factor and steps to reproduce. Use original or redistributable fixtures.

For performance changes, compare the same release build type, project count, preview dimensions, cache state and desktop session. Report first visible window time separately from thumbnail completion.
