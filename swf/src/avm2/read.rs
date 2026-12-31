use crate::avm2::types::*;
use crate::error::AbcParseError;
use crate::extensions::ReadSwfExt;

type Result<T, E = AbcParseError> = std::result::Result<T, E>;

pub struct Reader<'a> {
    input: &'a [u8],
}

impl<'a> ReadSwfExt<'a> for Reader<'a> {
    #[inline(always)]
    fn as_mut_slice(&mut self) -> &mut &'a [u8] {
        &mut self.input
    }

    #[inline(always)]
    fn as_slice(&self) -> &'a [u8] {
        self.input
    }
}

impl<'a> Reader<'a> {
    pub fn new(input: &'a [u8]) -> Self {
        Self { input }
    }

    #[inline]
    pub fn seek(&mut self, data: &'a [u8], relative_offset: i32) {
        ReadSwfExt::seek(self, data, relative_offset as isize)
    }

    #[inline]
    pub fn seek_absolute(&mut self, data: &'a [u8], pos: usize) {
        ReadSwfExt::seek_absolute(self, data, pos)
    }

    pub fn read(&mut self) -> Result<AbcFile> {
        let minor_version = self.read_u16()?;
        let major_version = self.read_u16()?;
        let constant_pool =
            self.read_constant_pool(AbcFile::version_has_floats(major_version, minor_version))?;

        let mut methods = self.read_vec_with_len(Self::read_method)?;
        let metadata = self.read_vec_with_len(Self::read_metadata_entry)?;
        let instances = self.read_vec_with_len(Self::read_instance)?;
        let classes = self.read_vec(instances.len(), Self::read_class)?;
        let scripts = self.read_vec_with_len(Self::read_script)?;
        let method_bodies = self.read_vec_with_len(Self::read_method_body)?;

        for (body_idx, body) in method_bodies.iter().enumerate() {
            let Some(dst) = methods.get_mut(body.method.0 as usize) else {
                return Err(AbcParseError::MethodInfoOutOfBounds {
                    method_count: methods.len() as u32,
                    method_index: body.method,
                });
            };
            if dst.body.is_some() {
                return Err(AbcParseError::DuplicateMethodBody {
                    method_index: body.method,
                });
            }
            dst.body = Some(Index::new(body_idx as u32));
        }

        Ok(AbcFile {
            major_version,
            minor_version,

            constant_pool,
            methods,
            metadata,
            instances,
            classes,
            scripts,
            method_bodies,
        })
    }

    fn read_u30(&mut self) -> Result<u32> {
        Ok(self.read_encoded_u32()?)
    }

    fn read_i24(&mut self) -> Result<i32> {
        Ok(i32::from(self.read_u8()?)
            | (i32::from(self.read_u8()?) << 8)
            | (i32::from(self.read_u8()? as i8) << 16))
    }

    fn read_i32(&mut self) -> Result<i32> {
        Ok(self.read_encoded_u32()? as i32)
    }

    fn read_string(&mut self) -> Result<Vec<u8>> {
        let len = self.read_u30()?;
        // TODO: Avoid allocating a String.
        let s = self.read_slice(len as usize)?;
        Ok(s.to_vec())
    }

    fn read_index<T>(&mut self) -> Result<Index<T>> {
        use std::marker::PhantomData;
        Ok(Index(self.read_u30()?, PhantomData))
    }

    fn read_vec<T>(
        &mut self,
        len: usize,
        mut read_elem: impl FnMut(&mut Self) -> Result<T>,
    ) -> Result<Vec<T>> {
        (0..len).map(|_| read_elem(self)).collect()
    }

    fn read_vec_with_len<T>(
        &mut self,
        read_elem: impl FnMut(&mut Self) -> Result<T>,
    ) -> Result<Vec<T>> {
        let len = self.read_u30()?;
        self.read_vec(len as usize, read_elem)
    }

    fn read_namespace(&mut self) -> Result<Namespace> {
        let kind = self.read_u8()?;
        let name: Index<String> = self.read_index()?;
        // TODO: AVM2 specs say that "non-system" namespaces
        // should have an empty name?
        Ok(match kind {
            0x05 => Namespace::Private(name),
            0x08 => Namespace::Namespace(name),
            0x16 => Namespace::Package(name),
            0x17 => Namespace::PackageInternal(name),
            0x18 => Namespace::Protected(name),
            0x19 => Namespace::Explicit(name),
            0x1a => Namespace::StaticProtected(name),
            _ => {
                return Err(AbcParseError::InvalidNamespace { kind });
            }
        })
    }

