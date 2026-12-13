use crate::avm2::op::Op;
use crate::avm2::verify::{DebugLineEntry, Exception};
use crate::string::AvmAtom;

/// Removes no-op ops from the code, rewriting jump and exception offsets.
///
/// `debugfile`/`debugline` ops are no-ops at runtime, but when
/// `record_debug_lines` is set, their information is recorded in a line table
/// (indexed by the final op positions) before removing them, so that stack
/// traces can show `[File.as:line]` like the debugger version of Flash Player
/// does for SWFs compiled with debugging enabled.
pub fn remove_nops<'gc>(
    code: &mut Vec<Op<'gc>>,
    exceptions: &mut [Exception<'gc>],
    record_debug_lines: bool,
) -> Vec<DebugLineEntry<'gc>> {
    let mut offset_vec = vec![0; code.len()];
    let mut current_offset = 0;

    let mut debug_lines: Vec<DebugLineEntry<'gc>> = Vec::new();
    let mut current_file: Option<AvmAtom<'gc>> = None;

    // First, remove nops
    let mut i = 0;
    while i < code.len() {
        offset_vec[i] = i - current_offset;
        match code[i] {
            _ if !record_debug_lines => {}
            Op::DebugFile { file_name } => current_file = Some(file_name),
            Op::DebugLine { line_num } => {
                let entry = DebugLineEntry {
                    start: offset_vec[i],
                    line: line_num,
                    file: current_file,
                };
                match debug_lines.last_mut() {
                    // Several debug ops before the same real op: keep the last one.
                    Some(last) if last.start == entry.start => *last = entry,
                    _ => debug_lines.push(entry),
                }
            }
            _ => {}
        }
        if code[i].is_nop() {
            current_offset += 1;
        } else {
            // Shift the ops over the nops
            code[i - current_offset] = code[i];
        }

        i += 1;
    }

    // The ops have all been shifted over now, so remove the garbage ops left
    // at the end of the code Vec
    code.truncate(code.len() - current_offset);

    // Rewrite jump offsets
    for op in code {
        match op {
            Op::IfTrue { offset }
            | Op::IfFalse { offset }
            | Op::Jump { offset }
            | Op::PopJump { offset } => {
                *offset = offset_vec[*offset];
            }
            Op::LookupSwitch(lookup_switch) => {
                for target in lookup_switch
                    .case_offsets
                    .iter()
                    .chain(std::slice::from_ref(&lookup_switch.default_offset))
                {
                    target.set(offset_vec[target.get()]);
                }
            }
            _ => {}
        }
    }

    // Rewrite exception offsets too
    for exception in exceptions {
        exception.from_offset = offset_vec[exception.from_offset];
        exception.to_offset = offset_vec[exception.to_offset];
        exception.target_offset = offset_vec[exception.target_offset];
    }

    debug_lines
}
