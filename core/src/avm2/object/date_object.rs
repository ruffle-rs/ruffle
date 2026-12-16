use crate::avm2::Error;
use crate::avm2::activation::Activation;
use crate::avm2::date::Date;
use crate::avm2::object::script_object::ScriptObjectData;
use crate::avm2::object::{ClassObject, Object, TObject};
use crate::avm2::value::Hint;
use crate::context::UpdateContext;
use chrono::{DateTime, Utc};
use core::fmt;
use gc_arena::{Collect, Gc, GcWeak};
use ruffle_common::utils::HasPrefixField;
use std::cell::Cell;

/// A class instance allocator that allocates Date objects.
pub fn date_allocator<'gc>(
    class: ClassObject<'gc>,
    activation: &mut Activation<'_, 'gc>,
) -> Result<Object<'gc>, Error<'gc>> {
    Ok(DateObject(Gc::new(
        activation.gc(),
        DateObjectData {
            base: ScriptObjectData::new(class),
            date: Cell::new(Date::INVALID),
        },
    ))
    .into())
}

#[derive(Clone, Collect, Copy)]
#[collect(no_drop)]
pub struct DateObject<'gc>(pub Gc<'gc, DateObjectData<'gc>>);

#[derive(Clone, Collect, Copy, Debug)]
#[collect(no_drop)]
pub struct DateObjectWeak<'gc>(pub GcWeak<'gc, DateObjectData<'gc>>);

impl fmt::Debug for DateObject<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DateObject")
            .field("ptr", &Gc::as_ptr(self.0))
            .finish()
    }
}

impl<'gc> DateObject<'gc> {
    pub fn from_date_time(
        context: &mut UpdateContext<'gc>,
        date_time: DateTime<Utc>,
    ) -> Object<'gc> {
        let class = context.avm2.classes().date;
        let base = ScriptObjectData::new(class);

        DateObject(Gc::new(
            context.gc(),
            DateObjectData {
                base,
                date: Cell::new(Date::from_millis_unclipped(
                    date_time.timestamp_millis() as f64
                )),
            },
        ))
        .into()
    }

    pub fn for_prototype(
        context: &mut UpdateContext<'gc>,
        date_class: ClassObject<'gc>,
    ) -> Object<'gc> {
        let object_class = context.avm2.classes().object;
        let base = ScriptObjectData::custom_new(
            date_class.inner_class_definition(),
            Some(object_class.prototype()),
            date_class.instance_vtable(),
        );

        DateObject(Gc::new(
            context.gc(),
            DateObjectData {
                base,
                date: Cell::new(Date::INVALID),
            },
        ))
        .into()
    }

    pub fn date(self) -> Date {
        self.0.date.get()
    }

    pub fn set_date(self, date: Date) {
        self.0.date.set(date);
    }
}

#[derive(Clone, Collect, HasPrefixField)]
#[collect(no_drop)]
#[repr(C, align(8))]
pub struct DateObjectData<'gc> {
    /// Base script object
    base: ScriptObjectData<'gc>,

    #[collect(require_static)]
    date: Cell<Date>,
}

impl<'gc> TObject<'gc> for DateObject<'gc> {
    fn gc_base(&self) -> Gc<'gc, ScriptObjectData<'gc>> {
        HasPrefixField::as_prefix_gc(self.0)
    }

    fn default_hint(&self) -> Hint {
        Hint::String
    }
}
