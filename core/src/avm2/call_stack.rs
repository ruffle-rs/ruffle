use crate::avm2::function::display_function;
use crate::avm2::method::Method;
use crate::string::WString;
use gc_arena::Collect;

/// The maximum number of frames kept in a captured stack trace.
///
/// Flash Player keeps only the innermost frames.
const MAX_CAPTURED_FRAMES: usize = 64;

#[derive(Collect, Clone)]
#[collect(no_drop)]
pub struct CallStack<'gc> {
    stack: Vec<Method<'gc>>,

    /// Index of the op each frame was executing when this stack was captured,
    /// parallel to `stack`. Only filled in captured stacks; used to print
    /// `[File.as:line]` for methods compiled with debug information.
    #[collect(require_static)]
    ips: Vec<usize>,
}

impl<'gc> CallStack<'gc> {
    pub fn new() -> Self {
        Self {
            stack: Vec::new(),
            ips: Vec::new(),
        }
    }

    pub fn push(&mut self, method: Method<'gc>) {
        self.stack.push(method)
    }

    pub fn pop(&mut self) {
        self.stack.pop();
    }

    /// Returns a copy of this call stack, limited to its innermost frames.
    ///
    /// `ips` holds the current op index of each frame (see `Avm2::push_call`).
    pub fn capture(&self, ips: &[usize]) -> Self {
        let start = self.stack.len().saturating_sub(MAX_CAPTURED_FRAMES);
        let ips = if ips.len() == self.stack.len() {
            ips[start..].to_vec()
        } else {
            Vec::new()
        };
        Self {
            stack: self.stack[start..].to_vec(),
            ips,
        }
    }

    pub fn display(&self, output: &mut WString) {
        for (i, method) in self.stack.iter().enumerate().rev() {
            output.push_utf8("\n\tat ");

            let bound_class = method.bound_class();

            let is_global_init = bound_class.is_some_and(|c| {
                // If the class is a script `global` class and its instance
                // initializer is this method, then this is a script initializer
                c.is_script_traits() && c.instance_init() == Some(*method)
            });

            // Special-case the printed message for script initializers
            if is_global_init {
                output.push_utf8("global$init()");
            } else {
                display_function(output, *method);
            }

            if let Some(&ip) = self.ips.get(i) {
                display_source_location(output, *method, ip);
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }

    /// Iterates over the methods of this call stack, innermost first.
    pub fn iter_innermost(&self) -> impl Iterator<Item = Method<'gc>> + '_ {
        self.stack.iter().rev().copied()
    }
}

/// Appends `[File.as:line]` like Flash Player does, when the method has debug
/// information (SWF compiled with "Permit debugging").
fn display_source_location(output: &mut WString, method: Method<'_>, ip: usize) {
    let Some(info) = method.verified_info() else {
        return;
    };
    let Some(entry) = info.debug_line_at(ip) else {
        return;
    };

    output.push_char('[');
    if let Some(file) = entry.file {
        // The compiler writes "base;package\path;File.as" (package may be empty).
        // Flash Player prints it as a regular path: "base\package\path\File.as".
        let file = file.as_wstr().to_utf8_lossy();
        let sep = if file.contains('\\') { "\\" } else { "/" };
        let path = file
            .split(';')
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(sep);
        output.push_utf8(&path);
    }
    output.push_char(':');
    output.push_utf8(&entry.line.to_string());
    output.push_char(']');
}

impl Default for CallStack<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for CallStack<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut output = WString::new();
        self.display(&mut output);
        write!(f, "{output}")
    }
}
