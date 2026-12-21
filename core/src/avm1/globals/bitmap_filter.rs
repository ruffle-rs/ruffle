//! flash.filters.BitmapFilter object

use crate::avm1::activation::Activation;
use crate::avm1::error::Error;
use crate::avm1::globals::bevel_filter::BevelFilter;
use crate::avm1::globals::blur_filter::BlurFilter;
use crate::avm1::globals::color_matrix_filter::ColorMatrixFilter;
use crate::avm1::globals::convolution_filter::ConvolutionFilter;
use crate::avm1::globals::displacement_map_filter::DisplacementMapFilter;
use crate::avm1::globals::drop_shadow_filter::DropShadowFilter;
use crate::avm1::globals::glow_filter::GlowFilter;
use crate::avm1::globals::gradient_filter::GradientFilter;
use crate::avm1::object::NativeObject;
use crate::avm1::property_decl::{DeclContext, PropertyOrder, StaticDeclarations, SystemClass};
use crate::avm1::{Object, Value};
use crate::context::UpdateContext;
use ruffle_macros::istr;
use ruffle_render::filters::Filter;

const PROTO_DECLS: StaticDeclarations = declare_static_properties! {
    "clone" => method(clone);
};

pub fn create_class<'gc>(
    context: &mut DeclContext<'_, 'gc>,
    super_proto: Object<'gc>,
) -> SystemClass<'gc> {
    let class = context.empty_class(super_proto, PropertyOrder::PrototypeFirst);
    context.define_properties_on(class.proto, PROTO_DECLS(context));
    class
}

pub fn clone<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let native = match this.native() {
        NativeObject::BlurFilter(blur_filter) => {
            NativeObject::BlurFilter(blur_filter.duplicate(activation.gc()))
        }
        NativeObject::BevelFilter(bevel_filter) => {
            NativeObject::BevelFilter(bevel_filter.duplicate(activation.gc()))
        }
        NativeObject::GlowFilter(glow_filter) => {
            NativeObject::GlowFilter(glow_filter.duplicate(activation.gc()))
        }
        NativeObject::DropShadowFilter(drop_shadow_filter) => {
            NativeObject::DropShadowFilter(drop_shadow_filter.duplicate(activation.gc()))
        }
        NativeObject::ColorMatrixFilter(color_matrix_filter) => {
            NativeObject::ColorMatrixFilter(color_matrix_filter.duplicate(activation.gc()))
        }
        NativeObject::DisplacementMapFilter(displacement_map_filter) => {
            NativeObject::DisplacementMapFilter(displacement_map_filter.duplicate(activation.gc()))
        }
        NativeObject::ConvolutionFilter(convolution_filter) => {
            NativeObject::ConvolutionFilter(convolution_filter.duplicate(activation.gc()))
        }
        NativeObject::GradientBevelFilter(gradient_bevel_filter) => {
            NativeObject::GradientBevelFilter(gradient_bevel_filter.duplicate(activation.gc()))
        }
        NativeObject::GradientGlowFilter(gradient_glow_filter) => {
            NativeObject::GradientGlowFilter(gradient_glow_filter.duplicate(activation.gc()))
        }
        _ => return Ok(Value::Undefined),
    };
    let proto = this.get_local_stored(istr!("__proto__"), activation);
    Ok(Object::new_with_native(activation.strings(), proto, native).into())
}

pub fn avm1_to_filter<'gc>(
    object: Object<'gc>,
    context: &mut UpdateContext<'gc>,
) -> Option<Filter> {
    let native = object.native();
    match native {
        NativeObject::BevelFilter(filter) => Some(Filter::BevelFilter(filter.filter())),
        NativeObject::BlurFilter(filter) => Some(Filter::BlurFilter(filter.filter())),
        NativeObject::ColorMatrixFilter(filter) => Some(Filter::ColorMatrixFilter(filter.filter())),
        NativeObject::ConvolutionFilter(filter) => Some(Filter::ConvolutionFilter(filter.filter())),
        NativeObject::GlowFilter(filter) => Some(Filter::GlowFilter(filter.filter())),
        NativeObject::DropShadowFilter(filter) => Some(Filter::DropShadowFilter(filter.filter())),
        NativeObject::DisplacementMapFilter(filter) => {
            Some(Filter::DisplacementMapFilter(filter.filter(context)))
        }
        NativeObject::GradientBevelFilter(filter) => {
            Some(Filter::GradientBevelFilter(filter.filter()))
        }
        NativeObject::GradientGlowFilter(filter) => {
            Some(Filter::GradientGlowFilter(filter.filter()))
        }

        // Invalid filters are silently dropped/ignored, no errors are thrown.
        _ => None,
    }
}

