use crate::avm1::callable_value::CallableValue;
use crate::avm1::error::Error;
use crate::avm1::function::{Avm1Function, ExecutionReason, FunctionObject};
use crate::avm1::property::Attribute;
use crate::avm1::runtime::skip_actions;
use crate::avm1::scope::{Scope, ScopeClass};
use crate::avm1::{ArrayBuilder, Object, Value, fscommand, globals, scope};
use crate::backend::navigator::{NavigationMethod, Request};
use crate::context::UpdateContext;
use crate::display_object::{
    DisplayObject, DisplayObjectContainer, GotoInfo, MovieClip, StopOrPlay, TDisplayObject,
    TDisplayObjectContainer,
};
use crate::ecma_conversions::{f64_to_wrapping_i32, f64_to_wrapping_u32};
use crate::loader::MovieLoaderVMData;
use crate::string::{AvmString, HasStringContext, StringContext, SwfStrExt as _, WStr, WString};
use crate::tag_utils::SwfSlice;
use crate::vminterface::Instantiator;
use crate::{avm_error, avm_warn};
use gc_arena::{Gc, Mutation};
use indexmap::IndexMap;
use ruffle_macros::istr;
use std::cell::Cell;
use std::cmp::min;
use std::fmt;
use swf::avm1::read::Reader;
use swf::avm1::types::*;
use url::form_urlencoded;
use web_time::Instant;

use super::object_reference::MovieClipReference;

#[derive(Clone)]
pub enum ReturnType<'gc> {
    Implicit,
    Explicit(Value<'gc>),
}

impl<'gc> ReturnType<'gc> {
    pub fn value(self) -> Value<'gc> {
        match self {
            ReturnType::Implicit => Value::Undefined,
            ReturnType::Explicit(value) => value,
        }
    }
}

#[derive(Clone)]
enum FrameControl<'gc> {
    Continue,
    Return(ReturnType<'gc>),
}

#[derive(Clone)]
pub struct ActivationIdentifier<'a> {
    parent: Option<&'a ActivationIdentifier<'a>>,
    reason: ExecutionReason,
    name: &'a str,
    depth: u16,
    function_count: u16,
    special_count: u8,
}

impl fmt::Display for ActivationIdentifier<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if let Some(parent) = self.parent {
            write!(f, "{parent} / ")?;
        }

        f.write_str(self.name)?;

        Ok(())
    }
}

impl<'a> ActivationIdentifier<'a> {
    pub fn root(name: &'a str) -> Self {
        Self {
            parent: None,
            reason: ExecutionReason::Special,
            name,
            depth: 0,
            function_count: 0,
            special_count: 0,
        }
    }

    pub fn child(&'a self, name: &'a str) -> Self {
        Self {
            parent: Some(self),
            reason: self.reason,
            name,
            depth: self.depth + 1,
            function_count: self.function_count,
            special_count: self.special_count,
        }
    }

    pub fn function<'gc>(
        &'a self,
        name: &'a str,
        reason: ExecutionReason,
        max_recursion_depth: u16,
    ) -> Result<Self, Error<'gc>> {
        let (function_count, special_count) = match reason {
            ExecutionReason::FunctionCall | ExecutionReason::ConstructorCall => {
                (self.function_count + 1, self.special_count)
            }
            ExecutionReason::PropertyCall { property_id } => {
                const PROPERTY_RECURSION_LIMIT: u16 = 65;
                if self.is_over_property_recursion_limit(property_id, PROPERTY_RECURSION_LIMIT) {
                    return Err(Error::PropertyRecursionLimit);
                }
                (self.function_count + 1, self.special_count)
            }
            ExecutionReason::Special => {
                if self.special_count == 65 {
                    return Err(Error::SpecialRecursionLimit);
                }
                (self.function_count, self.special_count + 1)
            }
        };

        if function_count >= max_recursion_depth {
            return Err(Error::FunctionRecursionLimit(max_recursion_depth));
        }

        Ok(Self {
            parent: Some(self),
            reason,
            name,
            depth: self.depth + 1,
            function_count,
            special_count,
        })
    }

    fn is_over_property_recursion_limit(&self, property_id: u32, limit: u16) -> bool {
        if limit == 0 {
            return true;
        }

        if self.depth < limit {
            // The stack is not big enough, the limit couldn't have been hit.
            // Exit early.
            return false;
        }

        let parent_limit = if let ExecutionReason::PropertyCall {
            property_id: other_id,
        } = self.reason
            && other_id == property_id
        {
            limit - 1
        } else {
            limit
        };

        if let Some(parent) = self.parent {
            parent.is_over_property_recursion_limit(property_id, parent_limit)
        } else {
            false
        }
    }

    pub fn depth(&self) -> u16 {
        self.depth
    }
}

/// Represents a single activation of a given AVM1 function or keyframe.
pub struct Activation<'a, 'gc: 'a> {
    /// Represents the SWF version of a given function.
    ///
    /// Certain AVM1 operations change behavior based on the version of the SWF
    /// file they were defined in. For example, case sensitivity changes based
    /// on the SWF version.
    swf_version: u8,

    /// All defined local variables in this stack frame.
    scope: Gc<'gc, Scope<'gc>>,

    /// The currently in use constant pool.
    constant_pool: Gc<'gc, Vec<Value<'gc>>>,

    /// The value of `this`.
    ///
    /// While this is not *usually* modified, ActionScript does allow `this` to be modified
    this: Value<'gc>,

    /// The function object being called.
    pub callee: Option<Object<'gc>>,

    /// Local registers, if any.
    ///
    /// An empty slice indicates a function executing out of the global register set.
    local_registers: &'a [Cell<Value<'gc>>],

    /// The base clip of this stack frame.
    /// This will be the MovieClip that contains the bytecode.
    base_clip: DisplayObject<'gc>,

    /// The current target display object of this stack frame.
    /// This can be changed with `tellTarget` (via `ActionSetTarget` and `ActionSetTarget2`).
    target_clip: Option<DisplayObject<'gc>>,

    pub context: &'a mut UpdateContext<'gc>,

    /// An identifier to refer to this activation by, when debugging.
    /// This is often the name of a function (if known), or some static name to indicate where
    /// in the code it is (for example, a with{} block).
    pub id: ActivationIdentifier<'a>,

    /// The display object whose AVM1 onUnload handler is currently executing.
    /// Nested ActionScript activations inherit this target.
    unload_target: Option<DisplayObject<'gc>>,

    #[cfg(feature = "tracy_avm")]
    _tracy_span: tracy_client::Span,
}

impl<'gc> HasStringContext<'gc> for Activation<'_, 'gc> {
    #[inline(always)]
    fn strings_ref(&self) -> &StringContext<'gc> {
        &self.context.strings
    }
}

