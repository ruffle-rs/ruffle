//! Declarative macro for defining AVM1 properties.

use gc_arena::Mutation;
use ruffle_macros::istr;

use crate::avm1::function::{FunctionObject, NativeFunction, TableNativeFunction};
use crate::avm1::property::Attribute;
use crate::avm1::{Activation, Object, Value};
use crate::string::{HasStringContext, StringContext, WStr};

/// Selects the own-property insertion order Flash uses when building a given
/// system class object.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PropertyOrder {
    /// `prototype, constructor, __proto__`.
    PrototypeFirst,
    /// `constructor, __proto__, prototype`.
    PrototypeLast,
}

pub struct DeclContext<'a, 'gc> {
    pub strings: &'a mut StringContext<'gc>,
    pub object_proto: Object<'gc>,
    pub fn_proto: Object<'gc>,
    pub function_class: Object<'gc>,
}

impl<'gc> HasStringContext<'gc> for DeclContext<'_, 'gc> {
    fn strings_ref(&self) -> &StringContext<'gc> {
        self.strings
    }
}

impl<'a, 'gc> DeclContext<'a, 'gc> {
    pub fn new(
        strings: &'a mut StringContext<'gc>,
        build_object: impl FnOnce(&mut Self) -> SystemClass<'gc>,
        build_function: impl FnOnce(&mut Self) -> SystemClass<'gc>,
    ) -> (Self, SystemClass<'gc>, SystemClass<'gc>) {
        let object_proto = Object::new_without_proto(strings.gc());
        let fn_proto = Object::new_without_proto(strings.gc());
        let mut ctx = Self {
            object_proto,
            fn_proto,
            // Placeholder, rewritten below.
            function_class: object_proto,
            strings,
        };

        let object = build_object(&mut ctx);
        let function = build_function(&mut ctx);

        ctx.function_class = function.constr;

        let constructor_name = istr!(ctx.strings, "constructor");
        object.constr.define_value(
            ctx.gc(),
            constructor_name,
            function.constr.into(),
            Attribute::DONT_ENUM | Attribute::DONT_DELETE,
        );
        function.constr.define_value(
            ctx.gc(),
            constructor_name,
            function.constr.into(),
            Attribute::DONT_ENUM | Attribute::DONT_DELETE,
        );

        fn_proto.define_value(
            ctx.gc(),
            istr!(ctx.strings, "__proto__"),
            object_proto.into(),
            Attribute::DONT_ENUM | Attribute::DONT_DELETE,
        );

        (ctx, object, function)
    }

    /// Creates a context for defining properties after the globals have been
    /// created, such as in [`define_lazy_proto_properties`].
    ///
    /// `Function` is resolved on the activation's `_global`, which user code
    /// can change. If it (or its prototype) isn't an object, the Object
    /// prototype is used instead, which doesn't matter for properties, as
    /// their functions are unobservable by user code. Such a context shouldn't
    /// be used to build classes.
    pub fn from_activation(activation: &'a mut Activation<'_, 'gc>) -> Self {
        let object_proto = activation.prototypes().object;
        let function_class = activation.resolve_class([istr!("Function")]);
        let fn_proto = match function_class.and_then(|c| c.prototype(activation)) {
            Some(Value::Object(fn_proto)) => fn_proto,
            _ => object_proto,
        };
        let function_class = function_class.unwrap_or(object_proto);
        Self {
            strings: &mut activation.context.strings,
            object_proto,
            fn_proto,
            function_class,
        }
    }

    pub const fn gc(&self) -> &'gc Mutation<'gc> {
        self.strings.gc()
    }

