use crate::{
    ast,
    diagnostic::{Diagnostic, Span},
    ir,
};
use ir::{GenericParam, Trait, Type};
use std::collections::{HashMap, HashSet};

#[derive(Clone)]
struct Signature {
    index: usize,
    generics: Vec<GenericParam>,
    params: Vec<Type>,
    result: Type,
}

pub fn check(program: &ast::Program) -> Result<ir::Program, Diagnostic> {
    let mut struct_names = HashMap::new();
    for (index, item) in program.structs.iter().enumerate() {
        if matches!(item.name.as_str(), "i64" | "bool" | "str") {
            return Err(Diagnostic::new(
                item.span,
                format!("`{}` is a built-in type", item.name),
            ));
        }
        if struct_names.insert(item.name.clone(), index).is_some() {
            return Err(Diagnostic::new(
                item.span,
                format!("type `{}` is already defined", item.name),
            ));
        }
    }
    let mut structs = Vec::new();
    for item in &program.structs {
        let mut fields = Vec::new();
        let mut names = HashSet::new();
        for field in &item.fields {
            if !names.insert(&field.name) {
                return Err(Diagnostic::new(
                    field.span,
                    format!("duplicate field `{}`", field.name),
                ));
            }
            fields.push((
                field.name.clone(),
                resolve_type(&field.ty, &[], &struct_names)?,
            ));
        }
        structs.push(ir::Struct {
            name: item.name.clone(),
            fields,
        });
    }
    let mut signatures = HashMap::new();
    for (index, function) in program.functions.iter().enumerate() {
        if function.name == "print" {
            return Err(Diagnostic::new(
                function.span,
                "`print` is a built-in function",
            ));
        }
        if signatures.contains_key(&function.name) {
            return Err(Diagnostic::new(
                function.span,
                format!("function `{}` is already defined", function.name),
            ));
        }
        let mut generics = Vec::new();
        for param in &function.generics {
            let name = &param.name;
            if name == "i64" || name == "bool" || name == "str" {
                return Err(Diagnostic::new(
                    param.span,
                    format!("`{name}` is a built-in type"),
                ));
            }
            if generics.iter().any(|p: &GenericParam| p.name == *name) {
                return Err(Diagnostic::new(
                    param.span,
                    format!("duplicate type parameter `{name}`"),
                ));
            }
            let mut bounds = Vec::new();
            for bound in &param.bounds {
                let bound_kind = match bound.name.as_str() {
                    "Add" => Trait::Add,
                    "Sub" => Trait::Sub,
                    "Mul" => Trait::Mul,
                    "Div" => Trait::Div,
                    "Rem" => Trait::Rem,
                    "Eq" => Trait::Eq,
                    "Ord" => Trait::Ord,
                    "Display" => Trait::Display,
                    _ => {
                        return Err(Diagnostic::new(
                            bound.span,
                            format!("unknown trait `{}`", bound.name),
                        ))
                    }
                };
                if bounds.contains(&bound_kind) {
                    return Err(Diagnostic::new(
                        bound.span,
                        format!("duplicate trait bound `{bound_kind}`"),
                    ));
                }
                bounds.push(bound_kind);
            }
            generics.push(GenericParam {
                name: name.clone(),
                bounds,
            });
        }
        let params = function
            .params
            .iter()
            .map(|p| resolve_type(&p.ty, &generics, &struct_names))
            .collect::<Result<_, _>>()?;
        let result = resolve_type(&function.return_type, &generics, &struct_names)?;
        signatures.insert(
            function.name.clone(),
            Signature {
                index,
                generics,
                params,
                result,
            },
        );
    }
    let main = signatures
        .get("main")
        .ok_or_else(|| Diagnostic::new(Span::default(), "missing `main` function"))?;
    if !main.generics.is_empty() || !main.params.is_empty() || main.result != Type::Unit {
        return Err(Diagnostic::new(
            program.functions[main.index].span,
            "`main` must have the signature `fn main()`",
        ));
    }
    let mut functions = Vec::new();
    for function in &program.functions {
        let sig = &signatures[&function.name];
        let mut checker = Checker {
            signatures: &signatures,
            struct_names: &struct_names,
            structs: &structs,
            generics: &sig.generics,
            scopes: vec![HashMap::new()],
            next_local: 0,
            return_type: &sig.result,
            loop_depth: 0,
        };
        let mut params = Vec::new();
        let mut names = HashSet::new();
        for (param, ty) in function.params.iter().zip(&sig.params) {
            if !names.insert(&param.name) {
                return Err(Diagnostic::new(
                    param.span,
                    format!("duplicate parameter `{}`", param.name),
                ));
            }
            let local = checker.bind(&param.name, ty.clone(), param.mutable);
            params.push(local);
        }
        let body = checker.block(&function.body)?;
        require_type(&sig.result, &body.ty, function.body.span)?;
        functions.push(ir::Function {
            name: function.name.clone(),
            generics: sig.generics.clone(),
            params,
            return_type: sig.result.clone(),
            body,
        });
    }
    Ok(ir::Program {
        functions,
        structs,
        main: main.index,
    })
}

