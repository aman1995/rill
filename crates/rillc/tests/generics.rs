mod common;

#[test]
fn dictionaries_cross_generic_calls() {
    let source = r#"
        fn add<T: Add>(a: T, b: T) -> T { a + b }
        fn twice<T: Add>(x: T) -> T { add(x, x) }
        fn show<T: Display>(x: T) { print(x); }
        fn same<T: Eq>(a: T, b: T) -> bool { a == b }
        fn main() {
            show(twice(21));
            show(same(true, false));
            show(same("rill", "rill"));
        }
    "#;
    common::assert_output(source, b"42\nfalse\ntrue\n");
    let c = rill::compile_to_c(source).unwrap();
    assert_eq!(
        c.matches("static RillValue rill_fn_0(const RillType *d0, RillValue v0, RillValue v1) {")
            .count(),
        1
    );
    assert!(c.contains("(d0)->add("));
}

#[test]
fn bound_violations_are_reported_before_codegen() {
    for (source, message) in [
        (
            "fn f<T>(x: T) { print(x); } fn main() {}",
            "does not satisfy `Display`",
        ),
        (
            "fn f<T>(x: T) -> T { x + x } fn main() {}",
            "does not satisfy `Add`",
        ),
        (
            "fn f<T: Add>(x: T) -> T { x + x } fn main() { f(true); }",
            "type `bool` does not satisfy `Add`",
        ),
        (
            "fn f<T: Display>(x: T) { print(x); } fn g<T>(x: T) { f(x); } fn main() {}",
            "type `T` does not satisfy `Display`",
        ),
        (
            "fn f<T: Missing>(x: T) {} fn main() {}",
            "unknown trait `Missing`",
        ),
    ] {
        let error = rill::analyze(source).unwrap_err();
        assert!(error.message.contains(message), "{error}");
    }
}

#[test]
fn ordinal_bound_includes_equality() {
    common::assert_output(
        r#"
        fn compare<T: Ord>(a: T, b: T) -> bool { if a == b { true } else { a < b } }
        fn main() { print(compare("a", "b")); print(compare(false, false)); }
    "#,
        b"true\ntrue\n",
    );
}

#[test]
fn string_values_preserve_unicode_escapes_and_embedded_zero() {
    common::assert_output(
        r#"
        fn same<T: Eq>(a: T, b: T) -> bool { a == b }
        fn main() { print("héllo\0world"); print(same("a\0b", "a\0c")); }
    "#,
        "héllo\0world\nfalse\n".as_bytes(),
    );
}
