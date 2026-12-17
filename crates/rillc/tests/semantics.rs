mod common;

use std::{fs, process::Command};

#[test]
fn arithmetic_and_control_flow_match_expected_language_semantics() {
    let program = r#"
        fn calculate(mut n: i64) -> i64 {
            let mut total = 0;
            while n > 0 {
                if n % 3 == 0 { total = total + n * 2; }
                else if n % 2 == 0 { total = total + n; }
                n = n - 1;
            }
            if total > 10 { total - 1 } else { total + 1 }
        }
        fn main() { emit(calculate(12)); emit(calculate(3)); }
    "#;
    let rust = format!("fn emit(x: i64) {{ println!(\"{{x}}\"); }}\n{program}");
    let rill = format!("fn emit(x: i64) {{ print(x); }}\n{program}");
    let dir = common::TestDirectory::new();
    let source = dir.path().join("reference.rs");
    let binary = dir.path().join("reference");
    fs::write(&source, rust).unwrap();
    let compile = Command::new("rustc")
        .arg(&source)
        .arg("-o")
        .arg(&binary)
        .output()
        .unwrap();
    assert!(
        compile.status.success(),
        "{}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let expected = Command::new(binary).output().unwrap();
    assert!(expected.status.success());
    common::assert_output(&rill, &expected.stdout);
}
