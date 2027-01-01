//! Array-structured objects

use crate::avm2::activation::Activation;
use crate::avm2::array::ArrayStorage;
use crate::avm2::error::Error;
use crate::avm2::index::ArrayIndex;
use crate::avm2::multiname::Multiname;
use crate::avm2::object::script_object::ScriptObjectData;
use crate::avm2::object::{ClassObject, Object, TObject};
use crate::avm2::value::Value;
use crate::context::UpdateContext;
use crate::string::AvmString;
use core::fmt;
use gc_arena::barrier::unlock;
use gc_arena::{Collect, Gc, GcWeak, Mutation, lock::RefLock};
use ruffle_common::utils::HasPrefixField;
use std::cell::{Ref, RefMut};
use std::num::NonZeroU32;

/// A class instance allocator that allocates array objects.
pub fn array_allocator<'gc>(
    class: ClassObject<'gc>,
    activation: &mut Activation<'_, 'gc>,
) -> Result<Object<'gc>, Error<'gc>> {
    let base = ScriptObjectData::new(class);

    Ok(ArrayObject(Gc::new(
        activation.gc(),
        ArrayObjectData {
            base,
            array: RefLock::new(ArrayStorage::new(0)),
        },
    ))
    .into())
}

/// An Object which stores numerical properties in an array.
#[derive(Collect, Clone, Copy)]
#[collect(no_drop)]
pub struct ArrayObject<'gc>(pub Gc<'gc, ArrayObjectData<'gc>>);

#[derive(Collect, Clone, Copy, Debug)]
#[collect(no_drop)]
pub struct ArrayObjectWeak<'gc>(pub GcWeak<'gc, ArrayObjectData<'gc>>);

impl fmt::Debug for ArrayObject<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ArrayObject")
            .field("ptr", &Gc::as_ptr(self.0))
            .finish()
    }
}

#[derive(Collect, Clone, HasPrefixField)]
#[collect(no_drop)]
#[repr(C, align(8))]
pub struct ArrayObjectData<'gc> {
    /// Base script object
    base: ScriptObjectData<'gc>,

    /// Array-structured properties
    array: RefLock<ArrayStorage<'gc>>,
}

impl<'gc> ArrayObject<'gc> {
    /// Construct an empty array.
    pub fn empty(context: &mut UpdateContext<'gc>) -> ArrayObject<'gc> {
        Self::from_storage(context, ArrayStorage::new(0))
    }

    /// Build an array object from a slice.
    pub fn from_slice(context: &mut UpdateContext<'gc>, values: &[Value<'gc>]) -> ArrayObject<'gc> {
        let storage = ArrayStorage::from_iter(values.iter().copied());

        Self::from_storage(context, storage)
    }

    /// Build an array object from an iterable.
    pub fn from_iter<I, V>(context: &mut UpdateContext<'gc>, values: I) -> ArrayObject<'gc>
    where
        I: IntoIterator<Item = V>,
        V: Into<Value<'gc>>,
    {
        let storage = ArrayStorage::from_iter(values);

        Self::from_storage(context, storage)
    }

    /// Build an array object from dense storage.
    ///
    /// This will produce an instance of the system `Array` class.
    pub fn from_storage(
        context: &mut UpdateContext<'gc>,
        array: ArrayStorage<'gc>,
    ) -> ArrayObject<'gc> {
        let class = context.avm2.classes().array;
        let base = ScriptObjectData::new(class);

        ArrayObject(Gc::new(
            context.gc(),
            ArrayObjectData {
                base,
                array: RefLock::new(array),
            },
        ))
    }

    pub fn for_prototype(
        context: &mut UpdateContext<'gc>,
        array_class: ClassObject<'gc>,
    ) -> Object<'gc> {
        let object_class = context.avm2.classes().object;
        let base = ScriptObjectData::custom_new(
            array_class.inner_class_definition(),
            Some(object_class.prototype()),
            array_class.instance_vtable(),
        );

        ArrayObject(Gc::new(
            context.gc(),
            ArrayObjectData {
                base,
                array: RefLock::new(ArrayStorage::new(0)),
            },
        ))
        .into()
    }

    pub fn set_element(self, mc: &Mutation<'gc>, index: ArrayIndex, value: Value<'gc>) {
        let index = index.as_usize();

        unlock!(Gc::write(mc, self.0), ArrayObjectData, array)
            .borrow_mut()
            .set(index, value);
    }

    pub fn storage(self) -> Ref<'gc, ArrayStorage<'gc>> {
        Gc::as_ref(self.0).array.borrow()
    }

    pub fn storage_mut(self, mc: &Mutation<'gc>) -> RefMut<'gc, ArrayStorage<'gc>> {
        unlock!(Gc::write(mc, self.0), ArrayObjectData, array).borrow_mut()
    }
}

