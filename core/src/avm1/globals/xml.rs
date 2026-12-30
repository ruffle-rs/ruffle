//! XML class

use std::cell::Cell;

use crate::avm1::function::ExecutionReason;
use crate::avm1::property_decl::{
    self, DeclContext, PropertyOrder, StaticDeclarations, SystemClass,
};
use crate::avm1::xml::{ELEMENT_NODE, TEXT_NODE, XmlNode, decode_xml_attribute};
use crate::avm1::{Activation, Attribute, Error, NativeObject, Object, Value};
use crate::backend::navigator::Request;
use crate::string::{AvmString, StringContext, WStr, WString};
use crate::{avm_warn, avm1_stub};
use gc_arena::barrier::unlock;
use gc_arena::lock::Lock;
use gc_arena::{Collect, Gc};
use quick_xml::encoding::EncodingError;
use quick_xml::errors::{IllFormedError, SyntaxError};
use quick_xml::events::attributes::AttrError;
use quick_xml::{Reader, events::Event};
use ruffle_common::xml::{CoalescedEvent, TextCoalescer, avm1_unescape};
use ruffle_macros::istr;

#[derive(Clone, Copy, Collect)]
#[collect(no_drop)]
pub enum XmlStatus {
    /// No error; parse was completed successfully.
    NoError = 0,

    /// A CDATA section was not properly terminated.
    CdataNotTerminated = -2,

    /// The XML declaration was not properly terminated.
    DeclNotTerminated = -3,

    /// The DOCTYPE declaration was not properly terminated.
    DoctypeNotTerminated = -4,

    /// A comment was not properly terminated.
    CommentNotTerminated = -5,

    /// An XML element was malformed.
    ElementMalformed = -6,

    /// Out of memory.
    OutOfMemory = -7,

    /// An attribute value was not properly terminated.
    AttributeNotTerminated = -8,

    /// A start-tag was not matched with an end-tag.
    MismatchedStart = -9,

    /// An end-tag was encountered without a matching start-tag.
    MismatchedEnd = -10,
}

#[derive(Copy, Clone, Collect)]
#[collect(no_drop)]
pub struct Xml<'gc>(Gc<'gc, XmlData<'gc>>);

#[derive(Clone, Collect)]
#[collect(no_drop)]
pub struct XmlData<'gc> {
    /// The root node of the XML document.
    root: XmlNode<'gc>,

    /// The XML declaration, if set.
    xml_decl: Lock<Option<AvmString<'gc>>>,

    /// The XML doctype, if set.
    doctype: Lock<Option<AvmString<'gc>>>,

    /// The document's ID map.
    ///
    /// When nodes are parsed into the document by way of `parseXML` or the
    /// document constructor, they get put into this object, which is accessible
    /// through the document's `idMap`.
    id_map: Object<'gc>,

    /// The last parse error encountered, if any.
    status: Cell<XmlStatus>,

    /// The value of `loaded`, if it was set to anything but `undefined`.
    loaded: Cell<Option<bool>>,
}

impl<'gc> Xml<'gc> {
    /// Associate an object with a new XML document.
    fn empty(context: &StringContext<'gc>, object: Object<'gc>) -> Self {
        let gc_context = context.gc();

        let root = XmlNode::new(gc_context, ELEMENT_NODE, None);
        root.introduce_script_object(gc_context, object);

        let xml = Self(Gc::new(
            gc_context,
            XmlData {
                root,
                xml_decl: Lock::new(None),
                doctype: Lock::new(None),
                id_map: Object::new_without_proto(context.gc()),
                status: Cell::new(XmlStatus::NoError),
                loaded: Cell::new(None),
            },
        ));
        object.set_native(gc_context, NativeObject::Xml(xml));
        xml
    }

