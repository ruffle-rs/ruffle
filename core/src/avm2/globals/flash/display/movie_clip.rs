//! `flash.display.MovieClip` builtin/prototype

use crate::avm2::Error;
use crate::avm2::activation::Activation;
use crate::avm2::array::ArrayStorage;
use crate::avm2::error::{make_error_2001, make_error_2109};
use crate::avm2::function::FunctionArgs;
use crate::avm2::object::ArrayObject;
use crate::avm2::parameters::ParametersExt;
use crate::avm2::value::Value;
use crate::display_object::{GotoInfo, MovieClip, Scene, StopOrPlay};
use crate::string::{AvmString, WString};

/// Implements `addFrameScript`, an undocumented method of `MovieClip` used to
/// specify what methods of a clip's class run on which frames.
pub fn add_frame_script<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if args.is_empty() || !args.len().is_multiple_of(2) {
        return Err(make_error_2001(activation, args.len()));
    }

    if let Some(mc) = this
        .as_display_object()
        .and_then(|dobj| dobj.as_movie_clip())
    {
        // TODO: Use `Iterator::array_chunks` once it gets stabilized.
        let args = args.to_slice();

        for (frame_id, callable) in args.as_chunks::<2>().0.iter().map(|s| (s[0], s[1])) {
            let frame_id = frame_id.coerce_to_u32(activation)? as u16 + 1;
            // This is correct; FP will attempt to call any Object when running
            // frame scripts
            let callable = callable.as_object();

            mc.register_frame_script(frame_id, callable, activation.context);
        }
    } else {
        tracing::error!("Attempted to add frame scripts to non-MovieClip this!");
    }

    Ok(Value::Undefined)
}

/// Implements `currentFrame`.
pub fn get_current_frame<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(mc) = this
        .as_display_object()
        .and_then(|dobj| dobj.as_movie_clip())
    {
        if let Some(Scene {
            name: _,
            start,
            length: _,
        }) = mc.current_scene()
        {
            return Ok(((mc.current_frame() + 1) - start).into());
        } else {
            return Ok(mc.current_frame().into());
        }
    }

    Ok(Value::Undefined)
}

/// Implements `currentFrameLabel`.
pub fn get_current_frame_label<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(mc) = this
        .as_display_object()
        .and_then(|dobj| dobj.as_movie_clip())
    {
        return Ok(mc
            .current_label()
            .and_then(|(label, start_frame)| {
                if start_frame < mc.current_frame() {
                    None
                } else {
                    Some(AvmString::new(activation.gc(), label).into())
                }
            })
            .unwrap_or(Value::Null));
    }

    Ok(Value::Undefined)
}

/// Implements `currentLabel`.
pub fn get_current_label<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(mc) = this
        .as_display_object()
        .and_then(|dobj| dobj.as_movie_clip())
    {
        return Ok(mc
            .current_label()
            .map(|(label, _start_frame)| AvmString::new(activation.gc(), label).into())
            .unwrap_or(Value::Null));
    }

    Ok(Value::Undefined)
}

/// Given a scene, produce its name, length, and a list of frame labels.
///
/// The intended purpose of this output is to be sent directly into the
/// constructor of `flash.display.Scene`.
fn labels_for_scene<'gc>(
    activation: &mut Activation<'_, 'gc>,
    mc: MovieClip<'gc>,
    scene: &Scene,
) -> Result<(String, u16, ArrayObject<'gc>), Error<'gc>> {
    let Scene {
        name: scene_name,
        start: scene_start,
        length: scene_length,
    } = scene;
    let frame_label_class = activation.context.avm2.classes().framelabel;

    let frame_labels = mc
        .labels_in_range(*scene_start, scene_start + scene_length)
        .into_iter()
        .map(|(name, frame)| {
            let name: Value<'gc> = AvmString::new(activation.gc(), name).into();
            let local_frame = frame - scene_start + 1;
            let args = [name, local_frame.into()];

            frame_label_class.construct(activation, &args)
        })
        .collect::<Result<ArrayStorage<'gc>, Error<'gc>>>()?;

    Ok((
        scene_name.to_string(),
        *scene_length,
        ArrayObject::from_storage(activation.context, frame_labels),
    ))
}

/// Implements `currentLabels`.
pub fn get_current_labels<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(mc) = this
        .as_display_object()
        .and_then(|dobj| dobj.as_movie_clip())
    {
        let scene = mc.current_scene().unwrap_or_else(|| Scene {
            name: WString::default(),
            start: 1,
            length: mc.header_frames(),
        });
        return Ok(labels_for_scene(activation, mc, &scene)?.2.into());
    }

    Ok(Value::Undefined)
}

