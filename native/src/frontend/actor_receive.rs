//! Opt-in single-actor component. The host supplies the supervisor, mailbox,
//! timer and output sink. No entrypoint, shared state, handles or user calls.
//! The only value live across suspension is an owned i64 mail payload.
use super::*;
use crate::{codegen, mir};

fn invalid(at: usize) -> String {
    format!("E_ACTOR_RECEIVE_V1 unsupported actor component at byte {at}")
}

mod machine;
use machine::Plan;

fn parse_component(source: &str, max_waits: usize) -> Result<(Program, Vec<i64>), String> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(invalid(MAX_SOURCE_BYTES));
    }
    if let Some(offset) = source.bytes().position(|b| matches!(b, 0 | 0x1b | 0x7f)) {
        return Err(invalid(offset));
    }
    let text = without_block_comments(source).map_err(|e| e.to_string())?;
    let mut words = Vec::new();
    for (kind, span) in Kind::lexer(&text).spanned() {
        let word = &text[span.clone()];
        // Dot is a member separator only in this component grammar.
        if (kind.is_err() && word != ".") || words.len() >= MAX_TOKENS {
            return Err(invalid(span.start));
        }
        words.push((word, span.start, kind.ok()));
    }
    let mut tokens = words.into_iter().peekable();
    macro_rules! take {
        ($value:expr) => {
            match tokens.next() {
                Some((w, _, _)) if w == $value => (),
                Some((_, at, _)) => return Err(invalid(at)),
                None => return Err(invalid(source.len())),
            }
        };
    }
    take!("define");
    let serial = tokens.peek().is_some_and(|t| t.0 == "serial");
    if serial {
        take!("serial");
    }
    take!("actor");
    match tokens.next() {
        Some((name, _, Some(Kind::Identifier)))
            if name.as_bytes()[0].is_ascii_uppercase() && name != "ActorMail" =>
        {
            ()
        }
        Some((_, at, _)) => return Err(invalid(at)),
        None => return Err(invalid(source.len())),
    }
    for w in [
        "as",
        "suspends",
        "receive",
        "(",
        "ActorMail",
        "<",
        "int",
        ">",
        "mail",
        ")",
        ":",
        "void",
        "{",
    ] {
        take!(w);
    }
    let number = |token: Option<(&str, usize, Option<Kind>)>| -> Result<i64, String> {
        match token {
            Some((w, at, Some(Kind::Number))) if w.bytes().all(|b| b.is_ascii_digit()) => {
                w.parse().map_err(|_| invalid(at))
            }
            Some((_, at, _)) => Err(invalid(at)),
            None => Err(invalid(source.len())),
        }
    };
    let mut delays = Vec::new();
    loop {
        if delays.len() >= max_waits {
            return Err(invalid(tokens.peek().map_or(source.len(), |t| t.1)));
        }
        for w in ["await", "time", ".", "sleep", "("] {
            take!(w);
        }
        let (digits, delay_at, _) = tokens
            .peek()
            .copied()
            .ok_or_else(|| invalid(source.len()))?;
        let delay = number(tokens.next())?;
        if !(1..=60_000).contains(&delay) {
            return Err(invalid(delay_at));
        }
        if tokens.peek().map(|t| t.1) != Some(delay_at + digits.len()) {
            return Err(invalid(delay_at));
        }
        for w in ["ms", ")", ";"] {
            take!(w);
        }
        delays.push(delay * 1_000_000);
        if !tokens.peek().is_some_and(|t| t.0 == "await") {
            break;
        }
    }
    for w in ["self", ".", "send", "(", "mail", ".", "value"] {
        take!(w);
    }
    let value = Expr::Name("payload".into());
    let result = match tokens.peek().map(|t| t.0) {
        Some("+") => {
            take!("+");
            Expr::Add(
                Box::new(value),
                Box::new(Expr::Integer(number(tokens.next())?)),
            )
        }
        Some("-") => {
            take!("-");
            Expr::Subtract(
                Box::new(value),
                Box::new(Expr::Integer(number(tokens.next())?)),
            )
        }
        _ => value,
    };
    for w in [")", ";", "return", ";", "}", "end"] {
        take!(w);
    }
    if let Some((_, at, _)) = tokens.next() {
        return Err(invalid(at));
    }
    let export = |name: &str, params, expression| Function {
        name: name.into(),
        exported: true,
        params,
        locals: Vec::new(),
        expression,
    };
    // The closed grammar has no state operations, aliasing or captures.
    // Unknown operations are rejected above, never assigned empty access.
    Ok((
        Program {
            functions: vec![
                export(
                    "atto_actor_serial_v1",
                    vec![],
                    Expr::Integer(i64::from(serial)),
                ),
                export("atto_actor_park_ns_v1", vec![], Expr::Integer(delays[0])),
                export("atto_actor_reply_v1", vec!["payload".into()], result),
            ],
            exports: Vec::new(),
        },
        delays,
    ))
}

