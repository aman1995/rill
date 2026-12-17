use crate::diagnostic::{Diagnostic, Span};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Ident(String),
    Integer(String),
    String(String),
    Fn,
    Struct,
    Let,
    Mut,
    While,
    Return,
    Break,
    Continue,
    If,
    Else,
    True,
    False,
    LParen,
    RParen,
    LBrace,
    RBrace,
    Comma,
    Colon,
    Dot,
    Semi,
    Arrow,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    AndAnd,
    Amp,
    OrOr,
    Bang,
    Eq,
    EqEq,
    BangEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    Eof,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: Kind,
    pub span: Span,
}

pub fn lex(source: &str) -> Result<Vec<Token>, Diagnostic> {
    let bytes = source.as_bytes();
    let mut pos = 0;
    let mut tokens = Vec::new();
    while pos < bytes.len() {
        let start = pos;
        let ch = bytes[pos];
        if ch.is_ascii_whitespace() {
            pos += 1;
            continue;
        }
        if ch == b'/' && bytes.get(pos + 1) == Some(&b'/') {
            pos += 2;
            while pos < bytes.len() && bytes[pos] != b'\n' {
                pos += 1;
            }
            continue;
        }
        if ch == b'/' && bytes.get(pos + 1) == Some(&b'*') {
            pos += 2;
            let mut depth = 1usize;
            while pos < bytes.len() && depth != 0 {
                if bytes.get(pos..pos + 2) == Some(b"/*") {
                    depth += 1;
                    pos += 2;
                } else if bytes.get(pos..pos + 2) == Some(b"*/") {
                    depth -= 1;
                    pos += 2;
                } else {
                    pos += 1;
                }
            }
            if depth != 0 {
                return Err(Diagnostic::new(
                    Span::new(start, pos),
                    "unterminated block comment",
                ));
            }
            continue;
        }
        let kind = if ch == b'"' {
            pos += 1;
            let mut value = String::new();
            loop {
                if pos == bytes.len() {
                    return Err(Diagnostic::new(
                        Span::new(start, pos),
                        "unterminated string literal",
                    ));
                }
                let current = source[pos..].chars().next().expect("character boundary");
                pos += current.len_utf8();
                match current {
                    '"' => break,
                    '\n' | '\r' => {
                        return Err(Diagnostic::new(
                            Span::new(start, pos),
                            "unterminated string literal",
                        ))
                    }
                    '\\' => {
                        let escape_start = pos - 1;
                        if pos == bytes.len() {
                            return Err(Diagnostic::new(
                                Span::new(start, pos),
                                "unterminated string literal",
                            ));
                        }
                        let escaped = source[pos..].chars().next().expect("character boundary");
                        pos += escaped.len_utf8();
                        value.push(match escaped {
                            'n' => '\n',
                            'r' => '\r',
                            't' => '\t',
                            '0' => '\0',
                            '\\' => '\\',
                            '"' => '"',
                            'x' => {
                                let first =
                                    bytes.get(pos).and_then(|byte| (*byte as char).to_digit(16));
                                let second = bytes
                                    .get(pos + 1)
                                    .and_then(|byte| (*byte as char).to_digit(16));
                                match (first, second) {
                                    (Some(first), Some(second)) if first * 16 + second <= 0x7f => {
                                        pos += 2;
                                        char::from_u32(first * 16 + second)
                                            .expect("ASCII character")
                                    }
                                    _ => {
                                        return Err(Diagnostic::new(
                                            Span::new(escape_start, pos),
                                            "invalid ASCII escape",
                                        ))
                                    }
                                }
                            }
                            'u' => unicode_escape(bytes, &mut pos, escape_start)?,
                            _ => {
                                return Err(Diagnostic::new(
                                    Span::new(escape_start, pos),
                                    "unknown escape sequence",
                                ))
                            }
                        });
                    }
                    other => value.push(other),
                }
            }
            Kind::String(value)
        } else if ch.is_ascii_alphabetic() || ch == b'_' {
            pos += 1;
            while pos < bytes.len() && (bytes[pos].is_ascii_alphanumeric() || bytes[pos] == b'_') {
                pos += 1;
            }
            match &source[start..pos] {
                "fn" => Kind::Fn,
                "struct" => Kind::Struct,
                "let" => Kind::Let,
                "mut" => Kind::Mut,
                "while" => Kind::While,
                "return" => Kind::Return,
                "break" => Kind::Break,
                "continue" => Kind::Continue,
                "if" => Kind::If,
                "else" => Kind::Else,
                "true" => Kind::True,
                "false" => Kind::False,
                name => Kind::Ident(name.to_owned()),
            }
        } else if ch.is_ascii_digit() {
            pos += 1;
            while pos < bytes.len() && (bytes[pos].is_ascii_alphanumeric() || bytes[pos] == b'_') {
                pos += 1;
            }
            Kind::Integer(source[start..pos].to_owned())
        } else {
            pos += 1;
            match ch {
                b'(' => Kind::LParen,
                b')' => Kind::RParen,
                b'{' => Kind::LBrace,
                b'}' => Kind::RBrace,
                b',' => Kind::Comma,
                b':' => Kind::Colon,
                b'.' => Kind::Dot,
                b';' => Kind::Semi,
                b'+' => Kind::Plus,
                b'*' => Kind::Star,
                b'/' => Kind::Slash,
                b'%' => Kind::Percent,
                b'&' if bytes.get(pos) == Some(&b'&') => {
                    pos += 1;
                    Kind::AndAnd
                }
                b'&' => Kind::Amp,
                b'|' if bytes.get(pos) == Some(&b'|') => {
                    pos += 1;
                    Kind::OrOr
                }
                b'-' if bytes.get(pos) == Some(&b'>') => {
                    pos += 1;
                    Kind::Arrow
                }
                b'-' => Kind::Minus,
                b'=' if bytes.get(pos) == Some(&b'=') => {
                    pos += 1;
                    Kind::EqEq
                }
                b'=' => Kind::Eq,
                b'!' if bytes.get(pos) == Some(&b'=') => {
                    pos += 1;
                    Kind::BangEq
                }
                b'!' => Kind::Bang,
                b'<' if bytes.get(pos) == Some(&b'=') => {
                    pos += 1;
                    Kind::LtEq
                }
                b'<' => Kind::Lt,
                b'>' if bytes.get(pos) == Some(&b'=') => {
                    pos += 1;
                    Kind::GtEq
                }
                b'>' => Kind::Gt,
                _ => {
                    return Err(Diagnostic::new(
                        Span::new(start, pos),
                        "unexpected character",
                    ))
                }
            }
        };
        tokens.push(Token {
            kind,
            span: Span::new(start, pos),
        });
    }
    tokens.push(Token {
        kind: Kind::Eof,
        span: Span::new(pos, pos),
    });
    Ok(tokens)
}

fn unicode_escape(bytes: &[u8], pos: &mut usize, start: usize) -> Result<char, Diagnostic> {
    let invalid = || Diagnostic::new(Span::new(start, start + 2), "invalid Unicode escape");
    if bytes.get(*pos) != Some(&b'{') {
        return Err(invalid());
    }
    *pos += 1;
    let mut value = 0u32;
    let mut digits = 0;
    loop {
        match bytes.get(*pos).copied() {
            Some(b'}') if digits > 0 => {
                *pos += 1;
                return char::from_u32(value).ok_or_else(invalid);
            }
            Some(b'_') => *pos += 1,
            Some(byte) if byte.is_ascii_hexdigit() && digits < 6 => {
                value = value * 16 + (byte as char).to_digit(16).expect("hex digit");
                digits += 1;
                *pos += 1;
            }
            _ => return Err(invalid()),
        }
    }
}