    #[inline(never)]
    pub fn define_properties_on(&mut self, this: Object<'gc>, decls: &[Declaration<'gc>]) {
        for decl in decls {
            decl.define_on(self.strings, this, self.fn_proto, self.object_proto);
        }
    }

    pub fn empty_class(&self, super_proto: Object<'gc>, order: PropertyOrder) -> SystemClass<'gc> {
        self.build_class(FunctionObject::empty(), super_proto, order)
    }

    /// Creates a class with a 'normal' constructor. This should be used for classes whose constructor
    /// is implemented in bytecode in Flash Player's `playerglobals.swf`.
    pub fn class(
        &self,
        function: NativeFunction,
        super_proto: Object<'gc>,
        order: PropertyOrder,
    ) -> SystemClass<'gc> {
        self.build_class(FunctionObject::native(function), super_proto, order)
    }

    /// Creates a class with a 'special' constructor. This should be used for classes with a native
    /// constructor in Flash Player's `playerglobals.swf`.
    pub fn native_class(
        &self,
        constructor: NativeFunction,
        function: Option<NativeFunction>,
        super_proto: Object<'gc>,
        order: PropertyOrder,
    ) -> SystemClass<'gc> {
        self.build_class(
            FunctionObject::constructor(constructor, function),
            super_proto,
            order,
        )
    }

    /// Like [`Self::native_class`] but uses the supplied `proto` instead of
    /// allocating a fresh one and does not attach a super-prototype to it.
    /// Used by `Object` and `Function`'s bootstraps, where `proto` is
    /// `object_proto` / `fn_proto` respectively.
    pub fn native_class_with_proto(
        &self,
        constructor: NativeFunction,
        function: Option<NativeFunction>,
        proto: Object<'gc>,
        order: PropertyOrder,
    ) -> SystemClass<'gc> {
        self.build_class_with_proto(
            FunctionObject::constructor(constructor, function),
            proto,
            order,
        )
    }

    fn build_class(
        &self,
        function_object: FunctionObject<'gc>,
        super_proto: Object<'gc>,
        order: PropertyOrder,
    ) -> SystemClass<'gc> {
        let proto = Object::new_without_proto(self.gc());
        let class = self.build_class_with_proto(function_object, proto, order);

        proto.define_value(
            self.gc(),
            istr!(self.strings, "__proto__"),
            super_proto.into(),
            Attribute::DONT_ENUM | Attribute::DONT_DELETE,
        );

        class
    }

    fn build_class_with_proto(
        &self,
        function_object: FunctionObject<'gc>,
        proto: Object<'gc>,
        order: PropertyOrder,
    ) -> SystemClass<'gc> {
        let constr = function_object.build_class_object(
            self.strings,
            self.fn_proto,
            proto,
            self.function_class,
            order,
        );

        SystemClass { proto, constr }
    }
}

#[derive(Copy, Clone)]
pub struct SystemClass<'gc> {
    pub proto: Object<'gc>,
    pub constr: Object<'gc>,
}

/// A list of static [`Declaration`]s.
///
/// Morally, this is `&'static [for<'gc> Declaration<'gc>]`, but due to Rust's limitations
/// we need to emulate it using a function type. Rust also requires the `'gc` lifetime to be
/// mentioned in the arguments, which is why the `fn` takes a `DeclContext` even though it
/// isn't useful at runtime.
pub type StaticDeclarations = for<'gc> fn(&DeclContext<'_, 'gc>) -> &'gc [Declaration<'gc>];

/// Defines `decls` on `proto`, the prototype of a newly created instance of a
/// native class, unless lazily defined properties were already defined on it.
///
/// Flash Player doesn't define some properties of native classes on their
/// prototype up front, but only when an instance with a native object is
/// created, on the prototype that instance gets. This happens at most once for
/// each prototype object, regardless of what it contains, and regardless of the
/// class: existing values are overwritten, deleted properties are never defined
/// on that prototype again, and a prototype that got the properties of one
/// class doesn't get those of another class.
pub fn define_lazy_proto_properties<'gc>(
    activation: &mut Activation<'_, 'gc>,
    proto: Object<'gc>,
    decls: StaticDeclarations,
) {
    if !activation
        .context
        .avm1
        .mark_lazy_proto_initialized(activation.gc(), proto)
    {
        return;
    }

    let mut context = DeclContext::from_activation(activation);
    context.define_properties_on(proto, decls(&context));
}

