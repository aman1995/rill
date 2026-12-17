# Rill

Rill is a compiler project written in Rust. It accepts a small Rust-like language, checks types, and generates native executables through a C backend.

## Getting started

You need Rust 1.75 or newer and a GCC- or Clang-compatible C compiler.

```sh
cargo run -p rillc -- run examples/loops.rill
cargo run -p rillc -- build examples/factorial.rill -o target/factorial
./target/factorial
cargo test --workspace
```

Set `CC` to the path of a C compiler if `cc` is unavailable.

```text
rillc check <file>             Check the program
rillc emit-c <file>            Write generated C to standard output
rillc build <file> [-o output] Build an executable
rillc run <file>               Build and run a program
```

Rill supports functions, records, generics with built-in trait bounds, `i64`, `bool`, string literals, local bindings, conditionals, loops, and early exits. See [the language reference](docs/language.md) for the exact supported syntax and [the architecture guide](docs/architecture.md) for the compiler pipeline.

This is an early compiler for a defined language subset. Full Rust projects, enums, ownership, general references, macros, modules, and user-defined traits are not supported yet.

## Development

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
```

## License

You may use Rill under either the [MIT License](LICENSE) or the [Apache License, Version 2.0](LICENSE-APACHE), at your option. Both are permissive open-source licenses. Cargo records this choice as `MIT OR Apache-2.0`.
