mod common;

#[test]
fn while_rechecks_condition_and_updates_locals() {
    common::assert_output(
        r#"
        fn main() {
            let mut n = 1;
            let mut result = 1;
            while n <= 6 {
                result = result * n;
                n = n + 1;
            }
            print(result);
            print(n % 4);
        }
    "#,
        b"720\n3\n",
    );
}

#[test]
fn logical_operators_short_circuit_and_evaluate_left_to_right() {
    common::assert_output(
        r#"
        fn main() {
            let mut n = 0;
            let ignored = false && { n = 1; true };
            let ignored2 = true || { n = 2; false };
            print(n);
            let x = n + { n = 4; 10 };
            print(x);
            print(n);
            print(true || false && false);
        }
    "#,
        b"0\n10\n4\ntrue\n",
    );
}

#[test]
fn conditionals_and_shadowing_use_lexical_scopes() {
    common::assert_output(
        r#"
        fn main() {
            let mut x = 1;
            if false { x = 2; } else if true { x = 3; } else { x = 4; }
            { let x = 9; print(x); }
            if x == 3 { print(x); }
        }
    "#,
        b"9\n3\n",
    );
}

#[test]
fn invalid_assignments_and_loop_conditions_fail() {
    for (source, message) in [
        (
            "fn main() { let x = 1; x = 2; }",
            "cannot assign to immutable variable `x`",
        ),
        (
            "fn main() { let mut x = 1; x = true; }",
            "expected `i64`, found `bool`",
        ),
        ("fn main() { while 1 {} }", "expected `bool`, found `i64`"),
        (
            "fn main() { while true { 1 } }",
            "expected `()`, found `i64`",
        ),
        (
            "fn main() { let x = true && 1; }",
            "expected `bool`, found `i64`",
        ),
    ] {
        let error = rill::analyze(source).unwrap_err();
        assert!(error.message.contains(message), "{}: {}", source, error);
    }
}

#[test]
fn early_return_and_loop_exits_work() {
    common::assert_output(
        r#"
        fn find(mut n: i64) -> i64 {
            while n > 0 {
                n = n - 1;
                if n == 5 { continue; }
                if n == 3 { break; }
                if n == 7 { return n; }
            }
            99
        }
        fn either(flag: bool) -> i64 {
            if flag { return 10; } else { return 20; }
        }
        fn main() {
            print(find(9));
            print(find(6));
            print(either(false));
        }
    "#,
        b"7\n99\n20\n",
    );
}

#[test]
fn loop_exits_and_return_types_are_checked() {
    for (source, message) in [
        ("fn main() { break; }", "`break` outside a loop"),
        ("fn main() { continue; }", "`continue` outside a loop"),
        (
            "fn f() -> i64 { return true; } fn main() {}",
            "expected `i64`, found `bool`",
        ),
        (
            "fn f() -> i64 { return; } fn main() {}",
            "expected `i64`, found `()`",
        ),
    ] {
        let error = rill::analyze(source).unwrap_err();
        assert!(error.message.contains(message), "{}: {}", source, error);
    }
}

#[test]
fn diverging_expressions_propagate_through_calls_and_operators() {
    common::assert_output(
        r#"
        fn consume(x: i64) { print(x); }
        fn from_print() -> i64 { print({ return 7; }); }
        fn from_call() -> i64 { consume({ return 9; }); }
        fn from_binary() -> i64 { print(1 + { return 11; }); }
        fn short_circuit() -> i64 {
            let result = false && { return 13; };
            if result { 1 } else { 15 }
        }
        fn main() {
            print(from_print());
            print(from_call());
            print(from_binary());
            print(short_circuit());
        }
    "#,
        b"7\n9\n11\n15\n",
    );
}

#[test]
fn operators_after_else_if_apply_to_the_whole_expression() {
    common::assert_output(
        r#"
        fn main() {
            print(if true { 1 } else if false { 2 } else { 3 } + 4);
            print(if false { 1 } else if true { 2 } else { 3 } + 4);
        }
    "#,
        b"5\n6\n",
    );
}
