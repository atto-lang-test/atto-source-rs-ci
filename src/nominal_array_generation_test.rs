//! A server opens one array generation per request, so opening must keep
//! working past the 32-bit range and stop before a handle could be reused.
//! The LLVM repository runs whole guests over the same lowering, including
//! rejection of a handle that is exactly 2^32 generations old.
use super::*;
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::Module;

#[test]
fn request_scratch_opens_past_the_32_bit_generation_range() {
    let mut module = JITModule::new(JITBuilder::new(default_libcall_names()).unwrap());
    let mut signature = module.make_signature();
    signature.params.push(AbiParam::new(I64));
    signature.returns.push(AbiParam::new(I32));
    let probe = module
        .declare_function("begin_probe", Linkage::Export, &signature)
        .unwrap();
    let mut context = module.make_context();
    context.func.signature = signature;
    let mut builder_context = FunctionBuilderContext::new();
    let mut builder = FunctionBuilder::new(&mut context.func, &mut builder_context);
    let entry = builder.create_block();
    let fail = builder.create_block();
    builder.append_block_params_for_function_params(entry);
    builder.switch_to_block(entry);
    builder.seal_block(entry);
    let arrays = builder.block_params(entry)[0];
    http_program::begin_array_scratch(&mut builder, arrays, fail);
    let opened = builder.ins().iconst(I32, 1);
    builder.ins().return_(&[opened]);
    builder.switch_to_block(fail);
    builder.seal_block(fail);
    let refused = builder.ins().iconst(I32, 0);
    builder.ins().return_(&[refused]);
    builder.finalize(module.target_config());
    module.define_function(probe, &mut context).unwrap();
    module.finalize_definitions().unwrap();
    // SAFETY: the signature above is one pointer-sized argument and an i32
    // result, and `module` keeps the code alive until every call is done.
    let begin: extern "C" fn(*mut i64) -> i32 =
        unsafe { std::mem::transmute(module.get_finalized_function(probe)) };
    let admitted = |generation: i64| {
        let mut arrays = vec![0_i64; ARRAY_CONTEXT_BYTES as usize / 8];
        arrays[ARRAY_GENERATION as usize / 8] = generation;
        let opened = begin(arrays.as_mut_ptr()) == 1;
        let next = arrays[ARRAY_GENERATION as usize / 8];
        assert_eq!(next, if opened { generation + 1 } else { generation });
        assert_eq!(arrays[ARRAY_SCRATCH_ACTIVE as usize / 8], i64::from(opened));
        opened
    };
    for generation in [
        1,
        i64::from(i32::MAX) - 1,
        i64::from(i32::MAX),
        i64::from(u32::MAX),
        1 << 32,
        ARRAY_GENERATION_LIMIT - 1,
    ] {
        assert!(admitted(generation), "generation {generation}");
    }
    for generation in [ARRAY_GENERATION_LIMIT, i64::MAX, -1] {
        assert!(!admitted(generation), "generation {generation}");
    }
}
