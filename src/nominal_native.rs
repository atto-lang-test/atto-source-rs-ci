//! Independent native code generation for the synchronous nominal graph.
//! Checked record/String ABI operations are shared with native runtimes; the
//! application control flow, typed calls and constructor values are CLIF.
use crate::nominal_frontend::{Binary, Function, Instruction, Program, Unary, Value as Guest};
use cranelift_codegen::ir::{
    AbiParam, Block, BlockArg, FuncRef, InstBuilder, MemFlagsData, StackSlotData, StackSlotKind,
    Value, condcodes::IntCC, types,
};
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_module::{DataDescription, FuncId, Linkage, Module, default_libcall_names};
use cranelift_object::{ObjectBuilder, ObjectModule};
use std::collections::BTreeMap;

const I64: cranelift_codegen::ir::Type = types::I64;
const I32: cranelift_codegen::ir::Type = types::I32;
fn declare(
    module: &mut ObjectModule,
    name: &str,
    linkage: Linkage,
    params: usize,
    returns: &[cranelift_codegen::ir::Type],
) -> Result<FuncId, String> {
    let mut signature = module.make_signature();
    signature
        .params
        .extend((0..params).map(|_| AbiParam::new(I64)));
    signature
        .returns
        .extend(returns.iter().copied().map(AbiParam::new));
    module
        .declare_function(name, linkage, &signature)
        .map_err(|e| e.to_string())
}
fn call(builder: &mut FunctionBuilder<'_>, function: FuncRef, args: &[Value]) -> Value {
    let call = builder.ins().call(function, args);
    builder.inst_results(call)[0]
}
fn constant(builder: &mut FunctionBuilder<'_>, value: i64) -> Value {
    builder.ins().iconst(I64, value)
}
fn guard(builder: &mut FunctionBuilder<'_>, condition: Value, fail: Block) {
    let next = builder.create_block();
    builder.ins().brif(condition, next, &[], fail, &[]);
    builder.switch_to_block(next);
    builder.seal_block(next);
}
fn zero_guard(builder: &mut FunctionBuilder<'_>, status: Value, fail: Block) {
    let ok = builder.ins().icmp_imm_s(IntCC::Equal, status, 0);
    guard(builder, ok, fail);
}
fn one_guard(builder: &mut FunctionBuilder<'_>, value: Value, fail: Block) {
    let ok = builder.ins().icmp_imm_s(IntCC::NotEqual, value, 0);
    guard(builder, ok, fail);
}

struct TextImports<T> {
    begin: T,
    end: T,
    healthy: T,
    literal: T,
    concat: T,
    equal: T,
    replace: T,
}
struct Imports<T> {
    begin: T,
    end: T,
    new: T,
    check: T,
    get: T,
    text: Option<TextImports<T>>,
}
impl Imports<FuncId> {
    fn declare(module: &mut ObjectModule, uses_text: bool) -> Result<Self, String> {
        let mut import = |name, count, ty| declare(module, name, Linkage::Import, count, &[ty]);
        let text = if uses_text {
            Some(TextImports {
                begin: import("ores_string_region_begin", 1, I64)?,
                end: import("ores_string_region_end", 0, I64)?,
                healthy: import("ores_string_region_is_healthy", 0, I32)?,
                literal: import("ores_string_literal", 2, I64)?,
                concat: import("ores_string_concat", 2, I64)?,
                equal: import("ores_string_equal", 2, I64)?,
                replace: import("ores_string_replace_literal", 3, I64)?,
            })
        } else {
            None
        };
        Ok(Self {
            begin: import("ores_record_region_begin", 0, I64)?,
            end: import("ores_record_region_end", 0, I64)?,
            new: import("ores_record_new", 3, I64)?,
            check: import("ores_record_check", 2, I64)?,
            get: import("ores_record_get", 3, I64)?,
            text,
        })
    }
    fn references(
        &self,
        module: &mut ObjectModule,
        ctx: &mut cranelift_codegen::Context,
    ) -> Imports<FuncRef> {
        let mut reference = |id| module.declare_func_in_func(id, &mut ctx.func);
        Imports {
            begin: reference(self.begin),
            end: reference(self.end),
            new: reference(self.new),
            check: reference(self.check),
            get: reference(self.get),
            text: self.text.as_ref().map(|text| TextImports {
                begin: reference(text.begin),
                end: reference(text.end),
                healthy: reference(text.healthy),
                literal: reference(text.literal),
                concat: reference(text.concat),
                equal: reference(text.equal),
                replace: reference(text.replace),
            }),
        }
    }
}

