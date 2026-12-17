use crate::{
    ast::{BinaryOp, UnaryOp},
    ir::{self, ExprKind, Type},
};
use std::fmt::Write;

const RUNTIME: &str = include_str!("../runtime/runtime.c");

pub fn generate(program: &ir::Program) -> String {
    let mut out = String::from(RUNTIME);
    for (index, _) in program.structs.iter().enumerate() {
        writeln!(out, "static const RillType rill_type_record_{index} = {{ NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL }};").unwrap();
    }
    for (index, function) in program.functions.iter().enumerate() {
        let mut params = vec!["const RillType *"; function.generics.len()];
        params.extend(vec!["RillValue"; function.params.len()]);
        let params = if params.is_empty() {
            "void".to_owned()
        } else {
            params.join(", ")
        };
        writeln!(out, "static RillValue rill_fn_{index}({params});").unwrap();
    }
    for (index, function) in program.functions.iter().enumerate() {
        let mut params = function
            .generics
            .iter()
            .enumerate()
            .map(|(index, _)| format!("const RillType *d{index}"))
            .collect::<Vec<_>>();
        params.extend(function.params.iter().map(|id| format!("RillValue v{id}")));
        let params = if params.is_empty() {
            "void".to_owned()
        } else {
            params.join(", ")
        };
        writeln!(out, "\nstatic RillValue rill_fn_{index}({params}) {{").unwrap();
        let mut emitter = Emitter {
            out: &mut out,
            next_temp: 0,
            indent: 1,
            generics: &function.generics,
        };
        let result = emitter.block(&function.body);
        emitter.line(&format!("return {result};"));
        writeln!(out, "}}").unwrap();
    }
    writeln!(
        out,
        "\nint main(void) {{ if (atexit(rill_cleanup) != 0) rill_fail(\"could not register cleanup\"); (void)rill_fn_{}(); return 0; }}",
        program.main
    )
    .unwrap();
    out
}

