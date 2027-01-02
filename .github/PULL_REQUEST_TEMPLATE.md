## Summary

<!-- Describe what changed and why. -->

## Type of change

- [ ] Bug fix
- [ ] New feature
- [ ] Performance / refactor
- [ ] Documentation / packaging / CI

## Checklist

- [ ] `npm run build`, `npm run lint`, and `npm test` pass
- [ ] `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check` passes
- [ ] `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` passes
- [ ] `cargo test --manifest-path src-tauri/Cargo.toml` passes
- [ ] No secrets or API keys leak to the UI, SQLite, or logs
- [ ] No background capture or telemetry added
- [ ] Screenshots / recordings attached for UI changes (if applicable)
