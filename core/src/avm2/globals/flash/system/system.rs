//! `flash.system.System` native methods

use crate::avm2::Error;
use crate::avm2::activation::Activation;
use crate::avm2::error::{make_error_2017, make_error_2018};
use crate::avm2::function::FunctionArgs;
use crate::avm2::parameters::ParametersExt;
use crate::avm2::value::Value;
use crate::avm2_stub_method;
use ruffle_common::sandbox::SandboxType;

/// Implements `flash.system.System.gc` method.
///
/// In Flash Player this is a debug-mode hint; release builds ignore it.
/// In Ruffle, the call sets the `Avm2::force_full_gc` flag; `Player::update`
/// reads the flag and runs a full `gc-arena finish_cycle` after the current
/// update completes. This promotes `System.gc()` to a first-class trigger
/// for full collection, usable both by diagnostic tooling and by application
/// code that wants to drain weak references and reclaim slot space at
/// well-defined points (typically after teardown of a large UI subtree).
pub fn gc<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    activation.context.avm2.force_full_gc.set(true);
    Ok(Value::Undefined)
}

/// Implements `flash.system.System.setClipboard` method
pub fn set_clipboard<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    // The following restrictions only apply to the plugin.
    // TODO: Check the type of event that triggered the function call.
    #[cfg(target_family = "wasm")]
    if false {
        return Err(crate::avm2::error::make_error_2176(activation));
    }

    let new_content = args.get_string_non_null(activation, 0, "text")?;
    activation
        .context
        .ui
        .set_clipboard_content(new_content.to_string());

    Ok(Value::Undefined)
}

pub fn dispose_xml<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    if let Some(xml) = args
        .try_get_object(0)
        .and_then(|object| object.as_xml_object())
    {
        xml.node().dispose(activation.gc());
    }
    Ok(Value::Undefined)
}

pub fn exit<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    avm2_stub_method!(activation, "flash.system.System", "exit");

    if cfg!(target_family = "wasm") {
        return Err(make_error_2018(activation));
    }

    let movie = activation.caller_movie_or_root();
    if !matches!(movie.sandbox_type(), SandboxType::LocalTrusted) {
        return Err(make_error_2017(activation));
    }

    // TODO: Actually quit.
    Err("Unsupported System.exit() was called".into())
}