impl<'a, 'gc> Activation<'a, 'gc> {
    pub(crate) fn unload_target(&self) -> Option<DisplayObject<'gc>> {
        self.unload_target
    }

    pub(crate) fn is_unload_target(&self, display_object: DisplayObject<'gc>) -> bool {
        self.unload_target
            .is_some_and(|target| DisplayObject::ptr_eq(target, display_object))
    }

    pub(crate) fn set_unload_target(&mut self, target: Option<DisplayObject<'gc>>) {
        self.unload_target = target;
    }
    /// Convenience method to retrieve the current GC context. Note that explicitly writing
    /// `self.context.gc_context` can be sometimes necessary to satisfy the borrow checker.
    #[inline(always)]
    pub fn gc(&self) -> &'gc Mutation<'gc> {
        self.context.gc()
    }

    #[inline(always)]
    pub fn strings(&mut self) -> &mut StringContext<'gc> {
        &mut self.context.strings
    }

    pub fn prototypes(&self) -> &crate::avm1::globals::SystemPrototypes<'gc> {
        self.context.avm1.prototypes(self.swf_version())
    }

    /// Obtain a reference to the global scope.
    pub fn global_scope(&self) -> Gc<'gc, Scope<'gc>> {
        self.context.avm1.global_scope(self.swf_version())
    }
    /// Obtain a reference to `_global`.
    pub fn global_object(&self) -> Object<'gc> {
        self.global_scope().locals_cell()
    }

    /// Resolve a class constructor on the global scope. This ignores the prototype chain, getters, and attributes.
    pub fn resolve_class(
        &self,
        path: impl IntoIterator<Item = AvmString<'gc>>,
    ) -> Option<Object<'gc>> {
        let mut obj = self.global_object();
        for name in path {
            match obj.get_data(name, self) {
                Some(Value::Object(o)) => obj = o,
                _ => return None,
            }
        }
        Some(obj)
    }

    /// Resolve a class prototype on the global scope. This ignores the prototype chain, getters, and attributes.
    pub fn resolve_prototype(
        &self,
        path: impl IntoIterator<Item = AvmString<'gc>>,
    ) -> Option<Value<'gc>> {
        self.resolve_class(path).and_then(|c| c.prototype(self))
    }

    /// Instiantiate the given class. This ignores the prototype chain, getters, and attributes.
    pub fn instantiate_class_fast(
        &mut self,
        path: impl IntoIterator<Item = AvmString<'gc>>,
        args: &[Value<'gc>],
    ) -> Result<Option<Value<'gc>>, Error<'gc>> {
        self.resolve_class(path)
            .map(|c| c.construct(self, args))
            .transpose()
    }

    /// Instiantiate the given class as if by AVM1 bytecode, taking into account the prototype chain, getters,
    /// and attributes.
    pub fn instantiate_class_as_script(
        &mut self,
        path: impl IntoIterator<Item = AvmString<'gc>>,
        args: &[Value<'gc>],
    ) -> Result<Value<'gc>, Error<'gc>> {
        let mut obj = self.global_object();
        for name in path {
            obj = obj.get(name, self)?.coerce_to_object_or_bare(self)?;
        }
        obj.construct(self, args)
    }

    /// Was this activation created by a constructor call? Note that native calls don't
    /// create activations, and so aren't taken into account for this check.
    pub fn in_bytecode_constructor(&self) -> bool {
        self.id.reason == ExecutionReason::ConstructorCall
    }

    #[expect(clippy::too_many_arguments)]
    pub fn from_action(
        context: &'a mut UpdateContext<'gc>,
        id: ActivationIdentifier<'a>,
        swf_version: u8,
        scope: Gc<'gc, Scope<'gc>>,
        constant_pool: Gc<'gc, Vec<Value<'gc>>>,
        base_clip: DisplayObject<'gc>,
        this: Value<'gc>,
        callee: Option<Object<'gc>>,
        local_registers: &'a [Cell<Value<'gc>>],
    ) -> Self {
        debug_assert!(swf_version > 0, "cannot execute code with SWF version 0");

        #[cfg(feature = "tracy_avm")]
        let tracy_span = {
            let span = tracy_client::Client::running()
                .expect("tracy_client should be running")
                .span_alloc(None, id.name, base_clip.movie().url(), 0, 0);
            span.emit_color(0x49802c);
            span
        };
        Self {
            #[cfg(feature = "tracy_avm")]
            _tracy_span: tracy_span,
            context,
            id,
            swf_version,
            scope,
            constant_pool,
            base_clip,
            target_clip: Some(base_clip),
            this,
            callee,
            local_registers,
            unload_target: None,
        }
    }

    /// Create a new activation to run a block of code with a given scope.
    pub fn with_new_scope<'b>(
        &'b mut self,
        name: &'b str,
        scope: Gc<'gc, Scope<'gc>>,
    ) -> Activation<'b, 'gc> {
        let id = self.id.child(name);

        #[cfg(feature = "tracy_avm")]
        let tracy_span = {
            let span = tracy_client::Client::running()
                .expect("tracy_client should be running")
                .span_alloc(None, name, self.base_clip.movie().url(), 0, 0);
            span.emit_color(0x49802c);
            span
        };
        Activation {
            #[cfg(feature = "tracy_avm")]
            _tracy_span: tracy_span,
            id,
            context: self.context,
            swf_version: self.swf_version,
            scope,
            constant_pool: self.constant_pool,
            base_clip: self.base_clip,
            target_clip: self.target_clip,
            this: self.this,
            callee: self.callee,
            local_registers: self.local_registers,
            unload_target: self.unload_target,
        }
    }

    /// Construct an empty stack frame with no code.
    ///
    /// This is used by tests and by callback methods (`onEnterFrame`) to create a base
    /// activation frame with access to the global context.
    ///
    /// Note: using the returned `Activation` directly to execute arbitrary bytecode and/or
    /// to define new local variables is a logic error, and will corrupt the global scope.
    pub fn from_nothing(
        context: &'a mut UpdateContext<'gc>,
        id: ActivationIdentifier<'a>,
        base_clip: DisplayObject<'gc>,
    ) -> Self {
        let swf_version = base_clip.swf_version();
        debug_assert!(swf_version > 0, "cannot execute code with SWF version 0");
        let scope = context.avm1.global_scope(swf_version);
        #[cfg(feature = "tracy_avm")]
        let tracy_span = {
            let span = tracy_client::Client::running()
                .expect("tracy_client should be running")
                .span_alloc(None, id.name, "rust", 0, 0);
            span.emit_color(0x49802c);
            span
        };
        Self {
            #[cfg(feature = "tracy_avm")]
            _tracy_span: tracy_span,
            id,
            swf_version,
            scope,
            constant_pool: context.avm1.constant_pool(),
            base_clip,
            target_clip: Some(base_clip),
            this: scope.locals_cell().into(),
            callee: None,
            local_registers: &[],
            context,
            unload_target: None,
        }
    }

    /// Construct an empty stack frame with no code running on the root movie in
    /// layer 0.
    pub fn from_stub(context: &'a mut UpdateContext<'gc>, id: ActivationIdentifier<'a>) -> Self {
        // [NA]: we have 3 options here:
        // 1 - Don't execute anything (return None and handle that at the caller)
        // 2 - Execute something with a temporary orphaned movie
        // 3 - Execute something with no movie at all
        // I have no idea if it's even possible to get into this situation as only AVM2 can remove
        // the root movie (as far as I can tell). So, panic for now.
        // When we see this panic happen in real world content, then let's see which approach it expects.
        let level0 = context
            .stage
            .root_clip()
            .expect("AVM1 should always have a root movie");
        Self::from_nothing(context, id, level0)
    }

    /// Construct an empty stack frame with no code running on the root move in
    /// layer 0.
    pub fn try_from_stub(
        context: &'a mut UpdateContext<'gc>,
        id: ActivationIdentifier<'a>,
    ) -> Option<Self> {
        if let Some(level0) = context.stage.root_clip() {
            Some(Self::from_nothing(context, id, level0))
        } else {
            None
        }
    }

    /// Add a stack frame that executes code in timeline scope
    pub fn run_child_frame_for_action(
        &mut self,
        name: &str,
        active_clip: DisplayObject<'gc>,
        code: SwfSlice,
    ) -> Result<ReturnType<'gc>, Error<'gc>> {
        let clip_obj = active_clip.object1_or_bare(self.gc());
        let child_scope = Gc::new(
            self.gc(),
            Scope::new(
                self.context.avm1.global_scope(active_clip.swf_version()),
                scope::ScopeClass::Target,
                clip_obj,
            ),
        );
        let constant_pool = self.context.avm1.constant_pool();
        let child_name = self.id.child(name);
        let unload_target = self.unload_target;
        let mut child_activation = Activation::from_action(
            self.context,
            child_name,
            active_clip.swf_version(),
            child_scope,
            constant_pool,
            active_clip,
            clip_obj.into(),
            None,
            &[],
        );
        child_activation.set_unload_target(unload_target);
        child_activation.run_actions(code)
    }

    /// Add a stack frame that executes code in initializer scope.
    pub fn run_with_child_frame_for_display_object<F, R>(
        &mut self,
        name: &str,
        active_clip: DisplayObject<'gc>,
        swf_version: u8,
        function: F,
    ) -> R
    where
        for<'c> F: FnOnce(&mut Activation<'c, 'gc>) -> R,
    {
        let clip_obj = active_clip
            .object1()
            .expect("No script object for display object");
        let child_scope = Gc::new(
            self.gc(),
            Scope::new(
                self.context.avm1.global_scope(swf_version),
                scope::ScopeClass::Target,
                clip_obj,
            ),
        );
        let constant_pool = self.context.avm1.constant_pool();
        let unload_target = self.unload_target;
        let mut activation = Activation::from_action(
            self.context,
            self.id.child(name),
            swf_version,
            child_scope,
            constant_pool,
            active_clip,
            clip_obj.into(),
            None,
            &[],
        );
        activation.set_unload_target(unload_target);
        function(&mut activation)
    }

    pub fn run_actions(&mut self, code: SwfSlice) -> Result<ReturnType<'gc>, Error<'gc>> {
        let mut read = Reader::new(&code.entire_data()[code.start..]);

        loop {
            let result = self.do_action(&code, &mut read);
            match result {
                Ok(FrameControl::Return(return_type)) => break Ok(return_type),
                Ok(FrameControl::Continue) => {}
                Err(e) => break Err(e),
            }
        }
    }

    /// Run a single action from a given action reader.
    fn do_action<'b>(
        &mut self,
        data: &'b SwfSlice,
        reader: &mut Reader<'b>,
    ) -> Result<FrameControl<'gc>, Error<'gc>> {
        *self.context.actions_since_timeout_check += 1;
        if *self.context.actions_since_timeout_check >= 2000 {
            *self.context.actions_since_timeout_check = 0;
            if self.context.update_start.elapsed() >= self.context.max_execution_duration {
                return Err(Error::ExecutionTimeout);
            }
        }

        if reader.get_ref().as_ptr() as usize >= data.as_ref().as_ptr_range().end as usize {
            //Executing beyond the end of a function constitutes an implicit return.
            Ok(FrameControl::Return(ReturnType::Implicit))
        } else {
            let action = reader.read_action()?;

            match action {
                Action::Add => self.action_add(),
                Action::Add2 => self.action_add_2(),
                Action::And => self.action_and(),
                Action::AsciiToChar => self.action_ascii_to_char(),
                Action::BitAnd => self.action_bit_and(),
                Action::BitLShift => self.action_bit_lshift(),
                Action::BitOr => self.action_bit_or(),
                Action::BitRShift => self.action_bit_rshift(),
                Action::BitURShift => self.action_bit_urshift(),
                Action::BitXor => self.action_bit_xor(),
                Action::Call => self.action_call(),
                Action::CallFunction => self.action_call_function(),
                Action::CallMethod => self.action_call_method(),
                Action::CastOp => self.action_cast_op(),
                Action::CharToAscii => self.action_char_to_ascii(),
                Action::CloneSprite => self.action_clone_sprite(),
                Action::ConstantPool(action) => self.action_constant_pool(action),
                Action::Decrement => self.action_decrement(),
                Action::DefineFunction(action) => self.action_define_function(action.into(), data),
                Action::DefineFunction2(action) => self.action_define_function(action, data),
                Action::DefineLocal => self.action_define_local(),
                Action::DefineLocal2 => self.action_define_local_2(),
                Action::Delete => self.action_delete(),
                Action::Delete2 => self.action_delete_2(),
                Action::Divide => self.action_divide(),
                Action::End => self.action_end(),
                Action::EndDrag => self.action_end_drag(),
                Action::Enumerate => self.action_enumerate(),
                Action::Enumerate2 => self.action_enumerate_2(),
                Action::Equals => self.action_equals(),
                Action::Equals2 => self.action_equals_2(),
                Action::Extends => self.action_extends(),
                Action::GetMember => self.action_get_member(),
                Action::GetProperty => self.action_get_property(),
                Action::GetTime => self.action_get_time(),
                Action::GetVariable => self.action_get_variable(),
                Action::GetUrl(action) => self.action_get_url(action),
                Action::GetUrl2(action) => self.action_get_url_2(action),
                Action::GotoFrame(action) => self.action_goto_frame(action),
                Action::GotoFrame2(action) => self.action_goto_frame_2(action),
                Action::Greater => self.action_greater(),
                Action::GotoLabel(action) => self.action_goto_label(action),
                Action::If(action) => self.action_if(action, reader, data),
                Action::Increment => self.action_increment(),
                Action::InitArray => self.action_init_array(),
                Action::InitObject => self.action_init_object(),
                Action::ImplementsOp => self.action_implements_op(),
                Action::InstanceOf => self.action_instance_of(),
                Action::Jump(action) => self.action_jump(action, reader, data),
                Action::Less => self.action_less(),
                Action::Less2 => self.action_less_2(),
                Action::MBAsciiToChar => self.action_mb_ascii_to_char(),
                Action::MBCharToAscii => self.action_mb_char_to_ascii(),
                Action::MBStringLength => self.action_mb_string_length(),
                Action::MBStringExtract => self.action_mb_string_extract(),
                Action::Modulo => self.action_modulo(),
                Action::Multiply => self.action_multiply(),
                Action::NextFrame => self.action_next_frame(),
                Action::NewMethod => self.action_new_method(),
                Action::NewObject => self.action_new_object(),
                Action::Not => self.action_not(),
                Action::Or => self.action_or(),
                Action::Play => self.action_play(),
                Action::Pop => self.action_pop(),
                Action::PreviousFrame => self.action_prev_frame(),
                Action::Push(action) => self.action_push(action),
                Action::PushDuplicate => self.action_push_duplicate(),
                Action::RandomNumber => self.action_random_number(),
                Action::RemoveSprite => self.action_remove_sprite(),
                Action::Return => self.action_return(),
                Action::SetMember => self.action_set_member(),
                Action::SetProperty => self.action_set_property(),
                Action::SetTarget(action) => self.action_set_target(action),
                Action::SetTarget2 => self.action_set_target_2(),
                Action::SetVariable => self.action_set_variable(),
                Action::StackSwap => self.action_stack_swap(),
                Action::StartDrag => self.action_start_drag(),
                Action::Stop => self.action_stop(),
                Action::StopSounds => self.action_stop_sounds(),
                Action::StoreRegister(action) => self.action_store_register(action),
                Action::StrictEquals => self.action_strict_equals(),
                Action::StringAdd => self.action_string_add(),
                Action::StringEquals => self.action_string_equals(),
                Action::StringExtract => self.action_string_extract(),
                Action::StringGreater => self.action_string_greater(),
                Action::StringLength => self.action_string_length(),
                Action::StringLess => self.action_string_less(),
                Action::Subtract => self.action_subtract(),
                Action::TargetPath => self.action_target_path(),
                Action::Throw => self.action_throw(),
                Action::ToggleQuality => self.action_toggle_quality(),
                Action::ToInteger => self.action_to_integer(),
                Action::ToNumber => self.action_to_number(),
                Action::ToString => self.action_to_string(),
                Action::Trace => self.action_trace(),
                Action::Try(action) => self.action_try(&action, data),
                Action::TypeOf => self.action_type_of(),
                Action::WaitForFrame(action) => self.action_wait_for_frame(action, reader),
                Action::WaitForFrame2(action) => self.action_wait_for_frame_2(action, reader),
                Action::With(action) => self.action_with(action, data),
                Action::Unknown(action) => self.action_unknown(action),
            }
        }
    }

    fn stack_push(&mut self, mut value: Value<'gc>) {
        if let Value::Object(obj) = value {
            // Note that there currently exists a subtle issue with this logic:
            // If the cached `Object` in a `MovieClipReference` becomes invalidated, causing it to switch back to path-based object resolution,
            // it should *never* switch back to cache-based resolution
            // However, currently if a `MovieClipReference` in this invalidated-cache state is converted back to an `Object`, such as when passed as an argument to a function,
            // if it pushed back onto the stack then it will be converted into a new `MovieClipReference`, causing it to switch back to cache-based resolution
            // Fixing this will require a thorough refactor of AVM1 to store `Either<MovieClipReference, Object>
            // can refer to a MovieClip
            // There is a ignored test for this issue of "reference laundering" at "avm1/string_paths_reference_launder"
            if let Some(mcr) = MovieClipReference::try_from_stage_object(self, obj) {
                value = Value::MovieClip(mcr);
            }
        }

        self.context.avm1.push(value);
    }

    fn pop_call_args(&mut self, num_args: usize) -> Vec<Value<'gc>> {
        (0..num_args.min(self.context.avm1.stack_len()))
            .map(|_| {
                let arg = self.context.avm1.pop();
                // Unwrap MovieClipReferences, if possible.
                arg.as_object_resolving_clip(self)
                    .map(Value::from)
                    .unwrap_or(arg)
            })
            .collect()
    }

    fn action_add(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let a = self.context.avm1.pop();
        let b = self.context.avm1.pop();
        let result = b.coerce_to_f64(self)? + a.coerce_to_f64(self)?;
        self.context.avm1.push(result.into());
        Ok(FrameControl::Continue)
    }

    fn action_add_2(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // ECMA-262 s. 11.6.1
        let a = self.context.avm1.pop().to_primitive(self)?;
        let b = self.context.avm1.pop().to_primitive(self)?;

        let result: Value<'_> = match (a, b) {
            (Value::String(a), Value::String(b)) => AvmString::concat(self.gc(), b, a).into(),
            (Value::String(a), b) => {
                AvmString::concat(self.gc(), b.coerce_to_string(self)?, a).into()
            }
            (a, Value::String(b)) => {
                AvmString::concat(self.gc(), b, a.coerce_to_string(self)?).into()
            }
            _ => (b.coerce_to_f64(self)? + a.coerce_to_f64(self)?).into(),
        };
        self.context.avm1.push(result);
        Ok(FrameControl::Continue)
    }

    fn action_and(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // AS1 logical and
        let a = self.context.avm1.pop();
        let b = self.context.avm1.pop();
        let result = b.as_bool(self.swf_version()) && a.as_bool(self.swf_version());
        self.context.avm1.push(result.into()); // Diverges from spec: returns a boolean even in SWF 4
        Ok(FrameControl::Continue)
    }

    fn action_ascii_to_char(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // In SWF6+, this operates on UTF-16 code units.
        // In SWF5 and below, this operates on bytes, regardless of the locale encoding.
        let char_code = self.context.avm1.pop().coerce_to_u16(self)?;
        let result = match char_code {
            0 => WString::default(),
            c if self.swf_version() < 6 || char::try_from(c as u32).is_ok() => {
                WString::from_unit(c)
            }
            _ => WString::from_unit(char::REPLACEMENT_CHARACTER as u16),
        };
        self.context
            .avm1
            .push(AvmString::new(self.gc(), result).into());
        Ok(FrameControl::Continue)
    }

    fn action_char_to_ascii(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // SWF4 ord function
        // In SWF6+, this operates on UTF-16 code units.
        // In SWF5 and below, this operates on bytes, regardless of the locale.
        let val = self.context.avm1.pop();
        let s = val.coerce_to_string(self)?;
        let char_code = s.get(0).unwrap_or(0);
        // Unpaired surrogate characters should return the code point for the replacement character.
        // Try to convert the code unit back to a character, which will fail if this is invalid UTF-16 (unpaired surrogate).
        // TODO: Should this happen in SWF5 and below?
        let c = crate::string::utils::utf16_code_unit_to_char(char_code);
        self.context.avm1.push(u32::from(c).into());
        Ok(FrameControl::Continue)
    }

    fn action_clone_sprite(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let depth = self.context.avm1.pop().coerce_to_i32(self)?;
        let target = self.context.avm1.pop().coerce_to_string(self)?;
        let source = self.context.avm1.pop();
        let start_clip = self.target_clip_or_root();
        let source_clip = self.resolve_target_display_object(start_clip, source, true)?;

        if let Some(source_clip) = source_clip {
            globals::movie_clip::clone_sprite(source_clip, self.context, target, depth, None);
        }

        Ok(FrameControl::Continue)
    }

    fn action_bit_and(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let a = self.context.avm1.pop().coerce_to_i32(self)?;
        let b = self.context.avm1.pop().coerce_to_i32(self)?;
        let result = a & b;
        self.context.avm1.push(result.into());
        Ok(FrameControl::Continue)
    }

    fn action_bit_lshift(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let a = self.context.avm1.pop().coerce_to_i32(self)? & 0b11111; // Only 5 bits used for shift count
        let b = self.context.avm1.pop().coerce_to_i32(self)?;
        let result = b << a;
        self.context.avm1.push(result.into());
        Ok(FrameControl::Continue)
    }

    fn action_bit_or(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let a = self.context.avm1.pop().coerce_to_i32(self)?;
        let b = self.context.avm1.pop().coerce_to_i32(self)?;
        let result = a | b;
        self.context.avm1.push(result.into());
        Ok(FrameControl::Continue)
    }

    fn action_bit_rshift(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let a = self.context.avm1.pop().coerce_to_u32(self)? & 0b11111; // Only 5 bits used for shift count
        let b = self.context.avm1.pop().coerce_to_i32(self)?;
        let result = b >> a;
        self.context.avm1.push(result.into());
        Ok(FrameControl::Continue)
    }

    fn action_bit_urshift(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let a = self.context.avm1.pop().coerce_to_u32(self)? & 0b11111; // Only 5 bits used for shift count
        let b = self.context.avm1.pop().coerce_to_u32(self)?;
        let result = b >> a;
        let result = if matches!(self.swf_version(), 8..=9) {
            // In SWF8 and SWF9, unsigned right shift actually has a signed result.
            (result as i32).into()
        } else {
            result.into()
        };
        self.context.avm1.push(result);
        Ok(FrameControl::Continue)
    }

    fn action_bit_xor(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let a = self.context.avm1.pop().coerce_to_i32(self)?;
        let b = self.context.avm1.pop().coerce_to_i32(self)?;
        let result = b ^ a;
        self.context.avm1.push(result.into());
        Ok(FrameControl::Continue)
    }

    fn action_call(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // Runs any actions on the given frame.
        let arg = self.context.avm1.pop();
        let target = self.target_clip_or_root();

        // The parameter can be a frame # or a path to a movie clip with a frame number.
        let mut call_frame = None;
        if let Value::Number(frame) = arg {
            // Frame # on the current clip.
            if let Some(target) = target.as_movie_clip() {
                call_frame = Some((target, f64_to_wrapping_u32(frame)));
            }
        } else {
            // An optional path to a MovieClip and a frame #/label, such as "/clip:framelabel".
            let frame_path = arg.coerce_to_string(self)?;
            if let Some((clip, frame)) = self.resolve_variable_path(target, &frame_path)?
                && let Some(clip) = clip.as_display_object().and_then(|o| o.as_movie_clip())
            {
                if let Ok(frame) = frame.parse().map(f64_to_wrapping_u32) {
                    // First try to parse as a frame number.
                    call_frame = Some((clip, frame));
                } else if let Some(frame) = clip.frame_label_to_number(frame, self.context) {
                    // Otherwise, it's a frame label.
                    call_frame = Some((clip, frame.into()));
                }
            }
        };

        if let Some((clip, frame)) = call_frame {
            if frame <= u16::MAX as u32 {
                for action in clip.actions_on_frame(frame as u16) {
                    let _ = self.run_child_frame_for_action("[Frame Call]", clip.into(), action)?;
                }
            }
        } else {
            avm_warn!(self, "Call: Invalid call");
        }

        self.continue_if_base_clip_exists()
    }

    fn action_call_function(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let fn_name_value = self.context.avm1.pop();
        let fn_name = fn_name_value.coerce_to_string(self)?;
        let num_args = self.context.avm1.pop().coerce_to_u32(self)? as usize;
        let args = self.pop_call_args(num_args);

        let variable = self.get_variable(fn_name)?;

        let result = variable.call_with_default_this(
            self.target_clip_or_root().object1_or_undef(),
            fn_name,
            self,
            &args,
        )?;
        self.stack_push(result);

        // After any function call, execution of this frame stops if the base clip doesn't exist.
        // For example, a _root.gotoAndStop moves the timeline to a frame where the clip was removed.
        self.continue_if_base_clip_exists()
    }

    fn action_call_method(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let method_name = self.context.avm1.pop();
        let object_val = self.context.avm1.pop();
        let num_args = self.context.avm1.pop().coerce_to_u32(self)? as usize;
        let args = self.pop_call_args(num_args);

        // Can not call method on undefined/null.
        if matches!(object_val, Value::Undefined | Value::Null) {
            self.stack_push(Value::Undefined);
            return Ok(FrameControl::Continue);
        }

        let object = object_val.coerce_to_object_or_bare(self)?;

        let method_name = if method_name == Value::Undefined {
            istr!(self, "")
        } else {
            method_name.coerce_to_string(self)?
        };

        let result = if method_name.is_empty() {
            // Undefined/empty method name; call `this` as a function.
            object.call("[Anonymous]", self, Value::Undefined, &args)?
        } else {
            // Call `this[method_name]`.
            object.call_method(method_name, &args, self, ExecutionReason::FunctionCall)?
        };
        self.stack_push(result);

        self.continue_if_base_clip_exists()
    }

    fn action_cast_op(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let obj = self.context.avm1.pop();
        let constr = self.context.avm1.pop();
        // For some reason, FP does this useless extra coercion.
        if obj.is_primitive() {
            let _ = obj.coerce_to_object(self)?;
        }

        let is_instance_of = obj.instance_of(constr, self)?;
        let result = if is_instance_of { obj } else { Value::Null };
        self.context.avm1.push(result);
        Ok(FrameControl::Continue)
    }

    fn action_constant_pool(
        &mut self,
        action: ConstantPoolStrings,
    ) -> Result<FrameControl<'gc>, Error<'gc>> {
        let encoding = self.encoding();
        let mut didnt_warn = true;
        let constants = action
            .map(|s| match s {
                Ok(s) => self.strings().intern_wstr(s.decode(encoding)).into(),
                // Newest Flash Player exits on truncated constant pools. However, older versions
                // (FP9 and FP10) accept them, and will replace missing entries by `Value::Number(0)`.
                // We follow the older, more lenient behavior.
                // TODO: Return an error depending on the player version?
                Err(e) => {
                    if std::mem::take(&mut didnt_warn) {
                        avm_warn!(self, "Couldn't parse string: {e}");
                    }
                    Value::Number(0.0)
                }
            })
            .collect();

        self.context
            .avm1
            .set_constant_pool(Gc::new(self.gc(), constants));
        self.set_constant_pool(self.context.avm1.constant_pool());

        Ok(FrameControl::Continue)
    }

    fn action_decrement(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let a = self.context.avm1.pop().coerce_to_f64(self)?;
        let result = a - 1.0;
        self.context.avm1.push(result.into());
        Ok(FrameControl::Continue)
    }

    fn action_define_function(
        &mut self,
        action: DefineFunction2,
        parent_data: &SwfSlice,
    ) -> Result<FrameControl<'gc>, Error<'gc>> {
        let swf_version = self.swf_version();
        let func_data = parent_data.to_unbounded_subslice(action.actions);
        let constant_pool = self.constant_pool();
        let bc = self.base_clip.object1_or_bare(self.gc());
        let func = Avm1Function::from_swf_function(
            self.gc(),
            swf_version,
            func_data,
            action,
            self.scope(),
            constant_pool,
            // `base_clip` is usually a living `MovieClip`, so this can't fail most of the time.
            MovieClipReference::try_from_stage_object(self, bc).unwrap_or_else(|| {
                // TODO: Can the base clip ever be something else besides the root
                // when `scope.class()` is `Global`? If not, then we can just fall
                // back to `base_clip.path()` for both of these cases.
                if self.scope.class() == ScopeClass::Global {
                    // The playerglobal doesn't have any movie clips,
                    // so we need to fall back to "something" for this.
                    MovieClipReference::from_path(self.gc(), WStr::from_units(b"_root"))
                } else if self.base_clip.as_avm1_button().is_some() {
                    // It's possible to get here from a button being inside
                    // another button, in which case functions run relative
                    // to the parent button.
                    MovieClipReference::from_path(self.gc(), &self.base_clip.path())
                } else {
                    panic!("No base clip for function")
                }
            }),
        );
        let name = func.name();
        let prototype = Object::new(&self.context.strings, Some(self.prototypes().object));
        let fn_class = self.resolve_class([istr!(self, "Function")]);
        let fn_proto = fn_class.and_then(|c| c.prototype(self));
        let func_obj = FunctionObject::bytecode(Gc::new(self.gc(), func)).build(
            &self.context.strings,
            fn_proto,
            Some(prototype),
        );

        // TODO: what if the Function class doesn't exist or isn't an object?
        // TODO: what about property ordering? should we use FunctionObject::build_class_object?
        if let Some(fn_class) = fn_class {
            func_obj.define_value(
                self.gc(),
                istr!(self, "constructor"),
                fn_class.into(),
                Attribute::DONT_ENUM,
            );
        }

        if let Some(name) = name {
            self.define_local(name, func_obj.into())?;
        } else {
            self.context.avm1.push(func_obj.into());
        }

        Ok(FrameControl::Continue)
    }

    fn action_define_local(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // If the property does not exist on the local object's prototype chain, it is created on the local object.
        // Otherwise, the property is set (including calling virtual setters).
        // Though this isn't in the SWF19 spec, dot paths and slash paths are also supported and affect the related
        // object in the same way as Action::SetVariable.
        let value = self.context.avm1.pop();
        let name_val = self.context.avm1.pop();
        let name = name_val.coerce_to_string(self)?;
        self.define_local(name, value)?;
        Ok(FrameControl::Continue)
    }

    fn action_define_local_2(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // If the property does not exist on the local object's prototype chain, it is created on the local object.
        // Otherwise, the property is unchanged.
        // Though this isn't in the SWF19 spec, dot paths and slash paths are also supported and affect the related
        // object in the same way as Action::SetVariable, if the variable doesn't already exist on the mentioned object.
        let name_val = self.context.avm1.pop();
        let name = name_val.coerce_to_string(self)?;
        if !self.in_local_scope() && name.find(b":.".as_ref()).is_some() {
            if matches!(
                self.get_variable(name)?,
                CallableValue::UnCallable(Value::Undefined)
            ) {
                self.set_variable(name, Value::Undefined)?;
            }
        } else if !self.scope().locals().has_property(self, name) {
            self.scope().define_local(name, Value::Undefined, self)?;
        };
        Ok(FrameControl::Continue)
    }

    fn action_delete(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let name_val = self.context.avm1.pop();
        let name = name_val.coerce_to_string(self)?;
        let object = self.context.avm1.pop();

        let success = if let Some(object) = object.as_object_resolving_clip(self) {
            object.delete(self, name)
        } else {
            avm_warn!(self, "Cannot delete property {} from {:?}", name, object);
            false
        };
        self.context.avm1.push(success.into());

        Ok(FrameControl::Continue)
    }

    fn action_delete_2(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let name_val = self.context.avm1.pop();
        let name = name_val.coerce_to_string(self)?;

        let success = if let Some((path, var_name)) = name.rsplit_once(b":.".as_ref()) {
            let path = AvmString::new(self.gc(), path);
            let var_name = AvmString::new(self.gc(), var_name);

            let var: Value<'gc> = self.get_variable(path)?.into();
            if let Some(obj) = var.as_object_resolving_clip(self) {
                obj.delete(self, var_name)
            } else {
                if !matches!(var, Value::Null | Value::Undefined) {
                    self.context.avm_trace("Parameters of primitive types are no longer coerced into the required type - Object.");
                }
                false
            }
        } else {
            self.scope().delete(self, name)
        };

        // Fun fact: This isn't in the Adobe SWF19 spec, but this opcode returns
        // a boolean based on if the delete actually deleted something.
        self.context.avm1.push(success.into());

        Ok(FrameControl::Continue)
    }

    fn action_divide(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let a = self.context.avm1.pop().coerce_to_f64(self)?;
        let b = self.context.avm1.pop().coerce_to_f64(self)?;

        // SWF19: "If A is zero, the result NaN, Infinity, or -Infinity is pushed to the stack in SWF 5 and later.
        // In SWF 4, the result is the string #ERROR#."
        let result: Value<'gc> = if a == 0.0 && self.swf_version() < 5 {
            AvmString::new_ascii_static(self.gc(), b"#ERROR#").into()
        } else {
            (b / a).into()
        };

        self.context.avm1.push(result);
        Ok(FrameControl::Continue)
    }

    fn action_end(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        Ok(FrameControl::Return(ReturnType::Implicit))
    }

    fn action_end_drag(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // We might not have had an opportunity to call `update_drag`
        // if AS did `startDrag(mc); stopDrag();` in one go,
        // so let's do it here.
        crate::player::Player::update_drag(self.context);

        *self.context.drag_object = None;
        Ok(FrameControl::Continue)
    }

    fn action_enumerate(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let name_value = self.context.avm1.pop();
        let name = name_value.coerce_to_string(self)?;
        let value: Value<'gc> = self.get_variable(name)?.into();
        self.context.avm1.push(Value::Undefined); // Sentinel that indicates end of enumeration

        if let Some(object) = value.as_object_resolving_clip(self) {
            for k in object.get_keys(self, false).into_iter().rev() {
                self.stack_push(k.into());
            }
        } else {
            avm_error!(self, "Cannot enumerate properties of {}", name);
        }

        Ok(FrameControl::Continue)
    }

    fn action_enumerate_2(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let value = self.context.avm1.pop();

        self.context.avm1.push(Value::Undefined); // Sentinel that indicates end of enumeration

        if let Some(object) = value.as_object_resolving_clip(self) {
            for k in object.get_keys(self, false).into_iter().rev() {
                self.stack_push(k.into());
            }
        } else {
            avm_warn!(self, "Cannot enumerate {:?}", value);
        }

        Ok(FrameControl::Continue)
    }

    fn action_equals(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // AS1 equality
        // If both of the values to compare coerce to `NaN`, the result will always be false.
        // This differs from the behavior used in `Action::Equals2`.
        let a = self.context.avm1.pop().coerce_to_f64(self)?;
        let b = self.context.avm1.pop().coerce_to_f64(self)?;
        let result = b == a;
        self.context.avm1.push(result.into()); // Diverges from spec: returns a boolean even in SWF 4
        Ok(FrameControl::Continue)
    }

    fn action_equals_2(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // Version >=5 equality
        let a = self.context.avm1.pop();
        let b = self.context.avm1.pop();
        let result = b.abstract_eq(a, self)?;
        self.context.avm1.push(result.into());
        Ok(FrameControl::Continue)
    }

    fn action_extends(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let superclass = self.context.avm1.pop().coerce_to_object_or_bare(self)?;
        let subclass = self.context.avm1.pop().coerce_to_object_or_bare(self)?;

        //TODO: What happens if we try to extend an object which has no `prototype`?
        //e.g. `class Whatever extends Object.prototype` or `class Whatever extends 5`
        let super_prototype = superclass.get(istr!(self, "prototype"), self)?;

        let sub_prototype = Object::new(self.strings(), Some(super_prototype));

        sub_prototype.define_value(
            self.gc(),
            istr!(self, "__constructor__"),
            superclass.into(),
            Attribute::DONT_ENUM,
        );

        subclass.set(istr!(self, "prototype"), sub_prototype, self)?;

        Ok(FrameControl::Continue)
    }

    fn action_get_member(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let name_val = self.context.avm1.pop();
        let name = name_val.coerce_to_string(self)?;
        let object_val = self.context.avm1.pop();
        let object = object_val.coerce_to_object_or_bare(self)?;

        let result = object.get(name, self)?;
        self.stack_push(result);

        Ok(FrameControl::Continue)
    }

    fn action_get_property(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let prop_index = self.context.avm1.pop().coerce_to_f64(self)?;
        let path = self.context.avm1.pop();

        let clip = if let Some(target) = self.target_clip() {
            self.resolve_target_display_object(target, path, true)?
        } else {
            self.resolve_target_display_object(self.base_clip(), path, false)?
        };

        let property = if !prop_index.is_finite() || prop_index <= -1.0 {
            None
        } else {
            self.context
                .avm1
                .display_properties()
                .get_by_index(prop_index as usize)
        };

        let result = if let Some(clip) = clip {
            if let Some(property) = property {
                property.get(self, clip)
            } else {
                avm_warn!(self, "GetProperty: Invalid property {}", prop_index);
                Value::Undefined
            }
        } else {
            avm_warn!(self, "GetProperty: Invalid target {:?}", path);
            Value::Undefined
        };

        self.stack_push(result);
        Ok(FrameControl::Continue)
    }

    fn action_get_time(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        self.context.times_get_time_called += 1;
        // heuristic to detect busy loops used for delays and slowly progress fake time
        if self.context.times_get_time_called >= 20
            && self.context.times_get_time_called.is_multiple_of(5)
        {
            *self.context.time_offset += 1;
        }

        let time = Instant::now()
            .duration_since(self.context.start_time)
            .as_millis() as u32;
        let result = time.wrapping_add(*self.context.time_offset);
        self.context.avm1.push(result.into());
        Ok(FrameControl::Continue)
    }

    fn action_get_variable(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let var_path = self.context.avm1.pop();
        let path = var_path.coerce_to_string(self)?;

        let value: Value<'gc> = self.get_variable(path)?.into();

        let value = if self.swf_version() <= 4 {
            value.as_swf4_variable()
        } else {
            value
        };

        self.stack_push(value);

        Ok(FrameControl::Continue)
    }

    fn action_get_url(&mut self, action: GetUrl) -> Result<FrameControl<'gc>, Error<'gc>> {
        let target = action.target.decode(self.encoding());
        let url = action.url.decode(self.encoding());
        // TODO: Use `StageObject::get_level_by_path`.
        if target.starts_with(WStr::from_units(b"_level")) && target.len() > 6 {
            match target[6..].parse::<i32>() {
                Ok(level_id) => {
                    if url.is_empty() {
                        let level = self.get_level(level_id);
                        // Blank URL on movie loads = unload!
                        if let Some(mc) = level.and_then(|o| o.as_movie_clip()) {
                            mc.avm1_unload_movie(self.context);
                        }
                    } else {
                        let level = self.get_or_create_level(level_id);
                        let future = self.context.load_manager.load_movie_into_clip(
                            self.context.player_handle(),
                            level,
                            Request::get(url.to_string()),
                            None,
                            MovieLoaderVMData::Avm1 {
                                broadcaster: None,
                                base_clip: self.base_clip,
                            },
                        );
                        self.context.navigator.spawn_future(future);
                    }
                }
                Err(e) => avm_warn!(
                    self,
                    "Couldn't parse level id {} for action_get_url: {}",
                    target,
                    e
                ),
            }
            return Ok(FrameControl::Continue);
        }

        if let Some(fscommand) = fscommand::parse(&url) {
            fscommand::handle(fscommand, &target, self)?;
        } else {
            self.context.navigator.navigate_to_url_normalized(
                &url.to_utf8_lossy(),
                &target.to_utf8_lossy(),
                None,
            );
        }

        Ok(FrameControl::Continue)
    }

    fn action_get_url_2(&mut self, action: GetUrl2) -> Result<FrameControl<'gc>, Error<'gc>> {
        // TODO: Support `LoadVariablesFlag`, `LoadTargetFlag`
        // TODO: What happens if there's only one string?
        let target_val = self.context.avm1.pop();
        let target = target_val.coerce_to_string(self)?;
        let url_val = self.context.avm1.pop();
        let url = url_val.coerce_to_string(self)?;

        if let Some(fscommand) = fscommand::parse(&url) {
            // `target` = fscommand arguments!
            fscommand::handle(fscommand, &target, self)?;
            return Ok(FrameControl::Continue);
        }

        // TODO: Use `StageObject::get_level_by_path`.
        let level_target = if target.starts_with(WStr::from_units(b"_level")) && target.len() >= 6 {
            match target[6..].parse::<f64>() {
                Ok(level_id) => level_id as i32,
                Err(_) => {
                    if target.len() == 6 {
                        0
                    } else {
                        -1
                    }
                }
            }
        } else {
            -1
        };

        let mut clip_target: Option<DisplayObject<'gc>> = if level_target > -1 {
            self.get_level(level_target)
        } else if action.is_load_vars() || action.is_target_sprite() {
            if let Some(target) = target_val.as_object_resolving_clip(self) {
                target.as_display_object()
            } else if target.is_empty() && self.target_clip().is_none() {
                // An empty path refers to the current target. Without one
                // (e.g. after a failed `tellTarget`), it targets nothing.
                None
            } else {
                let start = self.target_clip_or_root();
                self.resolve_target_display_object(start, target_val, true)?
            }
        } else {
            None
        };

        if action.is_load_vars() {
            // `loadVariables` or `loadVariablesNum` call.
            // Depending on the situation, it will open a link in the browser instead.
            let mut is_load_vars = true;
            if !(action.is_target_sprite() || level_target > -1) {
                is_load_vars = false;
                if matches!(target_val, Value::Object(_) | Value::MovieClip(_))
                    && let Some(clip) = clip_target
                {
                    is_load_vars = DisplayObject::ptr_eq(clip, self.base_clip().avm1_root());
                }
            }
            if is_load_vars {
                if let Some(clip_target) = clip_target {
                    let target_obj = clip_target.object1_or_bare(self.gc());
                    let request = self.locals_into_request(
                        url,
                        NavigationMethod::from_send_vars_method(action.send_vars_method()),
                    );
                    let future =
                        crate::loader::load_form_into_object(self.context, target_obj, request);
                    self.context.navigator.spawn_future(future);
                }
                return Ok(FrameControl::Continue);
            }
        } else if action.is_target_sprite() {
            // `loadMovie`, `unloadMovie` or `unloadMovieNum` call.
            if url.is_empty() {
                // Blank URL on movie loads = unload!
                if let Some(mc) = clip_target.and_then(|o| o.as_movie_clip()) {
                    mc.avm1_unload_movie(self.context);
                }
            } else {
                if clip_target.is_none() && level_target > -1 {
                    // Ensure the level exists
                    // [NA] TODO: This should actually create the level in the future when it's loaded
                    clip_target = Some(self.get_or_create_level(level_target));
                }
                if let Some(clip_target) = clip_target {
                    let request = self.locals_into_request(
                        url,
                        NavigationMethod::from_send_vars_method(action.send_vars_method()),
                    );
                    let future = self.context.load_manager.load_movie_into_clip(
                        self.context.player_handle(),
                        clip_target,
                        request,
                        None,
                        MovieLoaderVMData::Avm1 {
                            broadcaster: None,
                            base_clip: self.base_clip,
                        },
                    );
                    self.context.navigator.spawn_future(future);
                }
            }
            return Ok(FrameControl::Continue);
        } else if level_target > -1 {
            // `loadMovieNum` call.
            if clip_target.is_none() && level_target > -1 {
                // Ensure the level exists
                // [NA] TODO: This should actually create the level in the future when it's loaded
                clip_target = Some(self.get_or_create_level(level_target));
            }
            if let Some(clip_target) = clip_target {
                if url.is_empty() {
                    // Blank URL on movie loads = unload!
                    if let Some(mc) = clip_target.as_movie_clip() {
                        mc.avm1_unload_movie(self.context);
                    }
                } else {
                    let future = self.context.load_manager.load_movie_into_clip(
                        self.context.player_handle(),
                        clip_target,
                        Request::get(url.to_utf8_lossy().into_owned()),
                        None,
                        MovieLoaderVMData::Avm1 {
                            broadcaster: None,
                            base_clip: self.base_clip,
                        },
                    );
                    self.context.navigator.spawn_future(future);
                }
            }
            return Ok(FrameControl::Continue);
        }

        // `getURL` call.
        let vars = match NavigationMethod::from_send_vars_method(action.send_vars_method()) {
            Some(method) => Some((method, self.locals_into_form_values())),
            None => None,
        };

        self.context.navigator.navigate_to_url_normalized(
            &url.to_utf8_lossy(),
            &target.to_utf8_lossy(),
            vars,
        );

        Ok(FrameControl::Continue)
    }

    fn action_goto_frame(&mut self, action: GotoFrame) -> Result<FrameControl<'gc>, Error<'gc>> {
        if let Some(clip) = self.target_clip() {
            if let Some(clip) = clip.as_movie_clip() {
                // The frame on the stack is 0-based, not 1-based.
                let goto_info = GotoInfo {
                    frame: action.frame + 1,
                    stop_or_play: StopOrPlay::Stop,
                };

                clip.goto_frame(self.context, goto_info);
            } else {
                avm_error!(self, "GotoFrame failed: Target is not a MovieClip");
            }
        } else {
            avm_error!(self, "GotoFrame failed: Invalid target");
        }
        Ok(FrameControl::Continue)
    }

    fn action_goto_frame_2(&mut self, action: GotoFrame2) -> Result<FrameControl<'gc>, Error<'gc>> {
        // Version 4+ gotoAndPlay/gotoAndStop
        // Param can either be a frame number or a frame label.
        if let Some(clip) = self.target_clip_or_root().as_movie_clip() {
            let frame = self.context.avm1.pop();

            let stop_or_play = if action.set_playing {
                StopOrPlay::Play
            } else {
                StopOrPlay::Stop
            };

            let _ = globals::movie_clip::goto_frame(
                clip,
                self,
                &[frame],
                stop_or_play,
                action.scene_offset,
            );
        } else {
            avm_warn!(self, "GotoFrame2: Target is not a MovieClip");
        }
        Ok(FrameControl::Continue)
    }

    fn action_goto_label(&mut self, action: GotoLabel) -> Result<FrameControl<'gc>, Error<'gc>> {
        if let Some(clip) = self.target_clip() {
            if let Some(clip) = clip.as_movie_clip() {
                let label = action.label.decode(self.encoding());
                if let Some(frame) = clip.frame_label_to_number(&label, self.context) {
                    let goto_info = GotoInfo {
                        frame,
                        stop_or_play: StopOrPlay::Stop,
                    };

                    clip.goto_frame(self.context, goto_info);
                } else {
                    avm_warn!(self, "GoToLabel: Frame label '{:?}' not found", label);
                }
            } else {
                avm_warn!(self, "GoToLabel: Target is not a MovieClip");
            }
        } else {
            avm_warn!(self, "GoToLabel: Invalid target");
        }
        Ok(FrameControl::Continue)
    }

    fn action_if<'b>(
        &mut self,
        action: If,
        reader: &mut Reader<'b>,
        data: &'b SwfSlice,
    ) -> Result<FrameControl<'gc>, Error<'gc>> {
        let val = self.context.avm1.pop();
        if val.as_bool(self.swf_version()) {
            reader.seek(data.entire_data(), action.offset);
        }
        Ok(FrameControl::Continue)
    }

    fn action_increment(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let a = self.context.avm1.pop().coerce_to_f64(self)?;
        let result = a + 1.0;
        self.context.avm1.push(result.into());
        Ok(FrameControl::Continue)
    }

    fn action_init_array(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let num_elements = self.context.avm1.pop().coerce_to_f64(self)?;
        let result = if num_elements < 0.0 || num_elements > i32::MAX.into() {
            // InitArray pops no args and pushes undefined if num_elements is out of range.
            Value::Undefined
        } else {
            ArrayBuilder::new(self)
                .with((0..num_elements as i32).map(|_| self.context.avm1.pop()))
                .into()
        };

        self.context.avm1.push(result);
        Ok(FrameControl::Continue)
    }

    fn action_init_object(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let num_props = self.context.avm1.pop().coerce_to_f64(self)?;
        let result = if num_props < 0.0 || num_props > i32::MAX.into() {
            // InitArray pops no args and pushes undefined if num_props is out of range.
            Value::Undefined
        } else {
            let proto = self.resolve_prototype([istr!(self, "Object")]);
            let object = Object::new(&self.context.strings, proto);
            for _ in 0..num_props as usize {
                let value = self.context.avm1.pop();
                let name_val = self.context.avm1.pop();
                let name = name_val.coerce_to_string(self)?;
                object.set(name, value, self)?;
            }
            Value::Object(object)
        };

        self.stack_push(result);
        Ok(FrameControl::Continue)
    }

    fn action_implements_op(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // Old Flash Players used to coerce primitives as well. However, this was changed and
        // now the following is logged:
        // Parameters of primitive types are no longer coerced into the required type - Object.
        let constructor = self.context.avm1.pop().as_object_resolving_clip(self);
        if constructor.is_none() {
            avm_warn!(self, "ImplementsOp: primitive not coerced into object");
        }

        let count = self.context.avm1.pop();
        // Old Flash Players (at least FP9) used to coerce objects as well. However, this was
        // changed at some point and instead the following is logged:
        // "Parameters of type Object are no longer coerced into the required primitive type - number."
        // Newer Flash Players coerce only primitives, and treat objects as 0.
        let count = if count.is_primitive() {
            count.coerce_to_i32(self)? as usize
        } else {
            avm_warn!(self, "ImplementsOp: Object not coerced into number");
            0
        };
        let count = count.min(self.context.avm1.stack_len());

        // This is a noop if there are no interfaces.
        if count > 0 {
            let mut interfaces = Vec::with_capacity(count);

            for _ in 0..count {
                // Old Flash Players used to coerce primitives as well. However, this was changed and
                // now the following is logged:
                // Parameters of primitive types are no longer coerced into the required type - Object.
                if let Some(obj) = self.context.avm1.pop().as_object_resolving_clip(self) {
                    if let Some(Value::Object(prototype)) = obj.prototype(self) {
                        interfaces.push(prototype);
                    }
                } else {
                    avm_warn!(self, "ImplementsOp: primitive not coerced into object");
                }
            }

            if let Some(prototype) = constructor
                .filter(|_| self.swf_version() >= 7)
                .and_then(|o| o.prototype(self))
                .and_then(|p| p.as_object_resolving_clip(self))
            {
                prototype.set_interfaces(self.gc(), interfaces);
            }
        }

        Ok(FrameControl::Continue)
    }

    fn action_instance_of(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let constr = self.context.avm1.pop();
        let obj = self.context.avm1.pop();
        let result = obj.instance_of(constr, self)?;
        self.context.avm1.push(result.into());
        Ok(FrameControl::Continue)
    }

    fn action_jump<'b>(
        &mut self,
        action: Jump,
        reader: &mut Reader<'b>,
        data: &'b SwfSlice,
    ) -> Result<FrameControl<'gc>, Error<'gc>> {
        reader.seek(data.entire_data(), action.offset);
        Ok(FrameControl::Continue)
    }

    fn action_less(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // AS1 less than
        // If one of the values to compare coerces to `NaN`, the result will be false.
        // This differs from the behavior used in `Action::Less2`.
        let a = self.context.avm1.pop();
        let b = self.context.avm1.pop();
        let result = b.coerce_to_f64(self)? < a.coerce_to_f64(self)?;
        self.context.avm1.push(result.into()); // Diverges from spec: returns a boolean even in SWF 4
        Ok(FrameControl::Continue)
    }

    fn action_less_2(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // ECMA-262 s. 11.8.1
        let a = self.context.avm1.pop();
        let b = self.context.avm1.pop();
        let result = b.abstract_lt(a, self)?;
        self.context.avm1.push(result);
        Ok(FrameControl::Continue)
    }

    fn action_greater(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // ECMA-262 s. 11.8.2
        let a = self.context.avm1.pop();
        let b = self.context.avm1.pop();
        let result = a.abstract_lt(b, self)?;
        self.context.avm1.push(result);
        Ok(FrameControl::Continue)
    }

    fn action_mb_ascii_to_char(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // In SWF6+, this operates on UTF-16 code units.
        // TODO: In SWF5 and below, this operates on locale-dependent characters.
        let char_code: u32 = self.context.avm1.pop().coerce_to_u16(self)?.into();
        let result = if char_code != 0 {
            // Unpaired surrogates turn into replacement char.
            char::try_from(char_code)
                .unwrap_or(char::REPLACEMENT_CHARACTER)
                .to_string()
        } else {
            String::default()
        };
        self.context
            .avm1
            .push(AvmString::new_utf8(self.gc(), result).into());
        Ok(FrameControl::Continue)
    }

    fn action_mb_char_to_ascii(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // SWF4 mbord function
        // In SWF6+, this operates on UTF-16 code units.
        // In SWF5 and below, this operates on locale-dependent characters.
        let val = self.context.avm1.pop();
        let s = val.coerce_to_string(self)?;
        let char_code = s.get(0).unwrap_or(0);
        let c = if self.swf_version() < 6 {
            char::from(char_code as u8)
        } else {
            // Unpaired surrogate characters should return the code point for the replacement character.
            // Try to convert the code unit back to a character, which will fail if this is invalid UTF-16 (unpaired surrogate).
            crate::string::utils::utf16_code_unit_to_char(char_code)
        };
        self.context.avm1.push(u32::from(c).into());
        Ok(FrameControl::Continue)
    }

    fn action_mb_string_extract(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // SWF4 mbsubstring
        // In SWF6+, this operates on UTF-16 code units.
        // In SWF5 and below, this operates on locale-dependent characters.
        let len = self.context.avm1.pop().coerce_to_i32(self)?;
        let len = usize::try_from(len).ok();

        // Index is 1-based for this opcode.
        let start = self.context.avm1.pop().coerce_to_i32(self)?;
        let start = if start >= 1 { start as usize - 1 } else { 0 };

        let val = self.context.avm1.pop();
        let s = val.coerce_to_string(self)?;

        let end = len
            .and_then(|l| start.checked_add(l))
            .filter(|l| *l <= s.len())
            .unwrap_or_else(|| s.len());

        let result = &s[start.min(end)..end];
        self.context
            .avm1
            .push(AvmString::new(self.gc(), result).into());
        Ok(FrameControl::Continue)
    }

    fn action_mb_string_length(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let val = self.context.avm1.pop();
        let len = val.coerce_to_string(self)?.len();
        self.context.avm1.push((len as f64).into());
        Ok(FrameControl::Continue)
    }

    fn action_multiply(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let a = self.context.avm1.pop();
        let b = self.context.avm1.pop();
        let result = b.coerce_to_f64(self)? * a.coerce_to_f64(self)?;
        self.context.avm1.push(result.into());
        Ok(FrameControl::Continue)
    }

    fn action_modulo(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // TODO: Wrong operands?
        let a = self.context.avm1.pop().coerce_to_f64(self)?;
        let b = self.context.avm1.pop().coerce_to_f64(self)?;
        let result = b % a;
        self.context.avm1.push(result.into());
        Ok(FrameControl::Continue)
    }

    fn action_not(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let a = self.context.avm1.pop();
        let result = !a.as_bool(self.swf_version());
        self.context.avm1.push(result.into()); // Diverges from spec: returns a boolean even in SWF 4
        Ok(FrameControl::Continue)
    }

    fn action_next_frame(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        if let Some(clip) = self.target_clip() {
            if let Some(clip) = clip.as_movie_clip() {
                clip.next_frame(self.context);
            } else {
                avm_warn!(self, "NextFrame: Target is not a MovieClip");
            }
        } else {
            avm_warn!(self, "NextFrame: Invalid target");
        }
        Ok(FrameControl::Continue)
    }

    fn action_new_method(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let method_name = self.context.avm1.pop();
        let object_val = self.context.avm1.pop();
        let num_args = self.context.avm1.pop().coerce_to_u32(self)? as usize;
        let args = self.pop_call_args(num_args);

        // Can not call method on undefined/null.
        if matches!(object_val, Value::Undefined | Value::Null) {
            self.context.avm1.push(Value::Undefined);
            return Ok(FrameControl::Continue);
        }

        let object = object_val.coerce_to_object_or_bare(self)?;

        let method_name = if method_name == Value::Undefined {
            istr!(self, "")
        } else {
            method_name.coerce_to_string(self)?
        };

        let result = if method_name.is_empty() {
            // Undefined/empty method name; construct `this` as a function.
            object.construct(self, &args)?
        } else {
            let constructor = object.get(method_name, self)?;
            if let Value::Object(constructor) = constructor {
                // Construct `this[method_name]`.
                constructor.construct(self, &args)?
            } else {
                avm_warn!(
                    self,
                    "Tried to construct with non-object constructor {:?}",
                    constructor
                );
                Value::Undefined
            }
        };

        self.stack_push(result);

        self.continue_if_base_clip_exists()
    }

    fn action_new_object(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let fn_name_val = self.context.avm1.pop();
        let fn_name = fn_name_val.coerce_to_string(self)?;
        let num_args = self.context.avm1.pop().coerce_to_u32(self)? as usize;
        let args = self.pop_call_args(num_args);

        let name_value: Value<'gc> = self.resolve(fn_name)?.into();
        let constructor = name_value.coerce_to_object_or_bare(self)?;
        let result = constructor.construct(self, &args)?;
        self.stack_push(result);

        self.continue_if_base_clip_exists()
    }

    fn action_or(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // AS1 logical or
        let a = self.context.avm1.pop();
        let b = self.context.avm1.pop();
        let result = b.as_bool(self.swf_version()) || a.as_bool(self.swf_version());
        self.context.avm1.push(result.into()); // Diverges from spec: returns a boolean even in SWF 4
        Ok(FrameControl::Continue)
    }

    fn action_play(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        if let Some(clip) = self.target_clip() {
            if let Some(clip) = clip.as_movie_clip() {
                clip.play()
            } else {
                avm_warn!(self, "Play: Target is not a MovieClip");
            }
        } else {
            avm_warn!(self, "Play: Invalid target");
        }
        Ok(FrameControl::Continue)
    }

    fn action_prev_frame(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        if let Some(clip) = self.target_clip() {
            if let Some(clip) = clip.as_movie_clip() {
                clip.prev_frame(self.context);
            } else {
                avm_warn!(self, "PrevFrame: Target is not a MovieClip");
            }
        } else {
            avm_warn!(self, "PrevFrame: Invalid target");
        }
        Ok(FrameControl::Continue)
    }

    fn action_pop(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        self.context.avm1.pop();
        Ok(FrameControl::Continue)
    }

    fn action_push(&mut self, action: PushValues) -> Result<FrameControl<'gc>, Error<'gc>> {
        for value in action {
            use swf::avm1::types::Value as SwfValue;
            let value = match value? {
                SwfValue::Undefined => Value::Undefined,
                SwfValue::Null => Value::Null,
                SwfValue::Bool(v) => v.into(),
                SwfValue::Int(v) => v.into(),
                SwfValue::Float(v) => v.into(),
                SwfValue::Double(v) => v.into(),
                SwfValue::Str(v) => AvmString::new(self.gc(), v.decode(self.encoding())).into(),
                SwfValue::Register(v) => self.current_register(v),
                SwfValue::ConstantPool(i) => {
                    if let Some(value) = self.constant_pool().get(i as usize) {
                        *value
                    } else {
                        avm_warn!(
                            self,
                            "ActionPush: Constant pool index {} out of range (len = {})",
                            i,
                            self.constant_pool().len()
                        );
                        Value::Undefined
                    }
                }
                SwfValue::Invalid { kind } => {
                    // Newest Flash Player exits on unknown value types. However, older versions
                    // (at least FP9) just ignore them and continue to the next value.
                    // We follow the lenient behavior in order to support more content (e.g. #8389
                    // doesn't work on newest Flash Player).
                    // TODO: Return an error depending on the player version?
                    avm_warn!(self, "Invalid value type in ActionPush: {kind}");
                    continue;
                }
            };
            self.stack_push(value); // Needs to handle MovieClipReferences, in case pushing a register
        }
        Ok(FrameControl::Continue)
    }

    fn action_push_duplicate(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let val = self.context.avm1.pop();
        self.context.avm1.push(val);
        self.context.avm1.push(val);
        Ok(FrameControl::Continue)
    }

    fn action_random_number(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // The max value is clamped to the range [0, 2^31 - 1).
        let max = self.context.avm1.pop().coerce_to_f64(self)? as i32;
        let result = if max > 0 {
            self.context.rng.generate_random_number(self.context.locale) % max
        } else {
            0
        };
        self.context.avm1.push(result.into());
        Ok(FrameControl::Continue)
    }

    fn action_remove_sprite(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let target = self.context.avm1.pop();
        let start_clip = self.target_clip_or_root();
        let target_clip = self.resolve_target_display_object(start_clip, target, true)?;

        if let Some(target_clip) = target_clip {
            crate::avm1::globals::remove_display_object(target_clip, self);
            if self.target_clip().is_some_and(|clip| clip.avm1_removed()) {
                // Revert the target to the base clip, or `None` if the base was also removed
                self.set_target_clip(Some(self.base_clip()));

                let clip_obj = self.target_clip_or_root().object1_or_bare(self.gc());

                self.set_scope(Scope::new_target_scope(self.scope(), clip_obj, self.gc()));
            }
        } else {
            avm_warn!(self, "RemoveSprite: Source is not a display object");
        }
        Ok(FrameControl::Continue)
    }

    fn action_return(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let return_value = self.context.avm1.pop();

        Ok(FrameControl::Return(ReturnType::Explicit(return_value)))
    }

    fn action_set_member(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let value = self.context.avm1.pop();
        let name_val = self.context.avm1.pop();
        let name = name_val.coerce_to_string(self)?;

        let object = self.context.avm1.pop().coerce_to_object_or_bare(self)?;
        object.set(name, value, self)?;

        Ok(FrameControl::Continue)
    }

    fn action_set_property(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let prop_value = self.context.avm1.pop();
        let prop_index = self.context.avm1.pop().coerce_to_f64(self)?;
        let path = self.context.avm1.pop();

        let clip = if let Some(target) = self.target_clip() {
            self.resolve_target_display_object(target, path, true)?
        } else {
            self.resolve_target_display_object(self.base_clip(), path, false)?
        };

        let property = if !prop_index.is_finite() || prop_index <= -1.0 {
            None
        } else if let Some(property) = self
            .context
            .avm1
            .display_properties()
            .get_by_index(prop_index as usize)
        {
            if clip.is_none() || property.is_read_only() {
                // `prop_value` must be coerced even if the target is invalid or the property is read-only.
                // This behavior is consistent since Flash Player 21. Previous versions usually only coerce
                // when valid data is provided, but Flash Player 19 and 20 make no coercion *at all*.
                let _ = crate::avm1::object::stage_object::action_property_coerce(
                    self,
                    prop_index as usize,
                    prop_value,
                );
            }
            Some(property)
        } else {
            None
        };

        if let Some(clip) = clip {
            if let Some(property) = property {
                property.set(self, clip, prop_value)?;
            } else {
                avm_warn!(self, "SetProperty: Invalid property {}", prop_index);
            }
        } else {
            avm_warn!(self, "SetProperty: Invalid target {:?}", path);
        };

        Ok(FrameControl::Continue)
    }

    fn action_set_variable(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // Flash 4-style variable
        let value = self.context.avm1.pop();
        let var_path_val = self.context.avm1.pop();
        let var_path = var_path_val.coerce_to_string(self)?;
        self.set_variable(var_path, value)?;
        Ok(FrameControl::Continue)
    }

    fn action_strict_equals(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // The same as normal equality but types must match
        let a = self.context.avm1.pop();
        let b = self.context.avm1.pop();
        let result = a == b;
        self.context.avm1.push(result.into());
        Ok(FrameControl::Continue)
    }

    fn action_set_target(&mut self, action: SetTarget) -> Result<FrameControl<'gc>, Error<'gc>> {
        let target = action.target.decode(self.encoding());
        self.set_target(&target)
    }

    fn action_set_target_2(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let target = self.context.avm1.pop();

        let base_clip = self.base_clip();
        if base_clip.avm1_removed() {
            self.set_target_clip(None);
            return Ok(FrameControl::Continue);
        }

        match target {
            Value::Undefined => {
                // In SWF6 and below, SetTarget2 on an undefined object resets the target to the base clip
                if self.swf_version() > 6 {
                    self.set_target_clip(None);
                } else {
                    self.set_target_clip(Some(base_clip));
                }
            }
            _ => {
                let target = target.coerce_to_string(self)?;
                return self.set_target(&target);
            }
        };

        let clip_obj = self.target_clip_or_base_clip().object1_or_bare(self.gc());

        self.set_scope(Scope::new_target_scope(self.scope(), clip_obj, self.gc()));
        Ok(FrameControl::Continue)
    }

    fn action_stack_swap(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let a = self.context.avm1.pop();
        let b = self.context.avm1.pop();
        self.context.avm1.push(a);
        self.context.avm1.push(b);
        Ok(FrameControl::Continue)
    }

    fn action_start_drag(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let target = self.context.avm1.pop();
        let start_clip = self.target_clip_or_root();
        let display_object = self.resolve_target_display_object(start_clip, target, true)?;

        let lock_center = self.context.avm1.pop().coerce_to_i32(self)? == 1;
        let constrain = self.context.avm1.pop().coerce_to_i32(self)? == 1;
        let constraint_args = if constrain {
            let y_max = self.context.avm1.pop().coerce_to_f64(self)?;
            let x_max = self.context.avm1.pop().coerce_to_f64(self)?;
            let y_min = self.context.avm1.pop().coerce_to_f64(self)?;
            let x_min = self.context.avm1.pop().coerce_to_f64(self)?;
            Some([x_min, y_min, x_max, y_max])
        } else {
            None
        };

        if let Some(display_object) = display_object {
            globals::movie_clip::start_drag_impl(
                display_object,
                self,
                lock_center,
                constraint_args,
            );
        } else {
            avm_warn!(self, "StartDrag: Invalid target");
        }

        Ok(FrameControl::Continue)
    }

    fn action_stop(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        if let Some(clip) = self.target_clip() {
            if let Some(clip) = clip.as_movie_clip() {
                clip.stop(self.context);
            } else {
                avm_warn!(self, "Stop: Target is not a MovieClip");
            }
        } else {
            avm_warn!(self, "Stop: Invalid target");
        }
        Ok(FrameControl::Continue)
    }

    fn action_stop_sounds(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        self.context.stop_all_sounds();
        Ok(FrameControl::Continue)
    }

    fn action_store_register(
        &mut self,
        action: StoreRegister,
    ) -> Result<FrameControl<'gc>, Error<'gc>> {
        // The value must remain on the stack.
        let val = self.context.avm1.pop();
        self.context.avm1.push(val);
        self.set_current_register(action.register, val);
        Ok(FrameControl::Continue)
    }

    fn action_string_add(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // SWFv4 string concatenation
        // TODO(Herschel): Result with non-string operands?
        let a = self.context.avm1.pop().coerce_to_string(self)?;
        let b = self.context.avm1.pop().coerce_to_string(self)?;
        let s = AvmString::concat(self.gc(), b, a);
        self.context.avm1.push(s.into());
        Ok(FrameControl::Continue)
    }

    fn action_string_equals(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // AS1 strcmp
        let a = self.context.avm1.pop().coerce_to_string(self)?;
        let b = self.context.avm1.pop().coerce_to_string(self)?;
        let result = b == a;
        self.context.avm1.push(result.into()); // Diverges from spec: returns a boolean even in SWF 4
        Ok(FrameControl::Continue)
    }

    fn action_string_extract(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // SWF4 substring function
        let len = self.context.avm1.pop().coerce_to_i32(self)?;
        let len = usize::try_from(len).ok();

        // Index is 1-based for this opcode.
        let start = self.context.avm1.pop().coerce_to_i32(self)?;
        let start = if start >= 1 { start as usize - 1 } else { 0 };

        let val = self.context.avm1.pop();
        let s = val.coerce_to_string(self)?;

        let end = len
            .and_then(|l| start.checked_add(l))
            .filter(|l| *l <= s.len())
            .unwrap_or_else(|| s.len());

        let result = &s[start.min(end)..end];
        self.context
            .avm1
            .push(AvmString::new(self.gc(), result).into());
        Ok(FrameControl::Continue)
    }

    fn action_string_greater(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // AS1 strcmp
        let a = self.context.avm1.pop();
        let b = self.context.avm1.pop();
        let result = b.coerce_to_string(self)?.gt(&a.coerce_to_string(self)?);
        self.context.avm1.push(result.into());
        Ok(FrameControl::Continue)
    }

    fn action_string_length(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // AS1 strlen
        // In SWF6+, this is the same as String.length (returns number of UTF-16 code units).
        // TODO: In SWF5, this returns the byte length, even though the encoding is locale dependent.
        let val = self.context.avm1.pop().coerce_to_string(self)?;
        self.context.avm1.push(Value::from_usize_lossy(val.len()));
        Ok(FrameControl::Continue)
    }

    fn action_string_less(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // AS1 strcmp
        let a = self.context.avm1.pop().coerce_to_string(self)?;
        let b = self.context.avm1.pop().coerce_to_string(self)?;
        let result = b.lt(&a);
        self.context.avm1.push(result.into()); // Diverges from spec: returns a boolean even in SWF 4
        Ok(FrameControl::Continue)
    }

    fn action_subtract(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let a = self.context.avm1.pop().coerce_to_f64(self)?;
        let b = self.context.avm1.pop().coerce_to_f64(self)?;
        let result = b - a;
        self.context.avm1.push(result.into());
        Ok(FrameControl::Continue)
    }

    fn action_target_path(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        // Prints out the dot-path for the parameter.
        // Parameter must be a display object (not a string path).
        let param = self.context.avm1.pop().coerce_to_object_or_bare(self)?;
        let result = if let Some(display_object) = param.as_display_object() {
            let path = display_object.path();
            AvmString::new(self.gc(), path).into()
        } else {
            Value::Undefined
        };
        self.context.avm1.push(result);
        Ok(FrameControl::Continue)
    }

    fn action_throw(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let value = self.context.avm1.pop();
        Err(Error::ThrownValue(value))
    }

    fn action_toggle_quality(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        use ruffle_render::quality::StageQuality;
        // Toggle between `Low` and `High`/`Best` quality.
        // This op remembers whether the stage quality was `Best` or higher, so we have to maintain
        // the bitmap downsampling flag to ensure we toggle back to the proper quality.
        let use_bitmap_downsamping = self.context.stage.use_bitmap_downsampling();
        let new_quality = match self.context.stage.quality() {
            StageQuality::High | StageQuality::Best => StageQuality::Low,
            _ if use_bitmap_downsamping => StageQuality::Best,
            _ => StageQuality::High,
        };
        self.context.stage.set_quality(self.context, new_quality);
        self.context
            .stage
            .set_use_bitmap_downsampling(use_bitmap_downsamping);
        Ok(FrameControl::Continue)
    }

    fn action_to_integer(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let val = self.context.avm1.pop();
        let result = val.coerce_to_i32(self)?;
        self.context.avm1.push(result.into());
        Ok(FrameControl::Continue)
    }

    fn action_to_number(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let val = self.context.avm1.pop();
        let result = val.coerce_to_f64(self)?;
        self.context.avm1.push(result.into());
        Ok(FrameControl::Continue)
    }

    fn action_to_string(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let val = self.context.avm1.pop();
        let string = val.coerce_to_string(self)?;
        self.context.avm1.push(string.into());
        Ok(FrameControl::Continue)
    }

    fn action_trace(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let val = self.context.avm1.pop();

        let mut ctrl = Ok(FrameControl::Continue);
        let out = if val == Value::Undefined {
            // trace always prints "undefined" even though SWF6 and below normally
            // coerce undefined to "".
            "undefined".into()
        } else {
            match val.coerce_to_string(self) {
                Ok(s) => s.as_wstr().to_utf8_lossy(),
                // If the coercion throws, trace both prints a fallback value and
                // propagates the exception.
                Err(err) => {
                    ctrl = Err(err);
                    "[type Object]".into()
                }
            }
        };

        self.context.avm_trace(&out);
        ctrl
    }

    fn action_try(
        &mut self,
        action: &Try,
        parent_data: &SwfSlice,
    ) -> Result<FrameControl<'gc>, Error<'gc>> {
        let original_stack_size = self.context.avm1.stack_len();
        let mut result = self.run_actions(parent_data.to_unbounded_subslice(action.try_body));

        if let Some((catch_vars, actions)) = &action.catch_body
            && let Err(Error::ThrownValue(value)) = &result
        {
            self.context.avm1.truncate_stack(original_stack_size);
            let unload_target = self.unload_target;
            let mut activation = Activation::from_action(
                self.context,
                self.id.child("[Catch]"),
                self.swf_version(),
                self.scope,
                self.constant_pool,
                self.base_clip,
                self.this,
                self.callee,
                &[],
            );

            activation.local_registers = self.local_registers;
            activation.set_unload_target(unload_target);

            match catch_vars {
                CatchVar::Var(name) => {
                    let name = AvmString::new(activation.gc(), name.decode(activation.encoding()));
                    activation.set_variable(name, value.to_owned())?
                }
                CatchVar::Register(id) => activation.set_current_register(*id, value.to_owned()),
            }

            result = activation.run_actions(parent_data.to_unbounded_subslice(actions));
        }

        if let Some(actions) = action.finally_body
            && let ReturnType::Explicit(value) =
                self.run_actions(parent_data.to_unbounded_subslice(actions))?
        {
            return Ok(FrameControl::Return(ReturnType::Explicit(value)));
        }

        match result? {
            ReturnType::Implicit => Ok(FrameControl::Continue),
            ReturnType::Explicit(value) => Ok(FrameControl::Return(ReturnType::Explicit(value))),
        }
    }

    fn action_type_of(&mut self) -> Result<FrameControl<'gc>, Error<'gc>> {
        let type_of = self.context.avm1.pop().type_of(self);
        self.context.avm1.push(type_of.into());
        Ok(FrameControl::Continue)
    }

    fn action_wait_for_frame(
        &mut self,
        action: WaitForFrame,
        r: &mut Reader<'_>,
    ) -> Result<FrameControl<'gc>, Error<'gc>> {
        let frame_num = action.frame;
        let loaded = if frame_num > 16000 {
            // Exceeded maximum number of frames.
            false
        } else {
            self.target_clip()
                .and_then(|dobj| dobj.as_movie_clip())
                .map(|mc| mc.frames_loaded() >= min(frame_num, mc.header_frames()) as i32)
                .unwrap_or(true)
        };

        if !loaded {
            // Note that the offset is given in # of actions, NOT in bytes.
            // Read the actions and toss them away.
            skip_actions(r, action.num_actions_to_skip);
        }

        Ok(FrameControl::Continue)
    }

    fn action_wait_for_frame_2(
        &mut self,
        action: WaitForFrame2,
        r: &mut Reader<'_>,
    ) -> Result<FrameControl<'gc>, Error<'gc>> {
        let frame_val = self.context.avm1.pop();
        let frame_num = match frame_val {
            Value::Number(n) if n.fract() == 0.0 => f64_to_wrapping_i32(n),
            val => {
                // The SWF19 spec says that the frame is evaluated in the same way as `Action::GotoFrame2`.
                // Though this may be true, this doesn't seem to work in practice for things like a label
                // name, as it is not possible to verify its existence if the related frame is not loaded
                // yet. In this situation, this action will consider the frame as loaded.
                let frame_str = val.coerce_to_string(self)?;
                match frame_str.parse::<f64>() {
                    Ok(n) if n.fract() == 0.0 => f64_to_wrapping_i32(n),
                    _ => 0,
                }
            }
        };
        let frame_num = frame_num.wrapping_sub(1);
        let frame_num = frame_num.saturating_add(1);

        let loaded = if frame_num > 16001 {
            // Exceeded maximum number of frames (off-by-one).
            false
        } else {
            // `ifFrameLoaded(_framesloaded + 1)` always evaluates to true (off-by-one).
            self.target_clip()
                .and_then(|dobj| dobj.as_movie_clip())
                .map(|mc| {
                    mc.frames_loaded() + 1 >= min(frame_num as u16, mc.header_frames()) as i32
                })
                .unwrap_or(true)
        };

        if !loaded {
            // Note that the offset is given in # of actions, NOT in bytes.
            // Read the actions and toss them away.
            skip_actions(r, action.num_actions_to_skip);
        }

        Ok(FrameControl::Continue)
    }

    fn action_with(
        &mut self,
        action: With,
        parent_data: &SwfSlice,
    ) -> Result<FrameControl<'gc>, Error<'gc>> {
        let code = parent_data.to_unbounded_subslice(action.actions);
        let value = self.context.avm1.pop();
        match value {
            // Undefined/null with is ignored.
            Value::Undefined | Value::Null => Ok(FrameControl::Continue),

            value => {
                // Note that primitives get boxed at this point.
                let object = value.coerce_to_object_or_bare(self)?;
                let with_scope = Gc::new(self.gc(), Scope::new_with_scope(self.scope(), object));
                let mut new_activation = self.with_new_scope("[With]", with_scope);
                if let ReturnType::Explicit(value) = new_activation.run_actions(code)? {
                    Ok(FrameControl::Return(ReturnType::Explicit(value)))
                } else {
                    Ok(FrameControl::Continue)
                }
            }
        }
    }

    fn action_unknown(
        &mut self,
        unknown: swf::avm1::types::Unknown,
    ) -> Result<FrameControl<'gc>, Error<'gc>> {
        avm_error!(self, "Unknown AVM1 opcode: {:?}", unknown);
        Ok(FrameControl::Continue)
    }

    /// Retrieve a given register value.
    ///
    /// If a given register does not exist, this function yields
    /// Value::Undefined, which is also a valid register value.
    pub fn current_register(&self, id: u8) -> Value<'gc> {
        let id = id as usize;
        if let Some(reg) = self.local_registers.get(id) {
            return reg.get();
        } else if !self.local_registers.is_empty() && self.context.player_version <= 10 {
            // Old FP versions do not fall back to the global register set.
            return Value::Undefined;
        }

        self.context
            .avm1
            .get_register(id)
            .copied()
            .unwrap_or(Value::Undefined)
    }

    /// Set a register to a given value.
    ///
    /// If a given register does not exist, this function does nothing.
    pub fn set_current_register(&mut self, id: u8, value: Value<'gc>) {
        if !self.set_local_register(id, value)
            && let Some(reg) = self.context.avm1.get_register_mut(id as usize)
        {
            *reg = value;
        }
    }

    /// Set a local register to a given value, and returns `true` if successful.
    ///
    /// If a given local register does not exist, this function does nothing.
    pub fn set_local_register(&mut self, id: u8, value: Value<'gc>) -> bool {
        if let Some(reg) = self.local_registers.get(id as usize) {
            reg.set(value);
            true
        } else {
            // Old FP versions do not fall back to the global register set.
            !self.local_registers.is_empty() && self.context.player_version <= 10
        }
    }

    /// Convert the enumerable properties of an object into a set of form values.
    ///
    /// This is necessary to support form submission from Flash via a couple of
    /// legacy methods, such as the `ActionGetURL2` opcode or `getURL` function.
    ///
    /// WARNING: This does not support user defined virtual properties!
    pub fn object_into_form_values(&mut self, object: Object<'gc>) -> IndexMap<String, String> {
        let mut form_values = IndexMap::new();
        let keys = object.get_keys(self, false);

        for k in keys {
            let v = object.get(k, self);

            //TODO: What happens if an error occurs inside a virtual property?
            form_values.insert(
                k.to_string(),
                v.ok()
                    .unwrap_or(Value::Undefined)
                    .coerce_to_string(self)
                    .unwrap_or_else(|_| istr!(self, "undefined"))
                    .to_string(),
            );
        }

        form_values
    }

    /// Construct a request for a fetch operation that may send object properties as form data in
    /// the request body or URL.
    pub fn object_into_request(
        &mut self,
        object: Object<'gc>,
        url: AvmString<'gc>,
        method: Option<NavigationMethod>,
    ) -> Request {
        match method {
            Some(method) => {
                let vars = self.object_into_form_values(object);
                let qstring = form_urlencoded::Serializer::new(String::new())
                    .extend_pairs(vars.iter())
                    .finish();

                match method {
                    NavigationMethod::Get if !url.contains(b'?') => {
                        Request::get(format!("{url}?{qstring}"))
                    }
                    NavigationMethod::Get => Request::get(format!("{url}&{qstring}")),
                    NavigationMethod::Post => Request::post(
                        url.to_utf8_lossy().into_owned(),
                        Some((
                            qstring.as_bytes().to_owned(),
                            "application/x-www-form-urlencoded".to_string(),
                        )),
                    ),
                }
            }
            None => Request::get(url.to_utf8_lossy().into_owned()),
        }
    }

    /// Convert the current locals pool into a set of form values.
    ///
    /// This is necessary to support form submission from Flash via a couple of
    /// legacy methods, such as the `ActionGetURL2` opcode or `getURL` function.
    ///
    /// WARNING: This does not support user defined virtual properties!
    pub fn locals_into_form_values(&mut self) -> IndexMap<String, String> {
        let locals = self.scope().locals_cell();
        self.object_into_form_values(locals)
    }

    /// Construct a request for a fetch operation that may send locals as form data in the request
    /// body or URL.
    pub fn locals_into_request(
        &mut self,
        url: AvmString<'gc>,
        method: Option<NavigationMethod>,
    ) -> Request {
        let locals = self.scope().locals_cell();
        self.object_into_request(locals, url, method)
    }

    /// Resolves a target value to a display object, relative to a starting display object.
    ///
    /// This is used by any action/function with a parameter that can be either
    /// a display object or a string path referencing the display object.
    /// For example, `removeMovieClip(mc)` takes either a string or a display object.
    ///
    /// This can be an object, dot path, slash path, or weird combination thereof:
    /// `_root/movieClip`, `movieClip.child._parent`, `movieClip:child`, etc.
    /// See the `target_path` test for many examples.
    ///
    /// A target path always resolves via the display list. It can look
    /// at the prototype chain, but not the scope chain.
    ///
    /// `allow_empty` will allow the empty string to resolve to the start movie clip.
    pub fn resolve_target_display_object(
        &mut self,
        start: DisplayObject<'gc>,
        target: Value<'gc>,
        allow_empty: bool,
    ) -> Result<Option<DisplayObject<'gc>>, Error<'gc>> {
        // If the value you got was a display object, we can just toss it straight back.
        if let Some(o) = target.as_object_ignoring_clip()
            && let Some(o) = o.as_display_object()
        {
            return Ok(Some(o));
        }

        // Otherwise, we coerce it into a string and try to resolve it as a path.
        // This means that values like `undefined` will resolve to clips with an instance name of
        // `"undefined"`, for example.
        let path = target.coerce_to_string(self)?;

        if !allow_empty && path.is_empty() {
            return Ok(None);
        }

        let root = start.avm1_root();
        let start = start.object1_or_bare(self.gc());
        Ok(self
            .resolve_target_path(root, start, &path, true, false)?
            .and_then(|o| o.as_display_object()))
    }

    /// Resolves a target path string to an object.
    /// This only returns `Object`; other values will bail out with `None`.
    ///
    /// This can be a dot path, slash path, or weird combination thereof:
    /// `_root/movieClip`, `movieClip.child._parent`, `movieClip:child`, etc.
    /// See the `target_path` test for many examples.
    ///
    /// A target path always resolves via the display list. It can look
    /// at the prototype chain, but not the scope chain.
    pub fn resolve_target_path(
        &mut self,
        root: DisplayObject<'gc>,
        start: Object<'gc>,
        mut path: &WStr,
        mut first_element: bool,
        handle_this: bool,
    ) -> Result<Option<Object<'gc>>, Error<'gc>> {
        // Empty path resolves immediately to start clip.
        if path.is_empty() {
            return Ok(Some(start));
        }

        // this, _root, and delimiters . and : are supported only in SWF5+.
        // In general, SWF4 is more restrictive when it comes to paths.
        let is_swf5 = self.swf_version() >= 5;

        // Starting / means an absolute path starting from root.
        // (`/bar` means `_root.bar`)
        let (mut object, mut is_slash_path) = if path.starts_with(b'/') {
            path = &path[1..];
            first_element = false;
            (root.object1_or_bare(self.gc()), true)
        } else {
            (start, false)
        };

        let case_sensitive = self.is_case_sensitive();

        // Iterate through each token in the path.
        while !path.is_empty() {
            if is_swf5 {
                // Skip any number of leading :
                // `foo`, `:foo`, and `:::foo` are all the same
                path = path.trim_start_matches(b':');
            }

            let prefix = &path[..path.len().min(3)];
            let val = if prefix == b".." || prefix == b"../" || (is_swf5 && prefix == b"..:") {
                // Check for ..
                // SWF-4 style _parent
                if path.get(2) == Some(u16::from(b'/')) {
                    is_slash_path = true;
                }
                path = path.slice(3..).unwrap_or_default();
                if let Some(parent) = object.as_display_object().and_then(|o| o.avm1_parent()) {
                    parent.object1_or_undef()
                } else {
                    // Tried to get parent of root, bail out.
                    return Ok(None);
                }
            } else {
                // Step until the next delimiter.
                // : . / all act as path delimiters.
                // The only restriction is that after a / appears,
                // . is no longer considered a delimiter.
                let mut pos = 0;
                while pos < path.len() {
                    match u8::try_from(path.at(pos)) {
                        Ok(b':') if is_swf5 => break,
                        Ok(b'.') if is_swf5 && !is_slash_path => break,
                        Ok(b'/') => {
                            is_slash_path = true;
                            break;
                        }
                        _ => (),
                    }
                    pos += 1;
                }

                // Slice out the identifier and step the cursor past the delimiter.
                let name = &path[..pos];
                path = path.slice(pos + 1..).unwrap_or_default();

                if is_swf5 && handle_this && name == b"this" {
                    // TODO This doesn't seem to be entirely right, but Ruffle
                    // does not support the `this` variable/keyword properly.
                    // We probably shouldn't handle `this` here at all.
                    self.this_cell()
                } else if is_swf5 && first_element && name == b"_root" {
                    self.base_clip().avm1_root().object1_or_undef()
                } else if first_element
                    && let Some(level) = super::object::stage_object::parse_level(name, self)
                {
                    level
                } else {
                    // Get the value from the object.
                    // Resolves display object instances first, then local variables.
                    // This is the opposite of general GetMember property access!
                    if let Some(child) = object
                        .as_display_object()
                        .and_then(|o| o.as_container())
                        .and_then(|o| o.child_by_name(name, case_sensitive))
                    {
                        child
                            .object1()
                            // If an object doesn't have an object representation, e.g. Graphic,
                            // then trying to access it returns the parent instead
                            .or_else(|| child.parent().and_then(|p| p.object1()))
                            .map_or(Value::Undefined, Value::from)
                    } else {
                        let name = AvmString::new(self.gc(), name);
                        object.get(name, self).unwrap()
                    }
                }
            };

            // `this`/`_root` can only be the first element in the path.
            first_element = false;

            // Resolve the value to an object while traversing the path.
            object = if let Some(o) = val.as_object_resolving_clip(self) {
                o
            } else {
                return Ok(None);
            };
        }

        Ok(Some(object))
    }

    /// Resolves a path for text field variable binding.
    /// Returns the parent object that owns the variable, and the variable name.
    /// Returns `None` if the path does not yet point to a valid object.
    /// TODO: This can probably be merged with some of the above `resolve_target_path` methods.
    pub fn resolve_variable_path<'s>(
        &mut self,
        start: DisplayObject<'gc>,
        path: &'s WStr,
    ) -> Result<Option<(Object<'gc>, &'s WStr)>, Error<'gc>> {
        // Find the right-most : or . in the path.
        // If we have one, we must resolve as a target path.
        if let Some(separator) = path.rfind(b":.".as_ref()) {
            // We have a . or :, so this is a path to an object plus a variable name.
            // We resolve it directly on the targeted object.
            let (path, var_name) = (&path[..separator], &path[separator + 1..]);

            for scope in Scope::ancestors(self.scope()) {
                let avm1_root = start.avm1_root();

                if let Some(object) =
                    self.resolve_target_path(avm1_root, *scope.locals(), path, true, true)?
                {
                    return Ok(Some((object, var_name)));
                }
            }

            return Ok(None);
        }

        // Finally! It's a plain old variable name.
        // Resolve using scope chain, as normal.
        Ok(start.object1().map(|object| (object, path)))
    }

    /// Gets the value referenced by a target path string.
    ///
    /// This can be a raw variable name, a slash path, a dot path, or weird combination thereof.
    /// For example:
    /// `_root/movieClip.foo`, `movieClip:child:_parent`, `blah`
    /// See the `target_path` test for many examples.
    ///
    /// The string first tries to resolve as target path with a variable name, such as
    /// "a/b/c:foo". The right-most : or . delimits the variable name, with the left side
    /// identifying the target object path. Note that the variable name on the right can
    /// contain a slash in this case. This path is resolved on the scope chain; if
    /// the path does not resolve to an existing property on a scope, the parent scope is
    /// searched. Undefined is returned if no path resolves successfully.
    ///
    /// If there is no variable name, but the path contains slashes, the path will still try
    /// to resolve on the scope chain as above. If this fails to resolve, we consider
    /// it a simple variable name and fall through to the variable case
    /// (i.e. "a/b/c" would be a variable named "a/b/c", not a path).
    ///
    /// Finally, if none of the above applies, it is a normal variable name resolved via the
    /// scope chain.
    pub fn get_variable(&mut self, path: AvmString<'gc>) -> Result<CallableValue<'gc>, Error<'gc>> {
        // Resolve a variable path for a GetVariable action.
        let start = self.target_clip_or_root();

        let is_swf5 = self.swf_version() >= 5;
        let variable_separator = if is_swf5 {
            // The separator . appeared in SWF5.
            b":.".as_ref()
        } else {
            b":".as_ref()
        };

        // Find the right-most : or . in the path.
        // If we have one, we must resolve as a target path.
        if let Some(separator) = path.rfind(variable_separator) {
            // We have a . or :, so this is a path to an object plus a variable name.
            // We resolve it directly on the targeted object.
            let (path, var_name) = (&path[..separator], &path[separator + 1..]);

            if path.is_empty() {
                return Ok(CallableValue::UnCallable(Value::Undefined));
            }

            for scope in Scope::ancestors(self.scope()) {
                let avm1_root = start.avm1_root();

                if let Some(object) =
                    self.resolve_target_path(avm1_root, *scope.locals(), path, true, true)?
                {
                    let var_name = AvmString::new(self.gc(), var_name);
                    if object.has_property(self, var_name) {
                        return Ok(CallableValue::Callable(object, object.get(var_name, self)?));
                    }
                }
            }

            return Ok(CallableValue::UnCallable(Value::Undefined));
        }

        // If it doesn't have a trailing variable, it can still be a slash path.
        // In SWF4 it has to have a trailing variable.
        if is_swf5 && path.contains(b'/') {
            for scope in Scope::ancestors(self.scope()) {
                let avm1_root = start.avm1_root();

                if let Some(object) =
                    self.resolve_target_path(avm1_root, *scope.locals(), &path, false, false)?
                {
                    return Ok(CallableValue::UnCallable(object.into()));
                }
            }
        }

        // Finally! It's a plain old variable name.
        // Resolve using scope chain, as normal.
        self.resolve(path)
    }

    /// Sets the value referenced by a target path string.
    ///
    /// This can be a raw variable name, a slash path, a dot path, or weird combination thereof.
    /// For example:
    /// `_root/movieClip.foo`, `movieClip:child:_parent`, `blah`
    /// See the `target_path` test for many examples.
    ///
    /// The string first tries to resolve as target path with a variable name, such as
    /// "a/b/c:foo". The right-most : or . delimits the variable name, with the left side
    /// identifying the target object path. Note that the variable name on the right can
    /// contain a slash in this case. This target path (sans variable) is resolved on the
    /// scope chain; if the path does not resolve to an existing property on a scope, the
    /// parent scope is searched. If the path does not resolve on any scope, the set fails
    /// and returns immediately. If the path does resolve, the variable name is created
    /// or overwritten on the target scope.
    ///
    /// This differs from `get_variable` because slash paths with no variable segment are invalid;
    /// For example, `foo/bar` sets a property named `foo/bar` on the current stack frame instead
    /// of drilling into the display list.
    ///
    /// If the string does not resolve as a path, the path is considered a normal variable
    /// name and is set on the scope chain as usual.
    pub fn set_variable(
        &mut self,
        path: AvmString<'gc>,
        value: Value<'gc>,
    ) -> Result<(), Error<'gc>> {
        // Resolve a variable path for a GetVariable action.
        let start = self.target_clip_or_root();

        // If the target clip is invalid, we default to root for the variable path.
        if path.is_empty() {
            return Ok(());
        }

        // Special case, mutating `this`
        if path.as_wstr() == b"this" && self.swf_version() >= 5 {
            self.this = value;
            return Ok(());
        }

        // Find the right-most : or . in the path.
        // If we have one, we must resolve as a target path.
        let separator = path.rfind(b":.".as_ref());

        if let Some(sep) = separator {
            // We have a . or :, so this is a path to an object plus a variable name.
            // We resolve it directly on the targeted object.
            let (path, var_name) = (&path[..sep], &path[sep + 1..]);

            for scope in Scope::ancestors(self.scope()) {
                let avm1_root = start.avm1_root();

                if let Some(object) =
                    self.resolve_target_path(avm1_root, *scope.locals(), path, true, true)?
                {
                    let var_name = AvmString::new(self.gc(), var_name);
                    object.set(var_name, value, self)?;
                    return Ok(());
                }
            }

            return Ok(());
        }

        // Finally! It's a plain old variable name.
        // Set using scope chain, as normal.
        // This will overwrite the value if the property exists somewhere
        // in the scope chain, otherwise it is created on the top-level object.
        self.scope().set(path, value, self)?;
        Ok(())
    }

    /// Resolve a level by ID.
    ///
    /// If the level does not exist, then it will be created and instantiated
    /// with a script object.
    pub fn get_or_create_level(&mut self, level_id: i32) -> DisplayObject<'gc> {
        if let Some(level) = self.get_level(level_id) {
            level
        } else {
            let level: DisplayObject<'_> =
                MovieClip::new(self.base_clip().movie(), self.gc()).into();

            level.set_depth(level_id);
            level.set_default_root_name(self.context);
            self.get_root_parent_container()
                .and_then(|c| c.replace_at_depth(self.context, level, level_id));
            level.post_instantiation(self.context, None, Instantiator::Movie, false);

            level
        }
    }

    /// Returns a reference to the DisplayObject that is the parent of the root.
    pub fn get_root_parent_container(&self) -> Option<DisplayObjectContainer<'gc>> {
        self.base_clip().avm1_stage().as_container()
    }

    /// Tries to resolve a level by ID. Returns None if it does not exist.
    pub fn get_level(&mut self, level_id: i32) -> Option<DisplayObject<'gc>> {
        self.get_root_parent_container()
            .and_then(|c| c.child_by_depth(level_id))
    }

    /// The current target clip of the executing code.
    /// Actions that affect `root` after an invalid `tellTarget` will use this.
    ///
    /// The `root` is determined relative to the base clip that defined the
    pub fn target_clip_or_root(&self) -> DisplayObject<'gc> {
        self.target_clip()
            .unwrap_or_else(|| self.base_clip().avm1_root())
    }

    /// The current target clip of the executing code.
    /// Actions that affect the base clip after an invalid `tellTarget` will use this.
    pub fn target_clip_or_base_clip(&self) -> DisplayObject<'gc> {
        self.target_clip().unwrap_or_else(|| self.base_clip())
    }

    /// Returns whether property keys should be case sensitive based on the current SWF version.
    pub fn is_case_sensitive(&self) -> bool {
        crate::avm1::runtime::Avm1::is_case_sensitive(self.swf_version())
    }

    /// Resolve a particular named local variable within this activation.
    ///
    /// Because scopes are object chains, the same rules for `Object::get`
    /// still apply here.
    pub fn resolve(&mut self, name: AvmString<'gc>) -> Result<CallableValue<'gc>, Error<'gc>> {
        let this_case_sensitive = if self.swf_version() <= 5 {
            self.scope().class() == ScopeClass::Local
        } else {
            self.is_case_sensitive()
        };

        if name.eq_with_case(b"this", this_case_sensitive) && self.swf_version() >= 5 {
            return Ok(CallableValue::UnCallable(self.this_cell()));
        }

        self.scope().resolve(name, self)
    }

    /// Returns the suggested string encoding for actions.
    /// For SWF version 6 and higher, this is always UTF-8.
    /// For SWF version 5 and lower, this is locale-dependent,
    /// and we default to WINDOWS-1252.
    pub fn encoding(&self) -> &'static swf::Encoding {
        swf::SwfStr::encoding_for_version(self.swf_version())
    }

    /// Returns the SWF version of the action or function being executed.
    pub fn swf_version(&self) -> u8 {
        self.swf_version
    }

    /// Returns AVM local variable scope for reference.
    pub fn scope(&self) -> Gc<'gc, Scope<'gc>> {
        self.scope
    }

    /// Completely replace the current scope with a new one.
    pub fn set_scope(&mut self, scope: Gc<'gc, Scope<'gc>>) {
        self.scope = scope;
    }

    pub fn set_scope_to_display_object(&mut self, object: DisplayObject<'gc>) {
        self.scope = Gc::new(
            self.gc(),
            Scope::new(
                self.scope,
                ScopeClass::Target,
                object.object1_or_bare(self.gc()),
            ),
        );
    }

    /// Whether this activation operates in a local scope.
    pub fn in_local_scope(&self) -> bool {
        for scope in Scope::ancestors(self.scope) {
            match scope.class() {
                scope::ScopeClass::Local => {
                    return true;
                }
                scope::ScopeClass::Target => {
                    return false;
                }
                _ => (),
            };
        }

        false
    }

    /// Gets the base clip of this stack frame.
    /// This is the movie clip that contains the executing bytecode.
    pub fn base_clip(&self) -> DisplayObject<'gc> {
        self.base_clip
    }

    /// Gets the current target clip of this stack frame.
    /// This is the movie clip to which `GotoFrame` and other actions apply.
    /// Changed via `ActionSetTarget`/`ActionSetTarget2`.
    pub fn target_clip(&self) -> Option<DisplayObject<'gc>> {
        self.target_clip
    }

    /// Changes the target clip.
    pub fn set_target_clip(&mut self, value: Option<DisplayObject<'gc>>) {
        // The target should revert to `None` if the clip is removed.
        self.target_clip = value.filter(|clip| !clip.avm1_removed());
    }

    /// Define a local property on the activation.
    ///
    /// If this activation operates in a local scope and `name` is a path string, we will resolve
    /// as a target path and set the variable on the mentioned object to `value`.
    /// Otherwise, we will create or set the property specified by `name` to `value` on the local
    /// scope. This does not crawl the scope chain. Any properties deeper in the scope chain with
    /// the same name will be shadowed.
    pub fn define_local(
        &mut self,
        name: AvmString<'gc>,
        value: Value<'gc>,
    ) -> Result<(), Error<'gc>> {
        if !self.in_local_scope() && name.find(b":.".as_ref()).is_some() {
            self.set_variable(name, value)
        } else {
            self.scope().define_local(name, value, self)
        }
    }

    /// Create a local property on the activation.
    ///
    /// This inserts a value as a stored property on the local scope. If the property already
    /// exists, it will be forcefully overwritten. Used internally to initialize objects.
    pub fn force_define_local(&mut self, name: AvmString<'gc>, value: Value<'gc>) {
        self.scope.force_define_local(name, value, self.gc())
    }

    /// Returns value of `this` as a reference.
    pub fn this_cell(&self) -> Value<'gc> {
        self.this
    }

    pub fn constant_pool(&self) -> Gc<'gc, Vec<Value<'gc>>> {
        self.constant_pool
    }

    pub fn set_constant_pool(&mut self, constant_pool: Gc<'gc, Vec<Value<'gc>>>) {
        self.constant_pool = constant_pool;
    }

    /// Checks that the clip executing a script still exists.
    /// If the clip executing a script is removed during execution, return from this activation.
    /// Should be called after any action that could potentially destroy a clip (gotos, etc.)
    fn continue_if_base_clip_exists(&self) -> Result<FrameControl<'gc>, Error<'gc>> {
        if self.base_clip.avm1_removed() {
            Ok(FrameControl::Return(ReturnType::Explicit(Value::Undefined)))
        } else {
            Ok(FrameControl::Continue)
        }
    }

    fn set_target(&mut self, target: &WStr) -> Result<FrameControl<'gc>, Error<'gc>> {
        let base_clip = self.base_clip();
        let new_target_clip;
        let root = base_clip.avm1_root();
        let start = base_clip.object1_or_bare(self.gc());
        if target.is_empty() {
            new_target_clip = Some(base_clip);
        } else if let Some(clip) = self
            .resolve_target_path(root, start, target, true, false)?
            .and_then(|o| o.as_display_object())
            .filter(|_| !self.base_clip.avm1_removed())
        // All properties invalid if base clip is removed.
        {
            new_target_clip = Some(clip);
        } else {
            avm_warn!(self, "SetTarget failed: {} not found", target);

            // When SetTarget has an invalid target, subsequent GetVariables act
            // as if they are targeting root, but subsequent Play/Stop/etc.
            // fail silently.
            new_target_clip = None;
        }

        self.set_target_clip(new_target_clip);

        let clip_obj = self.target_clip_or_root().object1_or_bare(self.gc());

        self.set_scope(Scope::new_target_scope(self.scope(), clip_obj, self.gc()));
        Ok(FrameControl::Continue)
    }
}
