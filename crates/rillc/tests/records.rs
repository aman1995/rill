mod common;

#[test]
fn records_work_across_functions_and_generic_calls() {
    common::assert_output(
        r#"
        struct Point { x: i64, y: i64 }
        struct Labelled { name: &str, point: Point }
        struct Empty {}
        fn identity<T>(value: T) -> T { value }
        fn move_point(p: Point) -> Point { Point { x: p.x + 1, y: p.y + 2 } }
        fn is_positive(p: Point) -> bool { p.x > 0 }
        fn main() {
            let mut n = 1;
            let p = Point { x: n, y: { n = 2; n } };
            let record = Labelled { point: identity(move_point(p)), name: "point" };
            let empty = identity(Empty {});
            print(record.name);
            print(record.point.x);
            print(record.point.y);
            if is_positive(Point { x: 1, y: 0 }) { print(true); }
        }
    "#,
        b"point\n2\n4\ntrue\n",
    );
}

#[test]
fn record_fields_and_types_are_checked() {
    for (source, message) in [
        (
            "struct A { x: i64, x: bool } fn main() {}",
            "duplicate field `x`",
        ),
        (
            "struct A {} struct A {} fn main() {}",
            "type `A` is already defined",
        ),
        (
            "struct A { x: i64 } fn main() { A {}; }",
            "missing field `x`",
        ),
        (
            "struct A { x: i64 } fn main() { A { x: 1, x: 2 }; }",
            "field `x` specified more than once",
        ),
        (
            "struct A { x: i64 } fn main() { A { x: 1, y: 2 }; }",
            "unknown field `y`",
        ),
        (
            "struct A { x: i64 } fn main() { A { x: true }; }",
            "expected `i64`, found `bool`",
        ),
        (
            "fn main() { let a = 1; print(a.x); }",
            "type `i64` has no fields",
        ),
        (
            "struct A {} fn main() { let a = A {}; print(a.x); }",
            "unknown field `x`",
        ),
        (
            "struct A {} fn main() { print(A {}); }",
            "does not satisfy `Display`",
        ),
    ] {
        let error = rill::analyze(source).unwrap_err();
        assert!(error.message.contains(message), "{}: {}", source, error);
    }
}

#[test]
fn records_can_reference_types_declared_later() {
    common::assert_output(
        r#"
        struct Outer { inner: Inner }
        struct Inner { value: bool }
        fn main() {
            let data: Outer = Outer { inner: Inner { value: true } };
            print(data.inner.value);
        }
    "#,
        b"true\n",
    );
}

#[test]
fn mutable_fields_preserve_value_semantics() {
    common::assert_output(
        r#"
        struct Inner { count: i64 }
        struct Outer { inner: Inner }
        fn main() {
            let mut first = Outer { inner: Inner { count: 1 } };
            let original = first;
            first.inner.count = 7;
            print(original.inner.count);
            print(first.inner.count);
            let mut second = first;
            second.inner = Inner { count: 9 };
            print(first.inner.count);
            print(second.inner.count);
        }
    "#,
        b"1\n7\n7\n9\n",
    );
}

#[test]
fn field_assignment_checks_mutability_and_types() {
    for (source, message) in [
        (
            "struct A { x: i64 } fn main() { let a = A { x: 1 }; a.x = 2; }",
            "cannot assign to immutable variable `a`",
        ),
        (
            "struct A { x: i64 } fn main() { let mut a = A { x: 1 }; a.x = true; }",
            "expected `i64`, found `bool`",
        ),
        (
            "struct A { x: i64 } fn main() { let mut a = A { x: 1 }; a.y = 2; }",
            "unknown field `y`",
        ),
        (
            "fn main() { let mut a = 1; a.x = 2; }",
            "type `i64` has no fields",
        ),
    ] {
        let error = rill::analyze(source).unwrap_err();
        assert!(error.message.contains(message), "{}: {}", source, error);
    }
}
