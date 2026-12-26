//! Object representation for Texture3D objects

use crate::avm2::activation::Activation;
use crate::avm2::object::script_object::ScriptObjectData;
use crate::avm2::object::{Object, TObject};
use gc_arena::{Collect, Gc, GcWeak};
use ruffle_common::utils::HasPrefixField;
use ruffle_render::backend::{Context3DTextureFormat, Texture};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::{ClassObject, Context3DObject};

#[derive(Clone, Collect, Copy)]
#[collect(no_drop)]
pub struct TextureObject<'gc>(pub Gc<'gc, TextureObjectData<'gc>>);

#[derive(Clone, Collect, Copy, Debug)]
#[collect(no_drop)]
pub struct TextureObjectWeak<'gc>(pub GcWeak<'gc, TextureObjectData<'gc>>);

impl<'gc> TextureObject<'gc> {
    pub fn from_handle(
        activation: &mut Activation<'_, 'gc>,
        context3d: Context3DObject<'gc>,
        handle: Rc<dyn Texture>,
        original_format: Context3DTextureFormat,
        is_cube: bool,
        class: ClassObject<'gc>,
    ) -> Object<'gc> {
        TextureObject(Gc::new(
            activation.gc(),
            TextureObjectData {
                base: ScriptObjectData::new(class),
                context3d,
                original_format,
                is_cube,
                handle: RefCell::new(handle),
                disposed: Cell::new(false),
            },
        ))
        .into()
    }

    pub fn original_format(self) -> Context3DTextureFormat {
        self.0.original_format
    }

    pub fn is_cube(self) -> bool {
        self.0.is_cube
    }

    pub fn handle(self) -> Rc<dyn Texture> {
        self.0.handle.borrow().clone()
    }

    pub fn context3d(self) -> Context3DObject<'gc> {
        self.0.context3d
    }

    pub fn is_disposed(self) -> bool {
        self.0.disposed.get() || self.context3d().is_disposed()
    }

    pub fn dispose(self) {
        if self.is_disposed() {
            return;
        }
        let handle = self.handle();
        self.context3d().dispose_texture(handle);
        let disposed_handle = self
            .context3d()
            .with_context_3d(|ctx| ctx.disposed_texture_handle());
        *self.0.handle.borrow_mut() = disposed_handle;
        self.0.disposed.set(true);
    }
}

#[derive(Collect, HasPrefixField)]
#[collect(no_drop)]
#[repr(C, align(8))]
pub struct TextureObjectData<'gc> {
    /// Base script object
    base: ScriptObjectData<'gc>,

    context3d: Context3DObject<'gc>,

    #[collect(require_static)]
    original_format: Context3DTextureFormat,

    is_cube: bool,

    #[collect(require_static)]
    handle: RefCell<Rc<dyn Texture>>,

    disposed: Cell<bool>,
}

impl<'gc> TObject<'gc> for TextureObject<'gc> {
    fn gc_base(&self) -> Gc<'gc, ScriptObjectData<'gc>> {
        HasPrefixField::as_prefix_gc(self.0)
    }
}

impl std::fmt::Debug for TextureObject<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Texture3D")
    }
}
