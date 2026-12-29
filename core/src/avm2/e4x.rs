use crate::avm2::error::{
    XmlErrorCode, make_error_1010, make_error_1085, make_error_1088, make_error_1098,
    make_error_1104, make_error_1118, make_unknown_ns_error, make_xml_error,
};
use crate::avm2::function::FunctionArgs;
use crate::avm2::multiname::NamespaceSet;
use crate::avm2::object::{
    E4XOrXml, FunctionObject, NamespaceObject, NotificationCommand, XmlObject,
};
use crate::avm2::{Activation, Error, Multiname, Namespace, Value};
use crate::string::{AvmString, StringContext, WStr, WString};

use gc_arena::barrier::unlock;
use gc_arena::{
    Collect, Gc, Mutation,
    lock::{Lock, RefLock},
};

use quick_xml::{
    Error as XmlError, NsReader,
    errors::{IllFormedError, SyntaxError as XmlSyntaxError},
    events::{BytesStart, Event, attributes::AttrError as XmlAttrError},
    name::ResolveResult,
};
use ruffle_common::xml::{CoalescedEvent, TextCoalescer, avm2_unescape};
use ruffle_macros::istr;

use std::cell::{Ref, RefMut};
use std::fmt::{self, Debug};

mod is_xml_name;

/// Gets the E4X namespace for a Multiname, using the default XML namespace
/// from the current activation if no explicit namespace is specified.
pub fn namespace_for_multiname<'gc>(
    name: &Multiname<'gc>,
    activation: &mut Activation<'_, 'gc>,
) -> Option<E4XNamespace<'gc>> {
    if let Some(uri) = name.explicit_namespace() {
        Some(E4XNamespace::new_uri(uri))
    } else if let Some(uri) = activation.default_xml_namespace() {
        Some(E4XNamespace::new_uri(uri))
    } else {
        None
    }
}

pub fn handle_input_multiname<'gc>(
    name: Multiname<'gc>,
    activation: &mut Activation<'_, 'gc>,
) -> Multiname<'gc> {
    // Special case to handle code like: xml["@attr"]
    // FIXME: Figure out the exact semantics.
    // NOTE: It is very important the code within the if-statement is not run
    // when the passed name has the Any namespace. Otherwise, we run the risk of
    // creating a NamespaceSet::Multiple with an Any namespace in it.
    if !name.has_explicit_namespace()
        && !name.is_attribute()
        && !name.is_any_name()
        && !name.is_any_namespace()
        && let Some(mut new_name) = name
            .local_name()
            .map(|name| string_to_multiname(activation, name))
    {
        // If there's a default XML namespace, use it exclusively for property access.
        // Otherwise, copy the namespaces from the previous name and include public.
        if !new_name.is_any_namespace() {
            if let Some(uri) = activation.default_xml_namespace() {
                let ns = Namespace::package(
                    uri,
                    activation.avm2().root_api_version,
                    activation.strings(),
                );
                new_name.set_ns(NamespaceSet::single(ns));
            } else {
                let mut ns = name.namespace_set().to_vec();

                if !name.contains_public_unnamed_namespace() {
                    ns.push(activation.avm2().namespaces.public_all());
                }

                new_name.set_ns(NamespaceSet::new(ns, activation.gc()));
            }
        }

        return new_name;
    }

    name
}

pub use is_xml_name::is_xml_name;

/// The underlying XML node data, based on E4XNode in avmplus
/// This wrapped by XMLObject when necessary (see `E4XOrXml`)
#[derive(Copy, Clone, Collect, Debug)]
#[collect(no_drop)]
pub struct E4XNode<'gc>(Gc<'gc, E4XNodeData<'gc>>);

#[derive(Collect)]
#[collect(no_drop)]
pub struct E4XNodeData<'gc> {
    parent: Lock<Option<E4XNode<'gc>>>,
    namespace: Lock<Option<E4XNamespace<'gc>>>,
    local_name: Lock<Option<AvmString<'gc>>>,
    kind: RefLock<E4XNodeKind<'gc>>,
    notification: Lock<Option<FunctionObject<'gc>>>,
}

impl Debug for E4XNodeData<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("E4XNodeData")
            // Don't print the actual parent, to avoid infinite recursion
            .field("parent", &self.parent.get().is_some())
            .field("local_name", &self.local_name.get())
            .field("kind", &self.kind.borrow())
            .finish()
    }
}

#[derive(Copy, Clone, Collect, PartialEq, Debug)]
#[collect(no_drop)]
pub struct E4XNamespace<'gc> {
    pub uri: AvmString<'gc>,
    pub prefix: Option<AvmString<'gc>>,
}

impl<'gc> E4XNamespace<'gc> {
    pub fn new_uri(uri: AvmString<'gc>) -> Self {
        E4XNamespace { prefix: None, uri }
    }

    pub fn default_namespace(context: &StringContext<'gc>) -> Self {
        E4XNamespace {
            prefix: None,
            uri: istr!(context, ""),
        }
    }
}

