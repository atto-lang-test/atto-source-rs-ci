//! Typed nominal source frontend for native synchronous roots.
//! Owned record and shared-reference types retain their declaration identity.
//! All guest expressions are lowered to a typed graph before native emission.
use crate::functional_pipelines::{LinkedImportKind, LinkedUnit};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

const MAX_SOURCE: usize = 64 * 1024;
const MAX_TOKENS: usize = 32768;
const MAX_DEPTH: usize = 48;
const MAX_FIELDS: usize = 16;
const MAX_FUNCTIONS: usize = 512;
const MAX_CLASSES: usize = 512;
const MAX_LOCALS: usize = 256;

fn error(detail: impl std::fmt::Display) -> String {
    format!("E_NOMINAL_SOURCE: {detail}")
}

fn lex(source: &str) -> Result<Vec<String>, String> {
    use crate::frontend::{line_break_width, quoted_source, skip_block_comment};
    if source.len() > MAX_SOURCE {
        return Err(error("source limit"));
    }
    crate::frontend::reject_source_unicode_controls(source)?;
    let bytes = source.as_bytes();
    let mut tokens = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let newline = line_break_width(bytes, at);
        if newline != 0 {
            at += newline;
            continue;
        }
        if bytes[at].is_ascii_whitespace() {
            at += 1;
            continue;
        }
        if bytes[at..].starts_with(b"//") {
            while at < bytes.len() && line_break_width(bytes, at) == 0 {
                at += 1;
            }
            continue;
        }
        if bytes[at..].starts_with(b"/*") {
            at = skip_block_comment(bytes, at)?;
            continue;
        }
        if tokens.len() == MAX_TOKENS {
            return Err(error("token limit"));
        }
        let begin = at;
        if matches!(bytes[at], b'\'' | b'"') {
            at = quoted_source::scan_quoted(source, at)?;
        } else if bytes[at].is_ascii_alphabetic() || bytes[at] == b'_' {
            at += 1;
            while at < bytes.len() && (bytes[at].is_ascii_alphanumeric() || bytes[at] == b'_') {
                at += 1;
            }
            if matches!(&source[begin..at], "borrow" | "share" | "take" | "copy")
                && bytes.get(at) == Some(&b'!')
                && bytes.get(at + 1) != Some(&b'=')
            {
                at += 1;
            }
        } else if bytes[at].is_ascii_digit() {
            at += 1;
            while at < bytes.len() && (bytes[at].is_ascii_digit() || bytes[at] == b'_') {
                at += 1;
            }
        } else if ["->", "<-", "==", "!=", "<=", ">=", "&&", "||", "++"]
            .iter()
            .any(|op| source[at..].starts_with(op))
        {
            at += 2;
        } else if b"(){}[]:;,<>.+-*/!?=^".contains(&bytes[at]) {
            at += 1;
        } else {
            return Err(error(format!("unexpected lexical token at byte {at}")));
        }
        tokens.push(source[begin..at].to_owned());
    }
    tokens.push("<eof>".into());
    Ok(tokens)
}