fn resolve_type(
    ty: &ast::TypeName,
    generics: &[GenericParam],
    struct_names: &HashMap<String, usize>,
) -> Result<Type, Diagnostic> {
    match ty.name.as_str() {
        "i64" => Ok(Type::I64),
        "bool" => Ok(Type::Bool),
        "str" => Ok(Type::Str),
        "()" => Ok(Type::Unit),
        name if generics.iter().any(|s| s.name == name) => Ok(Type::Generic(name.to_owned())),
        name if struct_names.contains_key(name) => Ok(Type::Struct {
            index: struct_names[name],
            name: name.to_owned(),
        }),
        name => Err(Diagnostic::new(ty.span, format!("unknown type `{name}`"))),
    }
}
fn require_type(expected: &Type, actual: &Type, span: Span) -> Result<(), Diagnostic> {
    if expected == actual || *actual == Type::Never {
        Ok(())
    } else {
        Err(Diagnostic::new(
            span,
            format!("expected `{expected}`, found `{actual}`"),
        ))
    }
}

struct Checker<'a> {
    signatures: &'a HashMap<String, Signature>,
    struct_names: &'a HashMap<String, usize>,
    structs: &'a [ir::Struct],
    generics: &'a [GenericParam],
    scopes: Vec<HashMap<String, Variable>>,
    next_local: usize,
    return_type: &'a Type,
    loop_depth: usize,
}

#[derive(Clone)]
struct Variable {
    local: usize,
    ty: Type,
    mutable: bool,
}