impl<'gc> E4XNamespace<'gc> {
    pub fn as_namespace_object(
        &self,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<NamespaceObject<'gc>, Error<'gc>> {
        let api_version = activation.avm2().root_api_version;
        let namespace = Namespace::package(self.uri, api_version, activation.strings());

        let prefix = if let Some(prefix) = self.prefix {
            // The only allowed prefix if the uri is empty is the literal empty string
            // TODO - This logic is copied from the `Namespace` constructor, but
            // is this true for XML? Seems like Flash prevents this situation
            // from happening during XML parsing.
            if self.uri.is_empty() && !prefix.is_empty() {
                return Err(make_error_1098(activation, prefix));
            }

            if !prefix.is_empty() && !is_xml_name(prefix) {
                None
            } else {
                Some(prefix)
            }
        } else {
            // `self.prefix` is `None`; if the URI is empty the prefix must be
            // the empty string.
            // TODO - See comment above, does Flash allow for this scenario
            // to happen in parsed XML?
            if self.uri.is_empty() {
                Some(istr!(""))
            } else {
                None
            }
        };

        Ok(NamespaceObject::from_ns_and_prefix(
            activation, namespace, prefix,
        ))
    }
}

#[derive(Collect, Debug)]
#[collect(no_drop)]
pub enum E4XNodeKind<'gc> {
    Text(AvmString<'gc>),
    CData(AvmString<'gc>),
    Comment(AvmString<'gc>),
    ProcessingInstruction(AvmString<'gc>),
    Attribute(AvmString<'gc>),
    Element {
        attributes: Vec<E4XNode<'gc>>,
        children: Vec<E4XNode<'gc>>,
        namespaces: Vec<E4XNamespace<'gc>>,
    },
}

impl<'gc> E4XNode<'gc> {
    pub fn dummy(mc: &Mutation<'gc>) -> Self {
        E4XNode(Gc::new(
            mc,
            E4XNodeData {
                parent: Lock::new(None),
                namespace: Lock::new(None),
                local_name: Lock::new(None),
                kind: RefLock::new(E4XNodeKind::Element {
                    attributes: vec![],
                    children: vec![],
                    namespaces: vec![],
                }),
                notification: Lock::new(None),
            },
        ))
    }

    pub fn text(mc: &Mutation<'gc>, text: AvmString<'gc>, parent: Option<Self>) -> Self {
        E4XNode(Gc::new(
            mc,
            E4XNodeData {
                parent: Lock::new(parent),
                namespace: Lock::new(None),
                local_name: Lock::new(None),
                kind: RefLock::new(E4XNodeKind::Text(text)),
                notification: Lock::new(None),
            },
        ))
    }

    pub fn element(
        mc: &Mutation<'gc>,
        namespace: Option<E4XNamespace<'gc>>,
        name: AvmString<'gc>,
        parent: Option<Self>,
    ) -> Self {
        E4XNode(Gc::new(
            mc,
            E4XNodeData {
                parent: Lock::new(parent),
                namespace: Lock::new(namespace),
                local_name: Lock::new(Some(name)),
                kind: RefLock::new(E4XNodeKind::Element {
                    attributes: vec![],
                    children: vec![],
                    namespaces: vec![],
                }),
                notification: Lock::new(None),
            },
        ))
    }

    pub fn attribute(
        mc: &Mutation<'gc>,
        namespace: Option<E4XNamespace<'gc>>,
        name: AvmString<'gc>,
        value: AvmString<'gc>,
        parent: Option<E4XNode<'gc>>,
    ) -> Self {
        E4XNode(Gc::new(
            mc,
            E4XNodeData {
                parent: Lock::new(parent),
                namespace: Lock::new(namespace),
                local_name: Lock::new(Some(name)),
                kind: RefLock::new(E4XNodeKind::Attribute(value)),
                notification: Lock::new(None),
            },
        ))
    }

    /// Returns true when the node is an attribute (E4XNodeKind::Attribute)
    pub fn is_attribute(self) -> bool {
        matches!(&*self.kind(), E4XNodeKind::Attribute(_))
    }

    /// Returns true when the node is an element (E4XNodeKind::Element)
    pub fn is_element(self) -> bool {
        matches!(&*self.kind(), E4XNodeKind::Element { .. })
    }

    /// Returns true when the node is text (E4XNodeKind::Text or E4XNodeKind::CData)
    pub fn is_text(self) -> bool {
        matches!(&*self.kind(), E4XNodeKind::Text(_) | E4XNodeKind::CData(_))
    }

    /// Returns true when the node is a comment (E4XNodeKind::Comment)
    pub fn is_comment(self) -> bool {
        matches!(&*self.kind(), E4XNodeKind::Comment(_))
    }

    /// Returns an iterator that yields ancestor nodes (including itself).
    pub fn ancestors(self) -> impl Iterator<Item = E4XNode<'gc>> {
        core::iter::successors(Some(self), |node| node.parent())
    }

    pub fn equals(self, other: Self) -> bool {
        if self.local_name() != other.local_name() {
            return false;
        }

        if self.namespace().map(|ns| ns.uri) != other.namespace().map(|ns| ns.uri) {
            return false;
        }

        match (&*self.kind(), &*other.kind()) {
            (
                E4XNodeKind::Text(a) | E4XNodeKind::CData(a),
                E4XNodeKind::Text(b) | E4XNodeKind::CData(b),
            ) => a == b,
            (E4XNodeKind::Comment(a), E4XNodeKind::Comment(b)) => a == b,
            (E4XNodeKind::ProcessingInstruction(a), E4XNodeKind::ProcessingInstruction(b)) => {
                a == b
            }
            (E4XNodeKind::Attribute(a), E4XNodeKind::Attribute(b)) => a == b,
            (
                E4XNodeKind::Element {
                    children: children_a,
                    attributes: attributes_a,
                    ..
                },
                E4XNodeKind::Element {
                    children: children_b,
                    attributes: attributes_b,
                    ..
                },
            ) => {
                if children_a.len() != children_b.len() || attributes_a.len() != attributes_b.len()
                {
                    return false;
                }

                // The attributes can be in a different order.
                for attr_a in attributes_a {
                    if !attributes_b.iter().any(|attr_b| attr_a.equals(*attr_b)) {
                        return false;
                    }
                }

                children_a
                    .iter()
                    .zip(children_b.iter())
                    .all(|(a, b)| a.equals(*b))
            }
            _ => false,
        }
    }

    pub fn deep_copy(&self, mc: &Mutation<'gc>) -> Self {
        // TODO: FP actually respects ignoreComments and ignoreProcessingInstructions here.
        let kind = match &*self.kind() {
            E4XNodeKind::Text(string) => E4XNodeKind::Text(*string),
            E4XNodeKind::CData(string) => E4XNodeKind::CData(*string),
            E4XNodeKind::Comment(string) => E4XNodeKind::Comment(*string),
            E4XNodeKind::ProcessingInstruction(string) => {
                E4XNodeKind::ProcessingInstruction(*string)
            }
            E4XNodeKind::Attribute(string) => E4XNodeKind::Attribute(*string),
            E4XNodeKind::Element {
                attributes,
                children,
                namespaces,
            } => E4XNodeKind::Element {
                attributes: attributes.iter().map(|attr| attr.deep_copy(mc)).collect(),
                children: children.iter().map(|child| child.deep_copy(mc)).collect(),
                namespaces: namespaces.clone(),
            },
        };

        let node = E4XNode(Gc::new(
            mc,
            E4XNodeData {
                parent: Lock::new(None),
                namespace: Lock::new(self.namespace()),
                local_name: Lock::new(self.local_name()),
                kind: RefLock::new(kind),
                notification: Lock::new(None),
            },
        ));

        if let E4XNodeKind::Element {
            attributes,
            children,
            ..
        } = &mut *node.kind_mut(mc)
        {
            for attr in attributes.iter_mut() {
                unlock!(Gc::write(mc, attr.0), E4XNodeData, parent).set(Some(node));
            }

            for child in children.iter_mut() {
                unlock!(Gc::write(mc, child.0), E4XNodeData, parent).set(Some(node));
            }
        }

        node
    }

    /// Returns the amount of children in this node if this node is of Element kind, otherwise returns [None].
    pub fn length(self) -> Option<usize> {
        if let E4XNodeKind::Element { children, .. } = &*self.kind() {
            Some(children.len())
        } else {
            None
        }
    }

    /// Removes all matching children matching provided name, returns the first child removed
    /// along with its index (if any), plus every removed node in document order (for change
    /// notifications).
    pub fn remove_matching_children(
        self,
        gc_context: &Mutation<'gc>,
        name: &Multiname<'gc>,
    ) -> (Option<(usize, E4XNode<'gc>)>, Vec<E4XNode<'gc>>) {
        let E4XNodeKind::Element { children, .. } = &mut *self.kind_mut(gc_context) else {
            return (None, Vec::new());
        };

        self.remove_matching_nodes(gc_context, children, name)
    }

    /// Removes all matching attributes matching provided name, returns the first attribute removed
    /// along with its index (if any), plus every removed node in document order (for change
    /// notifications).
    pub fn remove_matching_attribute(
        self,
        gc_context: &Mutation<'gc>,
        name: &Multiname<'gc>,
    ) -> (Option<(usize, E4XNode<'gc>)>, Vec<E4XNode<'gc>>) {
        let E4XNodeKind::Element { attributes, .. } = &mut *self.kind_mut(gc_context) else {
            return (None, Vec::new());
        };

        self.remove_matching_nodes(gc_context, attributes, name)
    }

    fn remove_matching_nodes(
        self,
        gc_context: &Mutation<'gc>,
        nodes: &mut Vec<E4XNode<'gc>>,
        name: &Multiname<'gc>,
    ) -> (Option<(usize, E4XNode<'gc>)>, Vec<E4XNode<'gc>>) {
        let index = nodes
            .iter()
            .position(|x| name.is_any_name() || x.matches_name(name));

        let val = if let Some(index) = index {
            Some((index, nodes[index]))
        } else {
            None
        };

        let mut removed = Vec::new();
        nodes.retain(|x| {
            if name.is_any_name() || x.matches_name(name) {
                // Remove parent.
                x.set_parent(None, gc_context);
                removed.push(*x);
                false
            } else {
                true
            }
        });

        (val, removed)
    }

    pub fn insert_at(self, gc_context: &Mutation<'gc>, index: usize, node: E4XNode<'gc>) {
        let E4XNodeKind::Element { children, .. } = &mut *self.kind_mut(gc_context) else {
            return;
        };

        node.set_parent(Some(self), gc_context);
        children.insert(index, node);
    }

    pub fn remove_all_children(&self, gc_context: &Mutation<'gc>) {
        let mut this_kind = self.kind_mut(gc_context);
        if let E4XNodeKind::Element { children, .. } = &mut *this_kind {
            for child in children.iter() {
                unlock!(Gc::write(gc_context, child.0), E4XNodeData, parent).set(None);
            }
            children.clear()
        }
    }

    pub fn remove_child(self, gc_context: &Mutation<'gc>, child: Self) {
        let mut this_kind = self.kind_mut(gc_context);
        if let E4XNodeKind::Element { children, .. } = &mut *this_kind {
            children.retain(|c| !Gc::ptr_eq(c.0, child.0));
        }
        child.set_parent(None, gc_context);
    }

    pub fn remove_attribute(self, gc_context: &Mutation<'gc>, attribute: Self) {
        let mut this_kind = self.kind_mut(gc_context);
        if let E4XNodeKind::Element { attributes, .. } = &mut *this_kind {
            attributes.retain(|a| !Gc::ptr_eq(a.0, attribute.0));
        }
        attribute.set_parent(None, gc_context);
    }

    /// Append a child to this node, which must be an Element node. This is an
    /// internal function used only during building an XML tree during parsing.
    fn append_child(&self, gc_context: &Mutation<'gc>, child: Self) {
        unlock!(Gc::write(gc_context, child.0), E4XNodeData, parent).set(Some(*self));

        let mut this_kind = self.kind_mut(gc_context);
        match &mut *this_kind {
            E4XNodeKind::Element { children, .. } => {
                children.push(child);
            }
            _ => unreachable!("append_child must be called on an Element node"),
        }
    }

    pub fn child_index(self) -> Option<usize> {
        let parent = self.parent()?;

        if self.is_attribute() {
            return None;
        }

        if let E4XNodeKind::Element { children, .. } = &*parent.kind() {
            let index = children
                .iter()
                .position(|child| E4XNode::ptr_eq(*child, self))
                .unwrap();
            return Some(index);
        }

        unreachable!("parent must be an element")
    }

    // ECMA-357 9.1.1.4 [[DeleteByIndex]] (P)
    pub fn delete_by_index(self, index: usize, activation: &mut Activation<'_, 'gc>) {
        let E4XNodeKind::Element { children, .. } = &mut *self.kind_mut(activation.gc()) else {
            return;
        };

        // 2.a. If i is less than x.[[Length]]
        if index < children.len() {
            // 2.a.i. If x has a property with name P
            // 2.a.i.2. Remove the property with the name P from x
            let element = children.remove(index);
            // 2.a.i.1. Let x[P].[[Parent]] = null
            element.set_parent(None, activation.gc());
        }
    }

    // ECMA-357 9.1.1.11 [[Insert]] (P, V)
    pub fn insert(
        self,
        index: usize,
        value: Value<'gc>,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<(), Error<'gc>> {
        // 1. If x.[[Class]] ∈ {"text", "comment", "processing-instruction", "attribute"}, return
        if !self.is_element() {
            return Ok(());
        }

        // 4. If Type(V) is XML and (V is x or an ancestor of x) throw an Error exception
        if let Some(xml) = value.as_object().and_then(|x| x.as_xml_object())
            && self.ancestors().any(|x| E4XNode::ptr_eq(x, xml.node()))
        {
            return Err(make_error_1118(activation));
        }

        // 10. If Type(V) is XMLList
        if let Some(list) = value.as_object().and_then(|x| x.as_xml_list_object()) {
            let E4XNodeKind::Element { children, .. } = &mut *self.kind_mut(activation.gc()) else {
                unreachable!("E4XNode should be of element kind");
            };

            // 10.a. For j = 0 to V.[[Length-1]]
            for (child_index, child) in list.children().iter().enumerate() {
                let child = child.node();
                // 10.a.i. V[j].[[Parent]] = x
                child.set_parent(Some(self), activation.gc());
                // 10.a.ii. x[i + j] = V[j]
                children.insert(index + child_index, child);
            }
        // 11. Else
        } else {
            // 11.a. Call the [[Replace]] method of x with arguments i and V
            if let E4XNodeKind::Element { children, .. } = &mut *self.kind_mut(activation.gc()) {
                // NOTE: Make room for the replace operation.
                children.insert(index, E4XNode::dummy(activation.gc()))
            }
            self.replace(index, value, None, activation)?;
        }

        // 12. Return
        Ok(())
    }

    // ECMA-357 9.1.1.12 [[Replace]] (P, V)
    //
    // `past_value` mirrors avmplus's `pastValue` argument: when the caller has
    // already cleared the replaced content (the primitive [[Put]] deletes all
    // properties of x[i] before replacing), it passes the old content here so
    // the "textSet" notification can still report it as detail.
    pub fn replace(
        self,
        index: usize,
        value: Value<'gc>,
        past_value: Option<Value<'gc>>,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<(), Error<'gc>> {
        // 1. If x.[[Class]] ∈ {"text", "comment", "processing-instruction", "attribute"}, return
        if !self.is_element() {
            return Ok(());
        }

        // 5. If Type(V) is XML and V.[[Class]] ∈ {"element", "comment", "processing-instruction", "text"}
        if let Some(xml) = value
            .as_object()
            .and_then(|x| x.as_xml_object())
            .filter(|x| !x.node().is_attribute())
        {
            // 5.a. If V.[[Class]] is “element” and (V is x or an ancestor of x) throw an Error exception
            if xml.node().is_element() && self.ancestors().any(|x| E4XNode::ptr_eq(x, xml.node())) {
                return Err(make_error_1118(activation));
            }

            // 5.b. Let V.[[Parent]] = x
            xml.node().set_parent(Some(self), activation.gc());

            let E4XNodeKind::Element { children, .. } = &mut *self.kind_mut(activation.gc()) else {
                unreachable!("E4XNode should be of element kind");
            };

            // 5.c. If x has a property with name P
            if let Some(node) = children.get(index) {
                // 5.c.i. Let x[P].[[Parent]] = null
                node.set_parent(None, activation.gc());
            }

            // 5.d. Let x[P] = V
            if index >= children.len() {
                children.push(xml.node());
            } else {
                children[index] = xml.node();
            }
        // 6. Else if Type(V) is XMLList
        } else if value
            .as_object()
            .and_then(|x| x.as_xml_list_object())
            .is_some()
        {
            // 6.a. Call the [[DeleteByIndex]] method of x with argument P
            self.delete_by_index(index, activation);
            // 6.b. Call the [[Insert]] method of x with arguments P and V
            self.insert(index, value, activation)?;
        // 7. Else
        } else {
            // 7.a. Let s = ToString(V)
            let s: AvmString<'_> = value.coerce_to_string(activation)?;
            // 7.b. Create a new XML object t with t.[[Class]] = "text", t.[[Parent]] = x and t.[[Value]] = s
            let text_node = E4XNode::text(activation.gc(), s, Some(self));

            let prior_value = {
                let E4XNodeKind::Element { children, .. } = &mut *self.kind_mut(activation.gc())
                else {
                    unreachable!("E4XNode should be of element kind");
                };

                // 7.c. If x has a property with name P
                let prior_value = children.get(index).and_then(|node| {
                    // 7.c.i. Let x[P].[[Parent]] = null
                    node.set_parent(None, activation.gc());
                    node.node_value()
                });

                // 7.d. Let the value of property P of x be t
                if index >= children.len() {
                    children.push(text_node);
                } else {
                    children[index] = text_node;
                }

                prior_value
            };

            // avmplus issues a "textSet" notification from the newly created text
            // node (see ElementE4XNode::_replace), so watchers on any ancestor see
            // target = the text node and value = the new text. The detail is the
            // replaced node's value, falling back to the caller-provided
            // `past_value` when the slot was already cleared.
            if self.notify_needed() {
                let target = XmlObject::new(text_node, activation);
                let detail = prior_value
                    .map(Value::from)
                    .or(past_value)
                    .unwrap_or(Value::Undefined);
                target.trigger_notification(
                    activation,
                    NotificationCommand::TextSet,
                    s.into(),
                    detail,
                );
            }
        }

        Ok(())
    }

    // ECMA-357 9.1.1.6 [[HasProperty]] (P)
    pub fn has_property(self, name: &Multiname<'gc>) -> bool {
        if !name.has_explicit_namespace() {
            if let Some(local_name) = name.local_name() {
                // 1. If ToString(ToUint32(P)) == P
                if let Ok(index) = local_name.parse::<usize>() {
                    // 1.a. Return (P == "0")
                    return index == 0;
                }
            }

            // FIXME: 2. Let n = ToXMLName(P).

            // 3. - 4.
            if let E4XNodeKind::Element {
                children,
                attributes,
                ..
            } = &*self.kind()
            {
                let search_children = if name.is_attribute() {
                    attributes
                } else {
                    children
                };

                return search_children.iter().any(|child| child.matches_name(name));
            }
        }

        // 5. Return false
        false
    }

    // ECMA-357 13.4.4.26 XML.prototype.normalize ()
    pub fn normalize(self, activation: &mut Activation<'_, 'gc>) {
        if !self.is_element() {
            return;
        }

        // avmplus AS3_normalize computes the notification fast path once up front.
        let notify = self.notify_needed();

        // 1. Let i = 0
        let mut index = 0;

        // 2. While i < x.[[Length]]
        // NOTE: Every iteration takes short borrows and re-validates `index`
        //       instead of holding one borrow across the loop, so that the
        //       change notifications below can safely run arbitrary AS3.
        loop {
            let child = {
                let E4XNodeKind::Element { children, .. } = &*self.kind() else {
                    unreachable!("Node should be of Element kind")
                };
                match children.get(index) {
                    Some(child) => *child,
                    None => break,
                }
            };

            // 2.a. If x[i].[[Class]] == "element"
            if child.is_element() {
                // 2.a.i. Call the normalize method of x[i]
                child.normalize(activation);
                // 2.a.ii. Let i = i + 1
                index += 1;
            // 2.b. Else if x[i].[[Class]] == "text"
            } else if child.is_text() {
                let prior_value = child.node_value().expect("Text node should have a value");
                let mut value_changed = false;

                // 2.b.i. While ((i+1) < x.[[Length]]) and (x[i + 1].[[Class]] == "text")
                loop {
                    let next = {
                        let E4XNodeKind::Element { children, .. } = &*self.kind() else {
                            unreachable!("Node should be of Element kind")
                        };
                        match children.get(index + 1) {
                            Some(next) if next.is_text() => *next,
                            _ => break,
                        }
                    };

                    // 2.b.i.1. Let x[i].[[Value]] be the result of concatenating x[i].[[Value]] and x[i + 1].[[Value]]
                    {
                        let other = next.node_value().expect("Text node should have a value");
                        let (E4XNodeKind::Text(text) | E4XNodeKind::CData(text)) =
                            &mut *child.kind_mut(activation.gc())
                        else {
                            unreachable!()
                        };
                        *text = AvmString::concat(activation.gc(), *text, other);
                    }
                    value_changed = true;

                    // 2.b.i.2. Call the [[DeleteByIndex]] method of x with argument ToString(i + 1)
                    self.delete_by_index(index + 1, activation);

                    // avmplus notifies the removal of the merged-away node.
                    if notify {
                        let removed = XmlObject::new(next, activation);
                        XmlObject::new(self, activation).trigger_notification(
                            activation,
                            NotificationCommand::NodeRemoved,
                            removed.into(),
                            Value::Undefined,
                        );
                    }
                }

                // NOTE: Non-standard avmplus behavior, spec says to check if length is 0, but avmplus
                //       checks if the string is made out of whitespace characters.
                let current_value = child.node_value().expect("Text node should have a value");
                let is_whitespace_text = current_value.chars().all(|c| {
                    if let Ok(c) = c {
                        matches!(c, '\t' | '\n' | '\r' | ' ')
                    } else {
                        false
                    }
                });

                // 2.b.ii. If x[i].[[Value]].length == 0
                if is_whitespace_text {
                    // 2.b.ii.1. Call the [[DeleteByIndex]] method of x with argument ToString(i)
                    self.delete_by_index(index, activation);

                    if notify {
                        let removed = XmlObject::new(child, activation);
                        XmlObject::new(self, activation).trigger_notification(
                            activation,
                            NotificationCommand::NodeRemoved,
                            removed.into(),
                            Value::Undefined,
                        );
                    }
                // 2.b.iii. Else
                } else {
                    // 2.b.iii.1. Let i = i + 1
                    index += 1;
                }

                // avmplus notifies "textSet" from the text node once merging
                // changed its value, even when the merged node was then dropped
                // as whitespace (matching AS3_normalize).
                if value_changed && notify {
                    XmlObject::new(child, activation).trigger_notification(
                        activation,
                        NotificationCommand::TextSet,
                        current_value.into(),
                        prior_value.into(),
                    );
                }
            // 2.c. Else
            } else {
                // 2.c.i. Let i = i + 1
                index += 1;
            }
        }
    }

    /// Parses a value provided to `XML`/`XMLList` into a list of nodes.
    /// The caller is responsible for validating that the number of top-level nodes
    /// is correct (for XML, there should be exactly one.)
    pub fn parse(
        mut value: Value<'gc>,
        activation: &mut Activation<'_, 'gc>,
        ignore_comments: bool,
        ignore_processing_instructions: bool,
        ignore_white: bool,
    ) -> Result<Vec<Self>, Error<'gc>> {
        let string = match &value {
            // The docs claim that this throws a TypeError, but it actually doesn't
            Value::Null | Value::Undefined => istr!(""),
            // The docs claim that only String, Number or Boolean are accepted, but that's also a lie
            val => {
                if let Some(obj) = val.as_object()
                    && (obj.as_xml_object().is_some() || obj.as_xml_list_object().is_some())
                {
                    value = val.call_public_property(
                        istr!("toXMLString"),
                        FunctionArgs::empty(),
                        activation,
                    )?;
                }
                value.coerce_to_string(activation)?
            }
        };

        let data_utf8 = string.to_utf8_lossy();
        let mut parser = NsReader::from_str(&data_utf8);
        // Flash has no limit on the number of namespace declarations per element.
        parser
            .resolver_mut()
            .set_max_declarations_per_element(usize::MAX);
        parser.config_mut().allow_dangling_amp = true;
        let mut open_tags: Vec<E4XNode<'gc>> = vec![];

        let mut top_level = vec![];
        let mut text_coalescer = TextCoalescer::default();

        // This can't be a closure that captures these variables, because we need to modify them
        // outside of this body.
        fn push_childless_node<'gc>(
            node: E4XNode<'gc>,
            open_tags: &mut [E4XNode<'gc>],
            top_level: &mut Vec<E4XNode<'gc>>,
            activation: &mut Activation<'_, 'gc>,
        ) {
            if let Some(current_tag) = open_tags.last_mut() {
                current_tag.append_child(activation.gc(), node);
            }

            if open_tags.is_empty() {
                top_level.push(node);
            }
        }

        fn handle_text_cdata<'gc>(
            text: &[u8],
            ignore_white: bool,
            open_tags: &mut [E4XNode<'gc>],
            top_level: &mut Vec<E4XNode<'gc>>,
            is_text: bool,
            activation: &mut Activation<'_, 'gc>,
        ) {
            let is_whitespace_char = |c: &u8| matches!(*c, b'\t' | b'\n' | b'\r' | b' ');
            let is_whitespace_text = text.iter().all(is_whitespace_char);
            if !(is_text && ignore_white && is_whitespace_text) {
                let text = AvmString::new_utf8_bytes(
                    activation.gc(),
                    if is_text && ignore_white {
                        text.trim_ascii()
                    } else {
                        text
                    },
                );
                let node = E4XNode(Gc::new(
                    activation.gc(),
                    E4XNodeData {
                        parent: Lock::new(None),
                        namespace: Lock::new(None),
                        local_name: Lock::new(None),
                        kind: RefLock::new(if is_text {
                            E4XNodeKind::Text(text)
                        } else {
                            E4XNodeKind::CData(text)
                        }),
                        notification: Lock::new(None),
                    },
                ));
                push_childless_node(node, open_tags, top_level, activation);
            }
        }

        loop {
            let event = match text_coalescer.read_event(|| parser.read_event()) {
                Ok(CoalescedEvent::Text(text)) => {
                    handle_text_cdata(
                        avm2_unescape(&text)
                            .map_err(|_| {
                                make_xml_error(activation, XmlErrorCode::ElementMalformed)
                            })?
                            .as_bytes(),
                        ignore_white,
                        &mut open_tags,
                        &mut top_level,
                        true,
                        activation,
                    );
                    continue;
                }
                Ok(CoalescedEvent::Event(event)) => event,
                Err(XmlError::IllFormed(IllFormedError::MismatchedEndTag { expected, found })) => {
                    // We must accept </a/>, </a />, and </a b="c">
                    // TODO: Reject </a bc>, </a//>, <a //> etc.
                    if let Some(rest) = found.strip_prefix(&expected)
                        && rest.starts_with([' ', '\t', '/'])
                    {
                        let node = open_tags.pop().unwrap();
                        if open_tags.is_empty() {
                            top_level.push(node);
                        }
                        continue;
                    }
                    return Err(make_error_1085(activation, &expected));
                }
                Err(XmlError::IllFormed(IllFormedError::UnmatchedEndTag(_)))
                    if open_tags.is_empty() =>
                {
                    return Err(make_error_1088(activation));
                }
                Err(XmlError::Syntax(syntax_error)) => {
                    let code = match syntax_error {
                        XmlSyntaxError::UnclosedPI => {
                            XmlErrorCode::UnterminatedProcessingInstruction
                        }
                        XmlSyntaxError::UnclosedXmlDecl => XmlErrorCode::UnterminatedXmlDecl,
                        XmlSyntaxError::UnclosedComment => XmlErrorCode::UnterminatedComment,
                        XmlSyntaxError::UnclosedDoctype => XmlErrorCode::UnterminatedDoctype,
                        XmlSyntaxError::UnclosedCData => XmlErrorCode::UnterminatedCData,
                        XmlSyntaxError::UnclosedTag => XmlErrorCode::ElementMalformed,
                        // TODO: handle other errors properly
                        _ => XmlErrorCode::ElementMalformed,
                    };

                    return Err(make_xml_error(activation, code));
                }
                // TODO: handle other errors properly
                _ => return Err(make_xml_error(activation, XmlErrorCode::ElementMalformed)),
            };

            match &event {
                Event::Start(bs) => {
                    let child = E4XNode::from_start_event(activation, &parser, bs)?;

                    if let Some(current_tag) = open_tags.last_mut() {
                        current_tag.append_child(activation.gc(), child);
                    }
                    open_tags.push(child);
                }
                Event::Empty(bs) => {
                    let node = E4XNode::from_start_event(activation, &parser, bs)?;
                    push_childless_node(node, &mut open_tags, &mut top_level, activation);
                }
                Event::End(_) => {
                    let node = open_tags.pop().unwrap();
                    if open_tags.is_empty() {
                        top_level.push(node);
                    }
                }
                Event::Text(_) | Event::GeneralRef(_) => {
                    unreachable!("Text is returned by the TextCoalescer")
                }
                Event::CData(bt) => {
                    // This is already unescaped
                    handle_text_cdata(
                        bt,
                        ignore_white,
                        &mut open_tags,
                        &mut top_level,
                        false,
                        activation,
                    );
                }

                Event::Comment(bt) => {
                    if ignore_comments {
                        continue;
                    }

                    let text = std::str::from_utf8(bt)
                        .map_err(|_| make_xml_error(activation, XmlErrorCode::ElementMalformed))?;
                    let text = AvmString::new_utf8(activation.gc(), text);

                    let node = E4XNode(Gc::new(
                        activation.gc(),
                        E4XNodeData {
                            parent: Lock::new(None),
                            namespace: Lock::new(None),
                            local_name: Lock::new(None),
                            kind: RefLock::new(E4XNodeKind::Comment(text)),
                            notification: Lock::new(None),
                        },
                    ));

                    push_childless_node(node, &mut open_tags, &mut top_level, activation);
                }
                Event::PI(bt) => {
                    if ignore_processing_instructions {
                        continue;
                    }

                    let text = std::str::from_utf8(bt)
                        .map_err(|_| make_xml_error(activation, XmlErrorCode::ElementMalformed))?;

                    let (name, value) = if let Some((name, value)) = text.split_once(' ') {
                        (
                            AvmString::new_utf8_bytes(activation.gc(), name.as_bytes()),
                            AvmString::new_utf8_bytes(
                                activation.gc(),
                                value.trim_start().as_bytes(),
                            ),
                        )
                    } else {
                        (
                            AvmString::new_utf8_bytes(activation.gc(), text.as_bytes()),
                            istr!(""),
                        )
                    };
                    let node = E4XNode(Gc::new(
                        activation.gc(),
                        E4XNodeData {
                            parent: Lock::new(None),
                            namespace: Lock::new(None),
                            local_name: Lock::new(Some(name)),
                            kind: RefLock::new(E4XNodeKind::ProcessingInstruction(value)),
                            notification: Lock::new(None),
                        },
                    ));

                    push_childless_node(node, &mut open_tags, &mut top_level, activation);
                }
                // These are completely ignored by AVM2
                Event::Decl(_) | Event::DocType(_) => {}
                Event::Eof => break,
            }
        }

        // Throw an error for unclosed tags.
        if let Some(current_tag) = open_tags.last() {
            return Err(make_error_1085(
                activation,
                &current_tag.local_name().unwrap().to_utf8_lossy(),
            ));
        }

        Ok(top_level)
    }

    /// Construct an XML Element node from a `quick_xml` `BytesStart` event.
    ///
    /// The returned node will always be an `Element`, and it must only contain
    /// valid encoded UTF-8 data. (Other encoding support is planned later.)
    pub fn from_start_event(
        activation: &mut Activation<'_, 'gc>,
        parser: &NsReader<&[u8]>,
        bs: &BytesStart<'_>,
    ) -> Result<Self, Error<'gc>> {
        let mut attribute_nodes = Vec::new();
        let mut namespaces = Vec::new();

        let attributes = bs
            .attributes()
            .collect::<Result<Vec<_>, XmlAttrError>>()
            .map_err(|e| match e {
                XmlAttrError::Duplicated(pos, _) => {
                    // Find end of attribute name, handling both a="" and a = "".
                    let tail = &bs[pos..];
                    let name_end = tail
                        .iter()
                        .position(|&b| b == b'=' || b.is_ascii_whitespace())
                        .unwrap();
                    let attr_name = &tail[..name_end];

                    make_error_1104(activation, attr_name, bs.name().as_ref())
                }
                _ => make_xml_error(activation, XmlErrorCode::ElementMalformed),
            })?;

        for attribute in attributes {
            let value_str = avm2_unescape(&attribute.value)
                .map_err(|_| make_xml_error(activation, XmlErrorCode::ElementMalformed))?;
            let value = AvmString::new_utf8(activation.gc(), value_str);

            let (ns, local_name) = parser.resolver().resolve_attribute(attribute.key);

            let local_name = ruffle_wstr::from_utf8_bytes(local_name.into_inner());
            let name = activation.strings().intern_wstr(local_name).into();

            let namespace = match ns {
                ResolveResult::Bound(ns) if ns.into_inner() == b"http://www.w3.org/2000/xmlns/" => {
                    namespaces.push(E4XNamespace {
                        uri: value,
                        prefix: Some(name),
                    });
                    continue;
                }
                ResolveResult::Bound(ns) => {
                    let prefix = attribute.key.prefix().map(|prefix| {
                        AvmString::new_utf8_bytes(activation.gc(), prefix.into_inner())
                    });
                    let uri = AvmString::new_utf8_bytes(activation.gc(), ns.into_inner());
                    Some(E4XNamespace { prefix, uri })
                }
                ResolveResult::Unknown(ns) => {
                    return Err(make_unknown_ns_error(activation, &ns, name));
                }
                ResolveResult::Unbound => {
                    // The default XML namespace declaration
                    if &*name == b"xmlns" {
                        namespaces.push(E4XNamespace {
                            uri: value,
                            prefix: Some(istr!("")),
                        });
                        continue;
                    }
                    None
                }
            };

            let attribute = E4XNode(Gc::new(
                activation.gc(),
                E4XNodeData {
                    parent: Lock::new(None),
                    namespace: Lock::new(namespace),
                    local_name: Lock::new(Some(name)),
                    kind: RefLock::new(E4XNodeKind::Attribute(value)),
                    notification: Lock::new(None),
                },
            ));
            attribute_nodes.push(attribute);
        }

        let (ns, local_name) = parser.resolver().resolve_element(bs.name());

        let local_name = ruffle_wstr::from_utf8_bytes(local_name.into_inner());
        let name = activation.strings().intern_wstr(local_name).into();

        let namespace = match ns {
            ResolveResult::Bound(ns) => {
                let prefix = bs
                    .name()
                    .prefix()
                    .map(|prefix| AvmString::new_utf8_bytes(activation.gc(), prefix.into_inner()));
                let uri = AvmString::new_utf8_bytes(activation.gc(), ns.into_inner());
                Some(E4XNamespace { prefix, uri })
            }
            ResolveResult::Unknown(ns) => {
                return Err(make_unknown_ns_error(activation, &ns, name));
            }
            ResolveResult::Unbound => {
                // Check if there's an explicit xmlns="" declaration in this element.
                // quick-xml returns Unbound for xmlns="", but Flash treats it as bound
                // to the empty namespace. Look for a default namespace declaration
                // (prefix is empty string) in the namespaces we've collected.
                if let Some(local_ns) = namespaces.iter().find(|ns| ns.prefix == Some(istr!(""))) {
                    Some(E4XNamespace {
                        prefix: None,
                        uri: local_ns.uri,
                    })
                } else if let Some(uri) = activation.default_xml_namespace() {
                    // Use the default XML namespace set by `default xml namespace = ...`
                    Some(E4XNamespace { prefix: None, uri })
                } else {
                    None
                }
            }
        };

        let result = E4XNode(Gc::new(
            activation.gc(),
            E4XNodeData {
                parent: Lock::new(None),
                namespace: Lock::new(namespace),
                local_name: Lock::new(Some(name)),
                kind: RefLock::new(E4XNodeKind::Element {
                    attributes: attribute_nodes,
                    children: Vec::new(),
                    namespaces,
                }),
                notification: Lock::new(None),
            },
        ));

        let mut result_kind = result.kind_mut(activation.gc());
        if let E4XNodeKind::Element { attributes, .. } = &mut *result_kind {
            for attribute in attributes {
                attribute.set_parent(Some(result), activation.gc());
            }
        }

        Ok(result)
    }

    pub fn set_namespace(&self, namespace: Option<E4XNamespace<'gc>>, mc: &Mutation<'gc>) {
        unlock!(Gc::write(mc, self.0), E4XNodeData, namespace).set(namespace);
    }

    pub fn namespace(self) -> Option<E4XNamespace<'gc>> {
        self.0.namespace.get()
    }

    pub fn set_local_name(&self, name: AvmString<'gc>, mc: &Mutation<'gc>) {
        unlock!(Gc::write(mc, self.0), E4XNodeData, local_name).set(Some(name));
    }

    pub fn local_name(self) -> Option<AvmString<'gc>> {
        self.0.local_name.get()
    }

    pub fn set_parent(&self, parent: Option<E4XNode<'gc>>, mc: &Mutation<'gc>) {
        unlock!(Gc::write(mc, self.0), E4XNodeData, parent).set(parent);
    }

    pub fn parent(self) -> Option<E4XNode<'gc>> {
        self.0.parent.get()
    }

    pub fn set_notification(&self, notification: Option<FunctionObject<'gc>>, mc: &Mutation<'gc>) {
        unlock!(Gc::write(mc, self.0), E4XNodeData, notification).set(notification);
    }

    pub fn notification(self) -> Option<FunctionObject<'gc>> {
        self.0.notification.get()
    }

    /// Whether a change notification on this node would reach a notification
    /// function on it or one of its ancestors (avmplus `XMLObject::notifyNeeded`).
    /// Used as a fast path to skip building notification arguments.
    pub fn notify_needed(self) -> bool {
        let mut node = Some(self);
        while let Some(current) = node {
            if current.notification().is_some() {
                return true;
            }
            node = current.parent();
        }
        false
    }

    /// The string value carried by this node, if it is a value kind
    /// (text, CDATA, comment, processing instruction or attribute).
    pub fn node_value(self) -> Option<AvmString<'gc>> {
        match &*self.kind() {
            E4XNodeKind::Text(s)
            | E4XNodeKind::CData(s)
            | E4XNodeKind::Comment(s)
            | E4XNodeKind::ProcessingInstruction(s)
            | E4XNodeKind::Attribute(s) => Some(*s),
            E4XNodeKind::Element { .. } => None,
        }
    }

    // 13.3.5.4 [[GetNamespace]] ( [ InScopeNamespaces ] )
    pub fn get_namespace(
        self,
        context: &StringContext<'gc>,
        in_scope_ns: &[E4XNamespace<'gc>],
    ) -> E4XNamespace<'gc> {
        // 1. If q.uri is null, throw a TypeError exception
        // NOTE: As stated in the spec, this isn't really possible.
        match self.namespace() {
            None => E4XNamespace::default_namespace(context),
            Some(ns) => {
                // 2. If InScopeNamespaces was not specified, let InScopeNamespaces = { }
                // 3. Find a Namespace ns in InScopeNamespaces, such that ns.uri == q.uri. If more than one such
                //    Namespace ns exists, the implementation may choose one of the matching Namespaces arbitrarily.
                // NOTE: Flash just uses whatever namespace URI matches first. They don't do anything with the prefix.
                if let Some(ns) = in_scope_ns.iter().find(|scope_ns| scope_ns.uri == ns.uri) {
                    *ns
                } else {
                    // 4. If no such namespace ns exists
                    //      a. Let ns be a new namespace created as if by calling the constructor new Namespace(q.uri)
                    // NOTE: We could preserve the prefix here, but Flash doesn't bother.
                    E4XNamespace::new_uri(ns.uri)
                }
            }
        }
        // 5. Return ns
    }

    pub fn in_scope_namespaces(self) -> Vec<E4XNamespace<'gc>> {
        let mut result: Vec<E4XNamespace<'gc>> = Vec::new();

        let mut next_node = Some(self);
        while let Some(node) = next_node {
            if let E4XNodeKind::Element { namespaces, .. } = &*node.kind() {
                for new_ns in namespaces {
                    let found = result.iter().any(|ns| {
                        if new_ns.prefix.is_some() {
                            new_ns.prefix == ns.prefix
                        } else {
                            // XXX check ns.prefix == None?
                            new_ns.uri == ns.uri
                        }
                    });
                    if !found {
                        result.push(*new_ns);
                    }
                }
            }
            next_node = node.parent();
        }

        result
    }

    // ECMA-357 9.1.1.13 [[AddInScopeNamespace]] (N)
    pub fn add_in_scope_namespace(self, gc: &Mutation<'gc>, namespace: E4XNamespace<'gc>) {
        // 1. If x.[[Class]] ∈ {"text", "comment", "processing-instruction", “attribute”}, return
        if !self.is_element() {
            return;
        }

        // 2. If N.prefix != undefined
        let Some(prefix) = namespace.prefix else {
            // 3. Return
            return;
        };

        // 2.a. If N.prefix == "" and x.[[Name]].uri == "", return
        if prefix.is_empty() && self.namespace().is_none_or(|ns| ns.uri.is_empty()) {
            return;
        }

        {
            let E4XNodeKind::Element { namespaces, .. } = &mut *self.kind_mut(gc) else {
                unreachable!("must be an element");
            };

            // 2.b. Let match be null
            // 2.c. For each ns in x.[[InScopeNamespaces]]
            // 2.c.i. If N.prefix == ns.prefix, let match = ns
            let found_index = namespaces.iter().position(|ns| Some(prefix) == ns.prefix);

            // 2.d. If match is not null and match.uri is not equal to N.uri
            if let Some(found_index) = found_index
                && namespaces[found_index].uri != namespace.uri
            {
                // 2.d.i. Remove match from x.[[InScopeNamespaces]]
                namespaces.remove(found_index);
            }

            // 2.e. Let x.[[InScopeNamespaces]] = x.[[InScopeNamespaces]] ∪ { N }
            namespaces.push(namespace);
        }

        // 2.f. If x.[[Name]].[[Prefix]] == N.prefix
        match self.namespace() {
            Some(self_ns) if self_ns.prefix == Some(prefix) => {
                // 2.f.i. Let x.[[Name]].prefix = undefined
                self.set_namespace(Some(E4XNamespace::new_uri(self_ns.uri)), gc);
            }
            _ => {}
        }

        // 2.g. For each attr in x.[[Attributes]]
        if let E4XNodeKind::Element { attributes, .. } = &mut *self.kind_mut(gc) {
            for attr in attributes.iter_mut() {
                // 2.g.i. If attr.[[Name]].[[Prefix]] == N.prefix, let attr.[[Name]].prefix = undefined
                match attr.namespace() {
                    Some(attr_ns) if attr_ns.prefix == Some(prefix) => {
                        attr.set_namespace(Some(E4XNamespace::new_uri(attr_ns.uri)), gc);
                    }
                    _ => {}
                }
            }
        }
    }

    // FIXME - avmplus constructs an actual QName here, and does the normal
    // Multiname matching logic. We should do the same.
    pub fn matches_name(self, name: &Multiname<'gc>) -> bool {
        if self.is_attribute() != name.is_attribute() {
            return false;
        }

        // A non-qname Any name matches all nodes, including Text etc.
        // See https://github.com/adobe/avmplus/blob/858d034a3bd3a54d9b70909386435cf4aec81d21/core/Multiname.cpp#L59
        if name.is_any_name() && !name.is_qname() {
            return true;
        }

        if !name.is_any_name() && self.local_name() != name.local_name() {
            return false;
        }

        if self.local_name().is_none() {
            return false;
        }

        if name.is_any_namespace() {
            return true;
        }

        let self_ns = self.namespace().map(|ns| ns.uri);
        // FIXME: For cases where we don't have *any* explicit namespace
        // we just give up and assume we should match the default public namespace.
        if !name.namespace_set().iter().any(|ns| ns.is_public()) {
            return self_ns.is_none_or(|n| n.is_empty());
        }

        name.namespace_set().iter().any(|ns| {
            let uri = ns.as_uri_opt().expect("NS set cannot contain Any");

            if let Some(self_ns) = self_ns {
                uri == self_ns
            } else {
                uri.is_empty()
            }
        })
    }

    pub fn descendants(self, name: &Multiname<'gc>, out: &mut Vec<E4XOrXml<'gc>>) {
        if let E4XNodeKind::Element {
            children,
            attributes,
            ..
        } = &*self.kind()
        {
            if name.is_attribute() {
                for attribute in attributes {
                    if attribute.matches_name(name) {
                        out.push(E4XOrXml::E4X(*attribute));
                    }
                }
            }
            for child in children {
                if child.matches_name(name) {
                    out.push(E4XOrXml::E4X(*child));
                }
                child.descendants(name, out)
            }
        }
    }

    pub fn has_complex_content(self) -> bool {
        match &*self.kind() {
            E4XNodeKind::Element { children, .. } => {
                children.iter().any(|child| child.is_element())
            }
            E4XNodeKind::Text(_) | E4XNodeKind::CData(_) => false,
            E4XNodeKind::Attribute(_) => false,
            E4XNodeKind::Comment(_) => false,
            E4XNodeKind::ProcessingInstruction(_) => false,
        }
    }

    pub fn has_simple_content(self) -> bool {
        match &*self.kind() {
            E4XNodeKind::Element { children, .. } => {
                children.iter().all(|child| !child.is_element())
            }
            E4XNodeKind::Text(_) | E4XNodeKind::CData(_) => true,
            E4XNodeKind::Attribute(_) => true,
            E4XNodeKind::Comment(_) => false,
            E4XNodeKind::ProcessingInstruction(_) => false,
        }
    }

    pub fn xml_to_string(self, activation: &mut Activation<'_, 'gc>) -> AvmString<'gc> {
        match &*self.kind() {
            E4XNodeKind::Text(text) | E4XNodeKind::CData(text) => *text,
            E4XNodeKind::Attribute(text) => *text,
            E4XNodeKind::Element { children, .. } => {
                if self.has_simple_content() {
                    return simple_content_to_string(
                        children.iter().map(|node| E4XOrXml::E4X(*node)),
                        activation,
                    );
                }

                to_xml_string(E4XOrXml::E4X(self), activation)
            }
            E4XNodeKind::Comment(_) | E4XNodeKind::ProcessingInstruction(_) => {
                to_xml_string(E4XOrXml::E4X(self), activation)
            }
        }
    }