struct Emitter<'a> {
    out: &'a mut String,
    next_temp: usize,
    indent: usize,
    generics: &'a [ir::GenericParam],
}
impl Emitter<'_> {
    fn dictionary(&self, ty: &Type) -> String {
        match ty {
            Type::I64 => "&rill_type_i64".into(),
            Type::Bool => "&rill_type_bool".into(),
            Type::Str => "&rill_type_str".into(),
            Type::Unit => "&rill_type_unit".into(),
            Type::Never => "&rill_type_unit".into(),
            Type::Struct { index, .. } => format!("&rill_type_record_{index}"),
            Type::Generic(name) => {
                let index = self
                    .generics
                    .iter()
                    .position(|param| param.name == *name)
                    .expect("checked generic parameter");
                format!("d{index}")
            }
        }
    }
    fn line(&mut self, text: &str) {
        writeln!(self.out, "{}{text}", "    ".repeat(self.indent)).unwrap();
    }
    fn temp(&mut self) -> String {
        let id = self.next_temp;
        self.next_temp += 1;
        format!("t{id}")
    }
    fn value(&mut self, code: &str) -> String {
        let name = self.temp();
        self.line(&format!("RillValue {name} = {code};"));
        name
    }
    fn block(&mut self, block: &ir::Block) -> String {
        for stmt in &block.statements {
            match stmt {
                ir::Stmt::Let { local, value } => {
                    let value = self.expr(value);
                    self.line(&format!("RillValue v{local} = {value};"));
                }
                ir::Stmt::Assign { local, value } => {
                    let value = self.expr(value);
                    self.line(&format!("v{local} = {value};"));
                }
                ir::Stmt::AssignField {
                    local,
                    fields,
                    value,
                } => {
                    let value = self.expr(value);
                    let root = self.value(&format!("rill_record_copy(v{local})"));
                    let mut current = root.clone();
                    for index in &fields[..fields.len() - 1] {
                        let child = self.value(&format!("rill_record_get({current}, {index})"));
                        let child_copy = self.value(&format!("rill_record_copy({child})"));
                        self.line(&format!(
                            "rill_record_set({current}, {index}, {child_copy});"
                        ));
                        current = child_copy;
                    }
                    let index = fields.last().expect("field assignment has a field");
                    self.line(&format!("rill_record_set({current}, {index}, {value});"));
                    self.line(&format!("v{local} = {root};"));
                }
                ir::Stmt::While { condition, body } => {
                    self.line("while (1) {");
                    self.indent += 1;
                    let condition = self.expr(condition);
                    self.line(&format!("if (!{condition}.data) break;"));
                    self.block(body);
                    self.indent -= 1;
                    self.line("}");
                }
                ir::Stmt::Return(value) => {
                    let value = match value {
                        Some(value) => self.expr(value),
                        None => self.value("rill_unit()"),
                    };
                    self.line(&format!("return {value};"));
                }
                ir::Stmt::Break => self.line("break;"),
                ir::Stmt::Continue => self.line("continue;"),
                ir::Stmt::Expr(expr) => {
                    self.expr(expr);
                }
            }
        }
        match &block.tail {
            Some(tail) => self.expr(tail),
            None => self.value("rill_unit()"),
        }
    }
    fn expr(&mut self, expr: &ir::Expr) -> String {
        match &expr.kind {
            ExprKind::Integer(n) if *n == i64::MIN => self.value("rill_int(INT64_MIN)"),
            ExprKind::Integer(n) => self.value(&format!("rill_int(INT64_C({n}))")),
            ExprKind::String(text) => {
                let escaped = text
                    .as_bytes()
                    .iter()
                    .map(|byte| format!("\\{byte:03o}"))
                    .collect::<String>();
                self.value(&format!(
                    "rill_str((const unsigned char *)\"{escaped}\", {})",
                    text.len()
                ))
            }
            ExprKind::Bool(b) => self.value(&format!("rill_bool({})", i32::from(*b))),
            ExprKind::Unit => self.value("rill_unit()"),
            ExprKind::Local(id) => self.value(&format!("v{id}")),
            ExprKind::Struct { fields, .. } => {
                let record = self.value(&format!("rill_record_new({})", fields.len()));
                for (index, field) in fields {
                    let value = self.expr(field);
                    self.line(&format!("rill_record_set({record}, {index}, {value});"));
                }
                record
            }
            ExprKind::Field { base, index } => {
                let base = self.expr(base);
                self.value(&format!("rill_record_get({base}, {index})"))
            }
            ExprKind::Call {
                function,
                type_args,
                args,
            } => {
                let mut arguments = type_args
                    .iter()
                    .map(|ty| self.dictionary(ty))
                    .collect::<Vec<_>>();
                arguments.extend(args.iter().map(|arg| self.expr(arg)).collect::<Vec<_>>());
                self.value(&format!("rill_fn_{function}({})", arguments.join(", ")))
            }
            ExprKind::Print(value) => {
                let dictionary = self.dictionary(&value.ty);
                let value = self.expr(value);
                self.value(&format!("({dictionary})->print({value})"))
            }
            ExprKind::Unary { op, value } => {
                let value = self.expr(value);
                match op {
                    UnaryOp::Neg => self.value(&format!("rill_neg({value})")),
                    UnaryOp::Not => self.value(&format!("rill_bool(!{value}.data)")),
                }
            }
            ExprKind::Binary { op, left, right } => {
                if matches!(op, BinaryOp::And | BinaryOp::Or) {
                    let left = self.expr(left);
                    let result = self.temp();
                    let initial = if *op == BinaryOp::And { 0 } else { 1 };
                    self.line(&format!("RillValue {result} = rill_bool({initial});"));
                    let prefix = if *op == BinaryOp::And { "" } else { "!" };
                    self.line(&format!("if ({prefix}{left}.data) {{"));
                    self.indent += 1;
                    let right = self.expr(right);
                    self.line(&format!("{result} = {right};"));
                    self.indent -= 1;
                    self.line("}");
                    return result;
                }
                let dictionary = self.dictionary(&left.ty);
                let left = self.expr(left);
                let right = self.expr(right);
                match op {
                    BinaryOp::Add
                    | BinaryOp::Sub
                    | BinaryOp::Mul
                    | BinaryOp::Div
                    | BinaryOp::Rem => {
                        let op = match op {
                            BinaryOp::Add => "add",
                            BinaryOp::Sub => "sub",
                            BinaryOp::Mul => "mul",
                            BinaryOp::Div => "div",
                            _ => "rem",
                        };
                        self.value(&format!("({dictionary})->{op}({left}, {right})"))
                    }
                    BinaryOp::Eq | BinaryOp::Ne => {
                        let prefix = if *op == BinaryOp::Eq { "" } else { "!" };
                        self.value(&format!(
                            "rill_bool({prefix}({dictionary})->equals({left}, {right}))"
                        ))
                    }
                    _ => {
                        let operator = match op {
                            BinaryOp::Lt => "<",
                            BinaryOp::Le => "<=",
                            BinaryOp::Gt => ">",
                            BinaryOp::Ge => ">=",
                            _ => unreachable!(),
                        };
                        self.value(&format!(
                            "rill_bool(({dictionary})->compare({left}, {right}) {operator} 0)"
                        ))
                    }
                }
            }
            ExprKind::If {
                condition,
                then_block,
                else_block,
            } => {
                let condition = self.expr(condition);
                let result = self.temp();
                self.line(&format!("RillValue {result};"));
                self.line(&format!("if ({condition}.data) {{"));
                self.indent += 1;
                let then_value = self.block(then_block);
                self.line(&format!("{result} = {then_value};"));
                self.indent -= 1;
                self.line("} else {");
                self.indent += 1;
                let else_value = self.block(else_block);
                self.line(&format!("{result} = {else_value};"));
                self.indent -= 1;
                self.line("}");
                result
            }
            ExprKind::Block(block) => {
                let result = self.temp();
                self.line(&format!("RillValue {result};"));
                self.line("{");
                self.indent += 1;
                let value = self.block(block);
                self.line(&format!("{result} = {value};"));
                self.indent -= 1;
                self.line("}");
                result
            }
        }
    }
}
