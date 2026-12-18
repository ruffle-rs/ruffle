//! Pixel bender bytecode parsing code.
//! This is heavily based on https://github.com/jamesward/pbjas and https://github.com/HaxeFoundation/format/tree/master/format/pbj

use byteorder::{BigEndian, LittleEndian, ReadBytesExt};
use num_traits::FromPrimitive;
use std::{
    any::Any,
    fmt::{Debug, Display, Formatter},
    io::Read,
    sync::Arc,
};
use thiserror::Error;

/// The name of a special parameter, which gets automatically filled in with the coordinates
/// of the pixel being processed.
pub const OUT_COORD_NAME: &str = "_OutCoord";

#[derive(Clone, Debug)]
pub struct PixelBenderShaderHandle(pub Arc<dyn PixelBenderShaderImpl>);

impl PartialEq for PixelBenderShaderHandle {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

pub trait PixelBenderShaderImpl: Any + Debug {
    fn parsed_shader(&self) -> &PixelBenderShader;
}

#[derive(Debug, Error)]
pub enum PixelBenderParsingError {
    #[error("Invalid conditional register kind")]
    InvalidConditionalKind,

    #[error("Incompatible register kinds")]
    IncompatibleRegisterKinds,

    #[error("Unsupported register kinds for opcode")]
    UnsupportedRegisterKinds,

    #[error("Missing output parameter")]
    MissingOutputParameter,

    #[error("Unknown opcode: {0}")]
    UnknownOpcode(u8),

    #[error("Unexpected meta type: {0}")]
    UnexpectedMetaType(u8),

    #[error("Unexpected param type: {0}")]
    UnexpectedParamType(u8),

    #[error("Non-zero padding")]
    NonZeroPadding,

    #[error("Invalid mask: {0}")]
    InvalidMask(u8),

    #[error("Invalid matrix operand")]
    InvalidMatrixOperand,

    #[error("Tried to apply metadata to a texture parameter")]
    MetadataOnTextureParameter,

    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),