    pub fn xml_to_xml_string(self, activation: &mut Activation<'_, 'gc>) -> AvmString<'gc> {
        to_xml_string(E4XOrXml::E4X(self), activation)
    }

    pub fn kind(&self) -> Ref<'_, E4XNodeKind<'gc>> {
        self.0.kind.borrow()
    }

    pub fn kind_mut(&self, mc: &Mutation<'gc>) -> RefMut<'_, E4XNodeKind<'gc>> {
        unlock!(Gc::write(mc, self.0), E4XNodeData, kind).borrow_mut()
    }

    pub fn ptr_eq(first: E4XNode<'gc>, second: E4XNode<'gc>) -> bool {
        Gc::ptr_eq(first.0, second.0)
    }
}

pub fn simple_content_to_string<'gc>(
    children: impl Iterator<Item = E4XOrXml<'gc>>,
    activation: &mut Activation<'_, 'gc>,
) -> AvmString<'gc> {
    let mut out = istr!("");
    for child in children {
        if matches!(
            &*child.node().kind(),
            E4XNodeKind::Comment(_) | E4XNodeKind::ProcessingInstruction { .. }
        ) {
            continue;
        }
        let child_str = child.node().xml_to_string(activation);
        out = AvmString::concat(activation.gc(), out, child_str);
    }
    out
}