pub fn compile(source: &str) -> Result<Vec<u8>, String> {
    let module = mir::lower(parse_component(source, 1)?.0).map_err(|e| e.to_string())?;
    codegen::emit_object_checked_i64(&module)
}

fn plan(source: &str) -> Result<Plan, String> {
    let (program, delays) = parse_component(source, 32)?;
    let module = mir::lower(program).map_err(|e| e.to_string())?;
    Plan::checked(&module, delays)
}

pub fn compile_v2(source: &str) -> Result<Vec<u8>, String> {
    plan(source)?.object()
}
pub fn emit_llvm_v2(source: &str) -> Result<Vec<u8>, String> {
    Ok(plan(source)?.llvm().into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_mutated_state_effects_before_emission() {
        let source = include_str!("../../tests/fixtures/receive_multi.atto");
        let (program, delays) = parse_component(source, 32).unwrap();
        let mut m = mir::lower(program).unwrap();
        assert!(Plan::checked(&m, vec![]).is_err());
        assert!(Plan::checked(&m, vec![0]).is_err());
        m.functions[2].return_value = Expr::Name("balance".into());
        assert!(Plan::checked(&m, delays.clone()).is_err());
        m.functions[2].return_value = Expr::Call {
            name: "unknown".into(),
            args: vec![],
        };
        assert!(Plan::checked(&m, delays).is_err());
    }
    #[test]
    fn versioned_wait_limit() {
        let source = include_str!("../../tests/fixtures/receive_concurrent.atto");
        let repeated = |count| {
            source.replace(
                "await time.sleep(1ms);",
                &"await time.sleep(1ms);".repeat(count),
            )
        };
        assert!(compile(&repeated(2)).is_err());
        for count in [0, 33] {
            assert!(compile_v2(&repeated(count)).is_err());
            assert!(emit_llvm_v2(&repeated(count)).is_err());
        }
        assert!(compile_v2(&repeated(32)).is_ok());
    }
    #[test]
    fn reject_unknown_effects_and_partial_input() {
        let valid = include_str!("../../tests/fixtures/receive_concurrent.atto");
        assert!(compile(valid).is_ok());
        for bad in [
            valid.replace("suspends ", ""),
            valid.replace("mail.value", "self.balance"),
            valid.replace("1ms", "0ms"),
            valid.replace("1ms", "1 ms"),
            valid.replace("1ms", "60001ms"),
            valid.replace("mail.value", "other.value"),
            valid.replace("await ", ""),
            valid.replace("+ 7", "+ 9223372036854775808"),
            valid.replace("return;", "return; self.end();"),
            format!("{valid} define actor Other as end"),
            format!("// hidden\0\n{valid}"),
        ] {
            assert!(compile_v2(&bad).is_err());
            assert!(emit_llvm_v2(&bad).is_err());
            assert!(compile(&bad).is_err(), "accepted {bad}");
        }
    }
}