    /// Yield the document in node form.
    pub fn root(self) -> XmlNode<'gc> {
        self.0.root
    }

    /// Retrieve the XML declaration of this document.
    fn xml_decl(self) -> Option<AvmString<'gc>> {
        self.0.xml_decl.get()
    }

    /// Retrieve the first DocType node in the document.
    fn doctype(self) -> Option<AvmString<'gc>> {
        self.0.doctype.get()
    }

    /// Obtain the script object for the document's `idMap` property.
    fn id_map(self) -> Object<'gc> {
        self.0.id_map
    }

    fn status(self) -> XmlStatus {
        self.0.status.get()
    }

    /// Replace the contents of this document with the result of parsing a string.
    ///
    /// This method does not yet actually remove existing node contents.
    fn parse(
        self,
        activation: &mut Activation<'_, 'gc>,
        data: &WStr,
        ignore_white: bool,
    ) -> Result<(), quick_xml::Error> {
        let data_utf8 = data.to_utf8_lossy();
        let mut parser = xml_reader(&data_utf8, XmlParserMode::Document);
        let mut text_coalescer = TextCoalescer::default();
        let mut open_tags = vec![self.root()];

        self.0.status.set(XmlStatus::NoError);

        loop {
            let event = text_coalescer.read_event(|| parser.read_event());
            let event = event.inspect_err(|error| {
                self.0.status.set(match error {
                    // Flash treats the start-tag as unmatched when the
                    // end-tag closes its parent, as in <a><b>foo</a>.
                    quick_xml::Error::IllFormed(IllFormedError::MismatchedEndTag {
                        found, ..
                    }) if open_tags
                        .iter()
                        .rev()
                        .nth(1)
                        .and_then(|node| node.node_name())
                        .is_some_and(|name| name.to_utf8_lossy() == found.as_str()) =>
                    {
                        XmlStatus::MismatchedStart
                    }
                    _ => xml_error_status(error, XmlParserMode::Document),
                });
            })?;

            let event = match event {
                CoalescedEvent::Text(text) => {
                    Self::handle_text_cdata(
                        avm1_unescape(&text)
                            .map_err(|e| quick_xml::Error::Encoding(EncodingError::Utf8(e)))?
                            .as_bytes(),
                        ignore_white,
                        &open_tags,
                        activation,
                    );
                    continue;
                }
                CoalescedEvent::Event(event) => event,
            };

            match event {
                Event::Start(bs) => {
                    let child = XmlNode::from_start_event(activation, bs, self.id_map())?;
                    open_tags
                        .last()
                        .unwrap()
                        .append_child(activation.gc(), child);
                    open_tags.push(child);
                }
                Event::Empty(bs) => {
                    let child = XmlNode::from_start_event(activation, bs, self.id_map())?;
                    open_tags
                        .last()
                        .unwrap()
                        .append_child(activation.gc(), child);
                }
                Event::End(_) => {
                    open_tags.pop();
                }
                Event::CData(bt) => {
                    // This is already unescaped
                    Self::handle_text_cdata(&bt.into_inner(), ignore_white, &open_tags, activation);
                }
                Event::Decl(bd) => {
                    let mut xml_decl = WString::from_buf(b"<?".to_vec());
                    xml_decl.push_str(WStr::from_units(&*bd));
                    xml_decl.push_str(WStr::from_units(b"?>"));
                    let xml_decl = Some(AvmString::new(activation.gc(), xml_decl));
                    unlock!(Gc::write(activation.gc(), self.0), XmlData, xml_decl).set(xml_decl);
                }
                Event::DocType(bt) => {
                    // TODO: `quick-xml` is case-insensitive for DOCTYPE declarations,
                    // but it doesn't expose the whole tag, only the inner portion of it.
                    // Flash is also case-insensitive for DOCTYPE declarations. However,
                    // the `.docTypeDecl` property preserves the original case.
                    let mut doctype = WString::from_buf(b"<!DOCTYPE ".to_vec());
                    doctype.push_str(WStr::from_units(&*bt.escape_ascii().collect::<Vec<_>>()));
                    doctype.push_byte(b'>');
                    let doctype = Some(AvmString::new(activation.gc(), doctype));
                    unlock!(Gc::write(activation.gc(), self.0), XmlData, doctype).set(doctype);
                }
                Event::Eof => {
                    if open_tags.len() > 1 {
                        self.0.status.set(XmlStatus::MismatchedStart);
                    }
                    break;
                }
                _ => {}
            }
        }

        self.root().refresh_cached_child_nodes(activation).unwrap(); // :(

        Ok(())
    }

    fn handle_text_cdata(
        text: &[u8],
        ignore_white: bool,
        open_tags: &[XmlNode<'gc>],
        activation: &mut Activation<'_, 'gc>,
    ) {
        if !should_skip_xml_text(text, ignore_white) {
            let text = AvmString::new_utf8_bytes(activation.gc(), text);
            let child = XmlNode::new(activation.gc(), TEXT_NODE, Some(text));
            open_tags
                .last()
                .unwrap()
                .append_child(activation.gc(), child);
        }
    }
}

