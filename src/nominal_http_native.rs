//! Lower typed HTTP capability operations to the shared source runtime ABI.
use super::*;
use crate::nominal_frontend::HttpOp;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy)]
struct Binding<T> {
    function: T,
    output: bool,
}
pub(super) struct HttpImports<T> {
    operations: BTreeMap<HttpOp, Binding<T>>,
    pub(super) root_storage: T,
    pub(super) request_begin: T,
    pub(super) request_end: T,
    pub(super) accept: T,
    pub(super) accept_result: T,
    pub(super) shutdown: T,
    pub(super) shutdown_result: T,
    pub(super) println: T,
    pub(super) println_result: T,
    pub(super) await_future: T,
    pub(super) take_void: T,
    pub(super) take_string: T,
    pub(super) unary_return: T,
    pub(super) actor_request: T,
    pub(super) frame_push: T,
    pub(super) frame_pop: T,
    pub(super) frame_store_string: T,
    pub(super) frame_load_string: T,
    pub(super) actor_store: T,
    pub(super) actor_load: T,
}

fn operation_spec(op: HttpOp) -> Option<(&'static str, usize, bool)> {
    use HttpOp::*;
    Some(match op {
        Handler => ("ores_source_http_handler", 1, true),
        HandlerPooled => ("ores_source_http_handler_pooled", 2, true),
        HandlerDispatch => ("ores_source_http_handler_dispatch", 2, false),
        HandlerIsolated => ("ores_source_http_handler_isolated", 1, true),
        HandlerCreated => ("ores_source_http_handler_created", 1, true),
        HandlerReused => ("ores_source_http_handler_reused", 1, true),
        Listen => ("ores_source_http_listen", 5, true),
        ServerPort => ("ores_source_http_server_port", 1, true),
        ServerActive => ("ores_source_http_server_active", 1, true),
        Claim => ("ores_source_http_actor_claim", 1, true),
        UnaryResponse => ("ores_source_http_unary_response", 3, true),
        ActorEnd => ("ores_source_http_actor_end", 0, false),
        Method => ("ores_source_http_exchange_method", 1, true),
        Target => ("ores_source_http_exchange_target", 1, true),
        OperationId => ("ores_source_http_exchange_operation_id", 1, true),
        PipelineId => ("ores_source_http_exchange_pipeline_id", 1, true),
        ContractId => ("ores_source_http_exchange_contract_id", 1, true),
        PathSize => ("ores_source_http_exchange_path_size", 1, true),
        PathAt => ("ores_source_http_exchange_path_at", 2, true),
        CanRespond => ("ores_source_http_exchange_can_respond", 1, true),
        Param => ("ores_source_http_exchange_param", 2, true),
        ParamAt => ("ores_source_http_exchange_param_at", 3, true),
        ParamSize => ("ores_source_http_exchange_param_size", 2, true),
        Query => ("ores_source_http_exchange_query", 2, true),
        Header => ("ores_source_http_exchange_header", 2, true),
        Cookie => ("ores_source_http_exchange_cookie", 2, true),
        SetRoute => ("ores_source_http_exchange_set_route", 4, false),
        AddParam => ("ores_source_http_exchange_add_param", 3, false),
        SetHeader => ("ores_source_http_exchange_set_header", 3, false),
        Respond => ("ores_source_http_exchange_respond", 4, true),
        BodyText => ("ores_source_http_exchange_body_text", 1, true),
        Start => ("ores_source_http_exchange_start", 3, true),
        ReadChunk => ("ores_source_http_exchange_read_chunk", 2, true),
        WriteText => ("ores_source_http_exchange_write_text", 2, true),
        Finish => ("ores_source_http_exchange_finish", 1, true),
        Abort => ("ores_source_http_exchange_abort", 1, false),
        MailValue | Accept | Shutdown | WriteBytes => return None,
    })
}
impl HttpImports<FuncId> {
    pub(super) fn declare(
        module: &mut ObjectModule,
        used: &BTreeSet<HttpOp>,
    ) -> Result<Self, String> {
        let mut import = |name, count| super::declare(module, name, Linkage::Import, count, &[I32]);
        let mut operations = BTreeMap::new();
        for op in used {
            if let Some((name, arity, output)) = operation_spec(*op) {
                operations.insert(
                    *op,
                    Binding {
                        function: import(name, arity + usize::from(output))?,
                        output,
                    },
                );
            }
        }
        Ok(Self {
            operations,
            root_storage: import("ores_source_http_root_storage", 4)?,
            request_begin: import("ores_source_http_root_request_begin", 1)?,
            request_end: import("ores_source_http_root_request_end", 1)?,
            accept: import("ores_source_http_server_accept", 2)?,
            accept_result: import("ores_source_http_accept_result", 2)?,
            shutdown: import("ores_source_http_server_shutdown", 3)?,
            shutdown_result: import("ores_source_http_shutdown_result", 1)?,
            println: import("ores_source_http_root_println", 2)?,
            println_result: import("ores_source_http_root_println_result", 0)?,
            await_future: import("ores_source_http_future_await", 2)?,
            take_void: import("ores_source_http_future_take_void", 1)?,
            take_string: import("ores_source_http_future_take_string", 2)?,
            unary_return: import("ores_source_http_unary_return", 1)?,
            actor_request: import("ores_source_http_actor_request", 1)?,
            frame_push: import("oreslang_source_actor_frame_push", 0)?,
            frame_pop: import("oreslang_source_actor_frame_pop", 0)?,
            frame_store_string: import("oreslang_source_actor_frame_store_string", 1)?,
            frame_load_string: import("oreslang_source_actor_frame_load_string", 1)?,
            actor_store: import("oreslang_source_actor_frame_http_store_local", 2)?,
            actor_load: import("oreslang_source_actor_frame_http_load_local", 2)?,
        })
    }
    pub(super) fn references(
        &self,
        module: &mut ObjectModule,
        ctx: &mut cranelift_codegen::Context,
    ) -> HttpImports<FuncRef> {
        let mut reference = |id| module.declare_func_in_func(id, &mut ctx.func);
        HttpImports {
            operations: self
                .operations
                .iter()
                .map(|(op, binding)| {
                    (
                        *op,
                        Binding {
                            function: reference(binding.function),
                            output: binding.output,
                        },
                    )
                })
                .collect(),
            root_storage: reference(self.root_storage),
            request_begin: reference(self.request_begin),
            request_end: reference(self.request_end),
            accept: reference(self.accept),
            accept_result: reference(self.accept_result),
            shutdown: reference(self.shutdown),
            shutdown_result: reference(self.shutdown_result),
            println: reference(self.println),
            println_result: reference(self.println_result),
            await_future: reference(self.await_future),
            take_void: reference(self.take_void),
            take_string: reference(self.take_string),
            unary_return: reference(self.unary_return),
            actor_request: reference(self.actor_request),
            frame_push: reference(self.frame_push),
            frame_pop: reference(self.frame_pop),
            frame_store_string: reference(self.frame_store_string),
            frame_load_string: reference(self.frame_load_string),
            actor_store: reference(self.actor_store),
            actor_load: reference(self.actor_load),
        }
    }
}
impl Lower<'_, '_> {
    pub(super) fn http_status(&mut self, status: Value) {
        // Shared ABI: 2 is a recoverable provider exception; 1 success;
        // authority/cancellation/invariant rejection follows the failure path.
        let thrown = self.builder.ins().icmp_imm_s(IntCC::Equal, status, 2);
        let normal = self.builder.create_block();
        self.builder
            .ins()
            .brif(thrown, self.exception, &[], normal, &[]);
        self.builder.switch_to_block(normal);
        self.builder.seal_block(normal);
        let success = self.builder.ins().icmp_imm_s(IntCC::Equal, status, 1);
        guard(self.builder, success, self.fail);
    }
    pub(super) fn http_out(&mut self, function: FuncRef, mut args: Vec<Value>) -> Value {
        let slot = self.builder.create_sized_stack_slot(StackSlotData::new(
            StackSlotKind::ExplicitSlot,
            8,
            3,
        ));
        let address = self.builder.ins().stack_addr(I64, slot, 0);
        args.push(address);
        let status = call(self.builder, function, &args);
        self.http_status(status);
        self.builder
            .ins()
            .load(I64, MemFlagsData::new(), address, 0)
    }
    pub(super) fn http_operation(
        &mut self,
        op: HttpOp,
        operands: &[Guest],
    ) -> Result<Value, String> {
        let mut args = Vec::new();
        for operand in operands {
            args.push(self.expression(operand)?);
        }
        if op == HttpOp::MailValue {
            return args
                .first()
                .copied()
                .ok_or_else(|| "E_HTTP_MAIL_VALUE".into());
        }
        let binding = self
            .imports
            .http
            .as_ref()
            .and_then(|http| http.operations.get(&op))
            .copied()
            .ok_or_else(|| format!("E_HTTP_OPERATION_REQUIRES_CONTINUATION {op:?}"))?;
        if binding.output {
            Ok(self.http_out(binding.function, args))
        } else {
            let status = call(self.builder, binding.function, &args);
            self.http_status(status);
            Ok(constant(self.builder, 0))
        }
    }
}