/// Converts the value assigned to the `filters` property of a display object.
///
/// Only the own data properties of the array (or array-like object) are used,
/// i.e. `length` and the elements in `0..length`, ignoring virtual properties
/// and the prototype.
pub fn value_to_filters<'gc>(
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<Box<[Filter]>, Error<'gc>> {
    let mut filters = vec![];
    if let Value::Object(array) = value {
        let length = array.length(activation)?;
        // Flash Player checks every index below `length`, which takes very
        // long for a large `length`. Missing elements are skipped anyway, so
        // check only the existing ones when there are fewer properties.
        let indices: Vec<i32> =
            if usize::try_from(length).unwrap_or(0) <= array.own_property_count() {
                (0..length).collect()
            } else {
                array.own_element_indices(length)
            };
        for index in indices {
            if let Value::Object(object) = array.get_element(activation, index)
                && let Some(filter) = avm1_to_filter(object, activation.context)
            {
                filters.push(filter);
            }
        }
    }
    Ok(filters.into_boxed_slice())
}

pub fn filter_to_avm1<'gc>(activation: &mut Activation<'_, 'gc>, filter: Filter) -> Value<'gc> {
    let (native, class_name) = match filter {
        Filter::BevelFilter(filter) => (
            NativeObject::BevelFilter(BevelFilter::from_filter(activation.gc(), filter)),
            istr!("BevelFilter"),
        ),
        Filter::BlurFilter(filter) => (
            NativeObject::BlurFilter(BlurFilter::from_filter(activation.gc(), filter)),
            istr!("BlurFilter"),
        ),
        Filter::ColorMatrixFilter(filter) => (
            NativeObject::ColorMatrixFilter(ColorMatrixFilter::from_filter(
                activation.gc(),
                filter,
            )),
            istr!("ColorMatrixFilter"),
        ),
        Filter::ConvolutionFilter(filter) => (
            NativeObject::ConvolutionFilter(ConvolutionFilter::from_filter(
                activation.gc(),
                filter,
            )),
            istr!("ConvolutionFilter"),
        ),
        Filter::GlowFilter(filter) => (
            NativeObject::GlowFilter(GlowFilter::from_filter(activation.gc(), filter)),
            istr!("GlowFilter"),
        ),
        Filter::DropShadowFilter(filter) => (
            NativeObject::DropShadowFilter(DropShadowFilter::from_filter(activation.gc(), filter)),
            istr!("DropShadowFilter"),
        ),
        Filter::DisplacementMapFilter(filter) => (
            NativeObject::DisplacementMapFilter(DisplacementMapFilter::from_filter(
                activation.gc(),
                filter,
            )),
            istr!("DisplacementMapFilter"),
        ),
        Filter::GradientBevelFilter(filter) => (
            NativeObject::GradientBevelFilter(GradientFilter::from_filter(activation.gc(), filter)),
            istr!("GradientBevelFilter"),
        ),
        Filter::GradientGlowFilter(filter) => (
            NativeObject::GradientGlowFilter(GradientFilter::from_filter(activation.gc(), filter)),
            istr!("GradientGlowFilter"),
        ),
        Filter::ShaderFilter(_) => {
            unreachable!(
                "There should be no way for a ShaderFilter to exist in AVM1-reachable world"
            )
        }
    };

    let proto = activation.resolve_prototype([istr!("flash"), istr!("filters"), class_name]);
    Object::new_with_native(activation.strings(), proto, native).into()
}
