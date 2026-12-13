mod blocks;
mod dce;
mod dse;
mod nop_remover;
mod peephole;
mod type_aware;

use crate::PlayerMode;
use crate::avm2::activation::Activation;
use crate::avm2::error::Error;
use crate::avm2::method::{Method, ResolvedParamConfig};
use crate::avm2::op::Op;
use crate::avm2::verify::{DebugLineEntry, Exception};

use std::cell::Cell;
use std::collections::HashSet;

/// Run all the optimizer passes on the given code. This method should be
/// run regardless of whether or not the "disable AVM2 optimizer" player option
/// is on. It will not perform observable optimizations if the "disable
/// AVM2 optimizer" player option is off.
pub fn optimize<'gc>(
    activation: &mut Activation<'_, 'gc>,
    method: Method<'gc>,
    code: &mut Vec<Op<'gc>>,
    method_exceptions: &mut [Exception<'gc>],
    resolved_parameters: &[ResolvedParamConfig<'gc>],
    mut jump_targets: HashSet<usize>,
) -> Result<Vec<DebugLineEntry<'gc>>, Error<'gc>> {
    let code_slice = Cell::from_mut(code.as_mut_slice());
    let code_slice = code_slice.as_slice_of_cells();

    let sets_local_0 = determine_sets_local_0(code_slice);

    // We run the preprocess peephole before assembling blocks because it removes
    // zero-length jumps, which usually reduces the number of blocks in obfuscated code.
    peephole::preprocess_peephole(code_slice);

    type_aware::type_aware_optimize(
        activation,
        method,
        code_slice,
        method_exceptions,
        resolved_parameters,
        &mut jump_targets,
        sets_local_0,
    )?;

    peephole::push_scope_removal_peephole(code_slice);
    peephole::postprocess_peephole(code_slice, &jump_targets);

    dse::eliminate_dead_stores(
        activation,
        method,
        code_slice,
        method_exceptions,
        &jump_targets,
        sets_local_0,
    );

    peephole::postprocess_peephole(code_slice, &jump_targets);

    dce::eliminate_dead_code(code_slice, &jump_targets);

    // Only the debugger version of Flash Player shows source locations in
    // stack traces, so only build the line table in debug mode.
    let record_debug_lines = activation.context.player_mode == PlayerMode::Debug;
    let debug_lines = nop_remover::remove_nops(code, method_exceptions, record_debug_lines);

    Ok(debug_lines)
}

fn determine_sets_local_0(ops: &[Cell<Op>]) -> bool {
    for op in ops {
        match op.get() {
            Op::SetLocal { index }
            | Op::Kill { index }
            | Op::DecLocal { index }
            | Op::DecLocalI { index }
            | Op::IncLocal { index }
            | Op::IncLocalI { index }
                if index == 0 =>
            {
                return true;
            }
            Op::HasNext2 {
                object_register,
                index_register,
            } if object_register == 0 || index_register == 0 => {
                return true;
            }
            _ => {}
        }
    }

    false
}