// Token types used by the undocumented ASnative XML tokenizer.
const NATIVE_XML_DECLARATION_NODE: u8 = 4;
const NATIVE_XML_DOCTYPE_NODE: u8 = 5;
const NATIVE_XML_CDATA_NODE: u8 = 6;

#[derive(Clone, Copy, PartialEq, Eq)]
enum XmlParserMode {
    Document,
    Native,
}

fn xml_error_status(error: &quick_xml::Error, mode: XmlParserMode) -> XmlStatus {
    match error {
        quick_xml::Error::IllFormed(
            IllFormedError::MismatchedEndTag { .. } | IllFormedError::UnmatchedEndTag { .. },
        ) => XmlStatus::MismatchedEnd,
        quick_xml::Error::IllFormed(IllFormedError::MissingDeclVersion(_)) => {
            XmlStatus::DeclNotTerminated
        }

        // Preserve the existing document parser's error mapping.
        // Its remaining Flash compatibility differences are separate.
        _ if mode == XmlParserMode::Document => match error {
            quick_xml::Error::Syntax(_)
            | quick_xml::Error::InvalidAttr(AttrError::ExpectedEq(_))
            | quick_xml::Error::InvalidAttr(AttrError::Duplicated(_, _)) => {
                XmlStatus::ElementMalformed
            }
            quick_xml::Error::InvalidAttr(AttrError::UnquotedValue(_)) => {
                XmlStatus::AttributeNotTerminated
            }
            _ => XmlStatus::OutOfMemory,
        },

        quick_xml::Error::Syntax(SyntaxError::UnclosedCData) => XmlStatus::CdataNotTerminated,
        quick_xml::Error::Syntax(SyntaxError::UnclosedComment) => XmlStatus::CommentNotTerminated,
        quick_xml::Error::Syntax(SyntaxError::UnclosedDoctype) => XmlStatus::DoctypeNotTerminated,
        quick_xml::Error::Syntax(SyntaxError::UnclosedXmlDecl) => XmlStatus::DeclNotTerminated,
        quick_xml::Error::Syntax(
            SyntaxError::UnclosedSingleQuotedAttributeValue
            | SyntaxError::UnclosedDoubleQuotedAttributeValue,
        )
        | quick_xml::Error::InvalidAttr(AttrError::ExpectedQuote(_, _)) => {
            XmlStatus::AttributeNotTerminated
        }
        _ => XmlStatus::ElementMalformed,
    }
}

fn xml_reader(source: &str, mode: XmlParserMode) -> Reader<&[u8]> {
    let mut parser = Reader::from_str(source);
    parser.config_mut().allow_dangling_amp = true;

    if mode == XmlParserMode::Native {
        parser.config_mut().check_end_names = false;
        parser.config_mut().allow_unmatched_ends = true;
    }

    parser
}

fn should_skip_xml_text(text: &[u8], ignore_white: bool) -> bool {
    text.is_empty()
        || ignore_white
            && text
                .iter()
                .all(|c| matches!(*c, b'\t' | b'\n' | b'\r' | b' '))
}