// Implementation of `EscapeAttributeValue` from ECMA-357 (10.2.1.2)
pub fn escape_attribute_value(s: AvmString) -> WString {
    let mut r = WString::with_capacity(s.len(), s.is_wide());
    for c in &s {
        let escape: &[u8] = match u8::try_from(c) {
            Ok(b'"') => b"&quot;",
            Ok(b'<') => b"&lt;",
            Ok(b'&') => b"&amp;",
            Ok(b'\x0A') => b"&#xA;",
            Ok(b'\x0D') => b"&#xD;",
            Ok(b'\x09') => b"&#x9;",
            Ok(b'\0') => b"&#x0;",
            _ => {
                r.push(c);
                continue;
            }
        };

        r.push_str(WStr::from_units(escape));
    }
    r
}

// Implementation of `EscapeElementValue` from ECMA-357 (10.2.1.1)
pub fn escape_element_value(s: AvmString) -> WString {
    let mut r = WString::with_capacity(s.len(), s.is_wide());
    for c in &s {
        let escape: &[u8] = match u8::try_from(c) {
            Ok(b'<') => b"&lt;",
            Ok(b'>') => b"&gt;",
            Ok(b'&') => b"&amp;",
            Ok(b'\0') => b"&#x0;",
            _ => {
                r.push(c);
                continue;
            }
        };

        r.push_str(WStr::from_units(escape));
    }
    r
}

