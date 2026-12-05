//! `flash.desktop.NativeApplication` native methods

use crate::avm2::Error;
use crate::avm2::activation::Activation;
use crate::avm2::function::FunctionArgs;
use crate::avm2::value::Value;
use crate::avm2_stub_getter;
use crate::string::AvmString;

pub fn get_application_id<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(application) = activation.context.air_application else {
        avm2_stub_getter!(
            activation,
            "flash.desktop.NativeApplication",
            "applicationID"
        );

        return Ok(activation.strings().empty().into());
    };

    Ok(AvmString::new_utf8(activation.gc(), application.id()).into())
}

pub fn get_publisher_id<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(application) = activation.context.air_application else {
        avm2_stub_getter!(activation, "flash.desktop.NativeApplication", "publisherID");

        return Ok(activation.strings().empty().into());
    };

    // TODO: Find out whether AIR also takes the publisher ID from
    // META-INF/AIR/publisherid or the package's signature.
    let publisher_id = application
        .publisher_id()
        .unwrap_or_default()
        .to_ascii_uppercase();

    Ok(AvmString::new_utf8(activation.gc(), publisher_id).into())
}

/// Returns the text of the application descriptor, or `null` without one.
pub fn get_descriptor_text<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(application) = activation.context.air_application else {
        return Ok(Value::Null);
    };

    Ok(AvmString::new_utf8(activation.gc(), application.descriptor()).into())
}
