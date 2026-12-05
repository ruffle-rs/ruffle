//! Object representation for DatagramSocket

use crate::avm2::Error;
use crate::avm2::activation::Activation;
use crate::avm2::object::script_object::ScriptObjectData;
use crate::avm2::object::{ClassObject, Object, TObject};
use crate::socket::DatagramHandle;
use gc_arena::{Collect, Gc, GcWeak};
use ruffle_common::utils::HasPrefixField;
use std::cell::Cell;
use std::fmt;
use std::fmt::Debug;

pub fn datagram_socket_allocator<'gc>(
    class: ClassObject<'gc>,
    activation: &mut Activation<'_, 'gc>,
) -> Result<Object<'gc>, Error<'gc>> {
    let base = ScriptObjectData::new(class);
    let this: Object<'gc> = DatagramSocketObject(Gc::new(
        activation.gc(),
        DatagramSocketObjectData {
            base,
            handle: Cell::new(None),
        },
    ))
    .into();

    Ok(this)
}

#[derive(Clone, Collect, Copy)]
#[collect(no_drop)]
pub struct DatagramSocketObject<'gc>(pub Gc<'gc, DatagramSocketObjectData<'gc>>);

#[derive(Collect, Clone, Copy, Debug)]
#[collect(no_drop)]
pub struct DatagramSocketObjectWeak<'gc>(pub GcWeak<'gc, DatagramSocketObjectData<'gc>>);

#[derive(Collect, HasPrefixField)]
#[collect(no_drop)]
#[repr(C, align(8))]
pub struct DatagramSocketObjectData<'gc> {
    base: ScriptObjectData<'gc>,

    handle: Cell<Option<DatagramHandle>>,
}

impl<'gc> TObject<'gc> for DatagramSocketObject<'gc> {
    fn gc_base(&self) -> Gc<'gc, ScriptObjectData<'gc>> {
        HasPrefixField::as_prefix_gc(self.0)
    }
}

impl DatagramSocketObject<'_> {
    pub fn handle(self) -> Option<DatagramHandle> {
        self.0.handle.get()
    }

    pub fn set_handle(self, handle: Option<DatagramHandle>) -> Option<DatagramHandle> {
        self.0.handle.replace(handle)
    }
}

impl Debug for DatagramSocketObject<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DatagramSocketObject")
    }
}
