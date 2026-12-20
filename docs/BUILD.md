# Build Guide

## Prerequisites

- Rust stable (`rustc >= 1.80`, verified on `1.100.1`)
- `gcc`, `pkg-config`
- Verified installed on this machine:
  - `gtk+-3.0` (`3.24.41`)
  - `webkit2gtk-4.1` (`2.52.6`)

## Core-only (fast dev/test)

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo run
```

## Full Desktop Browser (`--features gui`)

```bash
cargo fmt --check
cargo clippy --all-targets --features gui -- -D warnings
cargo test --features gui
cargo build --release --features gui
./target/release/lightning-browser
```

## Release Profile

Configured in `Cargo.toml` for lean binary size and solid dual-core performance:
- `opt-level = 3`
- `lto = "thin"`
- `codegen-units = 1`
- `strip = true`
