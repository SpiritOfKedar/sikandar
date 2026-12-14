# Sikandar

- Any change to the desktop app's UI (`crates/app/src/ui/`, `theme.rs`,
  `motion.rs`) must follow [DESIGN.md](DESIGN.md): its principles, spring
  motion, materials, typography and tokens. Go through its review checklist
  before calling UI work done.
- Use only the tokens in `crates/app/src/theme.rs`, with no raw colours or
  sizes in `ui/`. When a token changes, update DESIGN.md too.
- Before committing: `cargo fmt --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace`.