struct Lower<'a, 'b> {
    builder: &'a mut FunctionBuilder<'b>,
    imports: Imports<FuncRef>,
    functions: Vec<FuncRef>,
    texts: BTreeMap<String, cranelift_codegen::ir::GlobalValue>,
    locals: Vec<Option<Value>>,
    fail: Block,
}
impl Lower<'_, '_> {
    fn healthy_text(&mut self) -> Result<(), String> {
        let text = self.imports.text.as_ref().ok_or("E_NOMINAL_TEXT_ABI")?;
        let good = call(self.builder, text.healthy, &[]);
        one_guard(self.builder, good, self.fail);
        Ok(())
    }
    fn expression(&mut self, expr: &Guest) -> Result<Value, String> {
        let result = match expr {
            Guest::Int(value) => constant(self.builder, *value),
            Guest::Text(text) => {
                let data = self
                    .texts
                    .get(text)
                    .copied()
                    .ok_or("E_NOMINAL_TEXT_LITERAL")?;
                let ptr = self.builder.ins().symbol_value(I64, data);
                let length = constant(self.builder, text.len() as i64);
                let runtime = self.imports.text.as_ref().ok_or("E_NOMINAL_TEXT_ABI")?;
                let handle = call(self.builder, runtime.literal, &[ptr, length]);
                one_guard(self.builder, handle, self.fail);
                self.healthy_text()?;
                handle
            }
            Guest::Local(index) => self.locals[*index].ok_or("E_NOMINAL_NATIVE_LOCAL")?,
            Guest::Unary(op, operand) => {
                let value = self.expression(operand)?;
                match op {
                    Unary::Not => self.builder.ins().bxor_imm_s(value, 1),
                    Unary::Negate => {
                        let zero = constant(self.builder, 0);
                        let (result, overflow) = self.builder.ins().ssub_overflow(zero, value);
                        zero_guard(self.builder, overflow, self.fail);
                        result
                    }
                }
            }
            Guest::Binary(Binary::And, lhs, rhs) => {
                let condition = self.expression(lhs)?;
                self.choose(condition, Some(rhs), None, 0, 0)?
            }
            Guest::Binary(Binary::Or, lhs, rhs) => {
                let condition = self.expression(lhs)?;
                self.choose(condition, None, Some(rhs), 1, 0)?
            }
            Guest::Binary(op, lhs, rhs) => {
                let lhs = self.expression(lhs)?;
                let rhs = self.expression(rhs)?;
                match op {
                    Binary::Add | Binary::Sub | Binary::Mul => {
                        let (value, overflow) = match op {
                            Binary::Add => self.builder.ins().sadd_overflow(lhs, rhs),
                            Binary::Sub => self.builder.ins().ssub_overflow(lhs, rhs),
                            _ => self.builder.ins().smul_overflow(lhs, rhs),
                        };
                        zero_guard(self.builder, overflow, self.fail);
                        value
                    }
                    Binary::Div => {
                        one_guard(self.builder, rhs, self.fail);
                        let min = self.builder.ins().icmp_imm_s(IntCC::Equal, lhs, i64::MIN);
                        let negative_one = self.builder.ins().icmp_imm_s(IntCC::Equal, rhs, -1);
                        let bad = self.builder.ins().band(min, negative_one);
                        zero_guard(self.builder, bad, self.fail);
                        self.builder.ins().sdiv(lhs, rhs)
                    }
                    Binary::Eq | Binary::Ne | Binary::Lt | Binary::Le | Binary::Gt | Binary::Ge => {
                        let code = match op {
                            Binary::Eq => IntCC::Equal,
                            Binary::Ne => IntCC::NotEqual,
                            Binary::Lt => IntCC::SignedLessThan,
                            Binary::Le => IntCC::SignedLessThanOrEqual,
                            Binary::Gt => IntCC::SignedGreaterThan,
                            _ => IntCC::SignedGreaterThanOrEqual,
                        };
                        let test = self.builder.ins().icmp(code, lhs, rhs);
                        self.builder.ins().uextend(I64, test)
                    }
                    Binary::Concat | Binary::TextEq | Binary::TextNe => {
                        let text = self.imports.text.as_ref().ok_or("E_NOMINAL_TEXT_ABI")?;
                        let callee = if *op == Binary::Concat {
                            text.concat
                        } else {
                            text.equal
                        };
                        let result = call(self.builder, callee, &[lhs, rhs]);
                        self.healthy_text()?;
                        if *op == Binary::Concat {
                            one_guard(self.builder, result, self.fail);
                        }
                        if *op == Binary::TextNe {
                            self.builder.ins().bxor_imm_s(result, 1)
                        } else {
                            result
                        }
                    }
                    Binary::And | Binary::Or => unreachable!(),
                }
            }
            Guest::Choose(condition, yes, no) => {
                let condition = self.expression(condition)?;
                self.choose(condition, Some(yes), Some(no), 0, 0)?
            }
            Guest::New(class, fields) => {
                let mut values = Vec::new();
                for field in fields {
                    values.push(self.expression(field)?);
                }
                let address = if values.is_empty() {
                    constant(self.builder, 0)
                } else {
                    let size = u32::try_from(values.len() * 8).map_err(|e| e.to_string())?;
                    let slot = self.builder.create_sized_stack_slot(StackSlotData::new(
                        StackSlotKind::ExplicitSlot,
                        size,
                        3,
                    ));
                    let address = self.builder.ins().stack_addr(I64, slot, 0);
                    for (index, value) in values.iter().enumerate() {
                        self.builder.ins().store(
                            MemFlagsData::new(),
                            *value,
                            address,
                            (index * 8) as i32,
                        );
                    }
                    address
                };
                let schema = constant(self.builder, *class as i64 + 1);
                let count = constant(self.builder, fields.len() as i64);
                let handle = call(self.builder, self.imports.new, &[schema, count, address]);
                one_guard(self.builder, handle, self.fail);
                handle
            }
            Guest::Field(class, field, record) => {
                let record = self.expression(record)?;
                let schema = constant(self.builder, *class as i64 + 1);
                let status = call(self.builder, self.imports.check, &[record, schema]);
                zero_guard(self.builder, status, self.fail);
                let index = constant(self.builder, *field as i64);
                call(self.builder, self.imports.get, &[record, schema, index])
            }
            Guest::Call(function, arguments) => {
                let mut args = Vec::new();
                for argument in arguments {
                    args.push(self.expression(argument)?);
                }
                let emitted = self.builder.ins().call(self.functions[*function], &args);
                let value = self.builder.inst_results(emitted)[0];
                let status = self.builder.inst_results(emitted)[1];
                zero_guard(self.builder, status, self.fail);
                value
            }
            Guest::Replace(receiver, needle, replacement) => {
                let receiver = self.expression(receiver)?;
                let needle = self.expression(needle)?;
                let replacement = self.expression(replacement)?;
                let runtime = self.imports.text.as_ref().ok_or("E_NOMINAL_TEXT_ABI")?;
                let handle = call(
                    self.builder,
                    runtime.replace,
                    &[receiver, needle, replacement],
                );
                one_guard(self.builder, handle, self.fail);
                self.healthy_text()?;
                handle
            }
        };
        Ok(result)
    }
    fn choose(
        &mut self,
        condition: Value,
        yes: Option<&Guest>,
        no: Option<&Guest>,
        yes_const: i64,
        no_const: i64,
    ) -> Result<Value, String> {
        let yes_block = self.builder.create_block();
        let no_block = self.builder.create_block();
        let join = self.builder.create_block();
        self.builder.append_block_param(join, I64);
        self.builder
            .ins()
            .brif(condition, yes_block, &[], no_block, &[]);
        self.builder.switch_to_block(yes_block);
        self.builder.seal_block(yes_block);
        let value = match yes {
            Some(value) => self.expression(value)?,
            None => constant(self.builder, yes_const),
        };
        self.builder.ins().jump(join, &[BlockArg::Value(value)]);
        self.builder.switch_to_block(no_block);
        self.builder.seal_block(no_block);
        let value = match no {
            Some(value) => self.expression(value)?,
            None => constant(self.builder, no_const),
        };
        self.builder.ins().jump(join, &[BlockArg::Value(value)]);
        self.builder.switch_to_block(join);
        self.builder.seal_block(join);
        Ok(self.builder.block_params(join)[0])
    }
    fn statements(&mut self, code: &[Instruction]) -> Result<bool, String> {
        for instr in code {
            match instr {
                Instruction::Let(index, expr) => {
                    self.locals[*index] = Some(self.expression(expr)?);
                }
                Instruction::Eval(expr) => {
                    self.expression(expr)?;
                }
                Instruction::Return(value) => {
                    let value = match value {
                        Some(value) => self.expression(value)?,
                        None => constant(self.builder, 0),
                    };
                    let success = self.builder.ins().iconst(I32, 0);
                    self.builder.ins().return_(&[value, success]);
                    return Ok(true);
                }
                Instruction::If(condition, yes, no) => {
                    let condition = self.expression(condition)?;
                    let yes_block = self.builder.create_block();
                    let no_block = self.builder.create_block();
                    let join = self.builder.create_block();
                    self.builder
                        .ins()
                        .brif(condition, yes_block, &[], no_block, &[]);
                    self.builder.switch_to_block(yes_block);
                    self.builder.seal_block(yes_block);
                    let yes_returns = self.statements(yes)?;
                    if !yes_returns {
                        self.builder.ins().jump(join, &[]);
                    }
                    self.builder.switch_to_block(no_block);
                    self.builder.seal_block(no_block);
                    let no_returns = self.statements(no)?;
                    if !no_returns {
                        self.builder.ins().jump(join, &[]);
                    }
                    if yes_returns && no_returns {
                        return Ok(true);
                    }
                    self.builder.switch_to_block(join);
                    self.builder.seal_block(join);
                }
            }
        }
        Ok(false)
    }
}

