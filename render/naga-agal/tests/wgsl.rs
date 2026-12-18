use naga::{
    Module,
    valid::{Capabilities, ValidationFlags, Validator},
};
use naga_agal::{
    AgalError, Error, VertexAttributeFormat, agal_to_naga, extract_sampler_configs, parse_bytecode,
};

pub fn to_wgsl(module: &Module) -> String {
    let mut out = String::new();

    let mut validator = Validator::new(ValidationFlags::all(), Capabilities::all());
    let module_info = validator
        .validate(module)
        .unwrap_or_else(|e| panic!("Validation failed: {e}"));

    let mut writer =
        naga::back::wgsl::Writer::new(&mut out, naga::back::wgsl::WriterFlags::EXPLICIT_TYPES);

    writer.write(module, &module_info).expect("Writing failed");
    out
}

// Making this a macro gives us a better span in 'inta'
macro_rules! test_shader {
    ($shader:expr, $attrs:expr, $shader_type:expr $(,)?) => {
        let parsed = parse_bytecode(&$shader).unwrap();
        let module = agal_to_naga(&parsed, $attrs).unwrap();
        let output = to_wgsl(&module);
        insta::assert_snapshot!(output);
    };
}

#[test]
fn test_shaders() {
    test_shader!(
        // m44 op, va0, vc0
        // mov v0, va1
        [
            160, 1, 0, 0, 0, 161, 0, 24, 0, 0, 0, 0, 0, 15, 3, 0, 0, 0, 228, 0, 0, 0, 0, 0, 0, 0,
            228, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 15, 4, 1, 0, 0, 228, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0
        ],
        &[
            Some(VertexAttributeFormat::Float3),
            Some(VertexAttributeFormat::Float3),
            None,
            None,
            None,
            None,
            None,
            None,
        ],
        ShaderType::Vertex,
    );

    test_shader!(
        // mov op, va0
        // mov v0, va1
        [
            160, 1, 0, 0, 0, 161, 0, 0, 0, 0, 0, 0, 0, 15, 3, 0, 0, 0, 228, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 15, 4, 1, 0, 0, 228, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
        ],
        &[
            Some(VertexAttributeFormat::Float4),
            Some(VertexAttributeFormat::Float4),
            None,
            None,
            None,
            None,
            None,
            None,
        ],
        ShaderType::Vertex,
    );

    test_shader!(
        // mov oc, v0
        [
            160, 1, 0, 0, 0, 161, 1, 0, 0, 0, 0, 0, 0, 15, 3, 0, 0, 0, 228, 4, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0
        ],
        &[None, None, None, None, None, None, None, None],
        ShaderType::Fragment,
    );
}

#[test]
fn test_complex_raytrace() {
    const RAYTRACE_VERTEX: &[u8] = include!("raytrace_vertex.agal");
    const RAYTRACE_FRAGMENT: &[u8] = include!("raytrace_fragment.agal");

    test_shader!(
        RAYTRACE_VERTEX,
        &[
            Some(VertexAttributeFormat::Float4),
            None,
            None,
            None,
            None,
            None,
            None,
            None
        ],
        ShaderType::Vertex
    );

    test_shader!(
        RAYTRACE_FRAGMENT,
        &[None, None, None, None, None, None, None, None],
        ShaderType::Fragment
    );
}

#[test]
fn test_complex_fractal() {
    const FRACTAL_VERTEX: &[u8] = include!("fractal_vertex.agal");
    const FRACTAL_FRAGMENT: &[u8] = include!("fractal_fragment.agal");

    test_shader!(
        FRACTAL_VERTEX,
        &[
            Some(VertexAttributeFormat::Float2),
            Some(VertexAttributeFormat::Float2),
            None,
            None,
            None,
            None,
            None,
            None
        ],
        ShaderType::Vertex
    );

    test_shader!(
        FRACTAL_FRAGMENT,
        &[None, None, None, None, None, None, None, None],
        ShaderType::Fragment
    );
}

#[test]
fn test_relative_load() {
    // mov vt0, vc[va0.x+5]
    // mov vt1, vc[va1.y+6]
    // add op, vt0, vt1
    const RELATIVE_VERTEX: &[u8] = include!("relative_vertex.agal");

    test_shader!(
        RELATIVE_VERTEX,
        &[
            Some(VertexAttributeFormat::Float4),
            Some(VertexAttributeFormat::Float4),
            None,
            None,
            None,
            None,
            None,
            None
        ],
        ShaderType::Vertex
    );
}