    #[error("UTF-8 error: {0}")]
    Utf8Error(#[from] std::string::FromUtf8Error),
}

type Result<T> = core::result::Result<T, PixelBenderParsingError>;

macro_rules! pixel_bender_type_with_opcode {
    (
        pub enum $type_enum:ident : $opcode_enum:ident {
            $( $name:ident($($data:tt)*) = $opcode:expr, )*
        }
    ) => {
        #[repr(u8)]
        #[derive(Debug, Clone, PartialEq)]
        pub enum $type_enum {
            $(
                $name($($data)*) = $opcode,
            )*
        }

        #[derive(num_derive::FromPrimitive, Debug, PartialEq, Clone, Copy)]
        pub enum $opcode_enum {
            $(
                $name = $opcode,
            )*
        }
    };
}

pixel_bender_type_with_opcode! {
    pub enum PixelBenderType : PixelBenderTypeOpcode {
        TFloat(f32) = 0x1,
        TFloat2(f32, f32) = 0x2,
        TFloat3(f32, f32, f32) = 0x3,
        TFloat4(f32, f32, f32, f32) = 0x4,
        TFloat2x2([f32; 4]) = 0x5,
        TFloat3x3([f32; 9]) = 0x6,
        TFloat4x4([f32; 16]) = 0x7,
        TInt(i16) = 0x8,
        TInt2(i16, i16) = 0x9,
        TInt3(i16, i16, i16) = 0xA,
        TInt4(i16, i16, i16, i16) = 0xB,
        TString(String) = 0xC,
        // NOTE: Boolean parameters are just ints, you can provide any int value
        //   as a boolean and it will be passed as-is to the shader.
        TBool(i16) = 0xD,
        TBool2(i16, i16) = 0xE,
        TBool3(i16, i16, i16) = 0xF,
        TBool4(i16, i16, i16, i16) = 0x10,
    }
}

#[derive(Debug, PartialEq, Eq, Copy, Clone, PartialOrd, Ord)]
pub enum PixelBenderRegChannel {
    R = 0,
    G = 1,
    B = 2,
    A = 3,
    M2x2 = 4,
    M3x3 = 5,
    M4x4 = 6,
}

impl PixelBenderRegChannel {
    pub const RG: [PixelBenderRegChannel; 2] = [PixelBenderRegChannel::R, PixelBenderRegChannel::G];
    pub const RGB: [PixelBenderRegChannel; 3] = [
        PixelBenderRegChannel::R,
        PixelBenderRegChannel::G,
        PixelBenderRegChannel::B,
    ];
    pub const RGBA: [PixelBenderRegChannel; 4] = [
        PixelBenderRegChannel::R,
        PixelBenderRegChannel::G,
        PixelBenderRegChannel::B,
        PixelBenderRegChannel::A,
    ];
}

#[derive(Debug, PartialEq, Clone)]
pub struct PixelBenderReg {
    pub index: u32,
    pub channels: Vec<PixelBenderRegChannel>,
    pub kind: PixelBenderRegKind,
}

impl PixelBenderReg {
    pub fn is_scalar(&self) -> bool {
        self.channels.len() == 1
            && !matches!(
                self.channels[0],
                PixelBenderRegChannel::M2x2
                    | PixelBenderRegChannel::M3x3
                    | PixelBenderRegChannel::M4x4
            )
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum PixelBenderRegKind {
    Float,
    Int,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum PixelBenderParamQualifier {
    Input = 1,
    Output = 2,
}

impl PixelBenderParamQualifier {
    pub fn from_u8(v: u8) -> Self {
        if v == 2 { Self::Output } else { Self::Input }
    }
}

impl Display for PixelBenderTypeOpcode {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            match self {
                PixelBenderTypeOpcode::TFloat => "float",
                PixelBenderTypeOpcode::TFloat2 => "float2",
                PixelBenderTypeOpcode::TFloat3 => "float3",
                PixelBenderTypeOpcode::TFloat4 => "float4",
                PixelBenderTypeOpcode::TFloat2x2 => "matrix2x2",
                PixelBenderTypeOpcode::TFloat3x3 => "matrix3x3",
                PixelBenderTypeOpcode::TFloat4x4 => "matrix4x4",
                PixelBenderTypeOpcode::TInt => "int",
                PixelBenderTypeOpcode::TInt2 => "int2",
                PixelBenderTypeOpcode::TInt3 => "int3",
                PixelBenderTypeOpcode::TInt4 => "int4",
                PixelBenderTypeOpcode::TString => "string",
                PixelBenderTypeOpcode::TBool => "bool",
                PixelBenderTypeOpcode::TBool2 => "bool2",
                PixelBenderTypeOpcode::TBool3 => "bool3",
                PixelBenderTypeOpcode::TBool4 => "bool4",
            }
        )
    }
}

#[derive(num_derive::FromPrimitive, Debug, PartialEq, Clone, Copy)]
pub enum Opcode {
    Nop = 0x0,
    Add = 0x1,
    Sub = 0x2,
    Mul = 0x3,
    Rcp = 0x4,
    Div = 0x5,
    Atan2 = 0x6,
    Pow = 0x7,
    Mod = 0x8,
    Min = 0x9,
    Max = 0xA,
    Step = 0xB,
    Sin = 0xC,
    Cos = 0xD,
    Tan = 0xE,
    Asin = 0xF,
    Acos = 0x10,
    Atan = 0x11,
    Exp = 0x12,
    Exp2 = 0x13,
    Log = 0x14,
    Log2 = 0x15,
    Sqrt = 0x16,
    RSqrt = 0x17,
    Abs = 0x18,
    Sign = 0x19,
    Floor = 0x1A,
    Ceil = 0x1B,
    Fract = 0x1C,
    Mov = 0x1D,
    FloatToInt = 0x1E,
    IntToFloat = 0x1F,
    MatMatMul = 0x20,
    VecMatMul = 0x21,
    MatVecMul = 0x22,
    Normalize = 0x23,
    Length = 0x24,
    Distance = 0x25,
    DotProduct = 0x26,
    CrossProduct = 0x27,
    Equal = 0x28,
    NotEqual = 0x29,
    LessThan = 0x2A,
    LessThanEqual = 0x2B,
    LogicalNot = 0x2C,
    LogicalAnd = 0x2D,
    LogicalOr = 0x2E,
    LogicalXor = 0x2F,
    SampleNearest = 0x30,
    SampleLinear = 0x31,
    LoadIntOrFloat = 0x32,
    Select = 0x33,
    If = 0x34,
    Else = 0x35,
    EndIf = 0x36,
    FloatToBool = 0x37,
    BoolToFloat = 0x38,
    IntToBool = 0x39,
    BoolToInt = 0x3A,
    VectorEqual = 0x3B,
    VectorNotEqual = 0x3C,
    BoolAny = 0x3D,
    BoolAll = 0x3E,
    PBJMeta1 = 0xA0,
    PBJParam = 0xA1,
    PBJMeta2 = 0xA2,
    PBJParamTexture = 0xA3,
    Name = 0xA4,
    Version = 0xA5,
}

#[derive(Debug, PartialEq, Clone)]
pub enum Operation {
    Nop,
    Normal {
        opcode: Opcode,
        dst: PixelBenderReg,
        src: PixelBenderReg,
    },
    LoadInt {
        dst: PixelBenderReg,
        val: i32,
    },
    LoadFloat {
        dst: PixelBenderReg,
        val: f32,
    },
    If {
        src: PixelBenderReg,
    },
    SampleNearest {
        dst: PixelBenderReg,
        src: PixelBenderReg,
        tf: u8,
    },
    SampleLinear {
        dst: PixelBenderReg,
        src: PixelBenderReg,
        tf: u8,
    },
    Else,
    EndIf,
    Select {
        src1: PixelBenderReg,
        src2: PixelBenderReg,
        condition: PixelBenderReg,
        dst: PixelBenderReg,
    },
}

#[derive(Debug, PartialEq, Clone)]
pub struct PixelBenderShader {
    pub name: String,
    pub version: i32,
    pub params: Vec<PixelBenderParam>,
    pub metadata: Vec<PixelBenderMetadata>,
    pub operations: Vec<Operation>,
}

impl PixelBenderShader {
    pub fn output_reg(&self) -> Option<(&PixelBenderReg, PixelBenderTypeOpcode)> {
        for param in self.params.iter().rev() {
            if let PixelBenderParam::Normal {
                qualifier: PixelBenderParamQualifier::Output,
                reg,
                param_type,
                ..
            } = param
            {
                return Some((reg, *param_type));
            }
        }
        None
    }

