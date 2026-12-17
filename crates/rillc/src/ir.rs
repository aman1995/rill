use crate::ast::{BinaryOp, UnaryOp};
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Type {
    I64,
    Bool,
    Str,
    Unit,
    Never,
    Struct { index: usize, name: String },
    Generic(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Trait {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ord,
    Display,
}

impl fmt::Display for Trait {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GenericParam {
    pub name: String,
    pub bounds: Vec<Trait>,
}
impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::I64 => f.write_str("i64"),
            Type::Bool => f.write_str("bool"),
            Type::Str => f.write_str("str"),
            Type::Unit => f.write_str("()"),
            Type::Never => f.write_str("!"),
            Type::Struct { name, .. } => f.write_str(name),
            Type::Generic(name) => f.write_str(name),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Program {
    pub functions: Vec<Function>,
    pub structs: Vec<Struct>,
    pub main: usize,
}
#[derive(Clone, Debug)]
pub struct Struct {
    pub name: String,
    pub fields: Vec<(String, Type)>,
}
#[derive(Clone, Debug)]
pub struct Function {
    pub name: String,
    pub generics: Vec<GenericParam>,
    pub params: Vec<usize>,
    pub return_type: Type,
    pub body: Block,
}
#[derive(Clone, Debug)]
pub struct Block {
    pub statements: Vec<Stmt>,
    pub tail: Option<Box<Expr>>,
    pub ty: Type,
}
#[derive(Clone, Debug)]
pub enum Stmt {
    Let {
        local: usize,
        value: Expr,
    },
    Assign {
        local: usize,
        value: Expr,
    },
    AssignField {
        local: usize,
        fields: Vec<usize>,
        value: Expr,
    },
    While {
        condition: Expr,
        body: Block,
    },
    Return(Option<Expr>),
    Break,
    Continue,
    Expr(Expr),
}
#[derive(Clone, Debug)]
pub struct Expr {
    pub kind: ExprKind,
    pub ty: Type,
}
#[derive(Clone, Debug)]
pub enum ExprKind {
    Integer(i64),
    String(String),
    Bool(bool),
    Unit,
    Local(usize),
    Struct {
        index: usize,
        fields: Vec<(usize, Expr)>,
    },
    Field {
        base: Box<Expr>,
        index: usize,
    },
    Call {
        function: usize,
        type_args: Vec<Type>,
        args: Vec<Expr>,
    },
    Print(Box<Expr>),
    Unary {
        op: UnaryOp,
        value: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    If {
        condition: Box<Expr>,
        then_block: Block,
        else_block: Block,
    },
    Block(Block),
}
