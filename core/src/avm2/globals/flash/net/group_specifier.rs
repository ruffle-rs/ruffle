use crate::avm2::function::FunctionArgs;
use crate::avm2::parameters::ParametersExt;
use crate::avm2::{Activation, Error, Value};
use crate::string::AvmString;
use sha2::{Digest, Sha256};
use std::fmt::Write;

/// Returns the SHA-256 hash of a ByteArray's contents, in hexadecimal.
pub fn sha256<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let data = args.get_object(activation, 0, "data")?;
    let bytes = data.as_bytearray().expect("sha256 is given a ByteArray");
    let hash = Sha256::digest(bytes.bytes());
    let mut text = String::with_capacity(hash.len() * 2);
    for byte in hash {
        let _ = write!(text, "{byte:02x}");
    }
    Ok(AvmString::new_utf8(activation.gc(), text).into())
}
