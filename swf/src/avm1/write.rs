use crate::avm1::opcode::OpCode;
use crate::avm1::types::*;
use crate::string::SwfStr;
use crate::write::SwfWriteExt;
use std::io::{self, Result, Write};

pub struct Writer<W: Write> {
    output: W,
}

impl<W: Write> SwfWriteExt for Writer<W> {
    #[inline]
    fn as_writer(&mut self) -> &mut impl Write {
        &mut self.output
    }
}

impl<W: Write> Writer<W> {
    pub fn new(output: W) -> Self {
        Self { output }
    }

    #[inline]
    fn write_f64_me(&mut self, n: f64) -> Result<()> {
        // Flash weirdly stores f64 as two LE 32-bit chunks.
        // First word is the hi-word, second word is the lo-word.
        self.write_u64(n.to_bits().rotate_left(32))
    }

    pub fn write_action(&mut self, action: &Action<'_>) -> Result<()> {
        match action {
            Action::Add => self.write_small_action(OpCode::Add),
            Action::Add2 => self.write_small_action(OpCode::Add2),
            Action::And => self.write_small_action(OpCode::And),
            Action::AsciiToChar => self.write_small_action(OpCode::AsciiToChar),
            Action::BitAnd => self.write_small_action(OpCode::BitAnd),
            Action::BitLShift => self.write_small_action(OpCode::BitLShift),
            Action::BitOr => self.write_small_action(OpCode::BitOr),
            Action::BitRShift => self.write_small_action(OpCode::BitRShift),
            Action::BitURShift => self.write_small_action(OpCode::BitURShift),
            Action::BitXor => self.write_small_action(OpCode::BitXor),
            Action::Call => self.write_small_action(OpCode::Call),
            Action::CallFunction => self.write_small_action(OpCode::CallFunction),
            Action::CallMethod => self.write_small_action(OpCode::CallMethod),
            Action::CastOp => self.write_small_action(OpCode::CastOp),
            Action::CharToAscii => self.write_small_action(OpCode::CharToAscii),
            Action::CloneSprite => self.write_small_action(OpCode::CloneSprite),
            Action::ConstantPool(action) => self.write_constant_pool_raw(action),
            Action::Decrement => self.write_small_action(OpCode::Decrement),
            Action::DefineFunction(action) => self.write_define_function(action),
            Action::DefineFunction2(action) => self.write_define_function_2(action),
            Action::DefineLocal => self.write_small_action(OpCode::DefineLocal),
            Action::DefineLocal2 => self.write_small_action(OpCode::DefineLocal2),
            Action::Divide => self.write_small_action(OpCode::Divide),
            Action::Delete => self.write_small_action(OpCode::Delete),
            Action::Delete2 => self.write_small_action(OpCode::Delete2),
            Action::End => self.write_small_action(OpCode::End),
            Action::EndDrag => self.write_small_action(OpCode::EndDrag),
            Action::Enumerate => self.write_small_action(OpCode::Enumerate),
            Action::Enumerate2 => self.write_small_action(OpCode::Enumerate2),
            Action::Equals => self.write_small_action(OpCode::Equals),
            Action::Equals2 => self.write_small_action(OpCode::Equals2),
            Action::Extends => self.write_small_action(OpCode::Extends),
            Action::GetMember => self.write_small_action(OpCode::GetMember),
            Action::GetProperty => self.write_small_action(OpCode::GetProperty),
            Action::GetTime => self.write_small_action(OpCode::GetTime),
            Action::GetUrl(action) => self.write_get_url(action),
            Action::GetUrl2(action) => self.write_get_url_2(*action),
            Action::GetVariable => self.write_small_action(OpCode::GetVariable),
            Action::GotoFrame(action) => self.write_goto_frame(*action),
            Action::GotoFrame2(action) => self.write_goto_frame_2(*action),
            Action::GotoLabel(action) => self.write_goto_label(action),
            Action::Greater => self.write_small_action(OpCode::Greater),
            Action::If(action) => self.write_if(*action),
            Action::ImplementsOp => self.write_small_action(OpCode::ImplementsOp),
            Action::Increment => self.write_small_action(OpCode::Increment),
            Action::InitArray => self.write_small_action(OpCode::InitArray),
            Action::InitObject => self.write_small_action(OpCode::InitObject),
            Action::InstanceOf => self.write_small_action(OpCode::InstanceOf),
            Action::Jump(action) => self.write_jump(*action),
            Action::Less => self.write_small_action(OpCode::Less),
            Action::Less2 => self.write_small_action(OpCode::Less2),
            Action::MBAsciiToChar => self.write_small_action(OpCode::MBAsciiToChar),
            Action::MBCharToAscii => self.write_small_action(OpCode::MBCharToAscii),
            Action::MBStringExtract => self.write_small_action(OpCode::MBStringExtract),
            Action::MBStringLength => self.write_small_action(OpCode::MBStringLength),
            Action::Modulo => self.write_small_action(OpCode::Modulo),
            Action::Multiply => self.write_small_action(OpCode::Multiply),
            Action::NewMethod => self.write_small_action(OpCode::NewMethod),
            Action::NewObject => self.write_small_action(OpCode::NewObject),
            Action::NextFrame => self.write_small_action(OpCode::NextFrame),
            Action::Not => self.write_small_action(OpCode::Not),
            Action::Or => self.write_small_action(OpCode::Or),
            Action::Play => self.write_small_action(OpCode::Play),
            Action::Pop => self.write_small_action(OpCode::Pop),
            Action::PreviousFrame => self.write_small_action(OpCode::PreviousFrame),
            Action::Push(action) => self.write_push_raw(action),
            Action::PushDuplicate => self.write_small_action(OpCode::PushDuplicate),
            Action::RandomNumber => self.write_small_action(OpCode::RandomNumber),
            Action::RemoveSprite => self.write_small_action(OpCode::RemoveSprite),
            Action::Return => self.write_small_action(OpCode::Return),
            Action::SetMember => self.write_small_action(OpCode::SetMember),
            Action::SetProperty => self.write_small_action(OpCode::SetProperty),
            Action::SetTarget(action) => self.write_set_target(action),
            Action::SetTarget2 => self.write_small_action(OpCode::SetTarget2),
            Action::SetVariable => self.write_small_action(OpCode::SetVariable),
            Action::StackSwap => self.write_small_action(OpCode::StackSwap),
            Action::StartDrag => self.write_small_action(OpCode::StartDrag),
            Action::Stop => self.write_small_action(OpCode::Stop),
            Action::StopSounds => self.write_small_action(OpCode::StopSounds),
            Action::StoreRegister(action) => self.write_store_register(*action),
            Action::StrictEquals => self.write_small_action(OpCode::StrictEquals),
            Action::StringAdd => self.write_small_action(OpCode::StringAdd),
            Action::StringEquals => self.write_small_action(OpCode::StringEquals),
            Action::StringExtract => self.write_small_action(OpCode::StringExtract),
            Action::StringGreater => self.write_small_action(OpCode::StringGreater),
            Action::StringLength => self.write_small_action(OpCode::StringLength),
            Action::StringLess => self.write_small_action(OpCode::StringLess),
            Action::Subtract => self.write_small_action(OpCode::Subtract),
            Action::TargetPath => self.write_small_action(OpCode::TargetPath),
            Action::Throw => self.write_small_action(OpCode::Throw),
            Action::ToggleQuality => self.write_small_action(OpCode::ToggleQuality),
            Action::ToInteger => self.write_small_action(OpCode::ToInteger),
            Action::ToNumber => self.write_small_action(OpCode::ToNumber),
            Action::ToString => self.write_small_action(OpCode::ToString),
            Action::Trace => self.write_small_action(OpCode::Trace),
            Action::Try(action) => self.write_try(action),
            Action::TypeOf => self.write_small_action(OpCode::TypeOf),
            Action::WaitForFrame(action) => self.write_wait_for_frame(*action),
            Action::WaitForFrame2(action) => self.write_wait_for_frame_2(*action),
            Action::With(action) => self.write_with(action),
            Action::Unknown(action) => self.write_unknown(action),
        }
    }

