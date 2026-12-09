use crate::avm1::{Activation, ArrayBuilder, Object, Value as Avm1Value};
use crate::string::AvmString;
use flv_rs::{Value as FlvValue, Variable as FlvVariable};

use ruffle_macros::istr;

fn avm1_object_from_flv_variables<'gc>(
    activation: &mut Activation<'_, 'gc>,
    variables: Vec<FlvVariable<'_>>,
) -> Avm1Value<'gc> {
    let object_proto = activation.prototypes().object;
    let info_object = Object::new(activation.strings(), Some(object_proto));

    for value in variables {
        let property_name = value.name;

        info_object
            .set(
                AvmString::new_utf8_bytes(activation.gc(), property_name),
                value.data.to_avm1_value(activation),
                activation,
            )
            .expect("valid set");
    }

    info_object.into()
}

fn avm1_date_from_flv_date<'gc>(
    activation: &mut Activation<'_, 'gc>,
    unix_time: f64,
    _local_offset: i16,
) -> Avm1Value<'gc> {
    // TODO(moulins): how exactly is the Date object instantiated? this matters when
    // the Date class was monkeypatched by the user.
    let args = &[Avm1Value::from(unix_time)];
    if let Ok(Some(date)) = activation.instantiate_class_fast([istr!("Date")], args) {
        date
    } else {
        Avm1Value::Undefined
    }
}

fn avm1_array_from_flv_values<'gc>(
    activation: &mut Activation<'_, 'gc>,
    values: Vec<FlvValue<'_>>,
) -> Avm1Value<'gc> {
    ArrayBuilder::new(activation)
        .with(values.iter().map(|v| v.clone().to_avm1_value(activation)))
        .into()
}

pub trait FlvValueAvm1Ext<'gc> {
    fn to_avm1_value(self, activation: &mut Activation<'_, 'gc>) -> Avm1Value<'gc>;
}

impl<'gc> FlvValueAvm1Ext<'gc> for FlvValue<'_> {
    fn to_avm1_value(self, activation: &mut Activation<'_, 'gc>) -> Avm1Value<'gc> {
        match self {
            FlvValue::EcmaArray(vars) | FlvValue::Object(vars) => {
                avm1_object_from_flv_variables(activation, vars)
            }
            FlvValue::StrictArray(values) => avm1_array_from_flv_values(activation, values),
            FlvValue::String(string_data) | FlvValue::LongString(string_data) => {
                AvmString::new_utf8_bytes(activation.gc(), string_data).into()
            }
            FlvValue::Date {
                unix_time,
                local_offset,
            } => avm1_date_from_flv_date(activation, unix_time, local_offset),
            FlvValue::Number(value) => value.into(),
            FlvValue::Boolean(value) => value.into(),
            FlvValue::Null => Avm1Value::Null,
            FlvValue::Undefined => Avm1Value::Undefined,
            _ => {
                unimplemented!(
                    "FLV data to AVM1 data conversion unimplemented for {:?}",
                    self
                );
            }
        }
    }
}
