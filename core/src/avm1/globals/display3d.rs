//! AVM1 `flash.display3D` classes and constants.
//!
//! The rendering objects themselves are implemented by the Stage3D bridge in
//! `stage.rs`. This module exposes their AS3-shaped class names and constant
//! holders so AVM1 code can use the same names as the AS3 API.

use crate::avm1::object::Object;
use crate::avm1::property_decl::{DeclContext, PropertyOrder, StaticDeclarations, SystemClass};

macro_rules! constant_class {
    ($function:ident, $declarations:ident, { $($name:literal => $value:expr),* $(,)? }) => {
        const $declarations: StaticDeclarations = declare_static_properties! {
            $($name => value($value);)*
        };

        pub fn $function<'gc>(
            context: &mut DeclContext<'_, 'gc>,
            super_proto: Object<'gc>,
        ) -> SystemClass<'gc> {
            let class = context.empty_class(super_proto, PropertyOrder::PrototypeFirst);
            context.define_properties_on(class.constr, $declarations(context));
            class
        }
    };
}

constant_class!(create_blend_factor_class, BLEND_FACTOR_DECLS, {
    "DESTINATION_ALPHA" => "destinationAlpha",
    "DESTINATION_COLOR" => "destinationColor",
    "ONE" => "one",
    "ONE_MINUS_DESTINATION_ALPHA" => "oneMinusDestinationAlpha",
    "ONE_MINUS_DESTINATION_COLOR" => "oneMinusDestinationColor",
    "ONE_MINUS_SOURCE_ALPHA" => "oneMinusSourceAlpha",
    "ONE_MINUS_SOURCE_COLOR" => "oneMinusSourceColor",
    "SOURCE_ALPHA" => "sourceAlpha",
    "SOURCE_COLOR" => "sourceColor",
    "ZERO" => "zero",
});

constant_class!(create_buffer_usage_class, BUFFER_USAGE_DECLS, {
    "DYNAMIC_DRAW" => "dynamicDraw",
    "STATIC_DRAW" => "staticDraw",
});

constant_class!(create_clear_mask_class, CLEAR_MASK_DECLS, {
    "ALL" => 7,
    "COLOR" => 1,
    "DEPTH" => 2,
    "STENCIL" => 4,
});

constant_class!(create_compare_mode_class, COMPARE_MODE_DECLS, {
    "ALWAYS" => "always",
    "EQUAL" => "equal",
    "GREATER" => "greater",
    "GREATER_EQUAL" => "greaterEqual",
    "LESS" => "less",
    "LESS_EQUAL" => "lessEqual",
    "NEVER" => "never",
    "NOT_EQUAL" => "notEqual",
});

constant_class!(create_mip_filter_class, MIP_FILTER_DECLS, {
    "MIPLINEAR" => "miplinear",
    "MIPNEAREST" => "mipnearest",
    "MIPNONE" => "mipnone",
});

constant_class!(create_profile_class, PROFILE_DECLS, {
    "BASELINE" => "baseline",
    "BASELINE_CONSTRAINED" => "baselineConstrained",
    "BASELINE_EXTENDED" => "baselineExtended",
    "STANDARD" => "standard",
    "STANDARD_CONSTRAINED" => "standardConstrained",
    "STANDARD_EXTENDED" => "standardExtended",
});

constant_class!(create_program_type_class, PROGRAM_TYPE_DECLS, {
    "FRAGMENT" => "fragment",
    "VERTEX" => "vertex",
});

constant_class!(create_render_mode_class, RENDER_MODE_DECLS, {
    "AUTO" => "auto",
    "SOFTWARE" => "software",
});

constant_class!(create_stencil_action_class, STENCIL_ACTION_DECLS, {
    "DECREMENT_SATURATE" => "decrementSaturate",
    "DECREMENT_WRAP" => "decrementWrap",
    "INCREMENT_SATURATE" => "incrementSaturate",
    "INCREMENT_WRAP" => "incrementWrap",
    "INVERT" => "invert",
    "KEEP" => "keep",
    "SET" => "set",
    "ZERO" => "zero",
});

constant_class!(create_texture_filter_class, TEXTURE_FILTER_DECLS, {
    "ANISOTROPIC16X" => "anisotropic16x",
    "ANISOTROPIC2X" => "anisotropic2x",
    "ANISOTROPIC4X" => "anisotropic4x",
    "ANISOTROPIC8X" => "anisotropic8x",
    "LINEAR" => "linear",
    "NEAREST" => "nearest",
});

constant_class!(create_texture_format_class, TEXTURE_FORMAT_DECLS, {
    "BGRA" => "bgra",
    "BGRA_PACKED" => "bgraPacked4444",
    "BGR_PACKED" => "bgrPacked565",
    "COMPRESSED" => "compressed",
    "COMPRESSED_ALPHA" => "compressedAlpha",
    "RGBA_HALF_FLOAT" => "rgbaHalfFloat",
});

constant_class!(create_triangle_face_class, TRIANGLE_FACE_DECLS, {
    "BACK" => "back",
    "FRONT" => "front",
    "FRONT_AND_BACK" => "frontAndBack",
    "NONE" => "none",
});

constant_class!(create_vertex_buffer_format_class, VERTEX_BUFFER_FORMAT_DECLS, {
    "BYTES_4" => "bytes4",
    "FLOAT_1" => "float1",
    "FLOAT_2" => "float2",
    "FLOAT_3" => "float3",
    "FLOAT_4" => "float4",
});

constant_class!(create_wrap_mode_class, WRAP_MODE_DECLS, {
    "CLAMP" => "clamp",
    "CLAMP_U_REPEAT_V" => "clamp_u_repeat_v",
    "REPEAT" => "repeat",
    "REPEAT_U_CLAMP_V" => "repeat_u_clamp_v",
});

pub struct Display3DClasses<'gc> {
    pub blend_factor: SystemClass<'gc>,
    pub buffer_usage: SystemClass<'gc>,
    pub clear_mask: SystemClass<'gc>,
    pub compare_mode: SystemClass<'gc>,
    pub mip_filter: SystemClass<'gc>,
    pub profile: SystemClass<'gc>,
    pub program_type: SystemClass<'gc>,
    pub render_mode: SystemClass<'gc>,
    pub stencil_action: SystemClass<'gc>,
    pub texture_filter: SystemClass<'gc>,
    pub texture_format: SystemClass<'gc>,
    pub triangle_face: SystemClass<'gc>,
    pub vertex_buffer_format: SystemClass<'gc>,
    pub wrap_mode: SystemClass<'gc>,
}

pub fn create_constant_classes<'gc>(
    context: &mut DeclContext<'_, 'gc>,
    super_proto: Object<'gc>,
) -> Display3DClasses<'gc> {
    Display3DClasses {
        blend_factor: create_blend_factor_class(context, super_proto),
        buffer_usage: create_buffer_usage_class(context, super_proto),
        clear_mask: create_clear_mask_class(context, super_proto),
        compare_mode: create_compare_mode_class(context, super_proto),
        mip_filter: create_mip_filter_class(context, super_proto),
        profile: create_profile_class(context, super_proto),
        program_type: create_program_type_class(context, super_proto),
        render_mode: create_render_mode_class(context, super_proto),
        stencil_action: create_stencil_action_class(context, super_proto),
        texture_filter: create_texture_filter_class(context, super_proto),
        texture_format: create_texture_format_class(context, super_proto),
        triangle_face: create_triangle_face_class(context, super_proto),
        vertex_buffer_format: create_vertex_buffer_format_class(context, super_proto),
        wrap_mode: create_wrap_mode_class(context, super_proto),
    }
}
