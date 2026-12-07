//! LocalConnection-specific AMF0 reference state.

use std::collections::HashMap;

use crate::avm1::Value;
use flash_lso::types::Reference;

/// Reference slots that `LocalConnection` tracks separately from its ordinary
/// receive cache. XML values occupy wire slots without entering that cache,
/// and Date references reconstruct distinct instances from their timestamps.
#[derive(Default)]
pub(super) struct LocalConnectionReferenceState<'gc> {
    date_times: Vec<Option<f64>>,
    xml_references: HashMap<u16, (Value<'gc>, Option<Value<'gc>>)>,
}

impl<'gc> LocalConnectionReferenceState<'gc> {
    /// Keep the timestamp vector aligned with every `LocalConnection` wire slot.
    pub(super) fn add_wire_reference_slot(&mut self) {
        self.date_times.push(None);
    }

    pub(super) fn record_date(&mut self, index: u16, time: f64) {
        if let Some(slot) = self.date_times.get_mut(usize::from(index)) {
            *slot = Some(time);
        }
    }

    pub(super) fn record_xml(
        &mut self,
        index: u16,
        value: Value<'gc>,
        containing_value: Option<Value<'gc>>,
    ) {
        self.xml_references.insert(index, (value, containing_value));
    }

    pub(super) fn date_time(&self, reference: Reference) -> Option<f64> {
        self.date_times
            .get(usize::from(reference.index()))
            .copied()
            .flatten()
    }

    pub(super) fn xml_reference(
        &self,
        reference: Reference,
    ) -> Option<(Value<'gc>, Option<Value<'gc>>)> {
        self.xml_references.get(&reference.index()).copied()
    }

    #[cfg(test)]
    pub(super) fn has_xml_references(&self) -> bool {
        !self.xml_references.is_empty()
    }
}