    pub fn write_action_header(&mut self, opcode: OpCode, length: usize) -> Result<()> {
        self.write_opcode_and_length(opcode as u8, length)
    }

    pub fn write_opcode_and_length(&mut self, opcode: u8, length: usize) -> Result<()> {
        self.write_u8(opcode)?;
        assert!(
            opcode >= 0x80 || length == 0,
            "Opcodes less than 0x80 must have length 0"
        );
        if opcode >= 0x80 {
            self.write_u16_len(length, "action length")?;
        }
        Ok(())
    }

    /// Writes a length or count field, failing if it does not fit in 16 bits.
    ///
    /// `what` describes the field in the error message.
    fn write_u16_len(&mut self, len: usize, what: &str) -> Result<()> {
        let len = u16::try_from(len).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{what} {len} does not fit in 16 bits"),
            )
        })?;
        self.write_u16(len)
    }

    /// Writes an action that has no payload.
    fn write_small_action(&mut self, opcode: OpCode) -> Result<()> {
        self.write_action_header(opcode, 0)
    }

    fn write_constant_pool_raw(&mut self, action: &ConstantPoolStrings<'_>) -> Result<()> {
        use crate::extensions::ReadSwfExt;

        let raw = action.inner.as_slice();
        self.write_action_header(OpCode::ConstantPool, raw.len() + 2)?;
        self.write_u16(action.count)?;
        self.output.write_all(raw)?;
        Ok(())
    }

    pub fn write_constant_pool(&mut self, strings: &[&SwfStr]) -> Result<()> {
        let len = 2 + strings.iter().map(|c| c.len() + 1).sum::<usize>();
        self.write_action_header(OpCode::ConstantPool, len)?;
        self.write_u16_len(strings.len(), "constant pool size")?;
        for string in strings {
            self.write_string(string)?;
        }
        Ok(())
    }

    fn write_define_function(&mut self, action: &DefineFunction<'_>) -> Result<()> {
        // 1 zero byte for string name, 1 zero byte per param, 2 bytes for # of params,
        // 2 bytes for code length
        let len = action.name.len()
            + 1
            + 2
            + action.params.iter().map(|p| p.len() + 1).sum::<usize>()
            + 2;
        self.write_action_header(OpCode::DefineFunction, len)?;
        self.write_string(action.name)?;
        self.write_u16_len(action.params.len(), "function parameter count")?;
        for param in &action.params {
            self.write_string(param)?;
        }
        self.write_u16_len(action.actions.len(), "function body length")?;
        self.output.write_all(action.actions)?;
        Ok(())
    }

    fn write_define_function_2(&mut self, action: &DefineFunction2<'_>) -> Result<()> {
        let len = action.name.len()
            + 1
            + 3
            + action
                .params
                .iter()
                .map(|p| p.name.len() + 2)
                .sum::<usize>()
            + 4;
        self.write_action_header(OpCode::DefineFunction2, len)?;
        self.write_string(action.name)?;
        self.write_u16_len(action.params.len(), "function parameter count")?;
        self.write_u8(action.register_count)?;
        self.write_u16(action.flags.bits())?;
        for param in &action.params {
            self.write_u8(param.register_index.map(|n| n.get()).unwrap_or_default())?;
            self.write_string(param.name)?;
        }
        self.write_u16_len(action.actions.len(), "function body length")?;
        self.output.write_all(action.actions)?;
        Ok(())
    }

    fn write_get_url(&mut self, action: &GetUrl<'_>) -> Result<()> {
        self.write_action_header(OpCode::GetUrl, action.url.len() + action.target.len() + 2)?;
        self.write_string(action.url)?;
        self.write_string(action.target)?;
        Ok(())
    }

    fn write_get_url_2(&mut self, action: GetUrl2) -> Result<()> {
        self.write_action_header(OpCode::GetUrl2, 1)?;
        self.write_u8(action.0.bits())?;
        Ok(())
    }

    fn write_goto_frame(&mut self, action: GotoFrame) -> Result<()> {
        self.write_action_header(OpCode::GotoFrame, 2)?;
        self.write_u16(action.frame)?;
        Ok(())
    }

    fn write_goto_frame_2(&mut self, action: GotoFrame2) -> Result<()> {
        if action.scene_offset != 0 {
            self.write_action_header(OpCode::GotoFrame2, 3)?;
            self.write_u8(if action.set_playing { 0b11 } else { 0b10 })?;
            self.write_u16(action.scene_offset)?;
        } else {
            self.write_action_header(OpCode::GotoFrame2, 1)?;
            self.write_u8(if action.set_playing { 0b01 } else { 0b00 })?;
        }
        Ok(())
    }

    fn write_goto_label(&mut self, action: &GotoLabel<'_>) -> Result<()> {
        self.write_action_header(OpCode::GotoLabel, action.label.len() + 1)?;
        self.write_string(action.label)?;
        Ok(())
    }

    fn write_if(&mut self, action: If) -> Result<()> {
        self.write_action_header(OpCode::If, 2)?;
        self.write_i16(action.offset)?;
        Ok(())
    }

    fn write_jump(&mut self, action: Jump) -> Result<()> {
        self.write_action_header(OpCode::Jump, 2)?;
        self.write_i16(action.offset)?;
        Ok(())
    }

    fn write_push_raw(&mut self, action: &PushValues<'_>) -> Result<()> {
        let raw = action.as_strict_slice();
        self.write_action_header(OpCode::Push, raw.len())?;
        self.output.write_all(raw)?;
        Ok(())
    }

    pub fn write_push(&mut self, values: &[Value<'_>]) -> Result<()> {
        let len = values
            .iter()
            .map(|v| match *v {
                Value::Str(string) => string.len() + 2,
                Value::Null | Value::Undefined => 1,
                Value::Register(_) | Value::Bool(_) => 2,
                Value::Double(_) => 9,
                Value::Float(_) | Value::Int(_) => 5,
                Value::ConstantPool(v) if v < 256 => 2,
                Value::ConstantPool(_) => 3,
                Value::Invalid { .. } => 1,
            })
            .sum();

        self.write_action_header(OpCode::Push, len)?;
        for value in values {
            self.write_push_value(value)?;
        }
        Ok(())
    }

    fn write_push_value(&mut self, value: &Value<'_>) -> Result<()> {
        match *value {
            Value::Str(string) => {
                self.write_u8(0)?;
                self.write_string(string)?;
            }
            Value::Float(v) => {
                self.write_u8(1)?;
                self.write_f32(v)?;
            }
            Value::Null => {
                self.write_u8(2)?;
            }
            Value::Undefined => {
                self.write_u8(3)?;
            }
            Value::Register(v) => {
                self.write_u8(4)?;
                self.write_u8(v)?;
            }
            Value::Bool(v) => {
                self.write_u8(5)?;
                self.write_u8(v as u8)?;
            }
            Value::Double(v) => {
                self.write_u8(6)?;
                self.write_f64_me(v)?;
            }
            Value::Int(v) => {
                self.write_u8(7)?;
                self.write_i32(v)?;
            }
            Value::ConstantPool(v) if v < 256 => {
                self.write_u8(8)?;
                self.write_u8(v as u8)?;
            }
            Value::ConstantPool(v) => {
                self.write_u8(9)?;
                self.write_u16(v)?;
            }
            Value::Invalid { kind } => self.write_u8(kind)?,
        };
        Ok(())
    }

    fn write_set_target(&mut self, action: &SetTarget<'_>) -> Result<()> {
        self.write_action_header(OpCode::SetTarget, action.target.len() + 1)?;
        self.write_string(action.target)?;
        Ok(())
    }

    fn write_store_register(&mut self, action: StoreRegister) -> Result<()> {
        self.write_action_header(OpCode::StoreRegister, 1)?;
        self.write_u8(action.register)?;
        Ok(())
    }

    fn write_try(&mut self, action: &Try<'_>) -> Result<()> {
        let len = 7 + if let Some((CatchVar::Var(name), _)) = action.catch_body {
            name.len() + 1
        } else {
            1
        };
        self.write_action_header(OpCode::Try, len)?;

        let mut flags = TryFlags::empty();
        flags.set(TryFlags::CATCH_BLOCK, action.catch_body.is_some());
        flags.set(TryFlags::FINALLY_BLOCK, action.finally_body.is_some());
        flags.set(
            TryFlags::CATCH_IN_REGISTER,
            matches!(action.catch_body, Some((CatchVar::Register(_), _))),
        );
        self.write_u8(flags.bits())?;

        let try_size = action.try_body.len();
        self.write_u16_len(try_size, "try body length")?;

        let catch_size = action
            .catch_body
            .as_ref()
            .map_or(0, |(_, catch_body)| catch_body.len());
        self.write_u16_len(catch_size, "catch body length")?;

        let finally_size = action
            .finally_body
            .map_or(0, |finally_body| finally_body.len());
        self.write_u16_len(finally_size, "finally body length")?;

        match action.catch_body {
            Some((CatchVar::Var(name), _)) => self.write_string(name)?,
            Some((CatchVar::Register(i), _)) => self.write_u8(i)?,
            None => self.write_u8(0)?,
        }

        self.output.write_all(action.try_body)?;

        if let Some((_, catch_body)) = action.catch_body {
            self.output.write_all(catch_body)?;
        }

        if let Some(finally_body) = action.finally_body {
            self.output.write_all(finally_body)?;
        }
        Ok(())
    }

    fn write_wait_for_frame(&mut self, action: WaitForFrame) -> Result<()> {
        self.write_action_header(OpCode::WaitForFrame, 3)?;
        self.write_u16(action.frame)?;
        self.write_u8(action.num_actions_to_skip)?;
        Ok(())
    }

    fn write_wait_for_frame_2(&mut self, action: WaitForFrame2) -> Result<()> {
        self.write_action_header(OpCode::WaitForFrame2, 1)?;
        self.write_u8(action.num_actions_to_skip)?;
        Ok(())
    }

    fn write_with(&mut self, action: &With<'_>) -> Result<()> {
        self.write_action_header(OpCode::With, 2)?;
        self.write_u16_len(action.actions.len(), "with body length")?;
        self.output.write_all(action.actions)?;
        Ok(())
    }

    fn write_unknown(&mut self, action: &Unknown<'_>) -> Result<()> {
        self.write_opcode_and_length(action.opcode, action.data.len())?;
        self.output.write_all(action.data)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_data;

    #[test]
    fn write_action() {
        for (_swf_version, action, expected_bytes) in test_data::avm1_tests() {
            let mut written_bytes = Vec::new();
            Writer::new(&mut written_bytes)
                .write_action(&action)
                .unwrap();
            assert_eq!(
                written_bytes, expected_bytes,
                "Error writing action.\nTag:\n{action:?}\n\nWrote:\n{written_bytes:?}\n\nExpected:\n{expected_bytes:?}",
            );
        }
    }

    #[test]
    fn write_push() {
        for (_swf_version, values, expected_bytes) in test_data::avm1_push_tests() {
            let mut written_bytes = Vec::new();
            Writer::new(&mut written_bytes).write_push(&values).unwrap();
            assert_eq!(
                written_bytes, expected_bytes,
                "Error writing push values.\nTag:\nPush({values:?})\n\nWrote:\n{written_bytes:?}\n\nExpected:\n{expected_bytes:?}",
            );
        }
    }

    fn write(action: &Action<'_>) -> Result<Vec<u8>> {
        let mut written_bytes = Vec::new();
        Writer::new(&mut written_bytes).write_action(action)?;
        Ok(written_bytes)
    }

    fn assert_action_too_long(action: &Action<'_>, expected_message: &str) {
        let err = write(action).expect_err("writing an oversized action should fail");
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
        assert_eq!(err.to_string(), expected_message);
    }

    #[test]
    fn write_action_max_length() {
        let data = vec![0; u16::MAX as usize];
        let bytes = write(&Action::Unknown(Unknown {
            opcode: 0x80,
            data: &data,
        }))
        .unwrap();
        assert_eq!(bytes[..3], [0x80, 0xFF, 0xFF]);
        assert_eq!(bytes.len(), 3 + u16::MAX as usize);
    }

    #[test]
    fn write_action_too_long() {
        let data = vec![0; u16::MAX as usize + 1];
        assert_action_too_long(
            &Action::Unknown(Unknown {
                opcode: 0x80,
                data: &data,
            }),
            "action length 65536 does not fit in 16 bits",
        );
    }

    #[test]
    fn write_push_too_long() {
        let mut written_bytes = Vec::new();
        let mut writer = Writer::new(&mut written_bytes);

        let string = "a".repeat(u16::MAX as usize - 1);

        let err = writer
            .write_push(&[Value::Str(string.as_str().into())])
            .expect_err("writing an oversized action should fail");
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
        assert_eq!(
            err.to_string(),
            "action length 65536 does not fit in 16 bits"
        );
    }

    #[test]
    fn write_constant_pool_too_long() {
        let mut written_bytes = Vec::new();
        let mut writer = Writer::new(&mut written_bytes);

        let strings = vec!["".into(); u16::MAX as usize - 1];
        let err = writer
            .write_constant_pool(&strings)
            .expect_err("writing an oversized action should fail");
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
        assert_eq!(
            err.to_string(),
            "action length 65536 does not fit in 16 bits"
        );
    }

    #[test]
    fn write_define_function_body_too_long() {
        let actions = vec![0; u16::MAX as usize + 1];
        assert_action_too_long(
            &Action::DefineFunction(DefineFunction {
                name: "".into(),
                params: vec![],
                actions: &actions,
            }),
            "function body length 65536 does not fit in 16 bits",
        );
    }

    #[test]
    fn write_define_function_2_body_too_long() {
        let actions = vec![0; u16::MAX as usize + 1];
        assert_action_too_long(
            &Action::DefineFunction2(DefineFunction2 {
                name: "".into(),
                register_count: 0,
                params: vec![],
                flags: FunctionFlags::empty(),
                actions: &actions,
            }),
            "function body length 65536 does not fit in 16 bits",
        );
    }

    #[test]
    fn write_try_bodies_too_long() {
        let body = vec![0; u16::MAX as usize + 1];
        assert_action_too_long(
            &Action::Try(Try {
                try_body: &body,
                catch_body: None,
                finally_body: None,
            }),
            "try body length 65536 does not fit in 16 bits",
        );
        assert_action_too_long(
            &Action::Try(Try {
                try_body: &[],
                catch_body: Some((CatchVar::Register(0), &body)),
                finally_body: None,
            }),
            "catch body length 65536 does not fit in 16 bits",
        );
        assert_action_too_long(
            &Action::Try(Try {
                try_body: &[],
                catch_body: None,
                finally_body: Some(&body),
            }),
            "finally body length 65536 does not fit in 16 bits",
        );
    }

    #[test]
    fn write_with_max_length() {
        let actions = vec![0; u16::MAX as usize];
        let bytes = write(&Action::With(With { actions: &actions })).unwrap();
        assert_eq!(bytes[..5], [0x94, 0x02, 0x00, 0xFF, 0xFF]);
        assert_eq!(bytes.len(), 5 + u16::MAX as usize);
    }

    #[test]
    fn write_with_body_too_long() {
        let actions = vec![0; u16::MAX as usize + 1];
        assert_action_too_long(
            &Action::With(With { actions: &actions }),
            "with body length 65536 does not fit in 16 bits",
        );
    }
}