/// Like [`define_lazy_proto_properties`], but on the prototype of `instance`,
/// for native constructors.
pub fn define_lazy_proto_properties_of<'gc>(
    activation: &mut Activation<'_, 'gc>,
    instance: Object<'gc>,
    decls: StaticDeclarations,
) {
    if let Some(Value::Object(proto)) = instance.get_data(istr!("__proto__"), activation) {
        define_lazy_proto_properties(activation, proto, decls);
    }
}

/// The declaration of a property, method, or simple field, that
/// can be defined on a [`Object`].
#[derive(Copy, Clone)]
pub struct Declaration<'gc> {
    pub name: &'static [u8],
    pub kind: DeclKind<'gc>,
    pub attributes: Attribute,
}

/// All the possible types of a [`Declaration`].
#[derive(Copy, Clone)]
pub enum DeclKind<'gc> {
    /// Declares a property with a getter and an optional setter.
    TableProperty {
        native: TableNativeFunction,
        getter: u16,
        setter: Option<u16>,
    },
    Property {
        getter: NativeFunction,
        setter: Option<NativeFunction>,
    },
    /// Declares a function with the given Rust implementation.
    TableMethod(DeclFunctionKind, TableNativeFunction, u16),
    Method(DeclFunctionKind, NativeFunction),
    /// Declares a static string value.
    String(&'static [u8]),
    /// Declares a static value.
    Value(Value<'gc>),
}

#[derive(Copy, Clone)]
pub enum DeclFunctionKind {
    /// An `ASnative` host function.
    ///
    /// These are instances of the `Function` class, but do not have a `prototype`.
    Native,
    /// A 'pure builtin' function, which has no `__proto__` and no `prototype`.
    Bare,
    /// A function implemented in ActionScript inside FP's `playerglobal`.
    ///
    /// These are 'full' `Function` instances, with a fresh `prototype`.`
    As2,
}

impl DeclFunctionKind {
    fn make_function<'gc>(
        self,
        context: &mut StringContext<'gc>,
        func: FunctionObject<'gc>,
        fn_proto: Option<Value<'gc>>,
        obj_proto: Option<Value<'gc>>,
    ) -> Value<'gc> {
        let (proto, prototype) = match self {
            Self::Native => (fn_proto, None),
            Self::Bare => (None, None),
            Self::As2 => (fn_proto, Some(Object::new(context, obj_proto))),
        };

        func.build(context, proto, prototype).into()
    }
}

impl<'gc> Declaration<'gc> {
    #[inline(never)]
    /// Defines the field represented by this declaration on a [`Object`].
    fn define_on(
        &self,
        context: &mut StringContext<'gc>,
        this: Object<'gc>,
        fn_proto_obj: Object<'gc>,
        object_proto_obj: Object<'gc>,
    ) {
        let mc = context.gc();
        let fn_proto = Some(Value::from(fn_proto_obj));
        let obj_proto = Some(Value::from(object_proto_obj));

        let name = context.intern_static(WStr::from_units(self.name));
        let value = match self.kind {
            DeclKind::Property { getter, setter } => {
                // Property objects are unobservable by user code, so a bare function is enough.
                let getter = FunctionObject::native(getter).build(context, fn_proto, None);
                let setter = setter
                    .map(|setter| FunctionObject::native(setter).build(context, fn_proto, None));
                this.add_property(mc, name.into(), getter, setter, self.attributes);
                return;
            }
            DeclKind::TableProperty {
                native,
                getter,
                setter,
            } => {
                // Property objects are unobservable by user code, so a bare function is enough.
                let getter =
                    FunctionObject::table_native(native, getter).build(context, fn_proto, None);
                let setter = setter.map(|setter| {
                    FunctionObject::table_native(native, setter).build(context, fn_proto, None)
                });
                this.add_property(mc, name.into(), getter, setter, self.attributes);
                return;
            }
            DeclKind::Method(kind, f) => {
                let f = FunctionObject::native(f);
                kind.make_function(context, f, fn_proto, obj_proto)
            }
            DeclKind::TableMethod(kind, f, index) => {
                let f = FunctionObject::table_native(f, index);
                kind.make_function(context, f, fn_proto, obj_proto)
            }
            DeclKind::String(s) => context.intern_static(WStr::from_units(s)).into(),
            DeclKind::Value(value) => value,
        };

        this.define_value(mc, name, value, self.attributes);
    }
}

