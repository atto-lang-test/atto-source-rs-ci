//! Opt-in v1 single-actor component. The host supplies the supervisor, mailbox,
//! timer and output sink. No entrypoint, shared state, handles or user calls.
//! The only value live across suspension is an owned i64 mail payload.
use super::*;
use crate::{codegen, mir};

fn invalid(at: usize) -> String {
    format!("E_ACTOR_RECEIVE_V1 unsupported actor component at byte {at}")
}

fn parse_component(source: &str) -> Result<Program, String> {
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
        "await",
        "time",
        ".",
        "sleep",
        "(",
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
    for w in [
        "ms", ")", ";", "self", ".", "send", "(", "mail", ".", "value",
    ] {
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
    Ok(Program {
        functions: vec![
            export(
                "atto_actor_serial_v1",
                vec![],
                Expr::Integer(i64::from(serial)),
            ),
            export(
                "atto_actor_park_ns_v1",
                vec![],
                Expr::Integer(delay * 1_000_000),
            ),
            export("atto_actor_reply_v1", vec!["payload".into()], result),
        ],
        exports: Vec::new(),
    })
}

pub fn compile(source: &str) -> Result<Vec<u8>, String> {
    let module = mir::lower(parse_component(source)?).map_err(|e| e.to_string())?;
    codegen::emit_object_checked_i64(&module)
}

#[cfg(test)]
mod tests {
    use super::*;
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
            assert!(compile(&bad).is_err(), "accepted {bad}");
        }
    }
}