fn to_xml_string_inner<'gc>(
    xml: E4XOrXml<'gc>,
    buf: &mut WString,
    ancestor_namespaces: &[E4XNamespace<'gc>],
    pretty: Option<(u32, u32)>,
) {
    let node = xml.node();
    let node_kind = node.kind();

    if let Some((indent_level, _)) = pretty {
        for _ in 0..indent_level {
            buf.push_char(' ');
        }
    }

    let (children, attributes) = match &*node_kind {
        E4XNodeKind::Text(text) => {
            // FIXME: Spec says to trim XMLWhitespace characters here
            buf.push_str(&escape_element_value(*text));
            return;
        }
        E4XNodeKind::ProcessingInstruction(value) => {
            buf.push_utf8("<?");
            buf.push_str(&node.local_name().unwrap());
            buf.push_char(' ');
            buf.push_str(value);
            buf.push_utf8("?>");
            return;
        }
        E4XNodeKind::Comment(data) => {
            buf.push_utf8("<!--");
            buf.push_str(data);
            buf.push_utf8("-->");
            return;
        }
        E4XNodeKind::Attribute(data) => {
            buf.push_str(&escape_attribute_value(*data));
            return;
        }
        E4XNodeKind::CData(data) => {
            buf.push_utf8("<![CDATA[");
            buf.push_str(data);
            buf.push_utf8("]]>");
            return;
        }
        E4XNodeKind::Element {
            children,
            attributes,
            ..
        } => (children, attributes),
    };

    // 9. Let namespaceDeclarations = { }
    let mut namespace_declarations = Vec::new();

    // 10. For each ns in x.[[InScopeNamespaces]]
    for ns in node.in_scope_namespaces() {
        // 10.a If there is no ans ∈ AncestorNamespaces, such that ans.uri == ns.uri
        //      and ans.prefix == ns.prefix
        if !ancestor_namespaces.contains(&ns) {
            // 10.a.i. Let ns1 be a copy of ns
            // 10.a.ii. Let namespaceDeclarations = namespaceDeclarations ∪ { ns1 }
            namespace_declarations.push(ns)
        }
    }

    // 11. For each name in the set of names consisting of x.[[Name]] and
    //     the name of each attribute in x.[[Attributes]]

    // TODO: Generate fake namespace prefixes when required.
    let get_namespace = |namespace_declarations: &[E4XNamespace<'gc>], ns: &E4XNamespace<'gc>| {
        ancestor_namespaces
            .iter()
            .chain(namespace_declarations.iter())
            .find(|ancestor_ns| ancestor_ns.uri == ns.uri)
            .copied()
    };

    if let Some(ns) = node.namespace()
        && get_namespace(&namespace_declarations, &ns).is_none()
    {
        namespace_declarations.push(ns);
    }

    for attribute in attributes {
        if let Some(ns) = attribute.namespace()
            && get_namespace(&namespace_declarations, &ns).is_none()
        {
            namespace_declarations.push(ns);
        }
    }

    let get_prefix = |node: &E4XNode<'gc>| {
        node.namespace().and_then(|ns| {
            get_namespace(&namespace_declarations, &ns)
                .and_then(|ns| ns.prefix)
                .filter(|p| !p.is_empty())
        })
    };

    buf.push_char('<');
    if let Some(prefix) = get_prefix(&node) {
        buf.push_str(&prefix);
        buf.push_char(':');
    }
    buf.push_str(&node.local_name().unwrap());

    for attribute in attributes {
        if let E4XNodeKind::Attribute(value) = &*attribute.kind() {
            buf.push_char(' ');
            if let Some(prefix) = get_prefix(attribute) {
                buf.push_str(&prefix);
                buf.push_char(':');
            }
            buf.push_str(&attribute.local_name().unwrap());
            buf.push_char('=');
            buf.push_char('"');
            buf.push_str(&escape_attribute_value(*value));
            buf.push_char('"');
        }
    }

    for ns in &namespace_declarations {
        buf.push_utf8(" xmlns");
        if let Some(prefix) = ns.prefix.filter(|p| !p.is_empty()) {
            buf.push_char(':');
            buf.push_str(&prefix);
        }
        buf.push_char('=');
        buf.push_char('"');
        buf.push_str(&escape_attribute_value(ns.uri));
        buf.push_char('"');
    }

    if children.is_empty() {
        buf.push_utf8("/>");
        return;
    }

    buf.push_char('>');

    let indent_children = children.len() > 1 || children.len() == 1 && !children[0].is_text();
    let child_pretty = if let Some((indent_level, pretty_indent)) = pretty {
        if indent_children {
            Some((indent_level + pretty_indent, pretty_indent))
        } else {
            None
        }
    } else {
        None
    };

    let mut all_namespaces = ancestor_namespaces.to_vec();
    all_namespaces.extend_from_slice(&namespace_declarations);

    for child in children {
        if pretty.is_some() && indent_children {
            buf.push_char('\n');
        }
        to_xml_string_inner(E4XOrXml::E4X(*child), buf, &all_namespaces, child_pretty);
    }

    if let Some((indent_level, _)) = pretty
        && indent_children
    {
        buf.push_char('\n');
        for _ in 0..indent_level {
            buf.push_char(' ');
        }
    }

    buf.push_utf8("</");
    if let Some(prefix) = get_prefix(&node) {
        buf.push_str(&prefix);
        buf.push_char(':');
    }
    buf.push_str(&node.local_name().unwrap());
    buf.push_char('>');
}

