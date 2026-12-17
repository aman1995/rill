pub mod ast;
pub mod check;
pub mod codegen;
pub mod diagnostic;
pub mod ir;
pub mod lexer;
pub mod native;
pub mod parser;

use diagnostic::Diagnostic;

pub fn analyze(source: &str) -> Result<ir::Program, Diagnostic> {
    let tokens = lexer::lex(source)?;
    let program = parser::parse(tokens)?;
    check::check(&program)
}

pub fn compile_to_c(source: &str) -> Result<String, Diagnostic> {
    analyze(source).map(|program| codegen::generate(&program))
}