fn native_xml_read_doctype(source: &str) -> Option<Result<Event<'_>, quick_xml::Error>> {
    const PREFIX: &str = "<!DOCTYPE";

    if !source
        .get(..PREFIX.len())
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(PREFIX))
    {
        return None;
    }

    // Flash balances angle brackets without interpreting quotes or
    // square brackets when reading a DOCTYPE declaration.
    let mut depth = 1;

    for (index, byte) in source.bytes().enumerate().skip(PREFIX.len()) {
        match byte {
            b'<' => depth += 1,
            b'>' => {
                depth -= 1;
                if depth == 0 {
                    let body = &source[PREFIX.len()..index];
                    return Some(Ok(Event::DocType(
                        quick_xml::events::BytesText::from_escaped(body),
                    )));
                }
            }
            _ => {}
        }
    }

    Some(Err(quick_xml::Error::Syntax(SyntaxError::UnclosedDoctype)))
}

fn native_xml_is_declaration(source: &str) -> bool {
    source
        .as_bytes()
        .get(..5)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"<?xml"))
}

fn native_xml_unclosed_tag_status(data: &str) -> XmlStatus {
    // The reader has already isolated one unterminated tag, so only the
    // remaining quote state distinguishes a malformed tag from an attribute.
    let mut quote = None;
    for byte in data.bytes() {
        quote = match quote {
            Some(current_quote) if byte == current_quote => None,
            None if matches!(byte, b'\'' | b'"') => Some(byte),
            _ => quote,
        };
    }

    if quote.is_some() {
        XmlStatus::AttributeNotTerminated
    } else {
        XmlStatus::ElementMalformed
    }
}

fn push_native_xml_node<'gc>(
    activation: &mut Activation<'_, 'gc>,
    output: Object<'gc>,
    output_index: &mut i32,
    node_type: u8,
    value: AvmString<'gc>,
    attrs: Object<'gc>,
    empty: bool,
) -> Result<(), Error<'gc>> {
    let node = Object::new_without_proto(activation.gc());

    node.set(istr!("type"), node_type as f64, activation)?;
    node.set(istr!("value"), value, activation)?;
    node.set(istr!("attrs"), attrs, activation)?;
    node.set(istr!("empty"), empty, activation)?;

    output.set_element(activation, *output_index, node.into())?;
    *output_index = output_index.wrapping_add(1);

    Ok(())
}

fn push_native_xml_text<'gc>(
    activation: &mut Activation<'_, 'gc>,
    output: Object<'gc>,
    output_index: &mut i32,
    node_type: u8,
    bytes: &[u8],
    ignore_white: bool,
) -> Result<(), Error<'gc>> {
    if should_skip_xml_text(bytes, ignore_white) {
        return Ok(());
    }

    push_native_xml_node(
        activation,
        output,
        output_index,
        node_type,
        AvmString::new_utf8_bytes(activation.gc(), bytes),
        Object::new_without_proto(activation.gc()),
        false,
    )
}