/// Implements `currentScene`.
pub fn get_current_scene<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(mc) = this
        .as_display_object()
        .and_then(|dobj| dobj.as_movie_clip())
    {
        let scene = mc.current_scene().unwrap_or_else(|| Scene {
            name: WString::default(),
            start: 1,
            length: mc.header_frames(),
        });
        let (scene_name, scene_length, scene_labels) = labels_for_scene(activation, mc, &scene)?;
        let scene_class = activation.context.avm2.classes().scene;
        let args = [
            AvmString::new_utf8(activation.gc(), scene_name).into(),
            scene_labels.into(),
            scene_length.into(),
        ];

        let scene = scene_class.construct(activation, &args)?;

        return Ok(scene);
    }

    Ok(Value::Undefined)
}

pub fn get_enabled<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(mc) = this
        .as_display_object()
        .and_then(|dobj| dobj.as_movie_clip())
    {
        return Ok(mc.avm2_enabled().into());
    }

    Ok(Value::Undefined)
}

pub fn set_enabled<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(mc) = this
        .as_display_object()
        .and_then(|dobj| dobj.as_movie_clip())
    {
        let enabled = args.get_bool(0);

        mc.set_avm2_enabled(enabled);
    }

    Ok(Value::Undefined)
}

/// Implements `scenes`.
pub fn get_scenes<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(mc) = this
        .as_display_object()
        .and_then(|dobj| dobj.as_movie_clip())
    {
        let mut mc_scenes = mc.scenes();
        if mc.scenes().is_empty() {
            mc_scenes.push(Scene {
                name: WString::default(),
                start: 1,
                length: mc.header_frames(),
            });
        }

        let scene_objects = mc_scenes
            .into_iter()
            .map(|scene| {
                let (scene_name, scene_length, scene_labels) =
                    labels_for_scene(activation, mc, &scene)?;
                let scene_class = activation.context.avm2.classes().scene;
                let args = [
                    AvmString::new_utf8(activation.gc(), scene_name).into(),
                    scene_labels.into(),
                    scene_length.into(),
                ];

                scene_class.construct(activation, &args)
            })
            .collect::<Result<ArrayStorage<'gc>, Error<'gc>>>()?;

        return Ok(ArrayObject::from_storage(activation.context, scene_objects).into());
    }

    Ok(Value::Undefined)
}

/// Implements `framesLoaded`.
pub fn get_frames_loaded<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(mc) = this
        .as_display_object()
        .and_then(|dobj| dobj.as_movie_clip())
    {
        return Ok(mc.frames_loaded().min(mc.header_frames() as i32).into());
    }

    Ok(Value::Undefined)
}

/// Implements `isPlaying`.
pub fn get_is_playing<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(mc) = this
        .as_display_object()
        .and_then(|dobj| dobj.as_movie_clip())
    {
        return Ok(mc.avm2_is_playing().into());
    }

    Ok(Value::Undefined)
}

/// Implements `totalFrames`.
pub fn get_total_frames<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(mc) = this
        .as_display_object()
        .and_then(|dobj| dobj.as_movie_clip())
    {
        return Ok(mc.header_frames().into());
    }

    Ok(Value::Undefined)
}

/// Implements `gotoAndPlay`.
pub fn goto_and_play<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(mc) = this
        .as_display_object()
        .and_then(|dobj| dobj.as_movie_clip())
    {
        let frame_or_label = args.get_value(0);
        let scene = args.try_get_string(1);

        if !mc.should_queue_gotos() {
            mc.set_avm2_is_playing(true);
        }

        goto_frame(activation, mc, frame_or_label, scene, StopOrPlay::Play)?;
    }

    Ok(Value::Undefined)
}

/// Implements `gotoAndStop`.
pub fn goto_and_stop<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(mc) = this
        .as_display_object()
        .and_then(|dobj| dobj.as_movie_clip())
    {
        let frame_or_label = args.get_value(0);
        let scene = args.try_get_string(1);

        goto_frame(activation, mc, frame_or_label, scene, StopOrPlay::Stop)?;
    }

    Ok(Value::Undefined)
}

