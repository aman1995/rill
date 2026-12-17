mod common;

#[test]
fn literals_and_nested_comments_are_understood() {
    common::assert_output(
        r#"
        /* outer /* nested */ comment */
        fn echo(s: &str) -> &str { s }
        fn main() {
            print(0xff + 0b10 + 0o7 + 1_000);
            print(-9223372036854775808 + 1);
            print(echo("hello"));
        }
    "#,
        b"1264\n-9223372036854775807\nhello\n",
    );
}

#[test]
fn invalid_literals_and_comments_produce_errors() {
    for (source, message) in [
        (
            "fn main() { print(0x); }",
            "invalid or out-of-range integer literal",
        ),
        (
            "fn main() { print(0b2); }",
            "invalid or out-of-range integer literal",
        ),
        (
            "fn main() { print(9223372036854775808); }",
            "out of range for `i64`",
        ),
        (
            "fn main() { print(\"bad\\q\"); }",
            "unknown escape sequence",
        ),
        ("fn main() { print(\"\\xFF\"); }", "invalid ASCII escape"),
        (
            "fn main() { print(\"\\u{d800}\"); }",
            "invalid Unicode escape",
        ),
        ("fn main() { print(\"\\u{}\"); }", "invalid Unicode escape"),
        ("fn main() { /* never closed", "unterminated block comment"),
    ] {
        let error = rill::analyze(source).unwrap_err();
        assert!(error.message.contains(message), "{source}: {error}");
    }
}

#[test]
fn string_escape_sequences_encode_unicode() {
    common::assert_output(
        r#"fn main() { print("\x41 \u{1f600} \u{0_3bb}"); }"#,
        "A 😀 λ\n".as_bytes(),
    );
}

#[test]
fn diagnostics_include_line_and_column() {
    let source = "fn main() {\n    print(missing);\n}";
    let diagnostic = rill::analyze(source)
        .unwrap_err()
        .render("example.rill", source);
    assert!(
        diagnostic.contains("example.rill:2:11: error: unknown variable `missing`"),
        "{diagnostic}"
    );
    assert!(diagnostic.contains("print(missing);"));
}

#[test]
fn arithmetic_failures_are_reported() {
    for source in [
        "fn main() { print(9223372036854775807 + 1); }",
        "fn main() { print(-9223372036854775808 / -1); }",
        "fn main() { print(-9223372036854775808 % -1); }",
    ] {
        let output = common::run(source);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("integer overflow"));
    }
}

#[test]
fn parser_rejects_incomplete_token_streams() {
    use rill::{
        diagnostic::Span,
        lexer::{Kind, Token},
    };
    assert!(rill::parser::parse(vec![]).is_err());
    assert!(rill::parser::parse(vec![Token {
        kind: Kind::Fn,
        span: Span::default()
    }])
    .is_err());
    assert!(rill::parser::parse(vec![
        Token {
            kind: Kind::Eof,
            span: Span::default()
        },
        Token {
            kind: Kind::Eof,
            span: Span::default()
        },
    ])
    .is_err());
}
