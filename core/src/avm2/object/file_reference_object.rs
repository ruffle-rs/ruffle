use crate::avm2::object::script_object::ScriptObjectData;
use crate::avm2::object::{ClassObject, Object, TObject};
use crate::avm2::{Activation, Error};
use crate::backend::ui::FileDialogSelection;
use crate::context::UpdateContext;
use gc_arena::{Collect, DynamicRoot, Gc, GcWeak, Rootable};
use ruffle_common::utils::HasPrefixField;
use std::cell::{Cell, Ref, RefCell};
use std::fmt;

pub fn file_reference_allocator<'gc>(
    class: ClassObject<'gc>,
    activation: &mut Activation<'_, 'gc>,
) -> Result<Object<'gc>, Error<'gc>> {
    let base = ScriptObjectData::new(class);

    Ok(FileReferenceObject(Gc::new(
        activation.gc(),
        FileReferenceObjectData {
            base,
            reference: RefCell::new(FileReference::None),
            loaded: Cell::new(false),
            load_generation: Cell::new(0),
            load_phase: Cell::new(FileReferenceLoadPhase::Unavailable),
        },
    ))
    .into())
}

#[derive(Clone, Collect, Copy)]
#[collect(no_drop)]
pub struct FileReferenceObject<'gc>(pub Gc<'gc, FileReferenceObjectData<'gc>>);

#[derive(Clone, Collect, Copy, Debug)]
#[collect(no_drop)]
pub struct FileReferenceObjectWeak<'gc>(pub GcWeak<'gc, FileReferenceObjectData<'gc>>);

#[derive(Clone)]
pub struct FileReferenceObjectHandle(DynamicRoot<Rootable![FileReferenceObjectData<'_>]>);

impl FileReferenceObjectHandle {
    pub fn stash<'gc>(context: &UpdateContext<'gc>, this: FileReferenceObject<'gc>) -> Self {
        Self(context.dynamic_root.stash(context.gc(), this.0))
    }

    pub fn fetch<'gc>(&self, context: &UpdateContext<'gc>) -> FileReferenceObject<'gc> {
        FileReferenceObject(context.dynamic_root.fetch(&self.0))
    }
}

impl<'gc> TObject<'gc> for FileReferenceObject<'gc> {
    fn gc_base(&self) -> Gc<'gc, ScriptObjectData<'gc>> {
        HasPrefixField::as_prefix_gc(self.0)
    }
}

impl FileReferenceObject<'_> {
    pub(crate) fn init_from_file_selection(self, selection: Box<dyn FileDialogSelection>) {
        self.set_file_selection(selection, FileReferenceLoadPhase::Ready);
    }

    pub(crate) fn init_from_save_destination(self, selection: Box<dyn FileDialogSelection>) {
        self.set_file_selection(selection, FileReferenceLoadPhase::Unavailable);
    }

    fn set_file_selection(
        self,
        selection: Box<dyn FileDialogSelection>,
        load_phase: FileReferenceLoadPhase,
    ) {
        self.set_load_phase(load_phase);
        self.set_loaded(false);
        self.0
            .reference
            .replace(FileReference::FileDialogSelection(selection));
    }

    pub fn file_reference(&self) -> Ref<'_, FileReference> {
        self.0.reference.borrow()
    }

    pub fn set_loaded(self, value: bool) {
        self.0.loaded.set(value)
    }

    pub(crate) fn begin_load(self) -> u64 {
        let generation = self.0.load_generation.get().wrapping_add(1);
        self.0.load_generation.set(generation);
        self.set_load_phase(FileReferenceLoadPhase::Pending);
        generation
    }

    pub(crate) fn load_phase(self) -> FileReferenceLoadPhase {
        self.0.load_phase.get()
    }

    pub(crate) fn is_pending_load(self, generation: u64) -> bool {
        self.load_phase() == FileReferenceLoadPhase::Pending
            && self.0.load_generation.get() == generation
    }

    pub(crate) fn set_load_phase(self, phase: FileReferenceLoadPhase) {
        self.0.load_phase.set(phase);
    }

    pub(crate) fn abort_load(self) {
        self.set_load_phase(FileReferenceLoadPhase::Unavailable);
        self.set_loaded(false);
    }

    pub fn loaded(self) -> bool {
        self.0.loaded.get()
    }
}

pub enum FileReference {
    None,
    FileDialogSelection(Box<dyn FileDialogSelection>),
}

#[derive(Clone, Collect, Copy, PartialEq, Eq)]
#[collect(no_drop)]
pub(crate) enum FileReferenceLoadPhase {
    /// A load requires a new browse selection.
    Unavailable,
    Ready,
    Pending,
    Dispatching,
    DispatchCanceled,
    CompletingCanceled,
}

#[derive(Collect, HasPrefixField)]
#[collect(no_drop)]
#[repr(C, align(8))]
pub struct FileReferenceObjectData<'gc> {
    /// Base script object
    base: ScriptObjectData<'gc>,

    reference: RefCell<FileReference>,

    loaded: Cell<bool>,
    load_generation: Cell<u64>,
    load_phase: Cell<FileReferenceLoadPhase>,
}

impl fmt::Debug for FileReferenceObject<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FileReferenceObject")
    }
}
