# Compiler architecture

The `rill` library exposes `analyze` and `compile_to_c`; `rillc` provides the command-line interface. The stages are:

1. `lexer` turns source into tokens with byte spans.
2. `parser` builds the syntax tree in `ast`.
3. `check` resolves names, checks scopes and types, checks generic bounds, and produces typed `ir`.
4. `codegen` lowers the typed IR into C, preserving expression evaluation order.
5. `native` invokes the configured C compiler and publishes the completed executable.

The runtime is in `crates/rillc/runtime/runtime.c` and is embedded into generated C. Values have a uniform representation. Each generic parameter receives a type dictionary carrying the operations allowed by the type checker; calls can pass a dictionary on to another generic function. A source function produces one C function definition.

Local variables receive unique IDs in the typed IR, so shadowing does not depend on source names in generated C. Conditional expressions and short-circuit operators lower to explicit control flow. The checker validates mutability, record fields, function signatures, trait bounds, return types, and loop exits before code generation.

Records are allocated in a runtime arena and reclaimed when the program exits. Field updates copy the affected path to preserve value semantics. Long-running programs currently retain record allocations until exit.

The tests in `crates/rillc/tests` exercise the frontend, diagnostics, control flow, generic calls, records, runtime failures, malformed input, and the command-line build path. Examples under `examples/` are executable programs.

Current boundaries include single-file input, one diagnostic per compilation, a fixed set of built-in traits, and a C backend. These boundaries are suitable places to extend the compiler as language features are added.