    fn read_namespace_set(&mut self) -> Result<NamespaceSet> {
        self.read_vec_with_len(Self::read_index)
    }

    fn read_multiname(&mut self) -> Result<Multiname> {
        let kind = self.read_u8()?;
        Ok(match kind {
            0x07 => Multiname::QName {
                namespace: self.read_index()?,
                name: self.read_index()?,
            },
            0x0d => Multiname::QNameA {
                namespace: self.read_index()?,
                name: self.read_index()?,
            },
            0x0f => Multiname::RTQName {
                name: self.read_index()?,
            },
            0x10 => Multiname::RTQNameA {
                name: self.read_index()?,
            },
            0x11 => Multiname::RTQNameL,
            0x12 => Multiname::RTQNameLA,
            0x09 => Multiname::Multiname {
                name: self.read_index()?,
                namespace_set: self.read_index()?,
            },
            0x0e => Multiname::MultinameA {
                name: self.read_index()?,
                namespace_set: self.read_index()?,
            },
            0x1b => Multiname::MultinameL {
                namespace_set: self.read_index()?,
            },
            0x1c => Multiname::MultinameLA {
                namespace_set: self.read_index()?,
            },
            0x1d => Multiname::TypeName {
                base_type: self.read_index()?,
                parameters: self.read_vec_with_len(Self::read_index)?,
            },
            _ => {
                return Err(AbcParseError::InvalidMultiname { kind });
            }
        })
    }

    fn read_constant_pool(&mut self, has_floats: bool) -> Result<ConstantPool> {
        fn read_vec_with_len_sub_1<'a, T>(
            this: &mut Reader<'a>,
            read_elem: impl FnMut(&mut Reader<'a>) -> Result<T>,
        ) -> Result<Vec<T>> {
            let len = this.read_u30()?.saturating_sub(1);
            this.read_vec(len as usize, read_elem)
        }

        Ok(ConstantPool {
            ints: read_vec_with_len_sub_1(self, Self::read_i32)?,
            uints: read_vec_with_len_sub_1(self, Self::read_u30)?,
            doubles: read_vec_with_len_sub_1(self, |this| this.read_f64().map_err(Into::into))?,
            floats: if has_floats {
                read_vec_with_len_sub_1(self, |this| this.read_f32().map_err(Into::into))?
            } else {
                Vec::new()
            },
            strings: read_vec_with_len_sub_1(self, Self::read_string)?,
            namespaces: read_vec_with_len_sub_1(self, Self::read_namespace)?,
            namespace_sets: read_vec_with_len_sub_1(self, Self::read_namespace_set)?,
            multinames: read_vec_with_len_sub_1(self, Self::read_multiname)?,
        })
    }

    fn read_method(&mut self) -> Result<Method> {
        let num_params = self.read_u30()?;
        let return_type = self.read_index()?;
        let mut params = self.read_vec(num_params as usize, |this| {
            Ok(MethodParam {
                kind: this.read_index()?,
                name: None,
                default_value: None,
            })
        })?;

        let name = self.read_index()?;
        let flags = MethodFlags::from_bits_truncate(self.read_u8()?);

        if flags.contains(MethodFlags::HAS_OPTIONAL) {
            let num_optional_params = self.read_u30()?;
            if let Some(start) = num_params.checked_sub(num_optional_params) {
                for param in &mut params[(start as usize)..] {
                    param.default_value = Some(self.read_constant_value()?);
                }
            } else {
                return Err(AbcParseError::TooManyOptionalParams {
                    num_params,
                    num_optional_params,
                });
            }
        }

        if flags.contains(MethodFlags::HAS_PARAM_NAMES) {
            for param in &mut params {
                param.name = Some(self.read_index()?);
            }
        }

        Ok(Method {
            name,
            params,
            return_type,
            flags,
            body: None,
        })
    }

    fn read_constant_value(&mut self) -> Result<DefaultValue> {
        let index = self.read_u30()?;
        self.read_default_value_with_index(index)
    }

    fn read_optional_value(&mut self) -> Result<Option<DefaultValue>> {
        let index = self.read_u30()?;
        if index == 0 {
            Ok(None)
        } else {
            self.read_default_value_with_index(index).map(Some)
        }
    }