fn native_xml_parse<'gc>(
    activation: &mut Activation<'_, 'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let [xml, Value::Object(output), ignore_white, ..] = args else {
        return Ok(Value::Undefined);
    };

    let xml = xml.coerce_to_string(activation)?;
    let ignore_white = ignore_white.as_bool(activation.swf_version());

    // Reset native array storage without introducing a length property on
    // other output objects.
    if matches!(output.native(), NativeObject::Array(_)) {
        output.set_length(activation, 0)?;
    }
    let mut output_index = 0;

    // Flash replaces unpaired UTF-16 surrogates with U+FFFD in the native tokenizer.
    let xml_utf8 = xml.to_utf8_lossy();
    let mut source: &str = &xml_utf8;
    let mut parser = xml_reader(source, XmlParserMode::Native);
    let mut text_coalescer = TextCoalescer::default();
    let mut event_start = 0;

    loop {
        // quick-xml discards an initial UTF-8 BOM and excludes it from its
        // offsets. Flash treats it as text, including with ignoreWhite enabled.
        // Consume the entire initial text run to preserve node boundaries.
        if parser.buffer_position() == 0 && source.starts_with('\u{feff}') {
            let text_end = source.find('<').unwrap_or(source.len());
            let text = match avm1_unescape(&source.as_bytes()[..text_end]) {
                Ok(text) => text,
                Err(error) => {
                    let error = quick_xml::Error::Encoding(EncodingError::Utf8(error));
                    return Ok(
                        (xml_error_status(&error, XmlParserMode::Native) as i8 as f64).into(),
                    );
                }
            };
            push_native_xml_text(
                activation,
                *output,
                &mut output_index,
                TEXT_NODE,
                text.as_bytes(),
                ignore_white,
            )?;
            source = &source[text_end..];
            parser = xml_reader(source, XmlParserMode::Native);
            continue;
        }

        // Keep the position of the raw event, including when it is
        // saved as lookahead by the text coalescer.
        let event = match text_coalescer.read_event(|| {
            event_start = parser.buffer_position() as usize;
            native_xml_read_doctype(&source[event_start..]).unwrap_or_else(|| parser.read_event())
        }) {
            Ok(CoalescedEvent::Event(event)) => event,
            Ok(CoalescedEvent::Text(bt)) => {
                let text = match avm1_unescape(&bt) {
                    Ok(text) => text,
                    Err(error) => {
                        let error = quick_xml::Error::Encoding(EncodingError::Utf8(error));
                        return Ok(
                            (xml_error_status(&error, XmlParserMode::Native) as i8 as f64).into(),
                        );
                    }
                };

                push_native_xml_text(
                    activation,
                    *output,
                    &mut output_index,
                    TEXT_NODE,
                    text.as_bytes(),
                    ignore_white,
                )?;
                continue;
            }
            Err(error) => {
                let invalid_markup = &source[parser.error_position() as usize..];
                let status = match error {
                    quick_xml::Error::Syntax(SyntaxError::UnclosedTag) => {
                        native_xml_unclosed_tag_status(invalid_markup)
                    }
                    quick_xml::Error::Syntax(SyntaxError::UnclosedPI)
                        if native_xml_is_declaration(invalid_markup) =>
                    {
                        XmlStatus::DeclNotTerminated
                    }
                    _ => xml_error_status(&error, XmlParserMode::Native),
                };
                return Ok((status as i8 as f64).into());
            }
        };

        let empty = matches!(&event, Event::Empty(_));
        match event {
            Event::Start(bs) | Event::Empty(bs) => {
                let value = AvmString::new_utf8_bytes(activation.gc(), bs.name().into_inner());
                let attrs = Object::new_without_proto(activation.gc());

                let mut attributes = bs.attributes();
                attributes.with_checks(false);
                // Validate in source order so an earlier raw `<` takes
                // precedence over a malformed attribute later in the tag.
                let attributes = attributes
                    .map(|attribute| {
                        let attribute = attribute.map_err(|error| {
                            xml_error_status(
                                &quick_xml::Error::InvalidAttr(error),
                                XmlParserMode::Native,
                            )
                        })?;
                        // Check before decoding so an encoded &lt; remains valid.
                        if attribute.value.contains(&b'<') {
                            return Err(XmlStatus::AttributeNotTerminated);
                        }
                        Ok(attribute)
                    })
                    .collect::<Result<Vec<_>, _>>();

                let attributes = match attributes {
                    Ok(attributes) => attributes,
                    Err(status) => return Ok((status as i8 as f64).into()),
                };

                // Flash keeps the first occurrence of a duplicate attribute.
                for attribute in attributes.iter().rev() {
                    let (key, value) = match decode_xml_attribute(activation, attribute) {
                        Ok(attribute) => attribute,
                        Err(error) => {
                            return Ok((xml_error_status(&error, XmlParserMode::Native) as i8
                                as f64)
                                .into());
                        }
                    };

                    attrs.set(key, value, activation)?;
                }

                push_native_xml_node(
                    activation,
                    *output,
                    &mut output_index,
                    ELEMENT_NODE,
                    value,
                    attrs,
                    empty,
                )?;
            }

            Event::End(be) => {
                let name = be.name();
                let mut value = Vec::with_capacity(name.as_ref().len() + 1);
                value.push(b'/');
                value.extend_from_slice(name.as_ref());

                push_native_xml_node(
                    activation,
                    *output,
                    &mut output_index,
                    ELEMENT_NODE,
                    AvmString::new_utf8_bytes(activation.gc(), &value),
                    Object::new_without_proto(activation.gc()),
                    false,
                )?;
            }

            Event::CData(bt) => {
                let text = bt.into_inner();
                push_native_xml_text(
                    activation,
                    *output,
                    &mut output_index,
                    NATIVE_XML_CDATA_NODE,
                    text.as_ref(),
                    ignore_white,
                )?;
            }
            Event::Decl(_) | Event::PI(_) => {
                let event_end = parser.buffer_position() as usize;
                let markup = &source[event_start..event_end];
                // Flash recognizes the case-insensitive prefix `<?xml`, even
                // when it is followed by more name characters.
                if !native_xml_is_declaration(markup) {
                    return Ok((XmlStatus::ElementMalformed as i8 as f64).into());
                }

                push_native_xml_node(
                    activation,
                    *output,
                    &mut output_index,
                    NATIVE_XML_DECLARATION_NODE,
                    AvmString::new_utf8(activation.gc(), markup),
                    Object::new_without_proto(activation.gc()),
                    false,
                )?;
            }
            Event::DocType(doctype) => {
                let event_end = event_start + "<!DOCTYPE".len() + doctype.len() + 1;

                push_native_xml_node(
                    activation,
                    *output,
                    &mut output_index,
                    NATIVE_XML_DOCTYPE_NODE,
                    AvmString::new_utf8(activation.gc(), &source[event_start..event_end]),
                    Object::new_without_proto(activation.gc()),
                    false,
                )?;

                // Resume immediately after the DOCTYPE consumed by our reader.
                source = &source[event_end..];
                parser = xml_reader(source, XmlParserMode::Native);
                text_coalescer = TextCoalescer::default();
            }
            Event::Eof => break,

            _ => {}
        }
    }

    Ok((XmlStatus::NoError as i8 as f64).into())
}