// Implementation of `ToXMLString` from ECMA-357 (10.2.1)
pub fn to_xml_string<'gc>(
    xml: E4XOrXml<'gc>,
    activation: &mut Activation<'_, 'gc>,
) -> AvmString<'gc> {
    let pretty_printing = activation.avm2().xml_settings.pretty_printing;

    let pretty = if pretty_printing {
        let pretty_indent = activation.avm2().xml_settings.pretty_indent;

        // NOTE: Negative values are invalid and are ignored.
        if pretty_indent < 0 {
            None
        } else {
            Some((0, pretty_indent as u32))
        }
    } else {
        None
    };

    let mut buf = WString::new();
    let ancestor_namespaces = Vec::new();
    to_xml_string_inner(xml, &mut buf, &ancestor_namespaces, pretty);
    AvmString::new(activation.gc(), buf)
}

// 10.6.1. ToXMLName Applied to the String Type
pub fn string_to_multiname<'gc>(
    activation: &mut Activation<'_, 'gc>,
    name: AvmString<'gc>,
) -> Multiname<'gc> {
    if let Some(name) = name.strip_prefix(b'@') {
        if name == b"*" {
            return Multiname::any_attribute();
        }

        let name = AvmString::new(activation.gc(), name);
        Multiname::attribute(activation.avm2().namespaces.public_all(), name)
    } else if &*name == b"*" {
        Multiname::any()
    } else {
        Multiname::new(activation.avm2().namespaces.public_all(), name)
    }
}