/// Declares a list of property [`Declaration`]s that can be later defined on [`Object`]s.
///
/// # Usage:
///
/// ```rust,ignore
/// const DECLS: StaticDeclarations = declare_static_properties! {
///     "length" => property(get_length);
///     "filters" => property(get_filters, set_filters);
///     "to_string" => method(to_string);
///     // you can indicate a `DeclFunctionKind` like so; the default is `Native`.
///     "to_string2" => method(@As2 to_string);
///     // switches to 'table mode': function-like definitions will now take
///     // an integer index instead of a function pointer, and will dispatch it to the
///     // method provided here.
///     use fn method;
///     "callme" => method(CALLME);
///     // you can go back to the 'default' mode
///     use default;
///     "locale" => value("en-US");
///     "enabled" => value(true);
///     "size" => value(123);
///     "scale" => value(0.85);
///     // all declarations can also specify attributes
///     "hidden" => value("shh!"; DONT_ENUM | DONT_DELETE | READ_ONLY);
/// };
///
/// mod method {
///   pub const CALLME: u16 = 0;
/// }
///
/// fn method(..., id: u16) -> Result<Value<'gc>, Error<'gc>> {
///   match id {
///     CALLME => { ... }
///     _ => Ok(Value::Undefined)
///   }
/// }
/// ```
macro_rules! declare_static_properties {
    ( $($tts:tt)* ) => {
        |_: &$crate::avm1::property_decl::DeclContext<'_, '_>| const { declare_properties!($($tts)*) }
    }
}

/// Like `declare_static_properties`, but can be used outside of const contexts.
macro_rules! declare_properties {
    ( $($tts:tt)* ) => {{
        const fn __assert_ascii(s: &str) -> &[u8] {
            assert!(s.is_ascii());
            s.as_bytes()
        }

        __declare_properties!(@stmt [default] [/* out */] $($tts)*)
    }};
}

