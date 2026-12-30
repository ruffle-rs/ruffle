//! Garbage-collectable XML DOM impl

mod iterators;
mod tree;

pub use tree::{ELEMENT_NODE, TEXT_NODE, XmlNode};

use crate::avm1::Activation;
use crate::string::AvmString;
use quick_xml::encoding::EncodingError;
use quick_xml::events::attributes::Attribute;
use ruffle_common::xml::avm1_unescape;

/// Decode an XML attribute after the parser has validated it.
pub(crate) fn decode_xml_attribute<'gc>(
    activation: &mut Activation<'_, 'gc>,
    attribute: &Attribute<'_>,
) -> Result<(AvmString<'gc>, AvmString<'gc>), quick_xml::Error> {
    let key = AvmString::new_utf8_bytes(activation.gc(), attribute.key.into_inner());
    let value = avm1_unescape(&attribute.value)
        .map_err(|e| quick_xml::Error::Encoding(EncodingError::Utf8(e)))?;
    let value = AvmString::new_utf8(activation.gc(), value);

    Ok((key, value))
}