// 10.6 ToXMLName
// note: the coercion rules in FP are slightly more complex.
// in FP there are 2 layers:
// - ToXMLName()
// - CoerceE4XMultiname()
// for example, the first layer doesn't propagate IS_QNAME on QNames, but latter does
// TODO: figure out if this matters for us, maybe there are some edge cases
pub fn name_to_multiname<'gc>(
    activation: &mut Activation<'_, 'gc>,
    name: Value<'gc>,
    force_attribute: bool,
) -> Result<Multiname<'gc>, Error<'gc>> {
    if matches!(name, Value::Undefined | Value::Null) {
        return Err(make_error_1010(activation, None));
    }

    if let Value::Object(o) = name
        && let Some(qname) = o.as_qname_object()
    {
        let mut name = qname.name().clone();
        if force_attribute {
            name.set_is_attribute(true);
        }
        return Ok(name);
    }

    let name = name.coerce_to_string(activation)?;
    let mut multiname = string_to_multiname(activation, name);
    if force_attribute {
        multiname.set_is_attribute(true);
    };
    Ok(multiname)
}

// Based on https://github.com/adobe/avmplus/blob/858d034a3bd3a54d9b70909386435cf4aec81d21/core/XMLObject.cpp#L1543
// This is needed to reproduce some weird behavior in SWFv9.
pub fn maybe_escape_child<'gc>(
    activation: &mut Activation<'_, 'gc>,
    child: Value<'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    // NOTE: This depends on root SWF version, not caller movie version.
    if activation.context.root_swf.version() <= 9 {
        if child
            .as_object()
            .is_some_and(|x| x.as_xml_object().is_some() || x.as_xml_list_object().is_some())
        {
            return Ok(child);
        } else {
            let string = child.coerce_to_string(activation)?;
            let xml = activation
                .avm2()
                .classes()
                .xml
                .construct(activation, &[string.into()])?;
            return Ok(xml);
        }
    }

    if activation.caller_movie_or_root().version() >= 21
        && let Some(xml) = child.as_object().and_then(|x| x.as_xml_object())
    {
        let node = xml.node();
        let parent = node.parent();

        let index = node.child_index();

        if let Some(parent) = parent
            && let Some(index) = index
        {
            parent.delete_by_index(index, activation);
        }
    }

    Ok(child)
}

pub struct XmlSettings {
    pub ignore_comments: bool,
    pub ignore_processing_instructions: bool,
    pub ignore_whitespace: bool,
    pub pretty_printing: bool,
    pub pretty_indent: i32,
}

impl XmlSettings {
    pub fn new_default() -> Self {
        XmlSettings {
            ignore_comments: true,
            ignore_processing_instructions: true,
            ignore_whitespace: true,
            pretty_printing: true,
            pretty_indent: 2,
        }
    }
}
