//! Scalar replacement for closed, immutable local Vector<int> and List<int> values.
//! Elements are ordinary checked scalar bindings. A persistent update
//! creates a fresh binding for the changed element and keeps the other
//! immutable bindings, so earlier sequence values remain available.
use crate::ast::{BindKind, Expr, ExprKind, Program, Stmt, Type, UnOp};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const VECTOR: &str = "$atto_local_vector_binding";
pub(crate) const LIST: &str = "$atto_local_list_binding";
const MAX_ELEMENTS: usize = 16;
const MAX_BINDINGS: usize = 16;

fn static_index(expr: &Expr) -> Option<usize> {
    match expr.kind {
        ExprKind::Int(Some(index)) => usize::try_from(index).ok(),
        _ => None,
    }
}

pub(crate) fn is_local(previous: &[Stmt], base: &Expr) -> bool {
    let ExprKind::Var(owner) = &base.kind else { return false };
    previous
        .iter()
        .rev()
        .find_map(|stmt| match stmt {
            Stmt::Bind { name, init, .. } if name == owner => Some(matches!(
                &init.kind, ExprKind::Call(marker, _) if matches!(marker.as_str(), VECTOR | LIST)
            )),
            _ => None,
        })
        .unwrap_or(false)
}

pub(crate) fn constant_literal(value: &Expr) -> bool {
    matches!(&value.kind, ExprKind::Array(items) if items.iter().all(integer_literal))
}

fn integer_literal(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Int(Some(_)) => true,
        ExprKind::Unary(UnOp::Neg, value) => matches!(value.kind, ExprKind::Int(_)),
        _ => false,
    }
}

struct Sequence {
    family: &'static str,
    rebindable: bool,
    elements: Vec<String>,
}

#[derive(Default)]
struct Scope {
    scalars: BTreeSet<String>,
    sequences: BTreeMap<String, Sequence>,
    body: Vec<Stmt>,
}

impl Scope {
    fn scalar(&self, source: &Expr) -> Option<Expr> {
        let rewrite = |expr| self.scalar(expr).map(Box::new);
        let kind = match &source.kind {
            ExprKind::Int(_) | ExprKind::Bool(_) => source.kind.clone(),
            ExprKind::Var(name) if self.scalars.contains(name) => source.kind.clone(),
            ExprKind::Unary(op, value) => ExprKind::Unary(*op, rewrite(value)?),
            ExprKind::Binary(op, left, right) => ExprKind::Binary(*op, rewrite(left)?, rewrite(right)?),
            ExprKind::Ternary(condition, yes, no) => ExprKind::Ternary(rewrite(condition)?, rewrite(yes)?, rewrite(no)?),
            ExprKind::Index(base, index) => {
                let ExprKind::Var(owner) = &base.kind else { return None };
                ExprKind::Var(self.sequences.get(owner)?.elements.get(static_index(index)?)?.clone())
            }
            _ => return None,
        };
        Some(Expr { kind, pos: source.pos })
    }

    fn new_element(&mut self, value: &Expr, constant: bool) -> Option<String> {
        if constant && !integer_literal(value) {
            return None;
        }
        let checked = self.scalar(value)?;
        let name = format!("$atto_vector_element_{}", self.body.len());
        self.body.push(Stmt::Bind {
            kind: if constant { BindKind::Const } else { BindKind::Val },
            name: name.clone(),
            ty: Some(Type::Int),
            init: checked,
            pos: value.pos,
        });
        Some(name)
    }

    fn sequence(&mut self, expr: &Expr, family: &str, constant: bool) -> Option<Vec<String>> {
        match &expr.kind {
            ExprKind::Array(items) if items.len() <= MAX_ELEMENTS => items.iter().map(|value| self.new_element(value, constant)).collect(),
            ExprKind::Var(name) if !constant => {
                let source = self.sequences.get(name)?;
                (source.family == family).then(|| source.elements.clone())
            }
            ExprKind::MethodCall(base, method, args) if !constant => {
                let ExprKind::Var(name) = &base.kind else { return None };
                let source = self.sequences.get(name)?;
                if family != source.family {
                    return None;
                }
                let mut elements = source.elements.clone();
                match (method.as_str(), args.as_slice()) {
                    ("prepended", [value]) if family == LIST && elements.len() < MAX_ELEMENTS => {
                        elements.insert(0, self.new_element(value, false)?);
                    }
                    ("updated", [index, value]) if family == VECTOR => {
                        *elements.get_mut(static_index(index)?)? = self.new_element(value, false)?;
                    }
                    ("appended", [value]) if elements.len() < MAX_ELEMENTS => {
                        elements.push(self.new_element(value, false)?);
                    }
                    _ => return None,
                }
                Some(elements)
            }
            _ => None,
        }
    }

    fn binding(&mut self, stmt: &Stmt) -> Option<()> {
        if let Stmt::Assign { name, value, .. } = stmt {
            let previous = self.sequences.get(name)?;
            if !previous.rebindable {
                return None;
            }
            // Resolve the entire RHS against the old version before rebinding.
            let family = previous.family;
            let elements = self.sequence(value, family, false)?;
            self.sequences.get_mut(name)?.elements = elements;
            return Some(());
        }
        let Stmt::Bind { kind, name, ty, init, pos } = stmt else {
            return None;
        };
        if self.scalars.contains(name) || self.sequences.contains_key(name) || matches!(name.as_str(), "Vector" | "List") {
            return None;
        }
        if let ExprKind::Call(marker, args) = &init.kind {
            if matches!(marker.as_str(), VECTOR | LIST) {
                if self.sequences.len() >= MAX_BINDINGS {
                    return None;
                }
                let [value] = args.as_slice() else { return None };
                let family = if marker == VECTOR { VECTOR } else { LIST };
                let elements = self.sequence(value, family, *kind == BindKind::Const)?;
                self.sequences.insert(
                    name.clone(),
                    Sequence {
                        family,
                        elements,
                        rebindable: *kind == BindKind::Let,
                    },
                );
                return Some(());
            }
        }
        let init = self.scalar(init)?;
        self.scalars.insert(name.clone());
        self.body.push(Stmt::Bind {
            kind: *kind,
            name: name.clone(),
            ty: *ty,
            init,
            pos: *pos,
        });
        Some(())
    }
}

pub(crate) fn lower(program: &mut Program) {
    if !program.classes.is_empty()
        || !program.enums.is_empty()
        || !program.actors.is_empty()
        || program.actor_interface.is_some()
        || program.funcs.len() != 1
    {
        return;
    }
    let main = &mut program.funcs[0];
    if main.name != "main" || !main.params.is_empty() || main.ret != Type::Int || main.is_generator || main.is_suspending {
        return;
    }
    let Some((Stmt::Return(Some(result), pos), bindings)) = main.body.split_last() else {
        return;
    };
    if !bindings.iter().any(|stmt| {
        matches!(stmt, Stmt::Bind { init, .. }
        if matches!(&init.kind, ExprKind::Call(marker, _) if matches!(marker.as_str(), VECTOR | LIST)))
    }) {
        return;
    }
    let mut scope = Scope::default();
    for stmt in bindings {
        if scope.binding(stmt).is_none() {
            return;
        }
    }
    let Some(result) = scope.scalar(result) else { return };
    scope.body.push(Stmt::Return(Some(result), *pos));
    main.body = scope.body;
}