pub fn native_method<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    args: &[Value<'gc>],
    id: u16,
) -> Result<Value<'gc>, Error<'gc>> {
    match id {
        0 => native_xml_parse(activation, args),
        _ => Ok(Value::Undefined),
    }
}

const PROTO_DECLS: StaticDeclarations = declare_static_properties! {
    "createElement" => method(create_element);
    "createTextNode" => method(create_text_node);
    "parseXML" => method(parse_xml);
    "load" => method(load);
    "send" => method(send);
    "sendAndLoad" => method(send_and_load);
    "onData" => method(@As2 on_data);
    "getBytesLoaded" => method(@As2 get_bytes_loaded);
    "getBytesTotal" => method(@As2 get_bytes_total);
    // TODO Looks like idMap is not a built-in property.
    "idMap" => property(id_map);
};

/// Defined lazily by the constructor, see
/// [`property_decl::define_lazy_proto_properties`].
///
/// TODO: In Flash Player, `contentType` and `ignoreWhite` are properties
/// too.
const LAZY_PROTO_DECLS: StaticDeclarations = declare_static_properties! {
    "contentType" => value("application/x-www-form-urlencoded"; READ_ONLY);
    "docTypeDecl" => property(doc_type_decl; READ_ONLY);
    "ignoreWhite" => value(false);
    "loaded" => property(loaded, set_loaded);
    "status" => property(status);
    "xmlDecl" => property(xml_decl);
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

/// Instantiate an AMF0 XML value without invoking the script-visible constructor.
pub(crate) fn from_amf0<'gc>(activation: &mut Activation<'_, 'gc>, content: &str) -> Value<'gc> {
    // Flash uses the current XML prototype, but bypasses a monkey-patched
    // constructor (and any accessor installed on the constructor's prototype).
    let resolved_prototype = activation.resolve_prototype([istr!("XML")]);
    let object = Object::new(activation.strings(), resolved_prototype);
    let content = Value::String(AvmString::new_utf8(activation.gc(), content));

    // The constructor reads ignoreWhite from stored properties, so it does
    // not invoke virtual accessors installed on XML.prototype. AMF0 treats
    // constructor errors as an undefined value.
    self::constructor(activation, object, &[content]).unwrap_or(Value::Undefined)
}

/// XML (document) constructor
fn constructor<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let xml = Xml::empty(&activation.context.strings, this);

    if let [text, ..] = args {
        let text = text.coerce_to_string(activation)?;

        // Flash reads the stored value, without invoking virtual accessors
        // installed on the XML prototype.
        let ignore_whitespace = this
            .get_stored(istr!("ignoreWhite"), activation)?
            .as_bool(activation.swf_version());

        if let Err(e) = xml.parse(activation, &text, ignore_whitespace) {
            avm_warn!(activation, "XML parsing error: {}", e);
        }
    }

    // Install lazy prototype properties only after reading ignoreWhite.
    if let Some(Value::Object(proto)) = this.get_data(istr!("__proto__"), activation) {
        property_decl::define_lazy_proto_properties(activation, proto, LAZY_PROTO_DECLS);
    }

    Ok(this.into())
}

