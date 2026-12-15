//! `flash.system.Security` native methods

use crate::avm2::Error;
use crate::avm2::activation::Activation;
use crate::avm2::error::{make_error_2001, make_error_3207};
use crate::avm2::function::FunctionArgs;
use crate::avm2::value::Value;
use crate::avm2_stub_method;
use crate::string::AvmString;
use crate::tag_utils::SwfMovie;
use url::Url;

use ruffle_common::sandbox::SandboxType;

pub fn get_page_domain<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    if let Some(url) = activation
        .context
        .page_url
        .as_ref()
        .and_then(|page_url| Url::parse(page_url).ok())
    {
        if !url.origin().is_tuple() {
            tracing::warn!("flash.system.Security.pageDomain: Returning null for opaque origin");
            return Ok(Value::Null);
        }

        let mut domain = url.origin().ascii_serialization();
        domain.push('/'); // Add trailing slash that is used by Flash, but isn't part of a standard origin.
        Ok(AvmString::new_utf8(activation.gc(), domain).into())
    } else {
        tracing::warn!("flash.system.Security.pageDomain: No page-url available");
        Ok(Value::Null)
    }
}

pub fn get_sandbox_type<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let movie = activation
        .caller_movie()
        .expect("Caller movie expected for sandboxType");
    let sandbox_type = match movie.sandbox_type() {
        SandboxType::Remote => "remote",
        SandboxType::LocalWithFile => "localWithFile",
        SandboxType::LocalWithNetwork => "localWithNetwork",
        SandboxType::LocalTrusted => "localTrusted",
        SandboxType::Application => "application",
    };
    Ok(AvmString::new_utf8(activation.gc(), sandbox_type).into())
}

pub fn allow_domain<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    allow_domains(activation.caller_movie(), activation, args, false)
}

pub fn allow_insecure_domain<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    allow_domains(activation.caller_movie(), activation, args, true)
}

fn allow_domains<'gc>(
    caller_movie: Option<SwfMovie<'gc>>,
    activation: &mut Activation<'_, 'gc>,
    args: FunctionArgs<'_, 'gc>,
    insecure: bool,
) -> Result<Value<'gc>, Error<'gc>> {
    let Some(movie) = caller_movie else {
        // An invocation without a script caller cannot grant access to any movie.
        return Ok(Value::Undefined);
    };

    if movie.sandbox_type() == SandboxType::Application {
        return Err(make_error_3207(activation));
    }

    if args.is_empty() {
        return Err(make_error_2001(activation, 0));
    }

    // Coerce every argument before granting, so a throwing `toString` does not
    // leave a partial grant behind.
    let mut domains = Vec::with_capacity(args.len());
    for value in args {
        let domain = value.coerce_to_string(activation)?;
        domains.push(domain.to_utf8_lossy().into_owned());
    }
    for domain in &domains {
        movie.allow_domain(domain, insecure);
    }
    Ok(Value::Undefined)
}

pub fn load_policy_file<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    avm2_stub_method!(activation, "flash.system.Security", "loadPolicyFile");
    Ok(Value::Undefined)
}

pub fn show_settings<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    avm2_stub_method!(activation, "flash.system.Security", "showSettings");
    Ok(Value::Undefined)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tag_utils::SwfMovieData;
    use crate::{PlayerBuilder, PlayerRuntime};
    use ruffle_common::sandbox::domain::ContentOrigin;
    use ruffle_common::tag_utils::LoadBytesInfo;

    #[test]
    fn application_sandbox_cannot_grant_access() {
        let player = PlayerBuilder::new()
            .with_player_runtime(PlayerRuntime::AIR)
            .build();
        player.lock().unwrap().mutate_with_update_context(|context| {
            let mut activation = Activation::from_nothing(context);
            let mut bytes = Vec::new();
            swf::write_swf(&swf::Header::default_with_swf_version(32), &[], &mut bytes).unwrap();
            let movie = SwfMovie::new(
                activation.gc(),
                SwfMovieData::from_data(
                    &bytes,
                    "app:/test.swf".into(),
                    None,
                    Some(LoadBytesInfo {
                        loader_sandbox_type: SandboxType::Application,
                    }),
                )
                .unwrap(),
            );
            let args = [AvmString::new_utf8(activation.gc(), "*").into()];
            for insecure in [false, true] {
                let error = allow_domains(
                    Some(movie),
                    &mut activation,
                    FunctionArgs::AsArgs(&args),
                    insecure,
                )
                .unwrap_err();
                assert_eq!(
                    error.to_string(&mut activation),
                    "SecurityError: Error #3207: Application-sandbox content cannot access this feature."
                );
            }
        });
    }

    #[test]
    fn domain_grants_belong_to_one_loaded_movie() {
        let player = PlayerBuilder::new().build();
        player
            .lock()
            .unwrap()
            .mutate_with_update_context(|context| {
                let mut activation = Activation::from_nothing(context);
                let data = SwfMovieData::error_movie("http://child.example/test.swf".into());
                let first = SwfMovie::new(activation.gc(), data.clone());
                let second = SwfMovie::new(activation.gc(), data);
                let child = ContentOrigin::from_url(first.sandbox_type(), first.url());
                let parent = ContentOrigin::from_url(SandboxType::Remote, "http://parent.example/");
                assert!(!child.is_same_domain(&parent));

                for insecure in [false, true] {
                    let error = allow_domains(
                        Some(second),
                        &mut activation,
                        FunctionArgs::AsArgs(&[]),
                        insecure,
                    )
                    .unwrap_err();
                    assert!(
                        error
                            .to_string(&mut activation)
                            .starts_with("ArgumentError: Error #2001:")
                    );
                }

                let args = [
                    Value::Null,
                    Value::Undefined,
                    123.into(),
                    AvmString::new_utf8(activation.gc(), "").into(),
                    AvmString::new_utf8(activation.gc(), "http://PARENT.EXAMPLE/a.swf").into(),
                ];
                allow_domains(
                    Some(first),
                    &mut activation,
                    FunctionArgs::AsArgs(&args),
                    false,
                )
                .unwrap();
                assert!(child.allows_accessor(&first.domain_permissions(), &parent));
                assert!(!child.allows_accessor(&second.domain_permissions(), &parent));
                assert!(!child.is_same_domain(&parent));
            });
    }
}