pub fn goto_frame<'gc>(
    activation: &mut Activation<'_, 'gc>,
    mc: MovieClip<'gc>,
    frame_or_label: Value<'gc>,
    scene_str: Option<AvmString<'gc>>,
    stop_or_play: StopOrPlay,
) -> Result<(), Error<'gc>> {
    let scene = match scene_str {
        None => mc
            .current_scene()
            .and_then(|scene| mc.scene_label_to_number(&scene.name))
            .map(|v| v.saturating_sub(1)),
        Some(label) => mc
            .scene_label_to_number(&label)
            .map(|v| v.saturating_sub(1)),
    }
    .unwrap_or(0) as i32;

    let frame = match frame_or_label.normalize() {
        Value::Integer(i) => i + scene,
        frame_or_label => {
            let frame_or_label = frame_or_label.coerce_to_string(activation)?;
            let frame = crate::avm2::value::string_to_int(&frame_or_label, 10, true);
            if !frame.is_nan() {
                (frame as i32)
                    .wrapping_sub(1)
                    .wrapping_add(scene)
                    .saturating_add(1)
            } else {
                if let Some(scene_str) = scene_str {
                    //If the user specified a scene, we need to validate that
                    //the requested frame exists within that scene.
                    if !mc.frame_exists_within_scene(
                        &frame_or_label,
                        &scene_str,
                        activation.context,
                    ) {
                        return Err(make_error_2109(activation, frame_or_label, scene_str));
                    }
                }

                let frame = mc.frame_label_to_number(&frame_or_label, activation.context);

                if activation.caller_movie_or_root().version() >= 11 {
                    if let Some(frame) = frame {
                        frame as i32
                    } else {
                        return Err(make_error_2109(
                            activation,
                            frame_or_label,
                            // For some reason Flash uses the frame label as the
                            // name of the scene
                            frame_or_label,
                        ));
                    }
                } else {
                    frame.unwrap_or(0) as i32 // Old swf versions silently jump to frame 1 for invalid labels.
                }
            }
        }
    };

    if frame == 0 && mc.is_executing_avm2_frame_script() {
        // Frame zero itself and other invalid values that get coerced into
        // it should NOOP the Goto.
        return Ok(());
    }

    let goto_info = GotoInfo {
        frame: frame.max(1) as u16,
        stop_or_play,
    };

    mc.goto_frame(activation.context, goto_info);

    Ok(())
}

/// Implements `stop`.
pub fn stop<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(mc) = this
        .as_display_object()
        .and_then(|dobj| dobj.as_movie_clip())
    {
        mc.set_avm2_is_playing(false);
        mc.stop(activation.context);
    }

    Ok(Value::Undefined)
}

/// Implements `play`.
pub fn play<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(mc) = this
        .as_display_object()
        .and_then(|dobj| dobj.as_movie_clip())
    {
        mc.set_avm2_is_playing(true);
        mc.play();
    }

    Ok(Value::Undefined)
}

/// Implements `prevFrame`.
pub fn prev_frame<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(mc) = this
        .as_display_object()
        .and_then(|dobj| dobj.as_movie_clip())
    {
        mc.prev_frame(activation.context);
    }

    Ok(Value::Undefined)
}

/// Implements `nextFrame`.
pub fn next_frame<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(mc) = this
        .as_display_object()
        .and_then(|dobj| dobj.as_movie_clip())
    {
        mc.next_frame(activation.context);
    }

    Ok(Value::Undefined)
}

/// Implements `prevScene`.
pub fn prev_scene<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(mc) = this
        .as_display_object()
        .and_then(|dobj| dobj.as_movie_clip())
        && let Some(Scene {
            name: _,
            start,
            length: _,
        }) = mc.previous_scene()
    {
        if !mc.should_queue_gotos() {
            mc.set_avm2_is_playing(true);
        }

        let goto_info = GotoInfo {
            frame: start,
            stop_or_play: StopOrPlay::Play,
        };

        mc.goto_frame(activation.context, goto_info);
    }

    Ok(Value::Undefined)
}

/// Implements `nextScene`.
pub fn next_scene<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(mc) = this
        .as_display_object()
        .and_then(|dobj| dobj.as_movie_clip())
        && let Some(Scene {
            name: _,
            start,
            length: _,
        }) = mc.next_scene()
    {
        if !mc.should_queue_gotos() {
            mc.set_avm2_is_playing(true);
        }

        let goto_info = GotoInfo {
            frame: start,
            stop_or_play: StopOrPlay::Play,
        };

        mc.goto_frame(activation.context, goto_info);
    }

    Ok(Value::Undefined)
}
