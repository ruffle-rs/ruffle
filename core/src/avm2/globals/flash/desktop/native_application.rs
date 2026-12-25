use crate::avm2::function::FunctionArgs;
use crate::avm2::{Activation, Error, Value};
use crate::string::AvmString;

/// Returns the application descriptor XML, or null if the frontend didn't
/// provide one.
pub fn descriptor_text<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(
        match &activation.context.system.air_application_descriptor {
            Some(text) => AvmString::new_utf8(activation.gc(), text).into(),
            None => Value::Null,
        },
    )
}
