#[test]
fn malformed_programs_do_not_panic() {
    let fragments = [
        "fn ",
        "struct ",
        "main",
        "T",
        "let ",
        "mut ",
        "if ",
        "else ",
        "while ",
        "return ",
        "break;",
        "continue;",
        "(",
        ")",
        "{",
        "}",
        "[",
        "]",
        ":",
        ";",
        ",",
        ".",
        "=",
        "==",
        "+",
        "-",
        "*",
        "/",
        "%",
        "&&",
        "||",
        "<",
        ">",
        "true",
        "false",
        "1",
        "0xff",
        "\"text\"",
        "/*",
        "*/",
        "\n",
    ];
    let mut state = 0x8a5c_03d1u32;
    for _ in 0..3000 {
        let mut source = String::new();
        for _ in 0..30 {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            source.push_str(fragments[(state as usize) % fragments.len()]);
        }
        let result = std::panic::catch_unwind(|| rill::analyze(&source));
        assert!(result.is_ok(), "compiler panicked on {source:?}");
    }
}

#[test]
fn nested_comments_and_expressions_are_balanced() {
    let mut source = String::from("/*");
    source.push_str(&"/*".repeat(40));
    source.push_str(&"*/".repeat(41));
    source.push_str("fn main() { print(");
    source.push_str(&"(".repeat(40));
    source.push('1');
    source.push_str(&")".repeat(40));
    source.push_str("); }");
    assert!(rill::analyze(&source).is_ok());
}