fn collect_expr(expr: &Guest, texts: &mut BTreeMap<String, ()>, calls: &mut Vec<usize>) {
    match expr {
        Guest::Text(text) => {
            texts.insert(text.clone(), ());
        }
        Guest::Unary(_, value) | Guest::Field(_, _, value) => collect_expr(value, texts, calls),
        Guest::Binary(_, left, right) => {
            collect_expr(left, texts, calls);
            collect_expr(right, texts, calls);
        }
        Guest::Choose(condition, yes, no) | Guest::Replace(condition, yes, no) => {
            collect_expr(condition, texts, calls);
            collect_expr(yes, texts, calls);
            collect_expr(no, texts, calls);
        }
        Guest::Call(function, args) => {
            calls.push(*function);
            for arg in args {
                collect_expr(arg, texts, calls);
            }
        }
        Guest::New(_, args) => {
            for arg in args {
                collect_expr(arg, texts, calls);
            }
        }
        Guest::Int(_) | Guest::Local(_) => {}
    }
}
fn collect_code(code: &[Instruction], texts: &mut BTreeMap<String, ()>, calls: &mut Vec<usize>) {
    for instruction in code {
        match instruction {
            Instruction::Let(_, expr)
            | Instruction::Eval(expr)
            | Instruction::Return(Some(expr)) => collect_expr(expr, texts, calls),
            Instruction::If(condition, yes, no) => {
                collect_expr(condition, texts, calls);
                collect_code(yes, texts, calls);
                collect_code(no, texts, calls);
            }
            Instruction::Return(None) => {}
        }
    }
}
// Native frame depth is bounded until a recursive function stack policy is
// integrated. Reject cycles before producing any machine code.
fn validate_calls(edges: &[Vec<usize>]) -> Result<(), String> {
    fn visit(
        edges: &[Vec<usize>],
        node: usize,
        active: &mut Vec<usize>,
        depths: &mut [Option<usize>],
    ) -> Result<usize, String> {
        if let Some(depth) = depths[node] {
            return Ok(depth);
        }
        if active.contains(&node) {
            return Err("E_NOMINAL_RECURSIVE_CALL".into());
        }
        if active.len() > 64 {
            return Err("E_NOMINAL_CALL_DEPTH".into());
        }
        active.push(node);
        let mut max_depth = 1;
        for child in &edges[node] {
            max_depth = max_depth.max(1 + visit(edges, *child, active, depths)?);
        }
        active.pop();
        if max_depth > 64 {
            return Err("E_NOMINAL_CALL_DEPTH".into());
        }
        depths[node] = Some(max_depth);
        Ok(max_depth)
    }
    let mut depths = vec![None; edges.len()];
    for node in 0..edges.len() {
        visit(edges, node, &mut Vec::new(), &mut depths)?;
    }
    Ok(())
}

