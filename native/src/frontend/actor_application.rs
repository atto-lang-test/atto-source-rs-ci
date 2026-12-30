//! Closed one-message actor applications. The compiled main supplies mode and
//! mail to the linked runtime. The receive body is a native i64 function.
use super::{without_block_comments, Kind, MAX_SOURCE_BYTES, MAX_TOKENS};
use cranelift::codegen::settings::Configurable;
use cranelift::{
    module::{Linkage, Module},
    object::{ObjectBuilder, ObjectModule},
    prelude::*,
};
use logos::Logos;

// Keep this standalone native crate independent of the browser compiler.
// Includes the shared parser's reserved words and profile-specific names.
const RESERVED: &[&str] = &[
    "ActorMail",
    "workers",
    "supervisor",
    "with",
    "under",
    "abstract",
    "actor",
    "arr",
    "as",
    "async",
    "await",
    "begin",
    "block",
    "bool",
    "break",
    "catch",
    "cb",
    "class",
    "conforms",
    "const",
    "continue",
    "contract",
    "cpu",
    "def",
    "default",
    "defer",
    "define",
    "do",
    "done",
    "durable",
    "elif",
    "else",
    "elseif",
    "end",
    "eq",
    "extends",
    "false",
    "fi",
    "finally",
    "fnc",
    "for",
    "from",
    "generator",
    "gpu",
    "guard",
    "if",
    "impl",
    "implements",
    "import",
    "int",
    "interface",
    "is",
    "isoactor",
    "let",
    "loop",
    "main",
    "match",
    "matches",
    "maybe",
    "module",
    "mut",
    "namespace",
    "nb",
    "neq",
    "new",
    "nlex",
    "null",
    "obj",
    "of",
    "over",
    "panic",
    "persistent",
    "pipe",
    "private",
    "pub",
    "pure",
    "quantum",
    "raise",
    "readch",
    "receive",
    "recover",
    "return",
    "routine",
    "rpipe",
    "rt",
    "select",
    "self",
    "serial",
    "shared",
    "spawn",
    "static",
    "stdio",
    "stop",
    "struct",
    "super",
    "susp",
    "suspends",
    "switch",
    "sync",
    "task",
    "then",
    "throw",
    "trait",
    "trap",
    "true",
    "try",
    "type",
    "typeof",
    "types",
    "unsafe",
    "untrusted",
    "using",
    "val",
    "void",
    "while",
    "writech",
    "yield",
];

pub struct Application {
    stages: i64,
    serial: bool,
    input: i64,
    delta: i64,
}

fn invalid(at: usize) -> String {
    format!("E_ACTOR_APP unsupported lifecycle or binding at byte {at}")
}