// Internal implementation
macro_rules! __declare_properties {
    // Main TT-muncher loop for distinguishing between `use ...` and `"name" => ...`
    // and for threading the current 'use' mode.
    (@stmt [$($mode:tt)*] [$($out:tt)*] )=> {
        &[ $($out)* ]
    };
    (
        @stmt [$($mode:tt)*]
        [$($out:tt)*]
        $name:literal => $kind:ident($($args:tt)*);
        $($rest:tt)*
    ) => {
        __declare_properties!(
            @stmt [$($mode)*]
            [ $($out)* __declare_properties!(
                @prop [$($mode)*] $name $kind [/* args out */] $($args)*
            ), ]
            $($rest)*
        )
    };
    (
        @stmt [$($mode:tt)*]
        [$($out:tt)*]
        use default;
        $($rest:tt)*
    ) => {
        __declare_properties!(@stmt [default] [ $($out)* ] $($rest)*)
    };
    (
        @stmt [$($mode:tt)*]
        [$($out:tt)*]
        use fn $($path:tt)::+;
        $($rest:tt)*
    ) => {
        __declare_properties!(@stmt [fn $($path)::+] [ $($out)* ] $($rest)*)
    };

    // Property args TT-muncher loop: we want to parse until the first ';'.
    // The $args need to be kept as tt's all the way to the end, where they
    // will be matched as an expr or an ident depending on the $mode.
    (
        @prop [$($mode:tt)*] $name:literal $kind:ident
        [$($args:tt)*] $(; $($attributes:ident)|*)?
    ) => {
        $crate::avm1::property_decl::Declaration {
            name: const { __assert_ascii($name) },
            kind: __declare_properties!(@kind [$($mode)*] $kind ($($args)*)),
            attributes: $crate::avm1::property::Attribute::from_bits_truncate(
                0 $($(| $crate::avm1::property::Attribute::$attributes.bits())*)?
            ),
        }
    };
    (
        @prop [$($mode:tt)*] $name:literal $kind:ident
        [$($args:tt)*] $tt:tt $($rest:tt)*
    ) => {
        __declare_properties!(
            @prop [$($mode)*] $name $kind [$($args)* $tt] $($rest)*
        )
    };

    // The various kinds of declarations.
    (@kind [default] property($getter:expr, $setter:expr)) => {
        $crate::avm1::property_decl::DeclKind::Property {
            getter: $getter,
            setter: Some($setter),
        }
    };
    (@kind [default] property($getter:expr)) => {
        $crate::avm1::property_decl::DeclKind::Property {
            getter: $getter,
            setter: None,
        }
    };
    (@kind [fn $($path:ident)::+] property($getter:ident, $setter:ident)) => {
        $crate::avm1::property_decl::DeclKind::TableProperty {
            native: $($path)::+,
            getter: $($path::)+$getter,
            setter: Some($($path::)+$setter),
        }
    };
    (@kind [fn $($path:ident)::+] property($getter:ident)) => {
        $crate::avm1::property_decl::DeclKind::TableProperty {
            native: $($path)::+,
            getter: $($path::)+$getter,
            setter: None,
        }
    };
    (@kind [default] method( $(@$fn_kind:ident)? $method:expr)) => {
        $crate::avm1::property_decl::DeclKind::Method(
            __declare_properties!(@fn_kind $($fn_kind)?),
            $method,
        )
    };
    (@kind [fn $($path:ident)::+] method( $(@$fn_kind:ident)? $method:ident)) => {
        $crate::avm1::property_decl::DeclKind::TableMethod(
            __declare_properties!(@fn_kind $($fn_kind)?),
            $($path)::+,
            $($path::)+$method,
        )
    };
    (@kind $_mode:tt value(null)) => {
        $crate::avm1::property_decl::DeclKind::Value(Value::Null)
    };
    (@kind $_mode:tt value($obj:expr)) => {
        $crate::avm1::property_decl::DeclValueConvertible($obj).convert()
    };

    (@fn_kind) => {
        $crate::avm1::property_decl::DeclFunctionKind::Native
    };

    (@fn_kind $fn_kind:ident) => {
        $crate::avm1::property_decl::DeclFunctionKind::$fn_kind
    };
}

macro_rules! table_constructor {
    ($($method:ident)::+) => {
        table_constructor!($($method)::*, CONSTRUCTOR)
    };
    ($($method:ident)::+, $index:ident) => {
        // TODO: add support to ASnative-style table constructors to FunctionObject.
        |activation, this, args| $($method)::+(activation, this, args, ($($method::)+$index))
    };
}

pub struct DeclValueConvertible<T>(pub T);

impl<'gc> DeclValueConvertible<i32> {
    pub const fn convert(self) -> DeclKind<'gc> {
        DeclKind::Value(Value::Number(self.0 as f64))
    }
}

impl<'gc> DeclValueConvertible<f64> {
    pub const fn convert(self) -> DeclKind<'gc> {
        DeclKind::Value(Value::Number(self.0))
    }
}

impl<'gc> DeclValueConvertible<bool> {
    pub const fn convert(self) -> DeclKind<'gc> {
        DeclKind::Value(Value::Bool(self.0))
    }
}

impl<'gc> DeclValueConvertible<Object<'gc>> {
    pub const fn convert(self) -> DeclKind<'gc> {
        DeclKind::Value(Value::Object(self.0))
    }
}

impl<'gc> DeclValueConvertible<&'static str> {
    pub const fn convert(self) -> DeclKind<'gc> {
        assert!(self.0.is_ascii());
        DeclKind::String(self.0.as_bytes())
    }
}
