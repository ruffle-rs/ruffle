use crate::avm2::Activation;
use crate::avm2::Error;
use crate::avm2::Value;
use crate::avm2::error::make_error_3694;
use crate::avm2::function::FunctionArgs;
use crate::avm2::parameters::ParametersExt;

pub fn upload_from_byte_array<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(index_buffer) = this.as_index_buffer() {
        if index_buffer.handle().is_none() {
            return Err(make_error_3694(activation));
        }

        let byte_array = args.get_object(activation, 0, "byteArray")?;
        let byte_array = byte_array
            .as_bytearray()
            .expect("Parameter must be a ByteArray");

        let byte_offset = args.get_u32(1);
        let start_offset = args.get_u32(2);
        let count = args.get_u32(3);

        let data = byte_array
            // Each index is always 16 bits (2 bytes)
            .read_at(count as usize * 2, byte_offset as usize)
            .map_err(|e| e.to_avm(activation))?;

        index_buffer.context3d().upload_index_buffer_data(
            index_buffer,
            data,
            start_offset as usize,
        );
    }
    Ok(Value::Undefined)
}

pub fn upload_from_vector<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(index_buffer) = this.as_index_buffer() {
        if index_buffer.handle().is_none() {
            return Err(make_error_3694(activation));
        }

        let vector = args.get_object(activation, 0, "data")?;

        let vector = vector
            .as_vector_storage()
            .expect("Parameter must be a Vector");

        let start_offset = args.get_u32(1);
        let count = args.get_u32(2);

        index_buffer.set_count(count as usize);

        let data = vector
            .iter()
            .map(|val| {
                // FIXME - use the low 16 bytes
                val.as_u32() as u16
            })
            .take(count as usize)
            .collect::<Vec<_>>();

        let data_bytes = bytemuck::cast_slice::<u16, u8>(&data);

        index_buffer.context3d().upload_index_buffer_data(
            index_buffer,
            data_bytes,
            start_offset as usize,
        );
    }
    Ok(Value::Undefined)
}

pub fn dispose<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    if let Some(index_buffer) = this.as_object().and_then(|o| o.as_index_buffer()) {
        index_buffer.dispose();
    }
    Ok(Value::Undefined)
}
