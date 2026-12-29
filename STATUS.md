# STATUS — SigmaOS-pivot_root

SigmaOS component: pivot_root — change the root filesystem (util-linux port)

## Verification

- `cargo test`, `cargo clippy --all-targets -- -D warnings`, and
  `cargo fmt --check` run in CI (`component-ci`).
- See the latest workflow run for current results.

## See Also

- `COMPONENT.toml` — component contract
- `AGENTS.md` — agent rules
- `tools-sigmaos.sh` — build/test/run/check entry point
