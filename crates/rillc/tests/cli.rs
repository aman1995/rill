mod common;

use std::{fs, process::Command};

fn compiler() -> Command {
    Command::new(env!("CARGO_BIN_EXE_rillc"))
}

#[test]
fn builds_an_executable_and_emits_c() {
    let dir = common::TestDirectory::new();
    let source = dir.path().join("program.rill");
    let binary = dir.path().join("program");
    fs::write(&source, "fn main() { print(42); }").unwrap();
    let output = compiler()
        .arg("build")
        .arg(&source)
        .arg("-o")
        .arg(&binary)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let output = Command::new(&binary).output().unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"42\n");
    assert!(fs::read_dir(dir.path()).unwrap().all(|entry| {
        !entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".rillc-")
    }));
    let output = compiler().arg("emit-c").arg(&source).output().unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8(output.stdout)
        .unwrap()
        .contains("int main(void)"));
    common::assert_output("fn main() { print(1); }", b"1\n");
}

#[test]
fn errors_are_reported_and_source_is_not_overwritten() {
    let dir = common::TestDirectory::new();
    let source = dir.path().join("program.rill");
    let original = "fn main() {}";
    fs::write(&source, original).unwrap();
    let output = compiler()
        .arg("build")
        .arg(&source)
        .arg("-o")
        .arg(&source)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("output path must differ"));
    assert_eq!(fs::read_to_string(&source).unwrap(), original);
    fs::write(&source, "fn main() { print(missing); }").unwrap();
    let output = compiler().arg("check").arg(&source).output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown variable `missing`"));
    let output = compiler().arg("unknown").output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown command"));
}

#[test]
fn missing_c_compiler_is_an_error() {
    let dir = common::TestDirectory::new();
    let source = dir.path().join("program.rill");
    fs::write(&source, "fn main() {}").unwrap();
    let output = compiler()
        .arg("run")
        .arg(source)
        .env("CC", dir.path().join("missing-cc"))
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("could not start C compiler"));
}

#[cfg(unix)]
#[test]
fn refuses_to_overwrite_a_hard_link_to_the_source() {
    let dir = common::TestDirectory::new();
    let source = dir.path().join("source.rill");
    let hard_link = dir.path().join("output");
    fs::write(&source, "fn main() {}\n").unwrap();
    fs::hard_link(&source, &hard_link).unwrap();
    let output = compiler()
        .arg("build")
        .arg(&source)
        .arg("-o")
        .arg(hard_link)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("output path must differ"));
    assert_eq!(fs::read_to_string(source).unwrap(), "fn main() {}\n");
}

#[cfg(unix)]
#[test]
fn failed_native_build_keeps_the_previous_output() {
    use std::os::unix::fs::PermissionsExt;
    let dir = common::TestDirectory::new();
    let source = dir.path().join("program.rill");
    let binary = dir.path().join("program");
    let cc = dir.path().join("broken-cc");
    fs::write(&source, "fn main() {}\n").unwrap();
    fs::write(&binary, "previous output").unwrap();
    fs::write(
        &cc,
        "#!/bin/sh\nwhile [ \"$#\" -gt 0 ]; do\n  if [ \"$1\" = \"-o\" ]; then shift; printf broken > \"$1\"; fi\n  shift\ndone\nexit 1\n",
    )
    .unwrap();
    fs::set_permissions(&cc, fs::Permissions::from_mode(0o755)).unwrap();
    let output = compiler()
        .arg("build")
        .arg(&source)
        .arg("-o")
        .arg(&binary)
        .env("CC", cc)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert_eq!(fs::read_to_string(binary).unwrap(), "previous output");
    assert!(fs::read_dir(dir.path()).unwrap().all(|entry| {
        !entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".rillc-")
    }));
}
