mod asc;
mod rascal;
mod swfasm;

use crate::compiler::asc::AscOptions;
use crate::compiler::rascal::RascalOptions;
use crate::compiler::swfasm::SwfasmOptions;
use serde::Deserialize;
use vfs::VfsPath;

#[derive(Clone, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
#[serde(tag = "type")]
pub enum SwfCompilerOptions {
    Rascal(RascalOptions),
    Asc(AscOptions),
    Swfasm(SwfasmOptions),
}

impl SwfCompilerOptions {
    pub fn validate(&self) -> anyhow::Result<()> {
        match self {
            Self::Rascal(options) => options.validate(),
            Self::Asc(options) => options.validate(),
            Self::Swfasm(options) => options.validate(),
        }
    }

    pub fn create_compiler(&self) -> anyhow::Result<Box<dyn SwfCompiler>> {
        match self {
            Self::Rascal(options) => options.create_compiler(),
            Self::Asc(options) => options.create_compiler(),
            Self::Swfasm(options) => options.create_compiler(),
        }
    }
}

pub trait SwfCompiler {
    fn compile(self: Box<Self>, root_dir: &VfsPath, verify_if_changed: bool) -> anyhow::Result<()>;
}
