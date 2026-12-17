# Contributing

Install Rust and a GCC- or Clang-compatible C compiler. From the repository root, run:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
```

Add frontend tests for accepted and rejected syntax, and add executable tests when a change affects generated behavior. Keep the language reference in `docs/language.md` aligned with implemented features.