fn emit_function(
    module: &mut ObjectModule,
    imports: &Imports<FuncId>,
    ids: &[FuncId],
    index: usize,
    function: &Function,
    texts: &BTreeMap<String, cranelift_module::DataId>,
) -> Result<(), String> {
    let mut ctx = module.make_context();
    ctx.func.signature = module
        .declarations()
        .get_function_decl(ids[index])
        .signature
        .clone();
    let imports = imports.references(module, &mut ctx);
    let refs = ids
        .iter()
        .map(|id| module.declare_func_in_func(*id, &mut ctx.func))
        .collect();
    let texts = texts
        .iter()
        .map(|(text, data)| {
            (
                text.clone(),
                module.declare_data_in_func(*data, &mut ctx.func),
            )
        })
        .collect();
    let mut fbctx = FunctionBuilderContext::new();
    let mut builder = FunctionBuilder::new(&mut ctx.func, &mut fbctx);
    let entry = builder.create_block();
    let fail = builder.create_block();
    builder.append_block_params_for_function_params(entry);
    builder.switch_to_block(entry);
    builder.seal_block(entry);
    let mut locals = vec![None; function.locals];
    for (position, value) in builder.block_params(entry).iter().copied().enumerate() {
        locals[position] = Some(value);
    }
    let mut lower = Lower {
        builder: &mut builder,
        imports,
        functions: refs,
        texts,
        locals,
        fail,
    };
    if !lower.statements(&function.body)? {
        return Err("E_NOMINAL_MISSING_NATIVE_RETURN".into());
    }
    builder.switch_to_block(fail);
    builder.seal_block(fail);
    let zero = constant(&mut builder, 0);
    let failure = builder.ins().iconst(I32, 1);
    builder.ins().return_(&[zero, failure]);
    builder.finalize(module.target_config());
    module
        .define_function(ids[index], &mut ctx)
        .map_err(|e| e.to_string())
}