    fn read_default_value_with_index(&mut self, index: u32) -> Result<DefaultValue> {
        let kind = self.read_u8()?;
        Ok(match kind {
            0x00 => DefaultValue::Undefined,
            0x01 => DefaultValue::String(Index::new(index)),
            0x03 => DefaultValue::Int(Index::new(index)),
            0x04 => DefaultValue::Uint(Index::new(index)),
            0x05 => DefaultValue::Private(Index::new(index)),
            0x06 => DefaultValue::Double(Index::new(index)),
            0x08 => DefaultValue::Namespace(Index::new(index)),
            0x0a => DefaultValue::False,
            0x0b => DefaultValue::True,
            0x0c => DefaultValue::Null,
            0x16 => DefaultValue::Package(Index::new(index)),
            0x17 => DefaultValue::PackageInternal(Index::new(index)),
            0x18 => DefaultValue::Protected(Index::new(index)),
            0x19 => DefaultValue::Explicit(Index::new(index)),
            0x1a => DefaultValue::StaticProtected(Index::new(index)),
            _ => {
                return Err(AbcParseError::InvalidNamespace { kind });
            }
        })
    }

    fn read_metadata_entry(&mut self) -> Result<Metadata> {
        let name = self.read_index()?;
        let num_items = self.read_u30()?;
        // Data includes the keys and values
        let key_value_data = self.read_vec(num_items as usize * 2, Self::read_index)?;

        // Split them up here
        let mut items = Vec::with_capacity(num_items as usize);
        for i in 0..num_items {
            items.push(MetadataItem {
                key: key_value_data[i as usize],
                value: key_value_data[(num_items + i) as usize],
            })
        }

        Ok(Metadata { name, items })
    }

    fn read_instance(&mut self) -> Result<Instance> {
        let name = self.read_index()?;
        let super_name = self.read_index()?;
        let flags = self.read_u8()?;

        let protected_namespace = if flags & 0x08 != 0 {
            Some(self.read_index()?)
        } else {
            None
        };

        let interfaces = self.read_vec_with_len(Self::read_index)?;
        let init_method = self.read_index()?;
        let traits = self.read_vec_with_len(Self::read_trait)?;

        Ok(Instance {
            name,
            super_name,
            protected_namespace,
            interfaces,
            traits,
            init_method,
            is_sealed: flags & 0x01 != 0,
            is_final: flags & 0x02 != 0,
            is_interface: flags & 0x04 != 0,
        })
    }

    fn read_class(&mut self) -> Result<Class> {
        Ok(Class {
            init_method: self.read_index()?,
            traits: self.read_vec_with_len(Self::read_trait)?,
        })
    }

    fn read_script(&mut self) -> Result<Script> {
        Ok(Script {
            init_method: self.read_index()?,
            traits: self.read_vec_with_len(Self::read_trait)?,
        })
    }

    fn read_trait(&mut self) -> Result<Trait> {
        let name = self.read_index()?;
        let flags = self.read_u8()?;
        let raw_kind = flags & 0b1111;
        let kind = match raw_kind {
            0 => TraitKind::Slot {
                slot_id: self.read_u30()?,
                type_name: self.read_index()?,
                value: self.read_optional_value()?,
            },
            1 => TraitKind::Method {
                disp_id: self.read_u30()?,
                method: self.read_index()?,
            },
            2 => TraitKind::Getter {
                disp_id: self.read_u30()?,
                method: self.read_index()?,
            },
            3 => TraitKind::Setter {
                disp_id: self.read_u30()?,
                method: self.read_index()?,
            },
            4 => TraitKind::Class {
                slot_id: self.read_u30()?,
                class: self.read_index()?,
            },
            5 => TraitKind::Function {
                slot_id: self.read_u30()?,
                function: self.read_index()?,
            },
            6 => TraitKind::Const {
                slot_id: self.read_u30()?,
                type_name: self.read_index()?,
                value: self.read_optional_value()?,
            },
            _ => {
                return Err(AbcParseError::InvalidTraitKind { kind: raw_kind });
            }
        };

        let mut metadata = vec![];
        if flags & 0b0100_0000 != 0 {
            let num_metadata = self.read_u30()?;
            metadata.reserve(num_metadata as usize);
            for _ in 0..num_metadata {
                metadata.push(self.read_index()?);
            }
        }

        Ok(Trait {
            name,
            kind,
            metadata,
            is_final: flags & 0b0001_0000 != 0,
            is_override: flags & 0b0010_0000 != 0,
        })
    }

