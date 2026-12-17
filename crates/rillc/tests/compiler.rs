use std::process::Command;

#[test]
fn generic_body_is_shared_and_types_are_inferred() {
    let source = r#"
        fn identity<T>(x: T) -> T { x }
        fn main() { print(identity(42)); print(identity(true)); }
    "#;
    let program = rill::analyze(source).unwrap();
    assert_eq!(program.functions.len(), 2);
    assert_eq!(program.functions[0].generics[0].name, "T");
    let c = rill::codegen::generate(&program);
    assert_eq!(
        c.matches("static RillValue rill_fn_0(const RillType *d0, RillValue v0) {")
            .count(),
        1
    );
}

#[test]
fn rejects_inconsistent_generic_arguments() {
    let source = "fn pick<T>(a: T, b: T) -> T { a } fn main() { pick(1, true); }";
    let error = rill::analyze(source).unwrap_err();
    assert!(
        error.message.contains("expected `i64`, found `bool`"),
        "{error}"
    );
}

#[test]
fn validates_branches_and_scopes() {
    let bad_branches = "fn main() { let a = if true { 1 } else { false }; }";
    assert!(rill::analyze(bad_branches)
        .unwrap_err()
        .message
        .contains("expected `i64`, found `bool`"));
    let bad_scope = "fn main() { { let x = 1; }; print(x); }";
    assert!(rill::analyze(bad_scope)
        .unwrap_err()
        .message
        .contains("unknown variable `x`"));
}

#[test]
fn examples_compile_and_run() {
    let compiler = env!("CARGO_BIN_EXE_rillc");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (example, expected) in [
        ("shared.rill", "42\ntrue\n20\n"),
        ("factorial.rill", "720\n"),
        ("generics.rill", "42\ntrue\n"),
        ("loops.rill", "30\n"),
        ("records.rill", "4\n5\n"),
    ] {
        let output = Command::new(compiler)
            .arg("run")
            .arg(root.join("examples").join(example))
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
    }
}

#[test]
fn runtime_reports_division_by_zero() {
    let compiler = env!("CARGO_BIN_EXE_rillc");
    let path = std::env::temp_dir().join(format!("rill-test-{}-zero.rill", std::process::id()));
    std::fs::write(&path, "fn main() { print(1 / 0); }").unwrap();
    let output = Command::new(compiler)
        .arg("run")
        .arg(&path)
        .output()
        .unwrap();
    std::fs::remove_file(path).unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("division by zero"));
}