fn emit_wrapper(
    module: &mut ObjectModule,
    imports: &Imports<FuncId>,
    entry_id: FuncId,
) -> Result<(), String> {
    let wrapper = declare(
        module,
        "oreslang_nominal_entry_v1",
        Linkage::Export,
        1,
        &[I32],
    )?;
    let mut ctx = module.make_context();
    ctx.func.signature = module
        .declarations()
        .get_function_decl(wrapper)
        .signature
        .clone();
    let refs = imports.references(module, &mut ctx);
    let guest = module.declare_func_in_func(entry_id, &mut ctx.func);
    let mut fbctx = FunctionBuilderContext::new();
    let mut builder = FunctionBuilder::new(&mut ctx.func, &mut fbctx);
    let entry = builder.create_block();
    let fail = builder.create_block();
    let record_fail = builder.create_block();
    builder.append_block_params_for_function_params(entry);
    builder.switch_to_block(entry);
    builder.seal_block(entry);
    let out = builder.block_params(entry)[0];
    one_guard(&mut builder, out, fail);
    let begin = call(&mut builder, refs.begin, &[]);
    zero_guard(&mut builder, begin, fail);
    if let Some(text) = &refs.text {
        let console = constant(&mut builder, 0);
        let status = call(&mut builder, text.begin, &[console]);
        zero_guard(&mut builder, status, record_fail);
    }
    let invocation = builder.ins().call(guest, &[]);
    let value = builder.inst_results(invocation)[0];
    let guest_status = builder.inst_results(invocation)[1];
    let text_status = if let Some(ref text) = refs.text {
        call(&mut builder, text.end, &[])
    } else {
        constant(&mut builder, 0)
    };
    let record_status = call(&mut builder, refs.end, &[]);
    zero_guard(&mut builder, guest_status, fail);
    zero_guard(&mut builder, text_status, fail);
    zero_guard(&mut builder, record_status, fail);
    builder.ins().store(MemFlagsData::new(), value, out, 0);
    let success = builder.ins().iconst(I32, 0);
    builder.ins().return_(&[success]);
    builder.switch_to_block(record_fail);
    builder.seal_block(record_fail);
    call(&mut builder, refs.end, &[]);
    builder.ins().jump(fail, &[]);
    builder.switch_to_block(fail);
    builder.seal_block(fail);
    let failure = builder.ins().iconst(I32, 1);
    builder.ins().return_(&[failure]);
    builder.finalize(module.target_config());
    module
        .define_function(wrapper, &mut ctx)
        .map_err(|e| e.to_string())
}

