//! `PrintJob` object

use crate::avm1::activation::Activation;
use crate::avm1::error::Error;
use crate::avm1::property_decl::{
    self, DeclContext, PropertyOrder, StaticDeclarations, SystemClass,
};
use crate::avm1::{Object, Value};
use crate::avm1_stub;
use ruffle_macros::istr;

const PROTO_DECLS: StaticDeclarations = declare_static_properties! {
    "start" => method(start; DONT_ENUM | DONT_DELETE | VERSION_7);
    "addPage" => method(add_page; DONT_ENUM | DONT_DELETE | VERSION_7);
    "send" => method(send; DONT_ENUM | DONT_DELETE | VERSION_7);
};

/// Defined lazily by the constructor, see
/// [`property_decl::define_lazy_proto_properties`].
const LAZY_PROTO_DECLS: StaticDeclarations = declare_static_properties! {
    "paperHeight" => property(paper_height; READ_ONLY);
    "paperWidth" => property(paper_width; READ_ONLY);
    "pageHeight" => property(page_height; READ_ONLY);
    "pageWidth" => property(page_width; READ_ONLY);
    "orientation" => property(orientation; READ_ONLY);
};

pub fn create_class<'gc>(
    context: &mut DeclContext<'_, 'gc>,
    super_proto: Object<'gc>,
) -> SystemClass<'gc> {
    let class = context.native_class(
        constructor,
        None,
        super_proto,
        PropertyOrder::PrototypeFirst,
    );
    context.define_properties_on(class.proto, PROTO_DECLS(context));
    class
}

fn constructor<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let Some(Value::Object(proto)) = this.get_data(istr!("__proto__"), activation) {
        property_decl::define_lazy_proto_properties(activation, proto, LAZY_PROTO_DECLS);
    }
    Ok(this.into())
}

fn start<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    avm1_stub!(activation, "PrintJob", "start");
    Ok(Value::Undefined)
}

fn add_page<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    avm1_stub!(activation, "PrintJob", "addPage");
    Ok(Value::Undefined)
}

fn send<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    avm1_stub!(activation, "PrintJob", "send");
    Ok(Value::Undefined)
}

fn paper_height<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    avm1_stub!(activation, "PrintJob", "paperHeight");
    Ok(0.into())
}

fn paper_width<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    avm1_stub!(activation, "PrintJob", "paperWidth");
    Ok(0.into())
}

fn page_height<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    avm1_stub!(activation, "PrintJob", "pageHeight");
    Ok(0.into())
}

fn page_width<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    avm1_stub!(activation, "PrintJob", "pageWidth");
    Ok(0.into())
}

fn orientation<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    avm1_stub!(activation, "PrintJob", "orientation");
    Ok(0.into())
}
