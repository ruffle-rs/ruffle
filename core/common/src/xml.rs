use quick_xml::Error as XmlError;
use quick_xml::escape::{EscapeError as XmlEscapeError, ParseCharRefError};
use quick_xml::events::Event;
use std::str::Utf8Error;

/// An event read through a [`TextCoalescer`].
pub enum CoalescedEvent<'a> {
    /// A run of text and general references, still escaped.
    Text(Vec<u8>),
    Event(Event<'a>),
}

/// Merges runs of `Event::Text` and `Event::GeneralRef` into one piece of text,
/// like quick-xml reported them before 0.38.
///
/// The text is kept as raw bytes, as it isn't necessarily UTF-8.
#[derive(Default)]
pub struct TextCoalescer<'a> {
    lookahead: Option<Result<Event<'a>, XmlError>>,
}

impl<'a> TextCoalescer<'a> {
    pub fn read_event(
        &mut self,
        mut read: impl FnMut() -> Result<Event<'a>, XmlError>,
    ) -> Result<CoalescedEvent<'a>, XmlError> {
        let mut text = Vec::new();

        loop {
            match self.lookahead.take().unwrap_or_else(&mut read) {
                Ok(Event::Text(e)) => text.extend_from_slice(&e),
                Ok(Event::GeneralRef(e)) => {
                    text.push(b'&');
                    text.extend_from_slice(&e);
                    text.push(b';');
                }
                other if text.is_empty() => return other.map(CoalescedEvent::Event),
                other => {
                    // Return the text first, and the following event or error next time.
                    self.lookahead = Some(other);
                    return Ok(CoalescedEvent::Text(text));
                }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Avm {
    Avm1,
    Avm2,
}

/// AVM1 XML unescaping. Decodes entities individually, even when
/// preceded by a bare '&' (e.g. "&&amp;" becomes "&&").
pub fn avm1_unescape(input: &[u8]) -> Result<String, Utf8Error> {
    custom_unescape(input, Avm::Avm1)
}

/// AVM2 E4X XML unescaping. Does not decode entities preceded by a
/// bare '&' (e.g. "&&amp;" is preserved as "&&amp;").
pub fn avm2_unescape(input: &[u8]) -> Result<String, Utf8Error> {
    custom_unescape(input, Avm::Avm2)
}

/// Handles flash-specific XML unescaping behavior.
/// We accept all XML entities, and also accept standalone '&' without
/// a corresponding ';'
fn custom_unescape(input: &[u8], avm: Avm) -> Result<String, Utf8Error> {
    let input = std::str::from_utf8(input)?;

    // The result can never be longer than the original.
    let mut result = String::with_capacity(input.len());

    // Each of these parts has at most one entity, at its end.
    for part in input.split_inclusive(';') {
        let entity_start = match avm {
            Avm::Avm1 => part.rfind('&'),
            // AVM2's E4X parser doesn't decode entities preceded by a bare '&'.
            // "&&amp;" is a single entity, which fails to decode and is preserved.
            Avm::Avm2 => part.find('&'),
        };
        let (text, entity) = part.split_at(entity_start.unwrap_or(part.len()));

        result.push_str(text);

        // Unfortunately, we need to call this on each entity individually,
        // since it bails out if *any* entities in the string lack a terminating ';'
        match quick_xml::escape::unescape(entity) {
            Ok(decoded) => result.push_str(&decoded),
            Err(XmlEscapeError::InvalidCharRef(ParseCharRefError::IllegalCharacter(0)))
                if avm == Avm::Avm2 =>
            {
                result.push('\0')
            }
            // Unknown, malformed or unterminated entities are preserved as-is.
            Err(
                XmlEscapeError::InvalidCharRef(_)
                | XmlEscapeError::UnrecognizedEntity(_, _)
                | XmlEscapeError::UnterminatedEntity(_)
                | XmlEscapeError::TooManyNestedEntities,
            ) => result.push_str(entity),
        }
    }

    Ok(result)
}
