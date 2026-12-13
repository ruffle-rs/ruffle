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
}

impl<'gc> CallStack<'gc> {
    pub fn new() -> Self {
        Self { stack: Vec::new() }
    }

    pub fn push(&mut self, method: Method<'gc>) {
        self.stack.push(method)
    }

    pub fn pop(&mut self) {
        self.stack.pop();
    }

    /// Returns a copy of this call stack, limited to its innermost frames.
    pub fn capture(&self) -> Self {
        let start = self.stack.len().saturating_sub(MAX_CAPTURED_FRAMES);
        Self {
            stack: self.stack[start..].to_vec(),
        }
    }

    pub fn display(&self, output: &mut WString) {
        for method in self.stack.iter().rev() {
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