    fn read_method_body(&mut self) -> Result<MethodBody> {
        Ok(MethodBody {
            method: self.read_index()?,
            max_stack: self.read_u30()?,
            num_locals: self.read_u30()?,
            init_scope_depth: self.read_u30()?,
            max_scope_depth: self.read_u30()?,
            code: {
                // Read the code data.
                let code_len = self.read_u30()?;
                // TODO: Avoid allocating a Vec.
                self.read_slice(code_len as usize)?.to_vec()
            },
            exceptions: self.read_vec_with_len(Self::read_exception)?,
            traits: self.read_vec_with_len(Self::read_trait)?,
        })
    }

    pub fn read_op(&mut self) -> Result<Op> {
        use crate::avm2::opcode::OpCode;
        use num_traits::FromPrimitive;

        let byte = self.read_u8()?;
        let Some(opcode) = OpCode::from_u8(byte) else {
            return Err(AbcParseError::IllegalOpcode { opcode: byte });
        };

        let op = match opcode {
            OpCode::Add => Op::Add,
            OpCode::AddI => Op::AddI,
            OpCode::ApplyType => Op::ApplyType {
                num_types: self.read_u30()?,
            },
            OpCode::AsType => Op::AsType {
                type_name: self.read_index()?,
            },
            OpCode::AsTypeLate => Op::AsTypeLate,
            OpCode::BitAnd => Op::BitAnd,
            OpCode::BitNot => Op::BitNot,
            OpCode::BitOr => Op::BitOr,
            OpCode::BitXor => Op::BitXor,
            OpCode::Bkpt => Op::Bkpt,
            OpCode::BkptLine => Op::BkptLine {
                line_num: self.read_u30()?,
            },
            OpCode::Call => Op::Call {
                num_args: self.read_u30()?,
            },
            OpCode::CallMethod => Op::CallMethod {
                index: self.read_u30()?,
                num_args: self.read_u30()?,
            },
            OpCode::CallProperty => Op::CallProperty {
                index: self.read_index()?,
                num_args: self.read_u30()?,
            },
            OpCode::CallPropLex => Op::CallPropLex {
                index: self.read_index()?,
                num_args: self.read_u30()?,
            },
            OpCode::CallPropVoid => Op::CallPropVoid {
                index: self.read_index()?,
                num_args: self.read_u30()?,
            },
            OpCode::CallStatic => Op::CallStatic {
                index: self.read_index()?,
                num_args: self.read_u30()?,
            },
            OpCode::CallSuper => Op::CallSuper {
                index: self.read_index()?,
                num_args: self.read_u30()?,
            },
            OpCode::CallSuperVoid => Op::CallSuperVoid {
                index: self.read_index()?,
                num_args: self.read_u30()?,
            },
            OpCode::CheckFilter => Op::CheckFilter,
            OpCode::Coerce => Op::Coerce {
                index: self.read_index()?,
            },
            OpCode::CoerceA => Op::CoerceA,
            OpCode::CoerceB => Op::CoerceB,
            OpCode::CoerceD => Op::CoerceD,
            OpCode::CoerceI => Op::CoerceI,
            OpCode::CoerceO => Op::CoerceO,
            OpCode::CoerceS => Op::CoerceS,
            OpCode::CoerceU => Op::CoerceU,
            OpCode::Construct => Op::Construct {
                num_args: self.read_u30()?,
            },
            OpCode::ConstructProp => Op::ConstructProp {
                index: self.read_index()?,
                num_args: self.read_u30()?,
            },
            OpCode::ConstructSuper => Op::ConstructSuper {
                num_args: self.read_u30()?,
            },
            OpCode::ConvertB => Op::ConvertB,
            OpCode::ConvertD => Op::ConvertD,
            OpCode::ConvertI => Op::ConvertI,
            OpCode::ConvertO => Op::ConvertO,
            OpCode::ConvertS => Op::ConvertS,
            OpCode::ConvertU => Op::ConvertU,
            OpCode::Debug => Op::Debug {
                is_local_register: self.read_u8()? != 0,
                register_name: self.read_index()?,
                register: self.read_u8()?,
                extra: self.read_u30()?,
            },
            OpCode::DebugFile => Op::DebugFile {
                file_name: self.read_index()?,
            },
            OpCode::DebugLine => Op::DebugLine {
                line_num: self.read_u30()?,
            },
            OpCode::DecLocal => Op::DecLocal {
                index: self.read_u30()?,
            },
            OpCode::DecLocalI => Op::DecLocalI {
                index: self.read_u30()?,
            },
            OpCode::Decrement => Op::Decrement,
            OpCode::DecrementI => Op::DecrementI,
            OpCode::DeleteProperty => Op::DeleteProperty {
                index: self.read_index()?,
            },
            OpCode::Divide => Op::Divide,
            OpCode::Dup => Op::Dup,
            OpCode::Dxns => Op::Dxns {
                index: self.read_index()?,
            },
            OpCode::DxnsLate => Op::DxnsLate,
            OpCode::Equals => Op::Equals,
            OpCode::EscXAttr => Op::EscXAttr,
            OpCode::EscXElem => Op::EscXElem,
            OpCode::FindDef => Op::FindDef {
                index: self.read_index()?,
            },
            OpCode::FindProperty => Op::FindProperty {
                index: self.read_index()?,
            },
            OpCode::FindPropStrict => Op::FindPropStrict {
                index: self.read_index()?,
            },
            OpCode::GetDescendants => Op::GetDescendants {
                index: self.read_index()?,
            },
            OpCode::GetGlobalScope => Op::GetGlobalScope,
            OpCode::GetGlobalSlot => Op::GetGlobalSlot {
                index: self.read_u30()?,
            },
            OpCode::GetLex => Op::GetLex {
                index: self.read_index()?,
            },
            OpCode::GetLocal => Op::GetLocal {
                index: self.read_u30()?,
            },
            OpCode::GetLocal0 => Op::GetLocal { index: 0 },
            OpCode::GetLocal1 => Op::GetLocal { index: 1 },
            OpCode::GetLocal2 => Op::GetLocal { index: 2 },
            OpCode::GetLocal3 => Op::GetLocal { index: 3 },
            OpCode::GetOuterScope => Op::GetOuterScope {
                index: self.read_u30()?,
            },
            OpCode::GetProperty => Op::GetProperty {
                index: self.read_index()?,
            },
            OpCode::GetScopeObject => Op::GetScopeObject {
                index: self.read_u8()?,
            },
            OpCode::GetSlot => Op::GetSlot {
                index: self.read_u30()?,
            },
            OpCode::GetSuper => Op::GetSuper {
                index: self.read_index()?,
            },
            OpCode::GreaterEquals => Op::GreaterEquals,
            OpCode::GreaterThan => Op::GreaterThan,
            OpCode::HasNext => Op::HasNext,
            OpCode::HasNext2 => Op::HasNext2 {
                object_register: self.read_u30()?,
                index_register: self.read_u30()?,
            },
            OpCode::IfEq => Op::IfEq {
                offset: self.read_i24()?,
            },
            OpCode::IfFalse => Op::IfFalse {
                offset: self.read_i24()?,
            },
            OpCode::IfGe => Op::IfGe {
                offset: self.read_i24()?,
            },
            OpCode::IfGt => Op::IfGt {
                offset: self.read_i24()?,
            },
            OpCode::IfLe => Op::IfLe {
                offset: self.read_i24()?,
            },
            OpCode::IfLt => Op::IfLt {
                offset: self.read_i24()?,
            },
            OpCode::IfNge => Op::IfNge {
                offset: self.read_i24()?,
            },
            OpCode::IfNgt => Op::IfNgt {
                offset: self.read_i24()?,
            },
            OpCode::IfNle => Op::IfNle {
                offset: self.read_i24()?,
            },
            OpCode::IfNlt => Op::IfNlt {
                offset: self.read_i24()?,
            },
            OpCode::IfNe => Op::IfNe {
                offset: self.read_i24()?,
            },
            OpCode::IfStrictEq => Op::IfStrictEq {
                offset: self.read_i24()?,
            },
            OpCode::IfStrictNe => Op::IfStrictNe {
                offset: self.read_i24()?,
            },
            OpCode::IfTrue => Op::IfTrue {
                offset: self.read_i24()?,
            },
            OpCode::In => Op::In,
            OpCode::IncLocal => Op::IncLocal {
                index: self.read_u30()?,
            },
            OpCode::IncLocalI => Op::IncLocalI {
                index: self.read_u30()?,
            },
            OpCode::Increment => Op::Increment,
            OpCode::IncrementI => Op::IncrementI,
            OpCode::InitProperty => Op::InitProperty {
                index: self.read_index()?,
            },
            OpCode::InstanceOf => Op::InstanceOf,
            OpCode::IsType => Op::IsType {
                index: self.read_index()?,
            },
            OpCode::IsTypeLate => Op::IsTypeLate,
            OpCode::Jump => Op::Jump {
                offset: self.read_i24()?,
            },
            OpCode::Kill => Op::Kill {
                index: self.read_u30()?,
            },
            OpCode::Label => Op::Label,
            OpCode::LessEquals => Op::LessEquals,
            OpCode::LessThan => Op::LessThan,
            OpCode::Lf32 => Op::Lf32,
            OpCode::Lf64 => Op::Lf64,
            OpCode::Li16 => Op::Li16,
            OpCode::Li32 => Op::Li32,
            OpCode::Li8 => Op::Li8,
            OpCode::LookupSwitch => Op::LookupSwitch(Box::new(LookupSwitch {
                default_offset: self.read_i24()?,
                case_offsets: {
                    let num_cases = self.read_u30()? as usize + 1;
                    self.read_vec(num_cases, Self::read_i24)?.into()
                },
            })),
            OpCode::LShift => Op::LShift,
            OpCode::Modulo => Op::Modulo,
            OpCode::Multiply => Op::Multiply,
            OpCode::MultiplyI => Op::MultiplyI,
            OpCode::Negate => Op::Negate,
            OpCode::NegateI => Op::NegateI,
            OpCode::NewActivation => Op::NewActivation,
            OpCode::NewArray => Op::NewArray {
                num_args: self.read_u30()?,
            },
            OpCode::NewCatch => Op::NewCatch {
                index: self.read_index()?,
            },
            OpCode::NewClass => Op::NewClass {
                index: self.read_index()?,
            },
            OpCode::NewFunction => Op::NewFunction {
                index: self.read_index()?,
            },
            OpCode::NewObject => Op::NewObject {
                num_args: self.read_u30()?,
            },
            OpCode::NextName => Op::NextName,
            OpCode::NextValue => Op::NextValue,
            OpCode::Nop => Op::Nop,
            OpCode::Not => Op::Not,
            OpCode::Pop => Op::Pop,
            OpCode::PopScope => Op::PopScope,
            OpCode::PushByte => Op::PushByte {
                value: self.read_u8()?,
            },
            OpCode::PushDouble => Op::PushDouble {
                value: self.read_index()?,
            },
            OpCode::PushFalse => Op::PushFalse,
            OpCode::PushInt => Op::PushInt {
                value: self.read_index()?,
            },
            OpCode::PushNamespace => Op::PushNamespace {
                value: self.read_index()?,
            },
            OpCode::PushNaN => Op::PushNaN,
            OpCode::PushNull => Op::PushNull,
            OpCode::PushScope => Op::PushScope,
            OpCode::PushShort => Op::PushShort {
                value: self.read_u30()? as i16,
            },
            OpCode::PushString => Op::PushString {
                value: self.read_index()?,
            },
            OpCode::PushTrue => Op::PushTrue,
            OpCode::PushUint => Op::PushUint {
                value: self.read_index()?,
            },
            OpCode::PushUndefined => Op::PushUndefined,
            OpCode::PushWith => Op::PushWith,
            OpCode::ReturnValue => Op::ReturnValue,
            OpCode::ReturnVoid => Op::ReturnVoid,
            OpCode::RShift => Op::RShift,
            OpCode::SetLocal => Op::SetLocal {
                index: self.read_u30()?,
            },
            OpCode::SetLocal0 => Op::SetLocal { index: 0 },
            OpCode::SetLocal1 => Op::SetLocal { index: 1 },
            OpCode::SetLocal2 => Op::SetLocal { index: 2 },
            OpCode::SetLocal3 => Op::SetLocal { index: 3 },
            OpCode::SetGlobalSlot => Op::SetGlobalSlot {
                index: self.read_u30()?,
            },
            OpCode::SetProperty => Op::SetProperty {
                index: self.read_index()?,
            },
            OpCode::SetSlot => Op::SetSlot {
                index: self.read_u30()?,
            },
            OpCode::SetSuper => Op::SetSuper {
                index: self.read_index()?,
            },
            OpCode::Sf32 => Op::Sf32,
            OpCode::Sf64 => Op::Sf64,
            OpCode::Si16 => Op::Si16,
            OpCode::Si32 => Op::Si32,
            OpCode::Si8 => Op::Si8,
            OpCode::StrictEquals => Op::StrictEquals,
            OpCode::Subtract => Op::Subtract,
            OpCode::SubtractI => Op::SubtractI,
            OpCode::Swap => Op::Swap,
            OpCode::Sxi1 => Op::Sxi1,
            OpCode::Sxi16 => Op::Sxi16,
            OpCode::Sxi8 => Op::Sxi8,
            OpCode::Timestamp => Op::Timestamp,
            OpCode::Throw => Op::Throw,
            OpCode::TypeOf => Op::TypeOf,
            OpCode::URShift => Op::URShift,
        };

        Ok(op)
    }