pub fn parse(source: &str) -> Result<Option<Application>, String> {
    if source.len() > MAX_SOURCE_BYTES {
        return Ok(None); // scalar admission owns the common oversized-source error
    }
    let clean = without_block_comments(source).map_err(|e| e.to_string())?;
    let mut lex = Kind::lexer(&clean).spanned();
    let mut prefix = lex.clone();
    if !matches!(prefix.next(), Some((Ok(Kind::Define), _))) {
        return Ok(None);
    }
    let mut second = prefix.next();
    if second
        .as_ref()
        .is_some_and(|(_, r)| &clean[r.clone()] == "serial")
    {
        second = prefix.next();
    }
    if !second.is_some_and(|(_, r)| &clean[r] == "actor") {
        return Ok(None);
    }
    if let Some(i) = source.bytes().position(|b| matches!(b, 0 | 0x1b | 0x7f)) {
        return Err(invalid(i));
    }
    let mut count = 0;
    let mut next = || {
        let (k, r) = lex.next().ok_or_else(|| invalid(source.len()))?;
        count += 1;
        if count > MAX_TOKENS {
            return Err(invalid(r.start));
        }
        Ok::<_, String>((&clean[r.clone()], k.map_err(|_| invalid(r.start))?, r.start))
    };
    macro_rules! expect {
        ($($word:expr),+) => {
            $({
                let (s, _, at) = next()?;
                if s != $word { return Err(invalid(at)); }
            })+
        };
    }
    let name = |(s, k, i): (&str, Kind, usize), upper: bool| {
        if k != Kind::Identifier
            || !(if upper {
                s.as_bytes()[0].is_ascii_uppercase()
            } else {
                s.as_bytes()[0].is_ascii_lowercase()
            })
            || RESERVED.contains(&s)
        {
            return Err(invalid(i));
        }
        Ok(s.to_owned())
    };
    let number = |(s, k, i): (&str, Kind, usize)| {
        if k != Kind::Number || !s.bytes().all(|b| b.is_ascii_digit()) {
            return Err(invalid(i));
        }
        s.parse::<i64>().map_err(|_| invalid(i))
    };
    expect!("define");
    let (word, _, at) = next()?;
    let serial = word == "serial";
    if serial {
        expect!("actor");
    } else if word != "actor" {
        return Err(invalid(at));
    }
    let actor = name(next()?, true)?;
    expect!("as", "receive", "(", "ActorMail", "<", "int", ">");
    let mail = name(next()?, false)?;
    expect!(")", ":", "void", "{", "self", ".", "send", "(", mail, ".", "value");
    let (op, _, at) = next()?;
    let delta = match op {
        "+" | "-" => {
            let n = number(next()?)?;
            expect!(")");
            if op == "+" {
                n
            } else {
                -n
            }
        }
        ")" => 0,
        _ => return Err(invalid(at)),
    };
    expect!(
        ";", "self", ".", "end", "(", ")", ";", "return", ";", "}", "end", "pub", "async",
        "routine", "main", "(", ")", ":", "void", "{", "val"
    );
    // The host owns a fixed-size cohort. All children are initialized
    // before the first send, and each output has exactly one consumer.
    let mut children = Vec::new();
    loop {
        if children.len() == 8 {
            return Err("E_ACTOR_APP too many siblings".into());
        }
        let worker = name(next()?, false)?;
        if children.contains(&worker) {
            return Err("E_ACTOR_APP duplicate child".into());
        }
        expect!("=", "spawn", actor, "(", ")");
        match next()? {
            ("under", _, _) => {
                expect!("workers");
            }
            ("with", _, _) => {
                expect!("{", "supervisor", "=", "workers", ";", "}");
            }
            (_, _, at) => return Err(format!("E_ACTOR_APP E_SUPERVISOR_REQUIRED at byte {at}")),
        }
        expect!(";", "await", worker, ".", "get_ready", "(", ")", ";");
        children.push(worker);
        let (start, _, at) = next()?;
        if start == "val" {
            continue;
        }
        if start != children[0] {
            return Err(invalid(at));
        }
        break;
    }
    expect!(".", "send", "(");
    let input = number(next()?)?;
    let mut value = input;
    let mut replies = Vec::new();
    for (index, worker) in children.iter().enumerate() {
        if index > 0 {
            expect!(worker.as_str(), ".", "send", "(");
            if next()?.0 != replies[index - 1] {
                return Err("E_ACTOR_APP E_REPLY_BINDING".into());
            }
            expect!(".", "value");
        }
        value = value.checked_add(delta).ok_or("E_ACTOR_APP E_OVERFLOW")?;
        expect!(")", ";", "val");
        let reply = name(next()?, false)?;
        if children.contains(&reply) || replies.contains(&reply) {
            return Err("E_ACTOR_APP duplicate local".into());
        }
        expect!(
            "=",
            "(",
            "await",
            worker.as_str(),
            ".",
            "outputs",
            ".",
            "next",
            "(",
            ")",
            ")",
            ".",
            "value",
            ".",
            "unwrap",
            "(",
            ")",
            ";"
        );
        replies.push(reply);
    }
    expect!(
        "stdio",
        ".",
        "stdout",
        ".",
        "write",
        "(",
        replies[replies.len() - 1],
        ".",
        "value",
        ")",
        ";"
    );
    for worker in &children {
        expect!("await", worker.as_str(), ".", "get_done", "(", ")", ";");
    }
    expect!("return", ";", "}");
    if let Some((_, span)) = lex.next() {
        return Err(invalid(span.start));
    }
    Ok(Some(Application {
        stages: children.len() as i64,
        serial,
        input,
        delta,
    }))
}

