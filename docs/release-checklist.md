# Release checklist

- [ ] `cargo fmt --all --check`
- [ ] `scripts/check-deps.sh`
- [ ] `cargo clippy --workspace --all-targets --locked -- -D warnings`
- [ ] `cargo test --workspace --locked`
- [ ] `cargo build --release --locked`
- [ ] Release flags `--automation`, `--data-dir`, `--measure`, `--state`, `--scroll-x`, `--exercise-keys` exit 2
- [ ] Agent permission-boundary suite (`p11_t7`) on release builds
- [ ] Agent safety suite (`p11_t8`) on release builds
- [ ] MCP fuzz (`p11_t9`) finds no panics
- [ ] Linux `.deb` and tarball install, launch, and uninstall with data preserved
- [ ] Windows installer verified on Windows, or listed unverified
- [ ] macOS bundle verified on macOS, or listed unverified
- [ ] Signing status recorded (unsigned unless credentials were provided)
- [ ] Upgrade from 0.11.0 fixture keeps company data, packs, attachments, and sync state
- [ ] Server SQLite and PostgreSQL artifacts start
- [ ] Checksums and SBOM attached
- [ ] Draft GitHub Release only; publish after explicit approval
- [ ] After publishing, every asset downloads and checksums match
