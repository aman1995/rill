use crate::ast::*;
use crate::diagnostic::{Diagnostic, Span};
use crate::lexer::{Kind, Token};
use std::mem::discriminant;

pub fn parse(tokens: Vec<Token>) -> Result<Program, Diagnostic> {
    if tokens.last().map(|token| &token.kind) != Some(&Kind::Eof)
        || tokens[..tokens.len().saturating_sub(1)]
            .iter()
            .any(|token| token.kind == Kind::Eof)
    {
        return Err(Diagnostic::new(Span::default(), "invalid token stream"));
    }
    Parser {
        tokens,
        pos: 0,
        allow_struct_literals: true,
    }
    .program()
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    allow_struct_literals: bool,
}
impl Parser {
    fn current(&self) -> &Token {
        &self.tokens[self.pos]
    }
    fn at(&self, kind: &Kind) -> bool {
        discriminant(&self.current().kind) == discriminant(kind)
    }
    fn bump(&mut self) -> Token {
        let token = self.current().clone();
        if !self.at(&Kind::Eof) {
            self.pos += 1;
        }
        token
    }
    fn eat(&mut self, kind: Kind) -> bool {
        if self.at(&kind) {
            self.bump();
            true
        } else {
            false
        }
    }
    fn expect(&mut self, kind: Kind, expected: &str) -> Result<Token, Diagnostic> {
        if self.at(&kind) {
            Ok(self.bump())
        } else {
            Err(Diagnostic::new(
                self.current().span,
                format!("expected {expected}"),
            ))
        }
    }
    fn ident(&mut self) -> Result<(String, Span), Diagnostic> {
        let token = self.expect(Kind::Ident(String::new()), "an identifier")?;
        match token.kind {
            Kind::Ident(name) => Ok((name, token.span)),
            _ => unreachable!(),
        }
    }
    fn program(&mut self) -> Result<Program, Diagnostic> {
        let mut functions = Vec::new();
        let mut structs = Vec::new();
        while !self.at(&Kind::Eof) {
            if self.at(&Kind::Struct) {
                structs.push(self.struct_def()?);
            } else {
                functions.push(self.function()?);
            }
        }
        Ok(Program { functions, structs })
    }
    fn struct_def(&mut self) -> Result<Struct, Diagnostic> {
        let start = self.expect(Kind::Struct, "`struct`")?.span.start;
        let (name, _) = self.ident()?;
        self.expect(Kind::LBrace, "`{`")?;
        let mut fields = Vec::new();
        while !self.at(&Kind::RBrace) {
            let (name, span) = self.ident()?;
            self.expect(Kind::Colon, "`:`")?;
            fields.push(StructField {
                name,
                span,
                ty: self.ty()?,
            });
            if !self.eat(Kind::Comma) {
                break;
            }
        }
        let end = self.expect(Kind::RBrace, "`}`")?.span.end;
        Ok(Struct {
            name,
            fields,
            span: Span::new(start, end),
        })
    }
    fn condition(&mut self) -> Result<Expr, Diagnostic> {
        let saved = self.allow_struct_literals;
        self.allow_struct_literals = false;
        let result = self.expr(0);
        self.allow_struct_literals = saved;
        result
    }
    fn nested_expr(&mut self) -> Result<Expr, Diagnostic> {
        let saved = self.allow_struct_literals;
        self.allow_struct_literals = true;
        let result = self.expr(0);
        self.allow_struct_literals = saved;
        result
    }
    fn if_expr(&mut self, start: usize) -> Result<Expr, Diagnostic> {
        let condition = self.condition()?;
        let then_block = self.block()?;
        let else_block = if self.eat(Kind::Else) {
            if self.at(&Kind::If) {
                let nested_start = self.bump().span.start;
                let nested = self.if_expr(nested_start)?;
                Block {
                    span: nested.span,
                    statements: Vec::new(),
                    tail: Some(Box::new(nested)),
                }
            } else {
                self.block()?
            }
        } else {
            Block {
                span: then_block.span,
                statements: Vec::new(),
                tail: None,
            }
        };
        let span = Span::new(start, else_block.span.end);
        Ok(Expr {
            kind: ExprKind::If {
                condition: Box::new(condition),
                then_block,
                else_block,
            },
            span,
        })
    }
    fn is_assignment(&self) -> bool {
        if !matches!(self.current().kind, Kind::Ident(_)) {
            return false;
        }
        let mut index = self.pos + 1;
        while self.tokens.get(index).is_some_and(|t| t.kind == Kind::Dot)
            && self
                .tokens
                .get(index + 1)
                .is_some_and(|t| matches!(t.kind, Kind::Ident(_)))
        {
            index += 2;
        }
        self.tokens.get(index).is_some_and(|t| t.kind == Kind::Eq)
    }
    fn function(&mut self) -> Result<Function, Diagnostic> {
        let start = self.expect(Kind::Fn, "`fn`")?.span.start;
        let (name, _) = self.ident()?;
        let mut generics = Vec::new();
        if self.eat(Kind::Lt) {
            loop {
                let (name, span) = self.ident()?;
                let mut bounds = Vec::new();
                if self.eat(Kind::Colon) {
                    loop {
                        let (name, span) = self.ident()?;
                        bounds.push(TypeName { name, span });
                        if !self.eat(Kind::Plus) {
                            break;
                        }
                    }
                }
                generics.push(GenericParam { name, span, bounds });
                if !self.eat(Kind::Comma) {
                    break;
                }
                if self.at(&Kind::Gt) {
                    break;
                }
            }
            self.expect(Kind::Gt, "`>`")?;
        }
        self.expect(Kind::LParen, "`(`")?;
        let mut params = Vec::new();
        while !self.at(&Kind::RParen) {
            let mutable = self.eat(Kind::Mut);
            let (name, span) = self.ident()?;
            self.expect(Kind::Colon, "`:`")?;
            params.push(Param {
                name,
                mutable,
                ty: self.ty()?,
                span,
            });
            if !self.eat(Kind::Comma) {
                break;
            }
        }
        self.expect(Kind::RParen, "`)`")?;
        let return_type = if self.eat(Kind::Arrow) {
            self.ty()?
        } else {
            TypeName {
                name: "()".into(),
                span: self.current().span,
            }
        };
        let body = self.block()?;
        let span = Span::new(start, body.span.end);
        Ok(Function {
            name,
            generics,
            params,
            return_type,
            body,
            span,
        })
    }
    fn ty(&mut self) -> Result<TypeName, Diagnostic> {
        if self.at(&Kind::Amp) {
            let start = self.bump().span.start;
            let (name, span) = self.ident()?;
            if name != "str" {
                return Err(Diagnostic::new(span, "only `&str` is supported"));
            }
            Ok(TypeName {
                name,
                span: Span::new(start, span.end),
            })
        } else if self.at(&Kind::LParen) {
            let start = self.bump().span.start;
            let end = self.expect(Kind::RParen, "`)`")?.span.end;
            Ok(TypeName {
                name: "()".into(),
                span: Span::new(start, end),
            })
        } else {
            let (name, span) = self.ident()?;
            Ok(TypeName { name, span })
        }
    }
    fn block(&mut self) -> Result<Block, Diagnostic> {
        let start = self.expect(Kind::LBrace, "`{`")?.span.start;
        let mut statements = Vec::new();
        let mut tail = None;
        while !self.at(&Kind::RBrace) && !self.at(&Kind::Eof) {
            if self.eat(Kind::Let) {
                let mutable = self.eat(Kind::Mut);
                let (name, span) = self.ident()?;
                let annotation = if self.eat(Kind::Colon) {
                    Some(self.ty()?)
                } else {
                    None
                };
                self.expect(Kind::Eq, "`=`")?;
                let value = self.expr(0)?;
                self.expect(Kind::Semi, "`;`")?;
                statements.push(Stmt::Let {
                    name,
                    mutable,
                    annotation,
                    value,
                    span,
                });
            } else if self.eat(Kind::While) {
                let span = self.tokens[self.pos - 1].span;
                let condition = self.condition()?;
                let body = self.block()?;
                self.eat(Kind::Semi);
                statements.push(Stmt::While {
                    condition,
                    body,
                    span,
                });
            } else if self.eat(Kind::Return) {
                let span = self.tokens[self.pos - 1].span;
                let value = if self.at(&Kind::Semi) {
                    None
                } else {
                    Some(self.expr(0)?)
                };
                self.expect(Kind::Semi, "`;`")?;
                statements.push(Stmt::Return { value, span });
            } else if self.eat(Kind::Break) {
                let span = self.tokens[self.pos - 1].span;
                self.expect(Kind::Semi, "`;`")?;
                statements.push(Stmt::Break(span));
            } else if self.eat(Kind::Continue) {
                let span = self.tokens[self.pos - 1].span;
                self.expect(Kind::Semi, "`;`")?;
                statements.push(Stmt::Continue(span));
            } else if self.is_assignment() {
                let (name, span) = self.ident()?;
                let mut fields = Vec::new();
                while self.eat(Kind::Dot) {
                    fields.push(self.ident()?);
                }
                self.expect(Kind::Eq, "`=`")?;
                let value = self.expr(0)?;
                self.expect(Kind::Semi, "`;`")?;
                if fields.is_empty() {
                    statements.push(Stmt::Assign { name, value, span });
                } else {
                    statements.push(Stmt::AssignField {
                        name,
                        fields,
                        value,
                        span,
                    });
                }
            } else {
                let expr = self.expr(0)?;
                if self.eat(Kind::Semi)
                    || (!self.at(&Kind::RBrace)
                        && matches!(expr.kind, ExprKind::If { .. } | ExprKind::Block(_)))
                {
                    statements.push(Stmt::Expr(expr));
                } else {
                    tail = Some(Box::new(expr));
                    break;
                }
            }
        }
        let end = self.expect(Kind::RBrace, "`}`")?.span.end;
        Ok(Block {
            statements,
            tail,
            span: Span::new(start, end),
        })
    }
    fn expr(&mut self, min_bp: u8) -> Result<Expr, Diagnostic> {
        let token = self.bump();
        let mut left = match token.kind {
            Kind::Integer(text) => Expr {
                kind: ExprKind::Integer(i64::try_from(parse_integer(&text, token.span)?).map_err(
                    |_| Diagnostic::new(token.span, "integer literal is out of range for `i64`"),
                )?),
                span: token.span,
            },
            Kind::String(text) => Expr {
                kind: ExprKind::String(text),
                span: token.span,
            },
            Kind::True | Kind::False => Expr {
                kind: ExprKind::Bool(matches!(token.kind, Kind::True)),
                span: token.span,
            },
            Kind::Ident(name) => {
                if self.eat(Kind::LParen) {
                    let mut args = Vec::new();
                    while !self.at(&Kind::RParen) {
                        args.push(self.nested_expr()?);
                        if !self.eat(Kind::Comma) {
                            break;
                        }
                    }
                    let end = self.expect(Kind::RParen, "`)`")?.span.end;
                    Expr {
                        kind: ExprKind::Call { name, args },
                        span: Span::new(token.span.start, end),
                    }
                } else if self.allow_struct_literals && self.eat(Kind::LBrace) {
                    let mut fields = Vec::new();
                    while !self.at(&Kind::RBrace) {
                        let (field, span) = self.ident()?;
                        self.expect(Kind::Colon, "`:`")?;
                        fields.push((field, self.nested_expr()?, span));
                        if !self.eat(Kind::Comma) {
                            break;
                        }
                    }
                    let end = self.expect(Kind::RBrace, "`}`")?.span.end;
                    Expr {
                        kind: ExprKind::Struct { name, fields },
                        span: Span::new(token.span.start, end),
                    }
                } else {
                    Expr {
                        kind: ExprKind::Name(name),
                        span: token.span,
                    }
                }
            }
            Kind::Minus | Kind::Bang => {
                let op = if matches!(token.kind, Kind::Minus) {
                    UnaryOp::Neg
                } else {
                    UnaryOp::Not
                };
                let minimum = if op == UnaryOp::Neg {
                    if let Kind::Integer(text) = &self.current().kind {
                        parse_integer(text, self.current().span)? == (i64::MAX as u64) + 1
                    } else {
                        false
                    }
                } else {
                    false
                };
                if minimum {
                    let end = self.bump().span.end;
                    Expr {
                        kind: ExprKind::Integer(i64::MIN),
                        span: Span::new(token.span.start, end),
                    }
                } else {
                    let value = self.expr(13)?;
                    let span = Span::new(token.span.start, value.span.end);
                    Expr {
                        kind: ExprKind::Unary {
                            op,
                            value: Box::new(value),
                        },
                        span,
                    }
                }
            }
            Kind::LParen => {
                if self.at(&Kind::RParen) {
                    let end = self.bump().span.end;
                    Expr {
                        kind: ExprKind::Unit,
                        span: Span::new(token.span.start, end),
                    }
                } else {
                    let value = self.nested_expr()?;
                    self.expect(Kind::RParen, "`)`")?;
                    value
                }
            }
            Kind::LBrace => {
                self.pos -= 1;
                let block = self.block()?;
                Expr {
                    span: block.span,
                    kind: ExprKind::Block(block),
                }
            }
            Kind::If => self.if_expr(token.span.start)?,
            _ => return Err(Diagnostic::new(token.span, "expected an expression")),
        };
        while self.eat(Kind::Dot) {
            let (name, span) = self.ident()?;
            let full_span = Span::new(left.span.start, span.end);
            left = Expr {
                kind: ExprKind::Field {
                    base: Box::new(left),
                    name,
                },
                span: full_span,
            };
        }
        loop {
            let (op, lbp, rbp) = match self.current().kind {
                Kind::OrOr => (BinaryOp::Or, 1, 2),
                Kind::AndAnd => (BinaryOp::And, 3, 4),
                Kind::EqEq => (BinaryOp::Eq, 5, 6),
                Kind::BangEq => (BinaryOp::Ne, 5, 6),
                Kind::Lt => (BinaryOp::Lt, 7, 8),
                Kind::LtEq => (BinaryOp::Le, 7, 8),
                Kind::Gt => (BinaryOp::Gt, 7, 8),
                Kind::GtEq => (BinaryOp::Ge, 7, 8),
                Kind::Plus => (BinaryOp::Add, 9, 10),
                Kind::Minus => (BinaryOp::Sub, 9, 10),
                Kind::Star => (BinaryOp::Mul, 11, 12),
                Kind::Slash => (BinaryOp::Div, 11, 12),
                Kind::Percent => (BinaryOp::Rem, 11, 12),
                _ => break,
            };
            if lbp < min_bp {
                break;
            }
            self.bump();
            let right = self.expr(rbp)?;
            let span = Span::new(left.span.start, right.span.end);
            left = Expr {
                kind: ExprKind::Binary {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                span,
            };
        }
        Ok(left)
    }
}

fn parse_integer(text: &str, span: Span) -> Result<u64, Diagnostic> {
    let (radix, digits) = if let Some(digits) = text.strip_prefix("0x") {
        (16, digits)
    } else if let Some(digits) = text.strip_prefix("0o") {
        (8, digits)
    } else if let Some(digits) = text.strip_prefix("0b") {
        (2, digits)
    } else {
        (10, text)
    };
    let digits = digits.replace('_', "");
    u64::from_str_radix(&digits, radix)
        .map_err(|_| Diagnostic::new(span, "invalid or out-of-range integer literal"))
}