#[test]
fn test_misc_opcodes() {
    // log vt0, va0
    // exp vt1, vt0
    // pow vt2, vt1, va0
    // sge vt3, vt2, va0
    // m33 vt4, vc0, vt3
    // m34 vt5, vc2, vt3
    // min vt6, vt5, vt4
    // rsq op, vt6
    const MISC_OPCODES_VERTEX: &[u8] = include!("misc_opcodes_vertex.agal");

    // ddx ft0, v0
    // ddy ft1, ft0
    // kil ft1.x
    // mov oc, ft0
    const MISC_OPCODES_FRAGMENT: &[u8] = include!("misc_opcodes_fragment.agal");

    test_shader!(
        MISC_OPCODES_VERTEX,
        &[
            Some(VertexAttributeFormat::Float4),
            Some(VertexAttributeFormat::Float4),
            Some(VertexAttributeFormat::Float4),
            Some(VertexAttributeFormat::Float4),
            Some(VertexAttributeFormat::Float4),
            Some(VertexAttributeFormat::Float4),
            Some(VertexAttributeFormat::Float4),
            Some(VertexAttributeFormat::Float4),
        ],
        ShaderType::Vertex
    );

    test_shader!(
        MISC_OPCODES_FRAGMENT,
        &[None, None, None, None, None, None, None, None],
        ShaderType::Fragment
    );
}

// ---- AGAL validation tests (audit findings C2, C3, C11) ----
// These programs are well-formed at the byte level, but contain
// out-of-range fields or unbalanced control flow. They used to panic
// during parsing or conversion; they must now return `Err`.

const OP_MOV: u32 = 0x00;
const OP_TEX: u32 = 0x28;
const OP_IFE: u32 = 0x1c;
const OP_ELS: u32 = 0x20;
const OP_EIF: u32 = 0x21;

const REG_ATTRIBUTE: u32 = 0;
const REG_CONSTANT: u32 = 1;
const REG_TEMPORARY: u32 = 2;
const REG_OUTPUT: u32 = 3;
const REG_VARYING: u32 = 4;
const REG_SAMPLER: u32 = 5;

const SHADER_VERTEX: u8 = 0;
const SHADER_FRAGMENT: u8 = 1;

fn dest_field(reg_num: u16, reg_type: u32) -> u32 {
    (reg_num as u32) | (0xF << 16) | (reg_type << 24)
}

fn source_field(reg_num: u16, reg_type: u32) -> u64 {
    // Swizzle 0b11100100 is 'xyzw'
    (reg_num as u64) | (0b1110_0100u64 << 24) | ((reg_type as u64) << 32)
}

fn sampler_field(reg_num: u16, dimension: u64) -> u64 {
    (reg_num as u64) | ((REG_SAMPLER as u64) << 32) | (dimension << 44)
}

fn token(opcode: u32, dest: u32, source1: u64, source2: u64) -> [u8; 24] {
    let mut token = [0u8; 24];
    token[0..4].copy_from_slice(&opcode.to_le_bytes());
    token[4..8].copy_from_slice(&dest.to_le_bytes());
    token[8..16].copy_from_slice(&source1.to_le_bytes());
    token[16..24].copy_from_slice(&source2.to_le_bytes());
    token
}

fn program(version: u32, shader_type: u8, tokens: &[[u8; 24]]) -> Vec<u8> {
    let mut out = vec![0xa0];
    out.extend_from_slice(&version.to_le_bytes());
    out.push(0xa1);
    out.push(shader_type);
    for token in tokens {
        out.extend_from_slice(token);
    }
    out
}

const NO_ATTRS: &[Option<VertexAttributeFormat>; 8] =
    &[None, None, None, None, None, None, None, None];

#[test]
fn dest_field_register_type_7_is_error() {
    // mov with a destination register-type nibble of 7 (only 0-6 are valid)
    let prog = program(
        1,
        SHADER_VERTEX,
        &[token(
            OP_MOV,
            dest_field(0, 7),
            source_field(0, REG_ATTRIBUTE),
            0,
        )],
    );
    assert!(matches!(
        parse_bytecode(&prog),
        Err(AgalError::InvalidRegisterType { value: 7 })
    ));
}

#[test]
fn sampler_field_invalid_dimension_is_error() {
    // tex with a sampler dimension nibble of 2 (only 0-1 are valid)
    let prog = program(
        1,
        SHADER_FRAGMENT,
        &[token(
            OP_TEX,
            dest_field(0, REG_TEMPORARY),
            source_field(0, REG_VARYING),
            sampler_field(0, 2),
        )],
    );
    assert!(matches!(
        parse_bytecode(&prog),
        Err(AgalError::InvalidSamplerDimension { value: 2 })
    ));
}

#[test]
fn tex_sampler_register_8_is_error() {
    // tex using sampler register 8, but only 8 textures (0-7) exist
    let prog = program(
        1,
        SHADER_FRAGMENT,
        &[token(
            OP_TEX,
            dest_field(0, REG_TEMPORARY),
            source_field(0, REG_VARYING),
            sampler_field(8, 0),
        )],
    );
    let parsed = parse_bytecode(&prog).unwrap();
    assert!(matches!(
        extract_sampler_configs(&parsed),
        Err(AgalError::RegisterOutOfRange { index: 8, limit: 8 })
    ));
    assert!(matches!(
        agal_to_naga(&parsed, NO_ATTRS),
        Err(Error::Agal(AgalError::RegisterOutOfRange {
            index: 8,
            limit: 8
        }))
    ));
}

