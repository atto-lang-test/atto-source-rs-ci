//! Closed actor lifecycle profile. No fallback for unrecognized tokens.
use std::collections::VecDeque;

type Result<T> = std::result::Result<T, &'static str>;
struct Tokens<'a>(VecDeque<&'a str>);
impl<'a> Tokens<'a> {
    fn lex(src: &'a str) -> Result<Self> {
        if src.len() > 65536 || !src.is_ascii() {
            return Err("E_SOURCE");
        }
        let mut tokens = VecDeque::new();
        for line in src.lines() {
            let mut s = line.split_once("//").map_or(line, |p| p.0);
            while !s.is_empty() {
                s = s.trim_start();
                if s.is_empty() {
                    break;
                }
                let n = s
                    .bytes()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == b'_')
                    .count()
                    .max(1);
                tokens.push_back(&s[..n]);
                s = &s[n..];
            }
        }
        Ok(Self(tokens))
    }
    fn next(&mut self) -> Result<&'a str> {
        self.0.pop_front().ok_or("E_END")
    }
    fn accept(&mut self, t: &str) -> bool {
        if self.0.front() == Some(&t) {
            self.0.pop_front();
            true
        } else {
            false
        }
    }
    fn require(&mut self, s: &str) -> Result<()> {
        for t in s.split_ascii_whitespace() {
            if !self.accept(t) {
                return Err("E_UNSUPPORTED_ACTOR_PROFILE");
            }
        }
        Ok(())
    }
    fn name(&mut self) -> Result<&'a str> {
        let s = self.next()?;
        if !s.as_bytes()[0].is_ascii_alphabetic()||"define serial actor receive main end return spawn val with under self await pub async routine supervisor int void workers stdio".split_whitespace().any(|w|w==s){return Err("E_NAME")}
        Ok(s)
    }
    fn number(&mut self) -> Result<i64> {
        let t = self.next()?;
        if t.len() > 1 && t.starts_with('0') {
            return Err("E_LITERAL");
        }
        t.parse().map_err(|_| "E_LITERAL")
    }
}
#[derive(Debug)]
pub struct Plan {
    serial: bool,
    input: i64,
    pub delta: i64,
}
pub fn parse(src: &str) -> Result<Plan> {
    let mut p = Tokens::lex(src)?;
    p.require("define")?;
    let serial = p.accept("serial");
    p.require("actor")?;
    let ty = p.name()?;
    p.require("as receive ( ActorMail < int >")?;
    let mail = p.name()?;
    p.require(") : void { self . send (")?;
    if p.name()? != mail {
        return Err("E_MAIL");
    }
    p.require(". value +")?;
    let delta = p.number()?;
    p.require(") ; self . end ( ) ; return ; } end pub async routine main ( ) : void { val")?;
    let worker = p.name()?;
    p.require("= spawn")?;
    if p.name()? != ty {
        return Err("E_ACTOR");
    }
    p.require("( )")?;
    if p.accept("under") {
        p.require("workers")?
    } else if p.accept("with") {
        p.require("{ supervisor = workers ; }")?
    } else {
        return Err("E_SUPERVISOR_REQUIRED");
    }
    p.require("; await")?;
    p.require(worker)?;
    p.require(". get_ready ( ) ;")?;
    p.require(worker)?;
    p.require(". send (")?;
    let input = p.number()?;
    input.checked_add(delta).ok_or("E_OVERFLOW")?;
    p.require(") ; val")?;
    let reply = p.name()?;
    if reply == worker {
        return Err("E_DUPLICATE");
    }
    p.require("= ( await")?;
    p.require(worker)?;
    p.require(". outputs . next ( ) ) . value . unwrap ( ) ; stdio . stdout . write (")?;
    p.require(reply)?;
    p.require(". value ) ; await")?;
    p.require(worker)?;
    p.require(". get_done ( ) ; return ; }")?;
    if !p.0.is_empty() {
        return Err("E_TRAILING");
    }
    Ok(Plan {
        serial,
        input,
        delta,
    })
}

impl Plan {
    pub fn scalar(&self) -> String {
        format!(
            "pub fnc main(int payload): int {{ return payload + {}; }}",
            self.delta
        )
    }
    pub fn entry(&self) -> String {
        format!(
            "const SERIAL:bool={}; const INPUT:i64={}; const DELTA:i64={};",
            self.serial, self.input, self.delta
        )
    }
}
#[test]
fn strict() {
    let src = include_str!("ordinary.atto");
    for (before, after) in [
        (" under workers", ""),
        ("under workers", "under unknown"),
        ("under workers", "under workers under workers"),
        ("mail.value", "other.value"),
        ("reply.value", "worker.value"),
        ("41", "9223372036854775807"),
        ("A1()", "Ghost()"),
        ("get_ready", "get_done"),
        ("self.end();", ""),
    ] {
        assert!(parse(&src.replace(before, after)).is_err(), "{after}")
    }
    assert!(parse(&format!("{src} garbage")).is_err());
    assert!(!parse(src).unwrap().serial);
    assert!(parse(include_str!("serial.atto")).unwrap().serial);
}

#[test]
fn source_limits_and_binding() {
    let s = include_str!("ordinary.atto");
    for invalid in [
        s.replace(
            "under workers",
            "with { supervisor = workers; supervisor = workers; }",
        ),
        s.replace("worker.send", "other.send"),
        s.replace("41", "0041"),
        s.replace("41", "9223372036854775808"),
        s.replace("A1()", "A1() under workers under workers"),
        " ".repeat(65537),
    ] {
        assert!(parse(&invalid).is_err());
    }
    let p = parse(&s.replace("41", "9223372036854775806")).unwrap();
    assert!(p.entry().contains("9223372036854775806"));
    assert!(p.scalar().contains("payload + 1;"));
}
