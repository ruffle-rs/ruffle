use crate::compiler::SwfCompiler;
use crate::util::write_bytes_and_verify_if_changed;
use pixel_bender::assembly::PixelBenderShaderAssembly;
use serde::Deserialize;
use vfs::VfsPath;

#[derive(Clone, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct PixelBenderOptions {
    pub target: String,
    pub source: String,
}

impl PixelBenderOptions {
    pub fn validate(&self) -> anyhow::Result<()> {
        Ok(())
    }

    pub fn create_compiler(&self) -> anyhow::Result<Box<dyn SwfCompiler>> {
        Ok(Box::new(PixelBenderCompiler {
            target: self.target.clone(),
            source: self.source.clone(),
        }))
    }
}

#[derive(Debug)]
pub struct PixelBenderCompiler {
    target: String,
    source: String,
}

impl SwfCompiler for PixelBenderCompiler {
    fn compile(self: Box<Self>, root_dir: &VfsPath, verify_if_changed: bool) -> anyhow::Result<()> {
        let source = root_dir.join(&self.source)?.read_to_string()?;

        let mut shader = Vec::new();
        PixelBenderShaderAssembly::new(&source, &mut shader)
            .assemble()
            .map_err(|e| anyhow::anyhow!("Failed to assemble '{}': {e}", self.source))?;
        let output_path = root_dir.join(&self.target)?;

        write_bytes_and_verify_if_changed(&output_path, &shader, verify_if_changed)
    }
}
