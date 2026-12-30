//! Erase one immutable callback parameter only when every call site supplies
//! the same named scalar function. No callable crosses the guest ABI.
//! Unknown forms fall back to ordinary checking (unsupported callable type).
use super::callable_ir::CallableSignature;
use crate::ast::*;
use std::collections::BTreeSet;

fn plain(name: &str) -> bool {
    name != "_" && !super::reserved_top_level_function_name(name) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

pub(super) fn specialize(p: &Program) -> Option<Program> {
    let (index, consumer) = p
        .funcs
        .iter()
        .enumerate()
        .find(|(_, f)| f.params.iter().any(|a| matches!(a.ty, Type::Callable(_))))?;
    if !p.classes.is_empty()
        || !p.actors.is_empty()
        || !p.enums.is_empty()
        || !p.contracts.is_empty()
        || p.actor_interface.is_some()
        || !p.newtypes.is_empty()
        || consumer.name == "main"
    {
        return None;
    }
    let slot = consumer.params.iter().position(|a| matches!(a.ty, Type::Callable(_)))?;
    let cb = &consumer.params[slot];
    let signature = CallableSignature::from_source_type(cb.ty, &p.type_names, cb.pos).ok()?;
    let mut names = BTreeSet::new();
    for f in &p.funcs {
        if !plain(&f.name)
            || !names.insert(f.name.as_str())
            || f.is_generator
            || f.is_suspending
            || f.declared_effects.is_some()
            || f.ret != Type::Int
        {
            return None;
        }
    }
    let mut target = None;
    let mut invoked = false;
    for (i, f) in p.funcs.iter().enumerate() {
        let mut params = BTreeSet::new();
        for (j, a) in f.params.iter().enumerate() {
            if a.mutable
                || a.omittable
                || a.none_default.is_some()
                || a.omission_default.is_some()
                || !plain(&a.name)
                || names.contains(a.name.as_str())
                || !params.insert(&a.name)
                || ((i, j) != (index, slot) && a.ty != Type::Int)
            {
                return None;
            }
        }
        let [Stmt::Return(Some(expr), _)] = f.body.as_slice() else {
            return None;
        };
        inspect(expr, 0, &mut |name, args| {
            if name == consumer.name {
                if i == index || args.len() != consumer.params.len() {
                    return None;
                }
                let ExprKind::Var(n) = &args[slot].kind else { return None };
                if target.is_some_and(|old| old != n) {
                    return None;
                }
                target = Some(n);
            } else if i == index && name == cb.name {
                invoked = true;
            } else if !names.contains(name) {
                return None;
            }
            Some(())
        })?;
    }
    let name = target?;
    let callee = p.funcs.iter().find(|f| &f.name == name)?;
    if !invoked
        || name == "main"
        || name == &consumer.name
        || callee.ret != signature.result
        || !callee.params.iter().map(|a| a.ty).eq(signature.params)
    {
        return None;
    }
    let mut result = p.clone();
    result.funcs[index].params.remove(slot);
    for (i, f) in result.funcs.iter_mut().enumerate() {
        let [Stmt::Return(Some(expr), _)] = f.body.as_mut_slice() else {
            return None;
        };
        rewrite(expr, &consumer.name, slot, (i == index).then_some((&cb.name, name)));
    }
    Some(result)
}

// No bindings, effects, captured environments or escaping function references.
// Validate depth before cloning. Ordinary checking validates remaining operands.
fn inspect<'a>(e: &'a Expr, depth: usize, visit: &mut impl FnMut(&'a str, &'a [Expr]) -> Option<()>) -> Option<()> {
    if depth >= 64 {
        return None;
    }
    match &e.kind {
        ExprKind::Int(_) | ExprKind::Var(_) => (),
        ExprKind::Unary(_, x) => inspect(x, depth + 1, visit)?,
        ExprKind::Binary(_, x, y) => {
            inspect(x, depth + 1, visit)?;
            inspect(y, depth + 1, visit)?;
        }
        ExprKind::Call(n, args) => {
            visit(n, args)?;
            for arg in args {
                inspect(arg, depth + 1, visit)?;
            }
        }
        _ => return None,
    }
    Some(())
}

fn rewrite(e: &mut Expr, consumer: &str, slot: usize, substitution: Option<(&String, &String)>) {
    let child = |x: &mut Expr| rewrite(x, consumer, slot, substitution);
    match &mut e.kind {
        ExprKind::Unary(_, x) => child(x),
        ExprKind::Binary(_, x, y) => {
            child(x);
            child(y);
        }
        ExprKind::Call(n, args) => {
            if n == consumer {
                args.remove(slot);
            }
            if let Some((from, to)) = substitution {
                if n == from {
                    *n = to.clone();
                }
            }
            for arg in args {
                child(arg);
            }
        }
        _ => (),
    }
}