fn create_element<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let (NativeObject::Xml(_), [name, ..]) = (this.native(), args) {
        let name = name.coerce_to_string(activation)?;
        let node = XmlNode::new(activation.gc(), ELEMENT_NODE, Some(name));
        return Ok(node.script_object(activation).into());
    }

    Ok(Value::Undefined)
}

fn create_text_node<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let (NativeObject::Xml(_), [text, ..]) = (this.native(), args) {
        let text = text.coerce_to_string(activation)?;
        let node = XmlNode::new(activation.gc(), TEXT_NODE, Some(text));
        return Ok(node.script_object(activation).into());
    }

    Ok(Value::Undefined)
}

fn get_bytes_loaded<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    // Forwards to undocumented property on the object.
    this.get(istr!("_bytesLoaded"), activation)
}

fn get_bytes_total<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    // Forwards to undocumented property on the object.
    this.get(istr!("_bytesTotal"), activation)
}

fn parse_xml<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Xml(xml) = this.native() {
        for child in xml.root().children().rev() {
            child.remove_node(activation.gc());
        }

        if let [text, ..] = args {
            let text = text.coerce_to_string(activation)?;

            let ignore_whitespace = this
                .get(istr!("ignoreWhite"), activation)?
                .as_bool(activation.swf_version());

            let result = xml.parse(activation, &text, ignore_whitespace);
            if let Err(e) = result {
                avm_warn!(activation, "XML parsing error: {}", e);
            }
        }
    }

    Ok(Value::Undefined)
}

fn send<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    avm1_stub!(activation, "XML", "send");
    Ok(true.into())
}

fn send_and_load<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let url_val = args.get(0).cloned().unwrap_or(Value::Undefined);
    let url = url_val.coerce_to_string(activation)?;

    if this.as_display_object().is_some() {
        return Ok(false.into());
    }

    let data = Value::from(this).coerce_to_string(activation)?;

    let target = args.get(1).and_then(|v| v.as_object_ignoring_clip());
    let Some(target) = target.filter(|o| o.as_display_object().is_none()) else {
        return Ok(false.into());
    };

    spawn_xml_fetch(activation, target, url, Some(&data))?;

    Ok(true.into())
}

fn load<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let url_val = args.get(0).cloned().unwrap_or(Value::Undefined);

    if let Value::Null = url_val {
        return Ok(false.into());
    }

    if let NativeObject::Xml(_) = this.native() {
        let url = url_val.coerce_to_string(activation)?;
        spawn_xml_fetch(activation, this, url, None)?;

        Ok(true.into())
    } else {
        Ok(false.into())
    }
}