#[test]
fn tex_non_sampler_register_type_is_error() {
    // tex whose second operand is a normal source field (register type
    // 'temporary'), not a sampler field
    let prog = program(
        1,
        SHADER_FRAGMENT,
        &[token(
            OP_TEX,
            dest_field(0, REG_TEMPORARY),
            source_field(0, REG_VARYING),
            sampler_field(0, 0) & !(0xFu64 << 32) | ((REG_TEMPORARY as u64) << 32),
        )],
    );
    let parsed = parse_bytecode(&prog).unwrap();
    assert!(matches!(
        agal_to_naga(&parsed, NO_ATTRS),
        Err(Error::Agal(AgalError::InvalidSampleRegisterType))
    ));
}

#[test]
fn temporary_register_8_in_agal1_is_error() {
    // mov vt8, va0 - AGAL1 only has temporary registers 0-7
    let prog = program(
        1,
        SHADER_VERTEX,
        &[token(
            OP_MOV,
            dest_field(8, REG_TEMPORARY),
            source_field(0, REG_ATTRIBUTE),
            0,
        )],
    );
    let parsed = parse_bytecode(&prog).unwrap();
    let attrs = &[
        Some(VertexAttributeFormat::Float4),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    ];
    assert!(matches!(
        agal_to_naga(&parsed, attrs),
        Err(Error::Agal(AgalError::RegisterOutOfRange {
            index: 8,
            limit: 8
        }))
    ));
}

#[test]
fn varying_register_8_is_error() {
    // mov v8, va0 - only varying registers 0-7 exist
    let prog = program(
        1,
        SHADER_VERTEX,
        &[token(
            OP_MOV,
            dest_field(8, REG_VARYING),
            source_field(0, REG_ATTRIBUTE),
            0,
        )],
    );
    let parsed = parse_bytecode(&prog).unwrap();
    let attrs = &[
        Some(VertexAttributeFormat::Float4),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    ];
    assert!(matches!(
        agal_to_naga(&parsed, attrs),
        Err(Error::Agal(AgalError::RegisterOutOfRange {
            index: 8,
            limit: 8
        }))
    ));
}

#[test]
fn vertex_attribute_8_is_error() {
    // mov op, va8 - only vertex attributes 0-7 exist
    let prog = program(
        1,
        SHADER_VERTEX,
        &[token(
            OP_MOV,
            dest_field(0, REG_OUTPUT),
            source_field(8, REG_ATTRIBUTE),
            0,
        )],
    );
    let parsed = parse_bytecode(&prog).unwrap();
    assert!(matches!(
        agal_to_naga(&parsed, NO_ATTRS),
        Err(Error::Agal(AgalError::RegisterOutOfRange {
            index: 8,
            limit: 8
        }))
    ));
}

#[test]
fn lone_eif_is_error() {
    let prog = program(1, SHADER_VERTEX, &[token(OP_EIF, 0, 0, 0)]);
    let parsed = parse_bytecode(&prog).unwrap();
    assert!(matches!(
        agal_to_naga(&parsed, NO_ATTRS),
        Err(Error::Agal(AgalError::EifWithoutMatchingIf))
    ));
}

#[test]
fn lone_els_is_error() {
    let prog = program(1, SHADER_VERTEX, &[token(OP_ELS, 0, 0, 0)]);
    let parsed = parse_bytecode(&prog).unwrap();
    assert!(matches!(
        agal_to_naga(&parsed, NO_ATTRS),
        Err(Error::Agal(AgalError::ElseWithoutMatchingIf))
    ));
}

#[test]
fn double_els_is_error() {
    let ife = token(
        OP_IFE,
        0,
        source_field(0, REG_CONSTANT),
        source_field(0, REG_CONSTANT),
    );
    let prog = program(
        1,
        SHADER_VERTEX,
        &[ife, token(OP_ELS, 0, 0, 0), token(OP_ELS, 0, 0, 0)],
    );
    let parsed = parse_bytecode(&prog).unwrap();
    assert!(matches!(
        agal_to_naga(&parsed, NO_ATTRS),
        Err(Error::Agal(AgalError::DuplicateElse))
    ));
}

#[test]
fn program_ending_inside_if_is_error() {
    // ife with no matching eif
    let prog = program(
        1,
        SHADER_VERTEX,
        &[token(
            OP_IFE,
            0,
            source_field(0, REG_CONSTANT),
            source_field(0, REG_CONSTANT),
        )],
    );
    let parsed = parse_bytecode(&prog).unwrap();
    assert!(matches!(
        agal_to_naga(&parsed, NO_ATTRS),
        Err(Error::Agal(AgalError::UnfinishedIfStatement))
    ));
}
