//! AIR application descriptors (`META-INF/AIR/application.xml`).

use encoding_rs::UTF_8;
use quick_xml::de::Deserializer as XmlDeserializer;
use quick_xml::{DeError, NsReader};
use serde::{Deserialize, Deserializer};

/// An AIR application, as described by its application descriptor.
///
/// TODO: Validate the descriptor like AIR does. According to the descriptor
/// schema in the AIR SDK, AIR refuses to start an application when:
/// - the root element's namespace isn't a known AIR namespace,
/// - `<id>` is missing or doesn't match `[A-Za-z0-9\-.]{1,212}`,
/// - `<filename>` is missing, empty, or contains characters like `/` or `:`,
/// - `<versionNumber>` is missing or doesn't match
///   `[0-9]{1,3}(\.[0-9]{1,3}){0,2}` (`<version>` before AIR 2.5),
/// - `<initialWindow>` or its `<content>` is missing or empty,
/// - `<publisherID>` doesn't match `[A-Fa-f0-9]{40}\.1`,
/// - an element appears twice or contains child elements.
///
/// AIR also ignores elements in other namespaces, while this matches
/// elements by their local name only.
#[derive(Clone, Debug)]
pub struct AirApplication {
    descriptor: String,
    elements: Elements,
}

#[derive(Clone, Debug, Deserialize)]
struct Elements {
    id: TrimmedText,

    #[serde(rename = "publisherID")]
    publisher_id: Option<TrimmedText>,

    filename: Option<TrimmedText>,

    #[serde(rename = "initialWindow")]
    initial_window: Option<InitialWindow>,
}

#[derive(Clone, Debug, Deserialize)]
struct InitialWindow {
    content: Option<TrimmedText>,
}

/// The descriptor of the application used when none is known, so that
/// content reading it doesn't error out.
const PLACEHOLDER_DESCRIPTOR: &str = r#"<application xmlns="http://ns.adobe.com/air/application/33.1"><id>com.example.Game</id><versionNumber>1.0.0</versionNumber></application>"#;

impl AirApplication {
    /// A placeholder application, for running AIR content without its
    /// application descriptor.
    pub fn placeholder() -> Self {
        Self {
            descriptor: PLACEHOLDER_DESCRIPTOR.to_owned(),
            elements: Elements {
                id: TrimmedText("com.example.Game".to_owned()),
                publisher_id: None,
                filename: None,
                initial_window: None,
            },
        }
    }

    /// Parses an application descriptor.
    ///
    /// The descriptor is decoded as UTF-8, unless it starts with a UTF-16 BOM.
    pub fn from_descriptor(descriptor: &[u8]) -> Result<Self, DeError> {
        let (descriptor, _, _) = UTF_8.decode(descriptor);
        let reader = NsReader::from_str(&descriptor);
        let elements = Elements::deserialize(&mut XmlDeserializer::borrowing(reader))?;

        Ok(Self {
            descriptor: descriptor.into_owned(),
            elements,
        })
    }

    /// The text of the application descriptor.
    pub fn descriptor(&self) -> &str {
        &self.descriptor
    }

    /// The application ID (`<id>`).
    pub fn id(&self) -> &str {
        self.elements.id.get()
    }

    /// The publisher ID (`<publisherID>`), if the descriptor has one.
    pub fn publisher_id(&self) -> Option<&str> {
        self.elements.publisher_id.as_ref().map(TrimmedText::get)
    }

    /// The file name of the application (`<filename>`).
    pub fn filename(&self) -> Option<&str> {
        self.elements.filename.as_ref().map(TrimmedText::get)
    }

    /// The path of the main SWF, relative to the application directory
    /// (`<initialWindow><content>`).
    pub fn content(&self) -> Option<&str> {
        let initial_window = self.elements.initial_window.as_ref()?;

        initial_window.content.as_ref().map(TrimmedText::get)
    }
}

const XML_WHITESPACE: [char; 4] = [' ', '\t', '\n', '\r'];

/// The text of an element, without surrounding whitespace.
#[derive(Clone, Debug)]
struct TrimmedText(String);

impl TrimmedText {
    fn get(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for TrimmedText {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // TODO: Find out which characters AIR trims.
        let text = String::deserialize(deserializer)?;

        Ok(Self(text.trim_matches(XML_WHITESPACE).to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESCRIPTOR: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<application xmlns="http://ns.adobe.com/air/application/51.1">
    <id> rs.ruffle.test </id>
    <publisherID>fedcba9876543210fedcba9876543210fedcba98.1</publisherID>
    <filename>Test</filename>
    <versionNumber>1.2.3</versionNumber>
    <initialWindow><content> main.swf </content></initialWindow>
</application>"#;

    #[test]
    fn valid() {
        let app = AirApplication::from_descriptor(DESCRIPTOR.as_bytes()).unwrap();

        assert_eq!(app.id(), "rs.ruffle.test");
        assert_eq!(
            app.publisher_id(),
            Some("fedcba9876543210fedcba9876543210fedcba98.1")
        );
        assert_eq!(app.filename(), Some("Test"));
        assert_eq!(app.content(), Some("main.swf"));
        assert_eq!(app.descriptor(), DESCRIPTOR);
    }

    #[test]
    fn entities() {
        let descriptor = DESCRIPTOR.replace("rs.ruffle.test", "a &amp; b");
        let app = AirApplication::from_descriptor(descriptor.as_bytes()).unwrap();

        assert_eq!(app.id(), "a & b");
    }

    #[test]
    fn missing_id() {
        let descriptor = DESCRIPTOR.replace("<id> rs.ruffle.test </id>", "");
        let error = AirApplication::from_descriptor(descriptor.as_bytes()).unwrap_err();

        assert_eq!(error.to_string(), "missing field `id`");
    }

    #[test]
    fn duplicate_id() {
        let descriptor = DESCRIPTOR.replace("<publisherID>", "<id>a</id><publisherID>");
        let error = AirApplication::from_descriptor(descriptor.as_bytes()).unwrap_err();

        assert_eq!(error.to_string(), "duplicate field `id`");
    }

    #[test]
    fn placeholder() {
        let placeholder = AirApplication::placeholder();
        let parsed = AirApplication::from_descriptor(PLACEHOLDER_DESCRIPTOR.as_bytes()).unwrap();

        for app in [&placeholder, &parsed] {
            assert_eq!(app.id(), "com.example.Game");
            assert_eq!(app.publisher_id(), None);
            assert_eq!(app.filename(), None);
            assert_eq!(app.content(), None);
            assert_eq!(app.descriptor(), PLACEHOLDER_DESCRIPTOR);
        }
    }

    #[test]
    fn byte_order_marks() {
        let text = format!("\u{feff}{DESCRIPTOR}");
        let utf16le: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let utf16be: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();

        for bytes in [text.as_bytes(), &utf16le, &utf16be] {
            let app = AirApplication::from_descriptor(bytes).unwrap();

            assert_eq!(app.id(), "rs.ruffle.test");
            assert_eq!(app.descriptor(), DESCRIPTOR);
        }
    }
}
