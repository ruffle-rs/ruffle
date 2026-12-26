//! Object representation for VertexBuffer3D objects

use crate::avm2::activation::Activation;
use crate::avm2::object::script_object::ScriptObjectData;
use crate::avm2::object::{Object, TObject};
use gc_arena::{Collect, Gc, GcWeak};
use ruffle_common::utils::HasPrefixField;
use ruffle_render::backend::VertexBuffer;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::Context3DObject;

#[derive(Clone, Collect, Copy)]
#[collect(no_drop)]
pub struct VertexBuffer3DObject<'gc>(pub Gc<'gc, VertexBuffer3DObjectData<'gc>>);

#[derive(Clone, Collect, Copy, Debug)]
#[collect(no_drop)]
pub struct VertexBuffer3DObjectWeak<'gc>(pub GcWeak<'gc, VertexBuffer3DObjectData<'gc>>);

impl<'gc> VertexBuffer3DObject<'gc> {
    pub fn from_handle(
        activation: &mut Activation<'_, 'gc>,
        context3d: Context3DObject<'gc>,
        handle: Rc<dyn VertexBuffer>,
        data32_per_vertex: u8,
    ) -> Object<'gc> {
        let class = activation.avm2().classes().vertexbuffer3d;

        VertexBuffer3DObject(Gc::new(
            activation.gc(),
            VertexBuffer3DObjectData {
                base: ScriptObjectData::new(class),
                context3d,
                handle: RefCell::new(handle),
                data32_per_vertex,
                disposed: Cell::new(false),
            },
        ))
        .into()
    }

    pub fn handle(self) -> Rc<dyn VertexBuffer> {
        self.0.handle.borrow().clone()
    }

    pub fn context3d(self) -> Context3DObject<'gc> {
        self.0.context3d
    }

    pub fn data32_per_vertex(self) -> u8 {
        self.0.data32_per_vertex
    }

    pub fn is_disposed(self) -> bool {
        self.0.disposed.get() || self.context3d().is_disposed()
    }

    pub fn dispose(self) {
        if self.is_disposed() {
            return;
        }
        let handle = self.handle();
        self.context3d().dispose_vertex_buffer(handle);
        let disposed_handle = self
            .context3d()
            .with_context_3d(|ctx| ctx.disposed_vertex_buffer_handle());
        *self.0.handle.borrow_mut() = disposed_handle;
        self.0.disposed.set(true);
    }
}

#[derive(Collect, HasPrefixField)]
#[collect(no_drop)]
#[repr(C, align(8))]
pub struct VertexBuffer3DObjectData<'gc> {
    /// Base script object
    base: ScriptObjectData<'gc>,

    context3d: Context3DObject<'gc>,

    #[collect(require_static)]
    handle: RefCell<Rc<dyn VertexBuffer>>,

    /// The 'data32PerVertex' value that this object was created with.
    /// This is the number of 32-bit values associated with each vertex,
    /// and is at most 64
    data32_per_vertex: u8,

    disposed: Cell<bool>,
}

impl<'gc> TObject<'gc> for VertexBuffer3DObject<'gc> {
    fn gc_base(&self) -> Gc<'gc, ScriptObjectData<'gc>> {
        HasPrefixField::as_prefix_gc(self.0)
    }
}

impl std::fmt::Debug for VertexBuffer3DObject<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "VertexBuffer3D")
    }
}