impl Application {
    pub fn object(&self) -> Result<Vec<u8>, String> {
        let mut flags = settings::builder();
        flags.set("is_pic", "true").map_err(|e| e.to_string())?;
        let isa = cranelift::native::builder()
            .map_err(|e| e.to_string())?
            .finish(settings::Flags::new(flags))
            .map_err(|e| e.to_string())?;
        let mut module = ObjectModule::new(
            ObjectBuilder::new(isa, "actor-app", cranelift::module::default_libcall_names())
                .map_err(|e| e.to_string())?,
        );
        let mut run = module.make_signature();
        run.params.extend([AbiParam::new(types::I64); 3]);
        run.returns.push(AbiParam::new(types::I32));
        let host = module
            .declare_function("atto_workers_run_one_v1", Linkage::Import, &run)
            .map_err(|e| e.to_string())?;
        for entry in [false, true] {
            let mut ctx = module.make_context();
            if !entry {
                ctx.func.signature.params.push(AbiParam::new(types::I64));
            }
            ctx.func.signature.returns.push(AbiParam::new(if entry {
                types::I32
            } else {
                types::I64
            }));
            let id = module
                .declare_function(
                    if entry { "main" } else { "atto_receive_one_v1" },
                    Linkage::Export,
                    &ctx.func.signature,
                )
                .map_err(|e| e.to_string())?;
            let mut fc = FunctionBuilderContext::new();
            let mut b = FunctionBuilder::new(&mut ctx.func, &mut fc);
            let block = b.create_block();
            b.append_block_params_for_function_params(block);
            b.switch_to_block(block);
            b.seal_block(block);
            let value = if entry {
                let call = module.declare_func_in_func(host, b.func);
                let mode = b.ins().iconst(types::I64, i64::from(self.serial));
                let payload = b.ins().iconst(types::I64, self.input);
                let count = b.ins().iconst(types::I64, self.stages);
                let result = b.ins().call(call, &[mode, payload, count]);
                b.inst_results(result)[0]
            } else {
                // The only caller sends the statically range-checked input above.
                let payload = b.block_params(block)[0];
                let delta = b.ins().iconst(types::I64, self.delta);
                let (value, overflow) = b.ins().sadd_overflow(payload, delta);
                b.ins().trapnz(overflow, TrapCode::INTEGER_OVERFLOW);
                value
            };
            b.ins().return_(&[value]);
            b.finalize(module.target_config());
            module
                .define_function(id, &mut ctx)
                .map_err(|e| e.to_string())?;
        }
        module.finish().emit().map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SOURCE: &str = include_str!("../../tests/fixtures/ordinary-lifecycle.atto");

    #[test]
    fn ordinary_compile_api_and_boundary() {
        assert!(crate::compile(SOURCE).is_ok());
        assert!(crate::compile_with_effect_ir(SOURCE).is_err());
        assert!(parse("// define actor X\npub fnc main(): int {return 42;}")
            .unwrap()
            .is_none());
        assert!(
            parse(&SOURCE.replace("define actor", "define /* outer /* inner */ */ actor"))
                .unwrap()
                .is_some()
        );
        assert!(parse(&SOURCE.replace("41", "9223372036854775806"))
            .unwrap()
            .is_some());
        assert!(parse(&SOURCE.replace("41", "9223372036854775807")).is_err());
    }

    #[test]
    fn reserved_bindings_and_hidden_controls_fail() {
        for word in RESERVED {
            assert!(
                parse(
                    &SOURCE
                        .replace("worker.", &format!("{word}."))
                        .replace("val worker ", &format!("val {word} "))
                )
                .is_err(),
                "{word}"
            );
        }
        for byte in ['\0', '\x1b', '\x7f'] {
            assert!(parse(&format!("//{byte}\n{SOURCE}")).is_err());
        }
    }
}