fn on_data<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let src = args.get(0).cloned().unwrap_or(Value::Undefined);

    if let Value::Undefined = src {
        this.call_method(
            istr!("onLoad"),
            &[false.into()],
            activation,
            ExecutionReason::Special,
        )?;
    } else {
        let src = src.coerce_to_string(activation)?;
        this.call_method(
            istr!("parseXML"),
            &[src.into()],
            activation,
            ExecutionReason::Special,
        )?;

        this.set(istr!("loaded"), true, activation)?;

        this.call_method(
            istr!("onLoad"),
            &[true.into()],
            activation,
            ExecutionReason::Special,
        )?;
    }

    Ok(Value::Undefined)
}

fn doc_type_decl<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Xml(xml) = this.native()
        && let Some(doctype) = xml.doctype()
    {
        return Ok(doctype.into());
    }

    Ok(Value::Undefined)
}

fn xml_decl<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Xml(xml) = this.native()
        && let Some(xml_decl) = xml.xml_decl()
    {
        return Ok(xml_decl.into());
    }

    Ok(Value::Undefined)
}

fn id_map<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Xml(xml) = this.native() {
        return Ok(xml.id_map().into());
    }

    Ok(Value::Undefined)
}

fn status<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Xml(xml) = this.native() {
        return Ok((xml.status() as i8).into());
    }

    Ok(Value::Undefined)
}

fn loaded<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Xml(xml) = this.native()
        && let Some(value) = xml.0.loaded.get()
    {
        return Ok(value.into());
    }

    Ok(Value::Undefined)
}

fn set_loaded<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Xml(xml) = this.native()
        && let Some(value) = args.get(0)
        && !matches!(value, Value::Undefined)
    {
        xml.0
            .loaded
            .set(Some(value.as_bool(activation.swf_version())));
    }

    Ok(Value::Undefined)
}

fn spawn_xml_fetch<'gc>(
    activation: &mut Activation<'_, 'gc>,
    loader_object: Object<'gc>,
    url: AvmString<'gc>,
    send_data: Option<&WStr>,
) -> Result<Value<'gc>, Error<'gc>> {
    let url = url.to_utf8_lossy().into_owned();

    let request = if let Some(data) = send_data {
        Request::post(
            url,
            Some((
                data.to_utf8_lossy().into_owned().into_bytes(),
                "application/x-www-form-urlencoded".to_string(),
            )),
        )
    } else {
        // Not sending any parameters.
        Request::get(url)
    };

    // Create hidden properties on object.
    let loaded_string = istr!("loaded");

    if !loader_object.has_property(activation, loaded_string) {
        loader_object.define_value(
            activation.gc(),
            loaded_string,
            false.into(),
            Attribute::DONT_DELETE | Attribute::DONT_ENUM,
        );
    } else {
        loader_object.set(loaded_string, false, activation)?;
    }

    let bytes_loaded_string = istr!("_bytesLoaded");

    if !loader_object.has_property(activation, bytes_loaded_string) {
        loader_object.define_value(
            activation.gc(),
            bytes_loaded_string,
            0.into(),
            Attribute::DONT_DELETE | Attribute::DONT_ENUM,
        );
    } else {
        loader_object.set(bytes_loaded_string, 0, activation)?;
    }

    let bytes_total_string = istr!("_bytesTotal");

    if !loader_object.has_property(activation, bytes_total_string) {
        loader_object.define_value(
            activation.gc(),
            bytes_total_string,
            Value::Undefined,
            Attribute::DONT_DELETE | Attribute::DONT_ENUM,
        );
    } else {
        loader_object.set(bytes_total_string, Value::Undefined, activation)?;
    }

    let future =
        crate::loader::load_form_into_load_vars(activation.context, loader_object, request);
    activation.context.navigator.spawn_future(future);

    Ok(true.into())
}