impl<'gc> TObject<'gc> for ArrayObject<'gc> {
    fn gc_base(&self) -> Gc<'gc, ScriptObjectData<'gc>> {
        HasPrefixField::as_prefix_gc(self.0)
    }

    fn get_property_local(
        self,
        name: &Multiname<'gc>,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<Value<'gc>, Error<'gc>> {
        if name.valid_dynamic_name()
            && let Some(name) = name.local_name()
            && let Some(index) = ArrayIndex::from_wstr(&name)
            && let Some(result) = self.get_index_property(index)
        {
            return Ok(result);
        }

        self.base().get_property_local(name, activation)
    }

    fn get_index_property(self, index: ArrayIndex) -> Option<Value<'gc>> {
        let index = index.as_usize();
        self.0.array.borrow().get(index)
    }

    fn set_index_property(
        self,
        activation: &mut Activation<'_, 'gc>,
        index: ArrayIndex,
        value: Value<'gc>,
    ) -> Option<Result<(), Error<'gc>>> {
        self.set_element(activation.gc(), index, value);

        Some(Ok(()))
    }

    fn set_property_local(
        self,
        name: &Multiname<'gc>,
        value: Value<'gc>,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<(), Error<'gc>> {
        let mc = activation.gc();

        if name.valid_dynamic_name()
            && let Some(name) = name.local_name()
            && let Some(index) = ArrayIndex::from_wstr(&name)
        {
            self.set_element(mc, index, value);

            return Ok(());
        }

        self.base().set_property_local(name, value, activation)
    }

    fn delete_property_local(
        self,
        activation: &mut Activation<'_, 'gc>,
        name: &Multiname<'gc>,
    ) -> Result<bool, Error<'gc>> {
        let mc = activation.gc();

        if name.valid_dynamic_name()
            && let Some(name) = name.local_name()
            && let Some(index) = ArrayIndex::from_wstr(&name)
        {
            let index = index.as_usize();

            unlock!(Gc::write(mc, self.0), ArrayObjectData, array)
                .borrow_mut()
                .delete(index);

            return Ok(true);
        }

        Ok(self.base().delete_property_local(mc, name))
    }

    fn has_own_property(self, name: &Multiname<'gc>) -> bool {
        if name.valid_dynamic_name()
            && let Some(name) = name.local_name()
            && let Some(index) = ArrayIndex::from_wstr(&name)
        {
            let index = index.as_usize();

            return self.0.array.borrow().get(index).is_some();
        }

        self.base().has_own_property(name)
    }

    fn get_next_enumerant(
        self,
        last_index: Option<NonZeroU32>,
        _activation: &mut Activation<'_, 'gc>,
    ) -> Result<Option<NonZeroU32>, Error<'gc>> {
        let last_index = last_index.map_or(0, NonZeroU32::get);
        let array = self.0.array.borrow();
        let array_length = array.length() as u32;

        // Array enumeration skips over holes.
        if let Some(index) = array.get_next_enumerant(last_index as usize) {
            return Ok(u32::try_from(index).ok().and_then(NonZeroU32::new));
        }

        drop(array);

        // After enumerating all of the 'normal' array entries,
        // we enumerate all of the local properties stored on the
        // ScriptObject.
        let base_last_index = NonZeroU32::new(last_index.max(array_length) - array_length);
        let index = self.base().get_next_enumerant(base_last_index);

        // TODO: Flash Player also enumerates the dynamic properties of very
        // long sparse arrays, whose indices would not fit after the elements
        // with the current approach.
        Ok(index.and_then(|index| index.checked_add(array_length)))
    }

    fn get_enumerant_name(
        self,
        index: NonZeroU32,
        _activation: &mut Activation<'_, 'gc>,
    ) -> Result<Value<'gc>, Error<'gc>> {
        let index = index.get();

        let arr_len = self.0.array.borrow().length() as u32;

        if arr_len >= index {
            Ok((index - 1).into())
        } else {
            let base_index = NonZeroU32::new(index - arr_len);

            Ok(base_index
                .and_then(|index| self.base().get_enumerant_name(index))
                .unwrap_or(Value::Null))
        }
    }

    fn property_is_enumerable(&self, name: AvmString<'gc>) -> bool {
        ArrayIndex::from_wstr(&name)
            .is_some_and(|index| index.as_usize() < self.0.array.borrow().length())
            || self.base().property_is_enumerable(name)
    }
}
