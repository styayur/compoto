## Summary

## Why

## Validation

- [ ] `pnpm typecheck`, `pnpm test`, and `pnpm build` pass when frontend/domain code changes.
- [ ] For Rust changes, I ran `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked` in `src-tauri/` and all passed.
- [ ] New scanner/provider behavior includes contract or regression tests.
- [ ] UI changes include screenshots or an explicit reason they are not applicable.
- [ ] Persistence or protocol changes include migration/compatibility details.
- [ ] No real secrets, proprietary source, private paths, or scanner credentials are included.

## Security and architecture

Describe effects on Security IR, matching/lifecycle, workspace access, process execution, redaction, provider trust, raw findings, or release assets.