pub(crate) fn emit(program: &Program) -> Result<Vec<u8>, String> {
    let mut flags = settings::builder();
    flags.set("is_pic", "true").map_err(|e| e.to_string())?;
    let isa = cranelift_native::builder()
        .map_err(|e| e.to_string())?
        .finish(settings::Flags::new(flags))
        .map_err(|e| e.to_string())?;
    let mut module = ObjectModule::new(
        ObjectBuilder::new(isa, "atto_nominal_v1", default_libcall_names())
            .map_err(|e| e.to_string())?,
    );
    if module.target_config().pointer_type() != I64 {
        return Err("E_NOMINAL_TARGET: 64-bit hosted target required".into());
    }
    let mut literals = BTreeMap::new();
    let mut edges = Vec::new();
    for function in &program.functions {
        let mut graph = Vec::new();
        collect_code(&function.body, &mut literals, &mut graph);
        edges.push(graph);
    }
    validate_calls(&edges)?;
    let imports = Imports::declare(&mut module, program.uses_text)?;
    let mut texts = BTreeMap::new();
    for (index, (text, ())) in literals.into_iter().enumerate() {
        let id = module
            .declare_data(
                &format!("atto_nominal_text_{index}"),
                Linkage::Local,
                false,
                false,
            )
            .map_err(|e| e.to_string())?;
        let mut data = DataDescription::new();
        let mut bytes = text.as_bytes().to_vec();
        if bytes.is_empty() {
            bytes.push(0);
        }
        data.define(bytes.into_boxed_slice());
        module.define_data(id, &data).map_err(|e| e.to_string())?;
        texts.insert(text, id);
    }
    let mut ids = Vec::new();
    for (index, function) in program.functions.iter().enumerate() {
        ids.push(declare(
            &mut module,
            &format!("atto_nominal_function_{index}"),
            Linkage::Local,
            function.parameters,
            &[I64, I32],
        )?);
    }
    for (index, function) in program.functions.iter().enumerate() {
        emit_function(&mut module, &imports, &ids, index, function, &texts)?;
    }
    emit_wrapper(&mut module, &imports, ids[program.entry])?;
    module.finish().emit().map_err(|e| e.to_string())
}
