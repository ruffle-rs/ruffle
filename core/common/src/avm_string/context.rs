use super::avm_string::AvmString;
use super::common::CommonStrings;
use super::interner::{AvmAtom, AvmStringInterner};
use super::repr::AvmStringRepr;

use gc_arena::{Gc, Mutation};
use ruffle_wstr::{WStr, WString};
use std::{borrow::Cow, ops::Range};

/// Context for managing `AvmString`s: allocating them, interning them, etc...
pub struct StringContext<'gc> {
    /// The mutation context to allocate and mutate `Gc` pointers.
    pub gc_context: &'gc Mutation<'gc>,

    /// The global string interner.
    interner: &'gc mut AvmStringInterner<'gc>,
}

impl<'gc> StringContext<'gc> {
    pub const fn from_parts(
        gc_context: &'gc Mutation<'gc>,
        interner: &'gc mut AvmStringInterner<'gc>,
    ) -> Self {
        Self {
            gc_context,
            interner,
        }
    }

    #[inline(always)]
    pub const fn gc(&self) -> &'gc Mutation<'gc> {
        self.gc_context
    }

    #[inline(always)]
    pub const fn common(&self) -> &CommonStrings<'gc> {
        &self.interner.common
    }

    #[must_use]
    pub fn intern_wstr<'a, S>(&mut self, s: S) -> AvmAtom<'gc>
    where
        S: Into<Cow<'a, WStr>>,
    {
        let s = s.into();
        let mc = self.gc();
        self.interner.intern_inner(mc, s, |s| {
            let repr = AvmStringRepr::from_raw(s.into_owned(), true);
            Gc::new(mc, repr)
        })
    }

    #[must_use]
    pub fn intern_static(&mut self, s: &'static WStr) -> AvmAtom<'gc> {
        let mc = self.gc();
        self.interner.intern_inner(mc, s, |s| {
            let repr = AvmStringRepr::from_raw_static(s, true);
            Gc::new(mc, repr)
        })
    }

    #[must_use]
    pub fn intern(&mut self, s: AvmString<'gc>) -> AvmAtom<'gc> {
        if let Some(atom) = s.as_interned() {
            atom
        } else {
            let mc = self.gc();
            self.interner.intern_inner(mc, s, |s| {
                let repr = s.to_fully_owned(mc);
                repr.mark_interned();
                repr
            })
        }
    }

    #[must_use]
    pub fn get_interned(&mut self, s: &WStr) -> Option<AvmAtom<'gc>> {
        self.interner.get(self.gc(), s)
    }

    #[must_use]
    pub fn empty(&self) -> AvmString<'gc> {
        self.common().str_.into()
    }

    #[must_use]
    pub fn make_char(&self, c: u16) -> AvmString<'gc> {
        if let Some(s) = self.common().ascii_chars.get(c as usize) {
            (*s).into()
        } else {
            AvmString::new(self.gc(), WString::from_unit(c))
        }
    }

    /// Like `make_char`, but panics if the passed char is not ASCII.
    #[must_use]
    pub fn ascii_char(&self, c: u8) -> AvmString<'gc> {
        self.common().ascii_chars[c as usize].into()
    }

    #[must_use]
    pub fn substring(&self, s: AvmString<'gc>, range: Range<usize>) -> AvmString<'gc> {
        self.interner
            .substring(self.gc(), s, range.start, range.end)
    }
}

pub trait HasStringContext<'gc> {
    fn strings_ref(&self) -> &StringContext<'gc>;
}

impl<'gc> HasStringContext<'gc> for StringContext<'gc> {
    #[inline(always)]
    fn strings_ref(&self) -> &StringContext<'gc> {
        self
    }
}