impl Checker<'_> {
    fn require_trait(&self, ty: &Type, required: Trait, span: Span) -> Result<(), Diagnostic> {
        let supported = match ty {
            Type::I64 => true,
            Type::Never => true,
            Type::Struct { .. } => false,
            Type::Bool | Type::Unit | Type::Str => {
                matches!(required, Trait::Eq | Trait::Ord | Trait::Display)
            }
            Type::Generic(name) => self
                .generics
                .iter()
                .find(|param| param.name == *name)
                .is_some_and(|param| {
                    param.bounds.contains(&required)
                        || (required == Trait::Eq && param.bounds.contains(&Trait::Ord))
                }),
        };
        if supported {
            Ok(())
        } else {
            Err(Diagnostic::new(
                span,
                format!("type `{ty}` does not satisfy `{required}`"),
            ))
        }
    }
    fn bind(&mut self, name: &str, ty: Type, mutable: bool) -> usize {
        let id = self.next_local;
        self.next_local += 1;
        self.scopes.last_mut().unwrap().insert(
            name.to_owned(),
            Variable {
                local: id,
                ty,
                mutable,
            },
        );
        id
    }
    fn variable(&self, name: &str, span: Span) -> Result<Variable, Diagnostic> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name))
            .cloned()
            .ok_or_else(|| Diagnostic::new(span, format!("unknown variable `{name}`")))
    }
    fn field(&self, ty: &Type, name: &str, span: Span) -> Result<(usize, Type), Diagnostic> {
        let Type::Struct { index, .. } = ty else {
            return Err(Diagnostic::new(span, format!("type `{ty}` has no fields")));
        };
        let definition = &self.structs[*index];
        definition
            .fields
            .iter()
            .enumerate()
            .find(|(_, (field, _))| field == name)
            .map(|(index, (_, ty))| (index, ty.clone()))
            .ok_or_else(|| {
                Diagnostic::new(
                    span,
                    format!("unknown field `{name}` on `{}`", definition.name),
                )
            })
    }
    fn block(&mut self, block: &ast::Block) -> Result<ir::Block, Diagnostic> {
        self.scopes.push(HashMap::new());
        let mut statements = Vec::new();
        let mut diverges = false;
        for stmt in &block.statements {
            match stmt {
                ast::Stmt::Let {
                    name,
                    mutable,
                    annotation,
                    value,
                    ..
                } => {
                    let value = self.expr(value)?;
                    diverges |= value.ty == Type::Never;
                    let ty = if let Some(ty) = annotation {
                        let annotated = resolve_type(ty, self.generics, self.struct_names)?;
                        require_type(&annotated, &value.ty, ty.span)?;
                        annotated
                    } else {
                        value.ty.clone()
                    };
                    let local = self.bind(name, ty, *mutable);
                    statements.push(ir::Stmt::Let { local, value });
                }
                ast::Stmt::Assign { name, value, span } => {
                    let variable = self.variable(name, *span)?;
                    if !variable.mutable {
                        return Err(Diagnostic::new(
                            *span,
                            format!("cannot assign to immutable variable `{name}`"),
                        ));
                    }
                    let value = self.expr(value)?;
                    diverges |= value.ty == Type::Never;
                    require_type(&variable.ty, &value.ty, *span)?;
                    statements.push(ir::Stmt::Assign {
                        local: variable.local,
                        value,
                    });
                }
                ast::Stmt::AssignField {
                    name,
                    fields,
                    value,
                    span,
                } => {
                    let variable = self.variable(name, *span)?;
                    if !variable.mutable {
                        return Err(Diagnostic::new(
                            *span,
                            format!("cannot assign to immutable variable `{name}`"),
                        ));
                    }
                    let mut ty = variable.ty;
                    let mut indices = Vec::new();
                    for (field, field_span) in fields {
                        let (index, field_type) = self.field(&ty, field, *field_span)?;
                        ty = field_type;
                        indices.push(index);
                    }
                    let value = self.expr(value)?;
                    diverges |= value.ty == Type::Never;
                    require_type(&ty, &value.ty, *span)?;
                    statements.push(ir::Stmt::AssignField {
                        local: variable.local,
                        fields: indices,
                        value,
                    });
                }
                ast::Stmt::While {
                    condition,
                    body,
                    span,
                } => {
                    let condition = self.expr(condition)?;
                    require_type(&Type::Bool, &condition.ty, *span)?;
                    diverges |= condition.ty == Type::Never;
                    self.loop_depth += 1;
                    let body = self.block(body)?;
                    self.loop_depth -= 1;
                    require_type(&Type::Unit, &body.ty, *span)?;
                    statements.push(ir::Stmt::While { condition, body });
                }
                ast::Stmt::Return { value, span } => {
                    let value = value.as_ref().map(|value| self.expr(value)).transpose()?;
                    let ty = value.as_ref().map_or(&Type::Unit, |value| &value.ty);
                    require_type(self.return_type, ty, *span)?;
                    statements.push(ir::Stmt::Return(value));
                    diverges = true;
                }
                ast::Stmt::Break(span) => {
                    if self.loop_depth == 0 {
                        return Err(Diagnostic::new(*span, "`break` outside a loop"));
                    }
                    statements.push(ir::Stmt::Break);
                    diverges = true;
                }
                ast::Stmt::Continue(span) => {
                    if self.loop_depth == 0 {
                        return Err(Diagnostic::new(*span, "`continue` outside a loop"));
                    }
                    statements.push(ir::Stmt::Continue);
                    diverges = true;
                }
                ast::Stmt::Expr(value) => {
                    let value = self.expr(value)?;
                    diverges |= value.ty == Type::Never;
                    statements.push(ir::Stmt::Expr(value));
                }
            }
        }
        let tail = block
            .tail
            .as_ref()
            .map(|e| self.expr(e).map(Box::new))
            .transpose()?;
        let ty = if diverges {
            Type::Never
        } else {
            tail.as_ref().map_or(Type::Unit, |e| e.ty.clone())
        };
        self.scopes.pop();
        Ok(ir::Block {
            statements,
            tail,
            ty,
        })
    }
    fn expr(&mut self, expr: &ast::Expr) -> Result<ir::Expr, Diagnostic> {
        use ast::ExprKind as A;
        use ir::ExprKind as I;
        let (kind, ty) = match &expr.kind {
            A::Integer(n) => (I::Integer(*n), Type::I64),
            A::String(text) => (I::String(text.clone()), Type::Str),
            A::Bool(b) => (I::Bool(*b), Type::Bool),
            A::Unit => (I::Unit, Type::Unit),
            A::Name(name) => {
                let variable = self.variable(name, expr.span)?;
                (I::Local(variable.local), variable.ty)
            }
            A::Struct { name, fields } => {
                let index = *self
                    .struct_names
                    .get(name)
                    .ok_or_else(|| Diagnostic::new(expr.span, format!("unknown type `{name}`")))?;
                let definition = self.structs[index].fields.clone();
                let mut seen = HashSet::new();
                let mut checked = Vec::new();
                let mut diverges = false;
                for (field_name, value, span) in fields {
                    let field_index = definition
                        .iter()
                        .position(|(name, _)| name == field_name)
                        .ok_or_else(|| {
                            Diagnostic::new(
                                *span,
                                format!("unknown field `{field_name}` on `{name}`"),
                            )
                        })?;
                    if !seen.insert(field_index) {
                        return Err(Diagnostic::new(
                            *span,
                            format!("field `{field_name}` specified more than once"),
                        ));
                    }
                    let value = self.expr(value)?;
                    require_type(&definition[field_index].1, &value.ty, *span)?;
                    diverges |= value.ty == Type::Never;
                    checked.push((field_index, value));
                }
                if let Some((field, _)) = definition
                    .iter()
                    .enumerate()
                    .find(|(index, _)| !seen.contains(index))
                    .map(|(_, field)| field)
                {
                    return Err(Diagnostic::new(
                        expr.span,
                        format!("missing field `{field}` in `{name}`"),
                    ));
                }
                let ty = if diverges {
                    Type::Never
                } else {
                    Type::Struct {
                        index,
                        name: name.clone(),
                    }
                };
                (
                    I::Struct {
                        index,
                        fields: checked,
                    },
                    ty,
                )
            }
            A::Field { base, name } => {
                let base = self.expr(base)?;
                let (field_index, ty) = self.field(&base.ty, name, expr.span)?;
                (
                    I::Field {
                        base: Box::new(base),
                        index: field_index,
                    },
                    ty,
                )
            }
            A::Call { name, args } if name == "print" => {
                if args.len() != 1 {
                    return Err(Diagnostic::new(expr.span, "`print` expects one argument"));
                }
                let value = self.expr(&args[0])?;
                self.require_trait(&value.ty, Trait::Display, args[0].span)?;
                let ty = if value.ty == Type::Never {
                    Type::Never
                } else {
                    Type::Unit
                };
                (I::Print(Box::new(value)), ty)
            }
            A::Call { name, args } => {
                let sig = self.signatures.get(name).ok_or_else(|| {
                    Diagnostic::new(expr.span, format!("unknown function `{name}`"))
                })?;
                if args.len() != sig.params.len() {
                    return Err(Diagnostic::new(
                        expr.span,
                        format!(
                            "`{name}` expects {} argument(s), found {}",
                            sig.params.len(),
                            args.len()
                        ),
                    ));
                }
                let mut substitutions = HashMap::new();
                let mut checked = Vec::new();
                for (arg, param) in args.iter().zip(&sig.params) {
                    let arg_ir = self.expr(arg)?;
                    match param {
                        Type::Generic(generic) => {
                            if let Some(existing) = substitutions.get_mut(generic) {
                                if *existing == Type::Never {
                                    *existing = arg_ir.ty.clone();
                                } else {
                                    require_type(existing, &arg_ir.ty, arg.span)?;
                                }
                            } else {
                                substitutions.insert(generic.clone(), arg_ir.ty.clone());
                            }
                        }
                        concrete => require_type(concrete, &arg_ir.ty, arg.span)?,
                    }
                    checked.push(arg_ir);
                }
                let result = match &sig.result {
                    Type::Generic(generic) => {
                        substitutions.get(generic).cloned().ok_or_else(|| {
                            Diagnostic::new(
                                expr.span,
                                format!("cannot infer type parameter `{generic}`"),
                            )
                        })?
                    }
                    other => other.clone(),
                };
                let mut type_args = Vec::new();
                for generic in &sig.generics {
                    let actual = substitutions.get(&generic.name).ok_or_else(|| {
                        Diagnostic::new(
                            expr.span,
                            format!("cannot infer type parameter `{}`", generic.name),
                        )
                    })?;
                    for bound in &generic.bounds {
                        self.require_trait(actual, *bound, expr.span)?;
                    }
                    type_args.push(actual.clone());
                }
                let result = if checked.iter().any(|arg| arg.ty == Type::Never) {
                    Type::Never
                } else {
                    result
                };
                (
                    I::Call {
                        function: sig.index,
                        type_args,
                        args: checked,
                    },
                    result,
                )
            }
            A::Unary { op, value } => {
                let value = self.expr(value)?;
                let ty = match op {
                    ast::UnaryOp::Neg => Type::I64,
                    ast::UnaryOp::Not => Type::Bool,
                };
                require_type(&ty, &value.ty, expr.span)?;
                let ty = if value.ty == Type::Never {
                    Type::Never
                } else {
                    ty
                };
                (
                    I::Unary {
                        op: *op,
                        value: Box::new(value),
                    },
                    ty,
                )
            }
            A::Binary { op, left, right } => {
                let lhs = self.expr(left)?;
                let rhs = self.expr(right)?;
                use ast::BinaryOp::*;
                if lhs.ty != Type::Never {
                    require_type(&lhs.ty, &rhs.ty, right.span)?;
                }
                let ty = match op {
                    And | Or => {
                        require_type(&Type::Bool, &lhs.ty, left.span)?;
                        require_type(&Type::Bool, &rhs.ty, right.span)?;
                        Type::Bool
                    }
                    Eq | Ne => {
                        self.require_trait(&lhs.ty, Trait::Eq, expr.span)?;
                        Type::Bool
                    }
                    Lt | Le | Gt | Ge => {
                        self.require_trait(&lhs.ty, Trait::Ord, expr.span)?;
                        Type::Bool
                    }
                    Add | Sub | Mul | Div | Rem => {
                        let bound = match op {
                            Add => Trait::Add,
                            Sub => Trait::Sub,
                            Mul => Trait::Mul,
                            Div => Trait::Div,
                            Rem => Trait::Rem,
                            _ => unreachable!(),
                        };
                        self.require_trait(&lhs.ty, bound, expr.span)?;
                        lhs.ty.clone()
                    }
                };
                let diverges =
                    lhs.ty == Type::Never || (rhs.ty == Type::Never && !matches!(op, And | Or));
                let ty = if diverges { Type::Never } else { ty };
                (
                    I::Binary {
                        op: *op,
                        left: Box::new(lhs),
                        right: Box::new(rhs),
                    },
                    ty,
                )
            }
            A::If {
                condition,
                then_block,
                else_block,
            } => {
                let condition = self.expr(condition)?;
                require_type(&Type::Bool, &condition.ty, expr.span)?;
                let then_block = self.block(then_block)?;
                let else_block = self.block(else_block)?;
                let ty = if then_block.ty == Type::Never {
                    else_block.ty.clone()
                } else {
                    require_type(&then_block.ty, &else_block.ty, expr.span)?;
                    then_block.ty.clone()
                };
                let ty = if condition.ty == Type::Never {
                    Type::Never
                } else {
                    ty
                };
                (
                    I::If {
                        condition: Box::new(condition),
                        then_block,
                        else_block,
                    },
                    ty,
                )
            }
            A::Block(block) => {
                let block = self.block(block)?;
                let ty = block.ty.clone();
                (I::Block(block), ty)
            }
        };
        Ok(ir::Expr { kind, ty })
    }
}
