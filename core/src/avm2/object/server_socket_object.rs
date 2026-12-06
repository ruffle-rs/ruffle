//! Object representation for ServerSocket

use crate::avm2::Error;
use crate::avm2::activation::Activation;
use crate::avm2::object::script_object::ScriptObjectData;
use crate::avm2::object::{ClassObject, Object, TObject};
use crate::socket::ServerHandle;
use gc_arena::{Collect, Gc, GcWeak};
use ruffle_common::utils::HasPrefixField;
use std::cell::Cell;
use std::fmt;
use std::fmt::Debug;

pub fn server_socket_allocator<'gc>(
    class: ClassObject<'gc>,
    activation: &mut Activation<'_, 'gc>,
) -> Result<Object<'gc>, Error<'gc>> {
    let base = ScriptObjectData::new(class);
    let this: Object<'gc> = ServerSocketObject(Gc::new(
        activation.gc(),
        ServerSocketObjectData {
            base,
            handle: Cell::new(None),
        },
    ))
    .into();

    Ok(this)
}

#[derive(Clone, Collect, Copy)]
#[collect(no_drop)]
pub struct ServerSocketObject<'gc>(pub Gc<'gc, ServerSocketObjectData<'gc>>);

#[derive(Collect, Clone, Copy, Debug)]
#[collect(no_drop)]
pub struct ServerSocketObjectWeak<'gc>(pub GcWeak<'gc, ServerSocketObjectData<'gc>>);

#[derive(Collect, HasPrefixField)]
#[collect(no_drop)]
#[repr(C, align(8))]
pub struct ServerSocketObjectData<'gc> {
    base: ScriptObjectData<'gc>,

    handle: Cell<Option<ServerHandle>>,
}

impl<'gc> TObject<'gc> for ServerSocketObject<'gc> {
    fn gc_base(&self) -> Gc<'gc, ScriptObjectData<'gc>> {
        HasPrefixField::as_prefix_gc(self.0)
    }
}

impl ServerSocketObject<'_> {
    pub fn handle(self) -> Option<ServerHandle> {
        self.0.handle.get()
    }

    pub fn set_handle(self, handle: Option<ServerHandle>) -> Option<ServerHandle> {
        self.0.handle.replace(handle)
    }
}

impl Debug for ServerSocketObject<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ServerSocketObject")
    }
}