#[derive(Clone, Debug)]
struct TypeSyntax {
    name: Vec<String>,
    args: Vec<TypeSyntax>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Loan {
    Borrow,
    BorrowMut,
    Take,
    Default,
}
#[derive(Clone)]
struct Parameter {
    name: String,
    ty: TypeSyntax,
    loan: Loan,
}

#[derive(Clone)]
struct RawField {
    name: String,
    ty: TypeSyntax,
    public: bool,
    mutable: bool,
    init: Option<Expr>,
}
#[derive(Clone)]
struct RawClass {
    name: String,
    public: bool,
    fields: Vec<RawField>,
    methods: Vec<RawFunction>,
}
#[derive(Clone)]
struct RawFunction {
    name: String,
    public: bool,
    params: Vec<Parameter>,
    result: TypeSyntax,
    body: Vec<Stmt>,
}

#[derive(Clone, Debug)]
enum Expr {
    Int(i64),
    Bool(bool),
    Text(String),
    Name(String),
    Member(Box<Expr>, String),
    Call(Box<Expr>, Vec<Expr>),
    New(TypeSyntax, Vec<Expr>),
    Prefix(String, Box<Expr>),
    Binary(String, Box<Expr>, Box<Expr>),
    Choose(Box<Expr>, Box<Expr>, Box<Expr>),
}
#[derive(Clone)]
enum Stmt {
    Let(String, Option<TypeSyntax>, Expr),
    Return(Option<Expr>),
    If(Expr, Vec<Stmt>, Vec<Stmt>),
    Eval(Expr),
}

struct RawUnit {
    namespace: Option<String>,
    module: Option<(String, bool)>,
    classes: Vec<RawClass>,
    functions: Vec<RawFunction>,
    imports: HashMap<String, usize>,
}
struct Parser {
    tokens: Vec<String>,
    at: usize,
}
impl Parser {
    fn new(source: &str) -> Result<Self, String> {
        Ok(Self {
            tokens: lex(source)?,
            at: 0,
        })
    }
    fn peek(&self) -> &str {
        &self.tokens[self.at]
    }
    fn eat(&mut self, token: &str) -> bool {
        if self.peek() == token {
            self.at += 1;
            true
        } else {
            false
        }
    }
    fn need(&mut self, token: &str) -> Result<(), String> {
        if self.eat(token) {
            Ok(())
        } else {
            Err(error(format!(
                "expected {token}, found {} (token {})",
                self.peek(),
                self.at
            )))
        }
    }
    fn name(&mut self) -> Result<String, String> {
        let value = self.peek();
        if !value
            .as_bytes()
            .first()
            .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
            || !value
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_')
            || matches!(
                value,
                "define"
                    | "module"
                    | "class"
                    | "actor"
                    | "as"
                    | "end"
                    | "pub"
                    | "fnc"
                    | "routine"
                    | "return"
                    | "if"
                    | "do"
                    | "else"
                    | "elif"
                    | "fi"
                    | "let"
                    | "val"
                    | "final"
                    | "new"
                    | "mut"
                    | "true"
                    | "false"
                    | "is"
                    | "eq"
                    | "neq"
                    | "constructor"
            )
        {
            return Err(error(format!("expected identifier, found {value}")));
        }
        let result = value.to_owned();
        self.at += 1;
        Ok(result)
    }
    fn path(&mut self) -> Result<Vec<String>, String> {
        let mut name = vec![self.name()?];
        while self.eat(".") {
            if name.len() == 8 {
                return Err(error("qualified name limit"));
            }
            name.push(self.name()?);
        }
        Ok(name)
    }
    fn ty(&mut self, depth: usize) -> Result<TypeSyntax, String> {
        if depth > MAX_DEPTH {
            return Err(error("type nesting limit"));
        }
        let name = self.path()?;
        let mut args = Vec::new();
        if self.eat("<") {
            loop {
                if args.len() == 4 {
                    return Err(error("type argument limit"));
                }
                args.push(self.ty(depth + 1)?);
                if !self.eat(",") {
                    break;
                }
            }
            self.need(">")?;
        }
        Ok(TypeSyntax { name, args })
    }
    fn parameters(&mut self) -> Result<Vec<Parameter>, String> {
        self.need("(")?;
        let mut params = Vec::new();
        if self.peek() != ")" {
            loop {
                let loan = if self.eat("borrow!") {
                    if self.eat("mut") {
                        Loan::BorrowMut
                    } else {
                        Loan::Borrow
                    }
                } else if self.eat("mut") {
                    Loan::BorrowMut
                } else if self.eat("take!") {
                    Loan::Take
                } else {
                    Loan::Default
                };
                let ty = self.ty(0)?;
                let name = self.name()?;
                params.push(Parameter { name, ty, loan });
                if params.len() > MAX_FIELDS {
                    return Err(error("parameter limit"));
                }
                if !self.eat(",") {
                    break;
                }
            }
        }
        self.need(")")?;
        Ok(params)
    }
    fn arguments(&mut self, depth: usize) -> Result<Vec<Expr>, String> {
        self.need("(")?;
        let mut args = Vec::new();
        if self.peek() != ")" {
            loop {
                args.push(self.expr(0, depth + 1)?);
                if args.len() > MAX_FIELDS {
                    return Err(error("argument limit"));
                }
                if !self.eat(",") {
                    break;
                }
            }
        }
        self.need(")")?;
        Ok(args)
    }
    fn expr(&mut self, precedence: u8, depth: usize) -> Result<Expr, String> {
        if depth > MAX_DEPTH {
            return Err(error("expression nesting limit"));
        }
        let mut value = if self.eat("(") {
            let result = self.expr(0, depth + 1)?;
            self.need(")")?;
            result
        } else if self.eat("new") {
            let ty = self.ty(0)?;
            Expr::New(ty, self.arguments(depth + 1)?)
        } else if matches!(
            self.peek(),
            "!" | "not" | "-" | "share!" | "take!" | "copy!" | "borrow!" | "mut"
        ) {
            let mut op = self.peek().to_owned();
            self.at += 1;
            if op == "borrow!" && self.eat("mut") {
                op = "borrow! mut".into();
            }
            Expr::Prefix(op, Box::new(self.expr(8, depth + 1)?))
        } else if self.eat("true") {
            Expr::Bool(true)
        } else if self.eat("false") {
            Expr::Bool(false)
        } else if self.peek().starts_with(['"', '\'']) {
            let text = crate::frontend::quoted_source::decode_ordinary(self.peek())?;
            self.at += 1;
            Expr::Text(text)
        } else if self
            .peek()
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_digit)
        {
            let text = crate::frontend::integer_digits(self.peek())?;
            let value = text.parse().map_err(|_| error("integer literal"))?;
            self.at += 1;
            Expr::Int(value)
        } else {
            Expr::Name(self.name()?)
        };
        let mut chain = 0;
        loop {
            chain += 1;
            if chain > MAX_DEPTH {
                return Err(error("expression chain limit"));
            }
            if self.eat(".") {
                value = Expr::Member(Box::new(value), self.name()?);
                continue;
            }
            if self.peek() == "(" {
                value = Expr::Call(Box::new(value), self.arguments(depth + 1)?);
                continue;
            }
            if precedence == 0 && self.eat("?") {
                let yes = self.expr(0, depth + 1)?;
                self.need(":")?;
                let no = self.expr(0, depth + 1)?;
                value = Expr::Choose(Box::new(value), Box::new(yes), Box::new(no));
                continue;
            }
            let level = match self.peek() {
                "||" | "or" => 1,
                "&&" | "and" => 2,
                "==" | "!=" | "eq" | "neq" | "is" => 3,
                "<" | "<=" | ">" | ">=" => 4,
                "+" | "-" => 5,
                "*" | "/" => 6,
                _ => break,
            };
            if level < precedence {
                break;
            }
            let op = self.peek().to_owned();
            self.at += 1;
            let rhs = self.expr(level + 1, depth + 1)?;
            value = Expr::Binary(op, Box::new(value), Box::new(rhs));
        }
        Ok(value)
    }
    fn branch(&mut self, depth: usize) -> Result<Stmt, String> {
        let condition = self.expr(0, 0)?;
        if self.eat("do") {
            let yes = self.statements(&["elif", "else", "fi"], depth + 1)?;
            let no = if self.eat("elif") {
                vec![self.branch(depth + 1)?]
            } else if self.eat("else") {
                let no = self.statements(&["fi"], depth + 1)?;
                self.need("fi")?;
                no
            } else {
                self.need("fi")?;
                Vec::new()
            };
            Ok(Stmt::If(condition, yes, no))
        } else {
            self.need("{")?;
            let yes = self.statements(&["}"], depth + 1)?;
            self.need("}")?;
            let no = if self.eat("else") {
                self.need("{")?;
                let no = self.statements(&["}"], depth + 1)?;
                self.need("}")?;
                no
            } else {
                Vec::new()
            };
            Ok(Stmt::If(condition, yes, no))
        }
    }
    fn statements(&mut self, terminators: &[&str], depth: usize) -> Result<Vec<Stmt>, String> {
        if depth > MAX_DEPTH {
            return Err(error("statement nesting limit"));
        }
        let mut body = Vec::new();
        while !terminators.contains(&self.peek()) {
            if body.len() == MAX_LOCALS {
                return Err(error("statement limit"));
            }
            let statement = if self.eat("val") || self.eat("const") {
                let inferred = self.tokens.get(self.at + 1).is_some_and(|next| next == "=");
                let ty = if inferred { None } else { Some(self.ty(0)?) };
                let name = self.name()?;
                self.need("=")?;
                let value = self.expr(0, 0)?;
                self.need(";")?;
                Stmt::Let(name, ty, value)
            } else if self.eat("return") || self.eat("^") {
                let value = if self.peek() == ";" {
                    None
                } else {
                    Some(self.expr(0, 0)?)
                };
                self.need(";")?;
                Stmt::Return(value)
            } else if self.eat("if") {
                self.branch(depth)?
            } else {
                let expr = self.expr(0, 0)?;
                self.need(";")?;
                Stmt::Eval(expr)
            };
            body.push(statement);
        }
        Ok(body)
    }
    fn function(&mut self, name: String, public: bool) -> Result<RawFunction, String> {
        let params = self.parameters()?;
        if !self.eat(":") {
            self.need("->")?;
        }
        let result = self.ty(0)?;
        let body = if self.eat("{") {
            let body = self.statements(&["}"], 0)?;
            self.need("}")?;
            body
        } else {
            self.need("->")?;
            let value = self.expr(0, 0)?;
            self.need(";")?;
            vec![Stmt::Return(Some(value))]
        };
        Ok(RawFunction {
            name,
            public,
            params,
            result,
            body,
        })
    }
    fn class(&mut self, public: bool) -> Result<RawClass, String> {
        let name = self.name()?;
        self.need("as")?;
        let mut fields = Vec::new();
        let mut methods = Vec::new();
        while !self.eat("end") {
            let member_public = self.eat("pub");
            if matches!(self.peek(), "val" | "final" | "let") {
                let mutable = self.eat("let");
                if !mutable {
                    self.at += 1;
                }
                let mutable = self.eat("mut") || mutable;
                let ty = self.ty(0)?;
                let field = self.name()?;
                let init = if self.eat("=") {
                    Some(self.expr(0, 0)?)
                } else {
                    None
                };
                self.need(";")?;
                if fields.len() == MAX_FIELDS {
                    return Err(error("class field limit"));
                }
                fields.push(RawField {
                    name: field,
                    ty,
                    public: member_public,
                    mutable,
                    init,
                });
            } else {
                self.eat("fnc");
                let method = self.name()?;
                methods.push(self.function(method, member_public)?);
                if methods.len() >= MAX_FUNCTIONS {
                    return Err(error("method limit"));
                }
            }
        }
        Ok(RawClass {
            name,
            public,
            fields,
            methods,
        })
    }
    fn unit(mut self, module: bool) -> Result<RawUnit, String> {
        let namespace = if self.eat("namespace") {
            let value = self.path()?.join(".");
            self.need(";")?;
            Some(value)
        } else {
            None
        };
        let module = if module {
            self.need("define")?;
            let public = self.eat("pub");
            self.need("module")?;
            let name = self.name()?;
            self.need("as")?;
            Some((name, public))
        } else {
            None
        };
        let mut classes = Vec::new();
        let mut functions = Vec::new();
        let terminator = if module.is_some() { "end" } else { "<eof>" };
        while self.peek() != terminator {
            let mut public = self.eat("pub");
            if self.eat("define") {
                public |= self.eat("pub");
                self.need("class")?;
                classes.push(self.class(public)?);
            } else if self.eat("class") {
                classes.push(self.class(public)?);
            } else {
                if !self.eat("fnc") {
                    self.need("routine")?;
                }
                let name = self.name()?;
                functions.push(self.function(name, public)?);
            }
            if functions.len() + classes.len() > MAX_FUNCTIONS {
                return Err(error("declaration limit"));
            }
        }
        if module.is_some() {
            self.need("end")?;
        }
        self.need("<eof>")?;
        Ok(RawUnit {
            namespace,
            module,
            classes,
            functions,
            imports: HashMap::new(),
        })
    }
}

