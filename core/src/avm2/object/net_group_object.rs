//! Object representation for NetGroup

use crate::avm2::Error;
use crate::avm2::activation::Activation;
use crate::avm2::object::script_object::ScriptObjectData;
use crate::avm2::object::{ClassObject, Object, TObject};
use crate::net_connection::NetConnectionHandle;
use gc_arena::{Collect, Gc, GcWeak};
use ruffle_common::utils::HasPrefixField;
use ruffle_rtmfp::GroupId;
use std::cell::Cell;
use std::fmt;
use std::fmt::Debug;

pub fn net_group_allocator<'gc>(
    class: ClassObject<'gc>,
    activation: &mut Activation<'_, 'gc>,
) -> Result<Object<'gc>, Error<'gc>> {
    let base = ScriptObjectData::new(class);
    let this: Object<'gc> = NetGroupObject(Gc::new(
        activation.gc(),
        NetGroupObjectData {
            base,
            group: Cell::new(None),
        },
    ))
    .into();

    Ok(this)
}

#[derive(Clone, Collect, Copy)]
#[collect(no_drop)]
pub struct NetGroupObject<'gc>(pub Gc<'gc, NetGroupObjectData<'gc>>);

#[derive(Collect, Clone, Copy, Debug)]
#[collect(no_drop)]
pub struct NetGroupObjectWeak<'gc>(pub GcWeak<'gc, NetGroupObjectData<'gc>>);

#[derive(Collect, HasPrefixField)]
#[collect(no_drop)]
#[repr(C, align(8))]
pub struct NetGroupObjectData<'gc> {
    base: ScriptObjectData<'gc>,

    /// The connection the group was joined on, and the group's id.
    group: Cell<Option<(NetConnectionHandle, GroupId)>>,
}

impl<'gc> TObject<'gc> for NetGroupObject<'gc> {
    fn gc_base(&self) -> Gc<'gc, ScriptObjectData<'gc>> {
        HasPrefixField::as_prefix_gc(self.0)
    }
}

impl NetGroupObject<'_> {
    pub fn group(self) -> Option<(NetConnectionHandle, GroupId)> {
        self.0.group.get()
    }

    pub fn set_group(self, group: Option<(NetConnectionHandle, GroupId)>) {
        self.0.group.set(group)
    }
}

impl Debug for NetGroupObject<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "NetGroupObject")
    }
}