    fn read_exception(&mut self) -> Result<Exception> {
        Ok(Exception {
            from_offset: self.read_u30()?,
            to_offset: self.read_u30()?,
            target_offset: self.read_u30()?,
            type_name: self.read_index()?,
            variable_name: self.read_index()?,
        })
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::test_data;

    pub fn read_abc_from_file(path: &str) -> Vec<u8> {
        use crate::types::Tag;
        let data = std::fs::read(path).unwrap();
        let swf_buf = crate::decompress_swf(&data[..]).unwrap();
        let swf = crate::parse_swf(&swf_buf).unwrap();
        for tag in swf.tags {
            if let Tag::DoAbc2(do_abc) = tag {
                return do_abc.data.to_vec();
            }
        }
        panic!("ABC tag not found in {path}");
    }

    #[test]
    fn read_abc() {
        for (_, abc_file, bytes) in test_data::avm2_tests() {
            let mut reader = Reader::new(&bytes[..]);
            let parsed = reader.read().unwrap();
            assert_eq!(
                parsed, abc_file,
                "Incorrectly parsed ABC.\nRead:\n{parsed:?}\n\nExpected:\n{abc_file:?}",
            );
        }
    }

    #[test]
    fn test_round_trip_default_value() {
        use crate::avm2::write::Writer;

        let orig_bytes = read_abc_from_file("tests/swfs/Avm2DefaultValue.swf");
        let mut reader = Reader::new(&orig_bytes[..]);
        let parsed = reader.read().unwrap();

        let mut out = vec![];
        let mut writer = Writer::new(&mut out);
        writer.write(parsed).unwrap();

        assert_eq!(
            orig_bytes, out,
            "Incorrectly written Avm2DefaultValue class"
        );
    }

    #[test]
    fn read_debug_op() {
        let mut reader = Reader::new(b"\xEF\x01\x02\x03\xAC\x02");
        assert_eq!(
            reader.read_op().unwrap(),
            Op::Debug {
                is_local_register: true,
                register_name: Index::new(2),
                register: 3,
                extra: 300,
            }
        );
    }

    #[test]
    fn test_round_trip_float_pool() {
        use crate::avm2::write::Writer;

        // ABC 47.16 with nothing but two floats (2.25 and 1.5) in the pool that
        // follows the doubles; everything else is empty.
        #[rustfmt::skip]
        let bytes = [
            16, 0, 47, 0,
            0, 0, 0,
            3, 0x00, 0x00, 0x10, 0x40, 0x00, 0x00, 0xc0, 0x3f,
            0, 0, 0, 0,
            0, 0, 0, 0, 0,
        ];
        let parsed = Reader::new(&bytes).read().unwrap();
        assert_eq!(parsed.constant_pool.floats, [2.25, 1.5]);

        let mut out = vec![];
        Writer::new(&mut out).write(parsed).unwrap();
        assert_eq!(out, bytes);
    }

    #[test]
    fn test_no_float_pool_before_47_16() {
        use crate::avm2::write::Writer;

        // ABC 47.15: the strings pool follows the doubles directly.
        #[rustfmt::skip]
        let bytes = [
            15, 0, 47, 0,
            0, 0, 0,
            0, 0, 0, 0,
            0, 0, 0, 0, 0,
        ];
        let parsed = Reader::new(&bytes).read().unwrap();
        assert!(parsed.constant_pool.floats.is_empty());

        let mut out = vec![];
        Writer::new(&mut out).write(parsed).unwrap();
        assert_eq!(out, bytes);
    }

    #[test]
    fn read_u30() {
        let read = |data: &[u8]| Reader::new(data).read_u30().unwrap();
        assert_eq!(read(&[0]), 0);
        assert_eq!(read(&[2]), 2);
        assert_eq!(read(&[0b1_0000001, 0b0_0000001]), 129);
        assert_eq!(
            read(&[0b1_0000001, 0b1_0000001, 0b0_1100111]),
            0b1100111_0000001_0000001
        );
        assert_eq!(
            read(&[
                0b1_0000000,
                0b1_0000000,
                0b1_0000000,
                0b1_0000000,
                0b0000_1111
            ]),
            0b1111_0000000_0000000_0000000_0000000
        );
        assert_eq!(
            read(&[
                0b1_0000000,
                0b1_0000000,
                0b1_0000000,
                0b1_0000000,
                0b1111_1111
            ]),
            0b1111_0000000_0000000_0000000_0000000
        );
    }

    #[test]
    fn read_i24() {
        let read = |data: &[u8]| Reader::new(data).read_i24().unwrap();
        assert_eq!(read(&[0, 0, 0]), 0);
        assert_eq!(read(&[2, 0, 0]), 2);
        assert_eq!(read(&[0b1101_0001, 0b0010_1111, 0b0000_0001]), 77777);
        assert_eq!(read(&[0b0010_1111, 0b1101_0000, 0b1111_1110]), -77777);
    }

    #[test]
    fn read_i32() {
        let read = |data: &[u8]| Reader::new(data).read_i32().unwrap();
        assert_eq!(read(&[0]), 0);
        assert_eq!(read(&[2]), 2);
        assert_eq!(read(&[0b1_0000001, 0b0_0000001]), 129);
        assert_eq!(
            read(&[
                0b1_0000001,
                0b1_0000001,
                0b1_0000001,
                0b1_0000001,
                0b0000_0100
            ]),
            1075855489
        );

        // Note that the value is NOT sign-extended, unlike what the AVM2 spec suggests.
        // Negatives must take up the full 5 bytes.
        assert_eq!(read(&[0b0_1000000]), 64);
        assert_eq!(read(&[0b1_0000000, 0b0_1000000]), 8192);
        assert_eq!(read(&[0b1_0000000, 0b1_0000000, 0b0_1000000]), 1048576);
        assert_eq!(
            read(&[0b1_0000000, 0b1_0000000, 0b1_0000000, 0b0_1000000]),
            134217728
        );
        assert_eq!(
            read(&[
                0b1_0000000,
                0b1_0000000,
                0b1_0000000,
                0b1_0000000,
                0b0000_0100
            ]),
            1073741824
        );
        assert_eq!(
            read(&[
                0b1_1111111,
                0b1_1111111,
                0b1_1111111,
                0b1_1111111,
                0b0000_0111
            ]),
            2147483647
        );

        assert_eq!(
            read(&[
                0b1_1000000,
                0b1_1111111,
                0b1_1111111,
                0b1_1111111,
                0b0000_1111,
            ]),
            -64
        );
        assert_eq!(
            read(&[
                0b1_0000000,
                0b1_1000000,
                0b1_1111111,
                0b1_1111111,
                0b0000_1111
            ]),
            -8192
        );
        assert_eq!(
            read(&[
                0b1_0000000,
                0b1_0000000,
                0b1_1000000,
                0b1_1111111,
                0b0000_1111
            ]),
            -1048576
        );
        assert_eq!(
            read(&[
                0b1_0000000,
                0b1_0000000,
                0b1_0000000,
                0b1_1000000,
                0b0000_1111
            ]),
            -134217728
        );
        assert_eq!(
            read(&[
                0b1_0000000,
                0b1_0000000,
                0b1_0000000,
                0b1_0000000,
                0b0000_1000
            ]),
            -2147483648
        );

        assert_eq!(read(&[0b1_0000100, 0b1_0000111, 0b0_0000100,]), 66436);

        assert_eq!(
            read(&[0b1_0000100, 0b1_0000111, 0b1_0000000, 0b0_1111111,]),
            266339204
        );

        // Final 4 bytes of a 5-byte value are unimportant.
        assert_eq!(
            read(&[
                0b1_0000100,
                0b1_0000100,
                0b1_0000100,
                0b1_0000100,
                0b1111_0111
            ]),
            1887502852
        );
    }
}