#[derive(Default)]
struct ModuleGraph {
    units: Vec<RawUnit>,
    paths: HashMap<PathBuf, usize>,
}
impl ModuleGraph {
    fn imported(&mut self, unit: &LinkedUnit) -> Result<usize, String> {
        if unit.kind != LinkedImportKind::Module || unit.compiler_owned {
            return Err(error("nominal module imports only"));
        }
        let path = unit
            .source_identity
            .as_ref()
            .ok_or_else(|| error("missing resolved source identity"))?;
        if let Some(index) = self.paths.get(path).copied() {
            Self::validate_export(&self.units[index], unit)?;
            return Ok(index);
        }
        let mut parsed = Parser::new(&unit.source)?.unit(true)?;
        Self::validate_export(&parsed, unit)?;
        parsed.imports = self.imports(&unit.imports)?;
        let index = self.units.len();
        self.units.push(parsed);
        self.paths.insert(path.clone(), index);
        Ok(index)
    }
    fn validate_export(parsed: &RawUnit, unit: &LinkedUnit) -> Result<(), String> {
        if parsed
            .module
            .as_ref()
            .is_none_or(|(name, public)| name != &unit.exported_name || !public)
        {
            return Err(error("module is missing or private"));
        }
        if unit
            .expected_namespace
            .as_ref()
            .is_some_and(|expected| parsed.namespace.as_ref() != Some(expected))
        {
            return Err(error("package namespace mismatch"));
        }
        Ok(())
    }
    fn imports(&mut self, imports: &[LinkedUnit]) -> Result<HashMap<String, usize>, String> {
        let mut bindings = HashMap::new();
        for unit in imports {
            let index = self.imported(unit)?;
            if bindings.insert(unit.local_name.clone(), index).is_some() {
                return Err(error("duplicate module binding"));
            }
        }
        Ok(bindings)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Ty {
    Int,
    Bool,
    Text,
    Void,
    Class(usize),
    Shared(usize),
}
impl Ty {
    fn owner(self) -> bool {
        matches!(self, Self::Class(_) | Self::Shared(_))
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Access {
    Copy,
    Own,
    Read,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Unary {
    Not,
    Negate,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Binary {
    Add,
    Sub,
    Mul,
    Div,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Concat,
    TextEq,
    TextNe,
}
pub(crate) enum Value {
    Int(i64),
    Text(String),
    Local(usize),
    Unary(Unary, Box<Value>),
    Binary(Binary, Box<Value>, Box<Value>),
    Choose(Box<Value>, Box<Value>, Box<Value>),
    New(usize, Vec<Value>),
    Field(usize, usize, Box<Value>),
    Call(usize, Vec<Value>),
    Replace(Box<Value>, Box<Value>, Box<Value>),
}
pub(crate) enum Instruction {
    Let(usize, Value),
    Return(Option<Value>),
    If(Value, Vec<Instruction>, Vec<Instruction>),
    Eval(Value),
}
pub(crate) struct Function {
    pub(crate) parameters: usize,
    pub(crate) locals: usize,
    pub(crate) body: Vec<Instruction>,
}
pub(crate) struct Program {
    pub(crate) functions: Vec<Function>,
    pub(crate) entry: usize,
    pub(crate) uses_text: bool,
}
struct TypedValue {
    ty: Ty,
    access: Access,
    value: Value,
}
impl TypedValue {
    fn plain(ty: Ty, value: Value) -> Self {
        Self {
            ty,
            access: Access::Copy,
            value,
        }
    }
    fn owned(ty: Ty, value: Value) -> Self {
        Self {
            ty,
            access: Access::Own,
            value,
        }
    }
    fn borrowed(ty: Ty, value: Value) -> Self {
        Self {
            ty,
            access: if ty.owner() {
                Access::Read
            } else {
                Access::Copy
            },
            value,
        }
    }
    fn expect(self, expected: Ty, own: bool) -> Result<Value, String> {
        if self.ty != expected || (own && expected.owner() && self.access != Access::Own) {
            return Err(error(format!(
                "type/ownership mismatch: expected {expected:?}, found {:?}",
                self.ty
            )));
        }
        Ok(self.value)
    }
}
#[derive(Clone)]
struct Field {
    name: String,
    ty: Ty,
    public: bool,
    mutable: bool,
    init: Option<Expr>,
}
struct Class {
    public: bool,
    fields: Vec<Field>,
}
#[derive(Clone)]
struct Formal {
    name: String,
    ty: Ty,
    loan: Loan,
}
struct Signature {
    unit: usize,
    owner: Option<usize>,
    public: bool,
    params: Vec<Formal>,
    result: Ty,
    body: Vec<Stmt>,
}
struct Declarations {
    units: Vec<RawUnit>,
    classes: Vec<Class>,
    class_names: HashMap<(usize, String), usize>,
    functions: Vec<Signature>,
    function_names: HashMap<(usize, String), usize>,
    method_names: HashMap<(usize, String), usize>,
}
impl Declarations {
    fn resolve_type(&self, unit: usize, ty: &TypeSyntax) -> Result<Ty, String> {
        if let [name] = ty.name.as_slice() {
            if name == "Shared" {
                let [payload] = ty.args.as_slice() else {
                    return Err(error("Shared requires one nominal payload"));
                };
                let Ty::Class(index) = self.resolve_type(unit, payload)? else {
                    return Err(error("Shared payload must be a class"));
                };
                return Ok(Ty::Shared(index));
            }
            if ty.args.is_empty() {
                let primitive = match name.as_str() {
                    "int" => Some(Ty::Int),
                    "bool" | "boolean" => Some(Ty::Bool),
                    "String" | "string" => Some(Ty::Text),
                    "void" => Some(Ty::Void),
                    _ => None,
                };
                if let Some(ty) = primitive {
                    return Ok(ty);
                }
            }
        }
        if !ty.args.is_empty() {
            return Err(error("generic type has no nominal lowering"));
        }
        let (owner, name) = match ty.name.as_slice() {
            [name] => (unit, name),
            [module, name] => (
                *self.units[unit]
                    .imports
                    .get(module)
                    .ok_or_else(|| error("unknown module qualifier"))?,
                name,
            ),
            _ => return Err(error("unsupported nominal type path")),
        };
        let class = *self
            .class_names
            .get(&(owner, name.clone()))
            .ok_or_else(|| error(format!("unknown class {name}")))?;
        if owner != unit && !self.classes[class].public {
            return Err(error(format!("private class {name}")));
        }
        Ok(Ty::Class(class))
    }
    fn frozen(&self, index: usize) -> bool {
        fn visit(
            declarations: &Declarations,
            index: usize,
            visiting: &mut HashSet<usize>,
            known: &mut HashMap<usize, bool>,
        ) -> bool {
            if let Some(value) = known.get(&index) {
                return *value;
            }
            if visiting.len() == MAX_DEPTH || !visiting.insert(index) {
                return false;
            }
            let result = declarations.classes[index].fields.iter().all(|field| {
                !field.mutable
                    && match field.ty {
                        Ty::Class(child) | Ty::Shared(child) => {
                            visit(declarations, child, visiting, known)
                        }
                        Ty::Int | Ty::Bool | Ty::Text => true,
                        Ty::Void => false,
                    }
            });
            visiting.remove(&index);
            known.insert(index, result);
            result
        }
        visit(self, index, &mut HashSet::new(), &mut HashMap::new())
    }
    fn validate_frozen_type(&self, ty: Ty) -> Result<(), String> {
        if let Ty::Shared(payload) = ty
            && !self.frozen(payload)
        {
            return Err(error("mutable Shared payload"));
        }
        Ok(())
    }
    fn register_function(
        &mut self,
        unit: usize,
        owner: Option<usize>,
        function: RawFunction,
    ) -> Result<(), String> {
        if self.functions.len() == MAX_FUNCTIONS {
            return Err(error("function graph limit"));
        }
        let mut params = Vec::new();
        if let Some(class) = owner {
            params.push(Formal {
                name: "self".into(),
                ty: Ty::Class(class),
                loan: Loan::Borrow,
            });
        }
        let mut names = params
            .iter()
            .map(|p| p.name.clone())
            .collect::<HashSet<_>>();
        for param in function.params {
            let ty = self.resolve_type(unit, &param.ty)?;
            if ty == Ty::Void
                || param.loan == Loan::BorrowMut
                || (!ty.owner() && param.loan != Loan::Default)
            {
                return Err(error("unsupported parameter ownership"));
            }
            self.validate_frozen_type(ty)?;
            if !names.insert(param.name.clone()) {
                return Err(error("duplicate parameter"));
            }
            let loan = if ty.owner() && param.loan == Loan::Default {
                Loan::Borrow
            } else {
                param.loan
            };
            params.push(Formal {
                name: param.name,
                ty,
                loan,
            });
        }
        let result = self.resolve_type(unit, &function.result)?;
        self.validate_frozen_type(result)?;
        let index = self.functions.len();
        let inserted = if let Some(class) = owner {
            self.method_names.insert((class, function.name), index)
        } else {
            self.function_names.insert((unit, function.name), index)
        };
        if inserted.is_some() {
            return Err(error("duplicate callable"));
        }
        self.functions.push(Signature {
            unit,
            owner,
            public: function.public,
            params,
            result,
            body: function.body,
        });
        Ok(())
    }
    fn build(units: Vec<RawUnit>) -> Result<Self, String> {
        let mut result = Self {
            units,
            classes: Vec::new(),
            class_names: HashMap::new(),
            functions: Vec::new(),
            function_names: HashMap::new(),
            method_names: HashMap::new(),
        };
        for (unit, module) in result.units.iter().enumerate() {
            for class in &module.classes {
                let id = result.classes.len();
                if id == MAX_CLASSES {
                    return Err(error("nominal class graph limit"));
                }
                if result
                    .class_names
                    .insert((unit, class.name.clone()), id)
                    .is_some()
                {
                    return Err(error("duplicate class"));
                }
                result.classes.push(Class {
                    public: class.public,
                    fields: Vec::new(),
                });
            }
        }
        for unit in 0..result.units.len() {
            for class in result.units[unit].classes.clone() {
                let id = result.class_names[&(unit, class.name.clone())];
                let mut fields = Vec::new();
                let mut names = HashSet::new();
                for field in class.fields {
                    let ty = result.resolve_type(unit, &field.ty)?;
                    if ty == Ty::Void || !names.insert(field.name.clone()) {
                        return Err(error("invalid class field"));
                    }
                    fields.push(Field {
                        name: field.name,
                        ty,
                        public: field.public,
                        mutable: field.mutable,
                        init: field.init,
                    });
                }
                result.classes[id].fields = fields;
            }
        }
        for class in &result.classes {
            for field in &class.fields {
                result.validate_frozen_type(field.ty)?;
                if let Some(init) = &field.init {
                    let actual = match init {
                        Expr::Int(_) => Ty::Int,
                        Expr::Bool(_) => Ty::Bool,
                        Expr::Text(_) => Ty::Text,
                        _ => return Err(error("nonconstant field initializer")),
                    };
                    if actual != field.ty {
                        return Err(error("field initializer type mismatch"));
                    }
                }
            }
        }
        for unit in 0..result.units.len() {
            for function in result.units[unit].functions.clone() {
                result.register_function(unit, None, function)?;
            }
            for class in result.units[unit].classes.clone() {
                let id = result.class_names[&(unit, class.name)];
                for method in class.methods {
                    result.register_function(unit, Some(id), method)?;
                }
            }
        }
        Ok(result)
    }
}

#[derive(Clone)]
struct Binding {
    ty: Ty,
    access: Access,
    index: usize,
    moved: bool,
}
type Scope = HashMap<String, Binding>;
struct Checker<'a> {
    declarations: &'a Declarations,
    signature: &'a Signature,
    locals: usize,
    uses_text: bool,
    temporary_loans: HashSet<usize>,
}
impl Checker<'_> {
    fn bind(
        &mut self,
        scope: &mut Scope,
        name: String,
        ty: Ty,
        access: Access,
    ) -> Result<usize, String> {
        if self.locals >= MAX_LOCALS
            || scope.contains_key(&name)
            || self.declarations.units[self.signature.unit]
                .imports
                .contains_key(&name)
        {
            return Err(error("duplicate, shadowed or excessive local"));
        }
        let index = self.locals;
        self.locals += 1;
        scope.insert(
            name,
            Binding {
                ty,
                access,
                index,
                moved: false,
            },
        );
        Ok(index)
    }
    fn local<'a>(scope: &'a Scope, name: &str) -> Result<&'a Binding, String> {
        let binding = scope
            .get(name)
            .ok_or_else(|| error(format!("unbound name {name}")))?;
        if binding.moved {
            return Err(error(format!("use after move: {name}")));
        }
        Ok(binding)
    }
    fn consume(&self, scope: &mut Scope, name: &str) -> Result<TypedValue, String> {
        let binding = Self::local(scope, name)?.clone();
        if !binding.ty.owner()
            || binding.access != Access::Own
            || self.temporary_loans.contains(&binding.index)
        {
            return Err(error("take requires an owner"));
        }
        scope.get_mut(name).expect("checked binding").moved = true;
        Ok(TypedValue::owned(binding.ty, Value::Local(binding.index)))
    }
    fn expression(&mut self, scope: &mut Scope, expr: &Expr) -> Result<TypedValue, String> {
        let result = match expr {
            Expr::Int(n) => TypedValue::plain(Ty::Int, Value::Int(*n)),
            Expr::Bool(n) => TypedValue::plain(Ty::Bool, Value::Int(i64::from(*n))),
            Expr::Text(s) => TypedValue::plain(Ty::Text, Value::Text(s.clone())),
            Expr::Name(name) => {
                let local = Self::local(scope, name)?;
                if local.ty.owner() {
                    self.temporary_loans.insert(local.index);
                }
                TypedValue::borrowed(local.ty, Value::Local(local.index))
            }
            Expr::Member(receiver, name) => {
                let receiver = self.expression(scope, receiver)?;
                let class = match receiver.ty {
                    Ty::Class(id) | Ty::Shared(id) => id,
                    _ => return Err(error("field receiver must be nominal")),
                };
                let (index, field) = self.declarations.classes[class]
                    .fields
                    .iter()
                    .enumerate()
                    .find(|(_, field)| field.name == *name)
                    .ok_or_else(|| error(format!("unknown field {name}")))?;
                if !field.public && self.signature.owner != Some(class) {
                    return Err(error("private field"));
                }
                if receiver.access == Access::Own && field.ty.owner() {
                    return Err(error("loan from temporary record"));
                }
                TypedValue::borrowed(
                    field.ty,
                    Value::Field(class, index, Box::new(receiver.value)),
                )
            }
            Expr::New(ty, arguments) => {
                let ty = self.declarations.resolve_type(self.signature.unit, ty)?;
                let Ty::Class(class) = ty else {
                    return Err(error("new requires nominal class"));
                };
                let fields = self.declarations.classes[class].fields.clone();
                let expected = fields.iter().filter(|f| f.init.is_none()).count();
                if arguments.len() != expected {
                    return Err(error("constructor arity mismatch"));
                }
                let mut actuals = arguments.iter();
                let mut values = Vec::new();
                for field in fields {
                    let value = if let Some(initial) = field.init {
                        // Initialized fields are declaration-scoped constants in this profile.
                        if !matches!(initial, Expr::Int(_) | Expr::Bool(_) | Expr::Text(_)) {
                            return Err(error("nonconstant field initializer"));
                        }
                        self.expression(scope, &initial)?
                    } else {
                        self.expression(scope, actuals.next().expect("checked arity"))?
                    };
                    values.push(value.expect(field.ty, true)?);
                }
                TypedValue::owned(ty, Value::New(class, values))
            }
            Expr::Prefix(op, operand) => match op.as_str() {
                "take!" => {
                    let Expr::Name(name) = operand.as_ref() else {
                        return Err(error("take requires a local owner place"));
                    };
                    self.consume(scope, name)?
                }
                "share!" => {
                    let mut inner = match operand.as_ref() {
                        Expr::Name(name)
                            if matches!(Self::local(scope, name)?.ty, Ty::Class(_)) =>
                        {
                            self.consume(scope, name)?
                        }
                        _ => self.expression(scope, operand)?,
                    };
                    let class = match inner.ty {
                        Ty::Shared(class) => class,
                        Ty::Class(class) => {
                            if inner.access != Access::Own {
                                let Expr::Name(name) = operand.as_ref() else {
                                    return Err(error("share requires a unique owner"));
                                };
                                inner = self.consume(scope, name)?;
                            }
                            class
                        }
                        _ => return Err(error("share requires a nominal object")),
                    };
                    if !self.declarations.frozen(class) {
                        return Err(error("Shared payload must be deeply immutable"));
                    }
                    TypedValue::owned(Ty::Shared(class), inner.value)
                }
                "borrow!" => {
                    let inner = self.expression(scope, operand)?;
                    if !inner.ty.owner() {
                        return Err(error("borrow requires an object"));
                    }
                    TypedValue::borrowed(inner.ty, inner.value)
                }
                "copy!" => {
                    let inner = self.expression(scope, operand)?;
                    if inner.ty.owner() {
                        return Err(error("object copy requires typed copy lowering"));
                    }
                    inner
                }
                "!" | "not" => TypedValue::plain(
                    Ty::Bool,
                    Value::Unary(
                        Unary::Not,
                        Box::new(self.expression(scope, operand)?.expect(Ty::Bool, false)?),
                    ),
                ),
                "-" => TypedValue::plain(
                    Ty::Int,
                    Value::Unary(
                        Unary::Negate,
                        Box::new(self.expression(scope, operand)?.expect(Ty::Int, false)?),
                    ),
                ),
                _ => return Err(error("mutable loan or unsupported prefix")),
            },
            Expr::Binary(op, left, right) => {
                let lhs = self.expression(scope, left)?;
                let before_right = scope.clone();
                let rhs = self.expression(scope, right)?;
                if lhs.ty != rhs.ty {
                    return Err(error("binary operand type mismatch"));
                }
                let (operation, ty) = match (op.as_str(), lhs.ty) {
                    ("is", Ty::Shared(_)) => (Binary::Eq, Ty::Bool),
                    ("==" | "eq", Ty::Int | Ty::Bool) => (Binary::Eq, Ty::Bool),
                    ("!=" | "neq", Ty::Int | Ty::Bool) => (Binary::Ne, Ty::Bool),
                    ("==" | "eq", Ty::Text) => (Binary::TextEq, Ty::Bool),
                    ("!=" | "neq", Ty::Text) => (Binary::TextNe, Ty::Bool),
                    ("+", Ty::Text) => (Binary::Concat, Ty::Text),
                    ("+", Ty::Int) => (Binary::Add, Ty::Int),
                    ("-", Ty::Int) => (Binary::Sub, Ty::Int),
                    ("*", Ty::Int) => (Binary::Mul, Ty::Int),
                    ("/", Ty::Int) => (Binary::Div, Ty::Int),
                    ("<", Ty::Int) => (Binary::Lt, Ty::Bool),
                    ("<=", Ty::Int) => (Binary::Le, Ty::Bool),
                    (">", Ty::Int) => (Binary::Gt, Ty::Bool),
                    (">=", Ty::Int) => (Binary::Ge, Ty::Bool),
                    ("&&" | "and", Ty::Bool) => (Binary::And, Ty::Bool),
                    ("||" | "or", Ty::Bool) => (Binary::Or, Ty::Bool),
                    _ => return Err(error(format!("invalid operator {op} for {:?}", lhs.ty))),
                };
                if matches!(operation, Binary::And | Binary::Or) {
                    Self::merge_moves(scope, &before_right);
                }
                TypedValue::plain(
                    ty,
                    Value::Binary(operation, Box::new(lhs.value), Box::new(rhs.value)),
                )
            }
            Expr::Choose(condition, yes, no) => {
                let condition = self.expression(scope, condition)?.expect(Ty::Bool, false)?;
                let mut alternate = scope.clone();
                let yes = self.expression(scope, yes)?;
                let no = self.expression(&mut alternate, no)?;
                if yes.ty != no.ty || yes.access != no.access {
                    return Err(error("conditional expression type/ownership mismatch"));
                }
                Self::merge_moves(scope, &alternate);
                TypedValue {
                    ty: yes.ty,
                    access: yes.access,
                    value: Value::Choose(
                        Box::new(condition),
                        Box::new(yes.value),
                        Box::new(no.value),
                    ),
                }
            }
            Expr::Call(callee, args) => self.call(scope, callee, args)?,
        };
        if result.ty == Ty::Text {
            self.uses_text = true;
        }
        if let Ty::Shared(class) = result.ty
            && !self.declarations.frozen(class)
        {
            return Err(error("mutable Shared payload"));
        }
        Ok(result)
    }
    fn call(
        &mut self,
        scope: &mut Scope,
        callee: &Expr,
        args: &[Expr],
    ) -> Result<TypedValue, String> {
        let unit = self.signature.unit;
        let mut actuals = Vec::new();
        let index = match callee {
            Expr::Name(name) => *self
                .declarations
                .function_names
                .get(&(unit, name.clone()))
                .ok_or_else(|| error(format!("unknown function {name}")))?,
            Expr::Member(receiver, name) => {
                if let Expr::Name(alias) = receiver.as_ref()
                    && let Some(imported) = self.declarations.units[unit].imports.get(alias)
                {
                    let index = *self
                        .declarations
                        .function_names
                        .get(&(*imported, name.clone()))
                        .ok_or_else(|| error("unknown imported member"))?;
                    if !self.declarations.functions[index].public {
                        return Err(error("private imported function"));
                    }
                    index
                } else {
                    let receiver = self.expression(scope, receiver)?;
                    if receiver.ty == Ty::Text && name == "replace_literal" {
                        let [needle, replacement] = args else {
                            return Err(error("replace_literal arity"));
                        };
                        let needle = self.expression(scope, needle)?.expect(Ty::Text, false)?;
                        let replacement = self
                            .expression(scope, replacement)?
                            .expect(Ty::Text, false)?;
                        return Ok(TypedValue::plain(
                            Ty::Text,
                            Value::Replace(
                                Box::new(receiver.value),
                                Box::new(needle),
                                Box::new(replacement),
                            ),
                        ));
                    }
                    let class = match receiver.ty {
                        Ty::Class(id) | Ty::Shared(id) => id,
                        _ => return Err(error("method receiver must be a class")),
                    };
                    let index = *self
                        .declarations
                        .method_names
                        .get(&(class, name.clone()))
                        .ok_or_else(|| error(format!("unknown method {name}")))?;
                    if self.signature.owner != Some(class)
                        && !self.declarations.functions[index].public
                    {
                        return Err(error("private method"));
                    }
                    actuals.push(receiver.value);
                    index
                }
            }
            _ => return Err(error("unsupported callable expression")),
        };
        let signature = &self.declarations.functions[index];
        if actuals.len() + args.len() != signature.params.len() {
            return Err(error("call arity mismatch"));
        }
        for (arg, formal) in args.iter().zip(&signature.params[actuals.len()..]) {
            let value = self.expression(scope, arg)?;
            actuals.push(value.expect(formal.ty, formal.loan == Loan::Take)?);
        }
        let ty = signature.result;
        let value = Value::Call(index, actuals);
        Ok(if ty.owner() {
            TypedValue::owned(ty, value)
        } else {
            TypedValue::plain(ty, value)
        })
    }
    fn merge_moves(scope: &mut Scope, alternate: &Scope) {
        for (name, binding) in scope {
            if let Some(other) = alternate.get(name) {
                binding.moved |= other.moved;
            }
        }
    }
    fn statements(
        &mut self,
        scope: &mut Scope,
        body: &[Stmt],
    ) -> Result<(Vec<Instruction>, bool), String> {
        let mut result = Vec::new();
        let mut returned = false;
        for statement in body {
            self.temporary_loans.clear();
            if returned {
                return Err(error("unreachable statement"));
            }
            match statement {
                Stmt::Let(name, annotation, value) => {
                    let value = self.expression(scope, value)?;
                    let ty = annotation
                        .as_ref()
                        .map(|ty| self.declarations.resolve_type(self.signature.unit, ty))
                        .transpose()?
                        .unwrap_or(value.ty);
                    if ty == Ty::Void {
                        return Err(error("void binding"));
                    }
                    let expression = value.expect(ty, ty.owner())?;
                    let index = self.bind(
                        scope,
                        name.clone(),
                        ty,
                        if ty.owner() {
                            Access::Own
                        } else {
                            Access::Copy
                        },
                    )?;
                    result.push(Instruction::Let(index, expression));
                }
                Stmt::Return(value) => {
                    let expression = match value {
                        Some(value) => Some(
                            self.expression(scope, value)?
                                .expect(self.signature.result, true)?,
                        ),
                        None if self.signature.result == Ty::Void => None,
                        None => return Err(error("missing return value")),
                    };
                    result.push(Instruction::Return(expression));
                    returned = true;
                }
                Stmt::If(condition, yes, no) => {
                    let condition = self.expression(scope, condition)?.expect(Ty::Bool, false)?;
                    let mut yes_scope = scope.clone();
                    let mut no_scope = scope.clone();
                    let (yes, yes_returns) = self.statements(&mut yes_scope, yes)?;
                    let (no, no_returns) = self.statements(&mut no_scope, no)?;
                    for (name, binding) in scope.iter_mut() {
                        if !yes_returns {
                            binding.moved |= yes_scope[name].moved;
                        }
                        if !no_returns {
                            binding.moved |= no_scope[name].moved;
                        }
                    }
                    returned = yes_returns && no_returns;
                    result.push(Instruction::If(condition, yes, no));
                }
                Stmt::Eval(value) => {
                    let value = self.expression(scope, value)?;
                    result.push(Instruction::Eval(value.value));
                }
            }
        }
        Ok((result, returned))
    }
}

pub(crate) fn parse(source: &str, imports: &[LinkedUnit]) -> Result<Program, String> {
    let mut graph = ModuleGraph::default();
    let mut root = Parser::new(source)?.unit(false)?;
    root.imports = graph.imports(imports)?;
    let root_id = graph.units.len();
    graph.units.push(root);
    let declarations = Declarations::build(graph.units)?;
    let entry = *declarations
        .function_names
        .get(&(root_id, "main".into()))
        .ok_or_else(|| error("main is missing"))?;
    let signature = &declarations.functions[entry];
    if !signature.public || !signature.params.is_empty() || signature.result != Ty::Int {
        return Err(error("expected public int main without parameters"));
    }
    let mut functions = Vec::new();
    let mut uses_text = false;
    for signature in &declarations.functions {
        let mut checker = Checker {
            declarations: &declarations,
            signature,
            locals: 0,
            uses_text: false,
            temporary_loans: HashSet::new(),
        };
        let mut scope = Scope::new();
        for param in &signature.params {
            checker.bind(
                &mut scope,
                param.name.clone(),
                param.ty,
                if param.ty.owner() {
                    if param.loan == Loan::Take {
                        Access::Own
                    } else {
                        Access::Read
                    }
                } else {
                    Access::Copy
                },
            )?;
        }
        let (mut body, returned) = checker.statements(&mut scope, &signature.body)?;
        if !returned {
            if signature.result != Ty::Void {
                return Err(error("missing return on a control-flow path"));
            }
            body.push(Instruction::Return(None));
        }
        functions.push(Function {
            parameters: signature.params.len(),
            locals: checker.locals,
            body,
        });
        uses_text |= checker.uses_text;
    }
    Ok(Program {
        functions,
        entry,
        uses_text,
    })
}