    pub fn output_channels(&self) -> Option<usize> {
        self.output_reg().map(|(reg, _)| reg.channels.len())
    }
}

#[derive(Debug, PartialEq, Clone)]
pub enum PixelBenderParam {
    Normal {
        qualifier: PixelBenderParamQualifier,
        param_type: PixelBenderTypeOpcode,
        reg: PixelBenderReg,
        name: String,
        metadata: Vec<PixelBenderMetadata>,
    },
    Texture {
        index: u8,
        channels: u8,
        name: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct PixelBenderMetadata {
    pub key: String,
    pub value: PixelBenderType,
    pub is_meta2: bool,
}

/// Parses PixelBender bytecode
pub fn parse_shader(mut data: &[u8], validate: bool) -> Result<PixelBenderShader> {
    let mut shader = PixelBenderShader {
        name: String::new(),
        version: 0,
        params: Vec::new(),
        metadata: Vec::new(),
        operations: Vec::new(),
    };
    let data = &mut data;
    let mut metadata = Vec::new();
    while !data.is_empty() {
        read_op(data, validate, &mut shader, &mut metadata)?;
    }
    // Any metadata left in the vec is associated with our final parameter.
    apply_metadata(&mut shader, &mut metadata)?;

    if validate && shader.output_channels().is_none() {
        return Err(PixelBenderParsingError::MissingOutputParameter);
    }

    Ok(shader)
}

const CHANNELS: [PixelBenderRegChannel; 7] = [
    PixelBenderRegChannel::R,
    PixelBenderRegChannel::G,
    PixelBenderRegChannel::B,
    PixelBenderRegChannel::A,
    PixelBenderRegChannel::M2x2,
    PixelBenderRegChannel::M3x3,
    PixelBenderRegChannel::M4x4,
];

fn read_src_reg(val: u32, size: u8) -> PixelBenderReg {
    let swizzle = val >> 16;
    let mut channels = Vec::new();
    for i in 0..size {
        channels.push(CHANNELS[((swizzle >> (6 - i * 2)) & 3) as usize])
    }

    let kind = if val & 0x8000 != 0 {
        PixelBenderRegKind::Int
    } else {
        PixelBenderRegKind::Float
    };

    PixelBenderReg {
        // Mask off the 0x8000 bit
        index: val & 0x7FFF,
        channels,
        kind,
    }
}

fn read_matrix_reg(val: u16, mask: u8) -> PixelBenderReg {
    read_reg(val, vec![CHANNELS[(mask + 3) as usize]])
}

fn read_dst_reg(val: u16, mask: u8) -> PixelBenderReg {
    let mut channels = Vec::new();
    if mask & 0x8 != 0 {
        channels.push(PixelBenderRegChannel::R);
    }
    if mask & 0x4 != 0 {
        channels.push(PixelBenderRegChannel::G);
    }
    if mask & 0x2 != 0 {
        channels.push(PixelBenderRegChannel::B);
    }
    if mask & 0x1 != 0 {
        channels.push(PixelBenderRegChannel::A);
    }

    read_reg(val, channels)
}

fn read_reg(val: u16, channels: Vec<PixelBenderRegChannel>) -> PixelBenderReg {
    let kind = if val & 0x8000 != 0 {
        PixelBenderRegKind::Int
    } else {
        PixelBenderRegKind::Float
    };

    PixelBenderReg {
        // Mask off the 0x8000 bit
        index: (val & 0x7FFF) as u32,
        channels,
        kind,
    }
}

fn read_op<R: Read>(
    data: &mut R,
    validate: bool,
    shader: &mut PixelBenderShader,
    metadata: &mut Vec<PixelBenderMetadata>,
) -> Result<()> {
    let raw = data.read_u8()?;
    let opcode = Opcode::from_u8(raw).ok_or(PixelBenderParsingError::UnknownOpcode(raw))?;
    match opcode {
        Opcode::Nop => {
            if data.read_u32::<LittleEndian>()? != 0 || data.read_u16::<LittleEndian>()? != 0 {
                return Err(PixelBenderParsingError::NonZeroPadding);
            }
            shader.operations.push(Operation::Nop);
        }
        Opcode::PBJMeta1 | Opcode::PBJMeta2 => {
            let meta_type = data.read_u8()?;
            let meta_key = read_string(data)?;
            let meta_value = read_value(
                data,
                PixelBenderTypeOpcode::from_u8(meta_type)
                    .ok_or(PixelBenderParsingError::UnexpectedMetaType(meta_type))?,
            )?;
            metadata.push(PixelBenderMetadata {
                key: meta_key,
                value: meta_value,
                is_meta2: matches!(opcode, Opcode::PBJMeta2),
            });
        }
        Opcode::PBJParam => {
            let qualifier = data.read_u8()?;
            let param_type = data.read_u8()?;
            let reg = data.read_u16::<LittleEndian>()?;
            let mask = data.read_u8()?;
            let name = read_string(data)?;

            let param_type = PixelBenderTypeOpcode::from_u8(param_type)
                .ok_or(PixelBenderParsingError::UnexpectedParamType(param_type))?;

            // Note - we deviate from Haxe's parser code here. We check that the provided mask value
            // is as expected, but we then construct a Matrix channel register as the dest reg,
            // which helps our naga-pixelbender backend.
            let dst_reg = match param_type {
                PixelBenderTypeOpcode::TFloat2x2 => {
                    if mask != 2 {
                        return Err(PixelBenderParsingError::InvalidMask(mask));
                    }
                    PixelBenderReg {
                        index: reg as u32,
                        channels: vec![PixelBenderRegChannel::M2x2],
                        kind: PixelBenderRegKind::Float,
                    }
                }
                PixelBenderTypeOpcode::TFloat3x3 => {
                    if mask != 3 {
                        return Err(PixelBenderParsingError::InvalidMask(mask));
                    }
                    PixelBenderReg {
                        index: reg as u32,
                        channels: vec![PixelBenderRegChannel::M3x3],
                        kind: PixelBenderRegKind::Float,
                    }
                }
                PixelBenderTypeOpcode::TFloat4x4 => {
                    if mask != 4 {
                        return Err(PixelBenderParsingError::InvalidMask(mask));
                    }
                    PixelBenderReg {
                        index: reg as u32,
                        channels: vec![PixelBenderRegChannel::M4x4],
                        kind: PixelBenderRegKind::Float,
                    }
                }
                _ => {
                    if mask >> 4 != 0 {
                        return Err(PixelBenderParsingError::InvalidMask(mask));
                    }
                    read_dst_reg(reg, mask)
                }
            };

            let qualifier = PixelBenderParamQualifier::from_u8(qualifier);
            apply_metadata(shader, metadata)?;

            shader.params.push(PixelBenderParam::Normal {
                qualifier,
                param_type,
                reg: dst_reg,
                name,
                metadata: Vec::new(),
            })
        }
        Opcode::PBJParamTexture => {
            let index = data.read_u8()?;
            let channels = data.read_u8()?;
            let name = read_string(data)?;
            apply_metadata(shader, metadata)?;

            shader.params.push(PixelBenderParam::Texture {
                index,
                channels,
                name,
            });
        }
        Opcode::Name => {
            let len = data.read_u16::<LittleEndian>()?;
            let mut string_bytes = vec![0; len as usize];
            data.read_exact(&mut string_bytes)?;
            shader.name = String::from_utf8(string_bytes)?;
        }
        Opcode::Version => {
            shader.version = data.read_i32::<LittleEndian>()?;
        }
        Opcode::If => {
            skip_padding(data, 3)?;
            let src = data.read_u24::<LittleEndian>()?;
            skip_padding(data, 1)?;
            let src_reg = read_src_reg(src, 1);

            if validate && src_reg.kind == PixelBenderRegKind::Float {
                return Err(PixelBenderParsingError::InvalidConditionalKind);
            }

            shader.operations.push(Operation::If { src: src_reg });
        }
        Opcode::Else => {
            skip_padding(data, 7)?;
            shader.operations.push(Operation::Else);
        }
        Opcode::EndIf => {
            skip_padding(data, 7)?;
            shader.operations.push(Operation::EndIf);
        }
        Opcode::LoadIntOrFloat => {
            let dst = data.read_u16::<LittleEndian>()?;
            let mask = data.read_u8()?;
            if mask & 0xF != 0 {
                return Err(PixelBenderParsingError::InvalidMask(mask));
            }
            let dst_reg = read_dst_reg(dst, mask >> 4);
            match dst_reg.kind {
                PixelBenderRegKind::Float => {
                    let val = read_float(data)?;
                    shader
                        .operations
                        .push(Operation::LoadFloat { dst: dst_reg, val })
                }
                PixelBenderRegKind::Int => {
                    let val = data.read_i32::<LittleEndian>()?;
                    shader
                        .operations
                        .push(Operation::LoadInt { dst: dst_reg, val })
                }
            }
        }
        Opcode::SampleNearest | Opcode::SampleLinear => {
            let dst = data.read_u16::<LittleEndian>()?;
            let mask = data.read_u8()?;
            let src = data.read_u24::<LittleEndian>()?;
            let tf = data.read_u8()?;

            let dst_reg = read_dst_reg(dst, mask >> 4);
            let src_reg = read_src_reg(src, 2);

            match opcode {
                Opcode::SampleNearest => shader.operations.push(Operation::SampleNearest {
                    dst: dst_reg,
                    src: src_reg,
                    tf,
                }),
                Opcode::SampleLinear => shader.operations.push(Operation::SampleLinear {
                    dst: dst_reg,
                    src: src_reg,
                    tf,
                }),
                _ => unreachable!(),
            }
        }
        Opcode::Select => {
            let dst = data.read_u16::<LittleEndian>()?;
            let mask = data.read_u8()?;
            if mask & 0xF != 0 {
                return Err(PixelBenderParsingError::InvalidMask(mask));
            }
            let dst_reg = read_dst_reg(dst, mask >> 4);

            let condition = data.read_u24::<LittleEndian>()?;
            skip_padding(data, 1)?;
            let condition_reg = read_src_reg(condition, 1);

            let src1 = data.read_u24::<LittleEndian>()?;
            skip_padding(data, 1)?;
            let src_reg1 = read_src_reg(src1, 1);

            let src2 = data.read_u24::<LittleEndian>()?;
            skip_padding(data, 1)?;
            let src_reg2 = read_src_reg(src2, 1);

            if validate {
                if condition_reg.kind == PixelBenderRegKind::Float {
                    return Err(PixelBenderParsingError::InvalidConditionalKind);
                }

                if dst_reg.kind != src_reg1.kind || src_reg1.kind != src_reg2.kind {
                    return Err(PixelBenderParsingError::IncompatibleRegisterKinds);
                }
            }

            shader.operations.push(Operation::Select {
                condition: condition_reg,
                src1: src_reg1,
                src2: src_reg2,
                dst: dst_reg,
            });
        }
        _ => {
            let dst = data.read_u16::<LittleEndian>()?;
            let mut mask = data.read_u8()?;
            let size = (mask & 0x3) + 1;
            let matrix = (mask >> 2) & 3;
            let src = data.read_u24::<LittleEndian>()?;

            skip_padding(data, 1)?;
            mask >>= 4;

            let op = if matrix != 0 {
                if src >> 16 != 0 || size != 1 {
                    return Err(PixelBenderParsingError::InvalidMatrixOperand);
                }
                let dst = if mask == 0 {
                    read_matrix_reg(dst, matrix)
                } else {
                    read_dst_reg(dst, mask)
                };
                Operation::Normal {
                    opcode,
                    dst,
                    src: read_matrix_reg(src as u16, matrix),
                }
            } else {
                let dst = read_dst_reg(dst, mask);
                let src = read_src_reg(src, size);
                Operation::Normal { opcode, dst, src }
            };

            if validate {
                validate_op(&op)?;
            }
            shader.operations.push(op);
        }
    };
    Ok(())
}

fn validate_op(op: &Operation) -> Result<()> {
    match op {
        Operation::Normal {
            opcode: Opcode::Ceil | Opcode::Sign,
            dst,
            src,
        } if dst.kind != PixelBenderRegKind::Float || src.kind != PixelBenderRegKind::Float => {
            return Err(PixelBenderParsingError::UnsupportedRegisterKinds);
        }
        _ => {}
    };

    Ok(())
}

fn read_string<R: Read>(data: &mut R) -> Result<String> {
    let mut string = String::new();
    let mut b = data.read_u8()?;
    while b != 0 {
        string.push(b as char);
        b = data.read_u8()?;
    }
    Ok(string)
}

fn read_float<R: Read>(data: &mut R) -> Result<f32> {
    Ok(data.read_f32::<BigEndian>()?)
}

fn read_value<R: Read>(data: &mut R, opcode: PixelBenderTypeOpcode) -> Result<PixelBenderType> {
    match opcode {
        PixelBenderTypeOpcode::TFloat => Ok(PixelBenderType::TFloat(read_float(data)?)),
        PixelBenderTypeOpcode::TFloat2 => Ok(PixelBenderType::TFloat2(
            read_float(data)?,
            read_float(data)?,
        )),
        PixelBenderTypeOpcode::TFloat3 => Ok(PixelBenderType::TFloat3(
            read_float(data)?,
            read_float(data)?,
            read_float(data)?,
        )),
        PixelBenderTypeOpcode::TFloat4 => Ok(PixelBenderType::TFloat4(
            read_float(data)?,
            read_float(data)?,
            read_float(data)?,
            read_float(data)?,
        )),
        PixelBenderTypeOpcode::TFloat2x2 => Ok(PixelBenderType::TFloat2x2([
            read_float(data)?,
            read_float(data)?,
            read_float(data)?,
            read_float(data)?,
        ])),
        PixelBenderTypeOpcode::TFloat3x3 => {
            let mut floats: [f32; 9] = [0.0; 9];
            for float in &mut floats {
                *float = read_float(data)?;
            }
            Ok(PixelBenderType::TFloat3x3(floats))
        }
        PixelBenderTypeOpcode::TFloat4x4 => {
            let mut floats: [f32; 16] = [0.0; 16];
            for float in &mut floats {
                *float = read_float(data)?;
            }
            Ok(PixelBenderType::TFloat4x4(floats))
        }
        PixelBenderTypeOpcode::TInt => Ok(PixelBenderType::TInt(data.read_i16::<LittleEndian>()?)),
        PixelBenderTypeOpcode::TInt2 => Ok(PixelBenderType::TInt2(
            data.read_i16::<LittleEndian>()?,
            data.read_i16::<LittleEndian>()?,
        )),
        PixelBenderTypeOpcode::TInt3 => Ok(PixelBenderType::TInt3(
            data.read_i16::<LittleEndian>()?,
            data.read_i16::<LittleEndian>()?,
            data.read_i16::<LittleEndian>()?,
        )),
        PixelBenderTypeOpcode::TInt4 => Ok(PixelBenderType::TInt4(
            data.read_i16::<LittleEndian>()?,
            data.read_i16::<LittleEndian>()?,
            data.read_i16::<LittleEndian>()?,
            data.read_i16::<LittleEndian>()?,
        )),
        PixelBenderTypeOpcode::TString => Ok(PixelBenderType::TString(read_string(data)?)),
        PixelBenderTypeOpcode::TBool => {
            Ok(PixelBenderType::TBool(data.read_i16::<LittleEndian>()?))
        }
        PixelBenderTypeOpcode::TBool2 => Ok(PixelBenderType::TBool2(
            data.read_i16::<LittleEndian>()?,
            data.read_i16::<LittleEndian>()?,
        )),
        PixelBenderTypeOpcode::TBool3 => Ok(PixelBenderType::TBool3(
            data.read_i16::<LittleEndian>()?,
            data.read_i16::<LittleEndian>()?,
            data.read_i16::<LittleEndian>()?,
        )),
        PixelBenderTypeOpcode::TBool4 => Ok(PixelBenderType::TBool4(
            data.read_i16::<LittleEndian>()?,
            data.read_i16::<LittleEndian>()?,
            data.read_i16::<LittleEndian>()?,
            data.read_i16::<LittleEndian>()?,
        )),
    }
}

fn skip_padding<R: Read>(data: &mut R, byte_count: u64) -> Result<()> {
    // Skip bytes without allocation and without needing Seek
    std::io::copy(&mut data.by_ref().take(byte_count), &mut std::io::sink())?;
    Ok(())
}

// The opcodes are laid out like this:
//
// ```
// PBJMeta1 (for overall program)
// PBJMeta1 (for overall program)
// PBJParam (param 1)
// ...
// PBJMeta1 (for param 1)
// PBJMeta1 (for param 1)
// ...
// PBJParam (param 2)
// ,,,
// PBJMeta2 (for param 2)
// ```
//
// The metadata associated with parameter is determined by all of the metadata opcodes
// that come after it and before the next parameter opcode. The metadata opcodes
// that come before all params are associated with the overall program.

fn apply_metadata(
    shader: &mut PixelBenderShader,
    metadata: &mut Vec<PixelBenderMetadata>,
) -> Result<()> {
    // Reset the accumulated metadata Vec - we will start accumulating metadata for the next param
    let metadata = std::mem::take(metadata);
    match shader.params.last_mut() {
        Some(PixelBenderParam::Normal { metadata: meta, .. }) => {
            *meta = metadata;
        }
        Some(_) => {
            if !metadata.is_empty() {
                return Err(PixelBenderParsingError::MetadataOnTextureParameter);
            }
        }
        None => {
            shader.metadata = metadata;
        }
    }
    Ok(())
}
