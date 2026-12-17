# Language reference

Rill compiles a single source file containing functions. The entry point is `fn main()` and must have no parameters, type parameters, or return value.

## Values and types

| Type | Examples |
| --- | --- |
| `i64` | `42`, `-7`, `0xff`, `0o17`, `0b101`, `1_000` |
| `bool` | `true`, `false` |
| `&str` | `"hello"`, `"line\n"` |
| `()` | `()` |

`str` is accepted as an alias for `&str`. Strings are immutable UTF-8 literals, stored for the lifetime of the program. Escapes include `\n`, `\r`, `\t`, `\0`, `\\`, `\"`, ASCII `\xNN`, and Unicode `\u{...}`.

Integer arithmetic is checked. Overflow and division or remainder by zero terminate the program with an error. Operators are `+`, `-`, `*`, `/`, `%`, unary `-`, `==`, `!=`, `<`, `<=`, `>`, `>=`, `!`, `&&`, and `||`. `&&` and `||` evaluate their right operand only when needed. Arguments and operands are evaluated left to right.

Line comments start with `//`. Block comments use `/*` and `*/` and can nest.

## Bindings and control flow

```rust
fn count_down(mut n: i64) -> i64 {
    let mut sum = 0;
    while n > 0 {
        if n == 2 {
            n = n - 1;
            continue;
        }
        sum = sum + n;
        n = n - 1;
    }
    sum
}

fn main() {
    let result: i64 = count_down(5);
    print(result);
}
```

Bindings and parameters are immutable unless declared with `mut`. Blocks have lexical scope; their final expression supplies their value. An `if` expression without `else` has type `()`. Loops support `break;` and `continue;`. `return;` and `return expression;` exit a function. The built-in `print(value)` prints a value followed by a newline.

## Records

```rust
struct Point { x: i64, y: i64 }

fn main() {
    let mut point = Point { x: 1, y: 2 };
    let original = point;
    point.x = 3;
    print(original.x);
    print(point.x);
}
```

Records use value semantics, can be nested and passed through functions, and have named fields. Every field must be initialized exactly once. Fields can be assigned through mutable bindings. Record values do not implement the built-in traits; generic functions without bounds can accept them. Generic records are not supported.

## Generic functions

```rust
fn add<T: Add>(a: T, b: T) -> T { a + b }
fn same<T: Eq>(a: T, b: T) -> bool { a == b }
fn show<T: Display>(value: T) { print(value); }
```

Type arguments are inferred from function arguments. The built-in bounds are `Add`, `Sub`, `Mul`, `Div`, `Rem`, `Eq`, `Ord`, and `Display`; multiple bounds are written `T: Eq + Display`. `i64` supports all of them. `bool`, `&str`, and `()` support `Eq`, `Ord`, and `Display`. `Ord` implies `Eq`. Bounds are checked at each call, including calls from another generic function.

User-defined traits, explicit type arguments, and generic bounds with associated types are not implemented.
