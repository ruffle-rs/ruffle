//! `flash.display.DisplayObjectContainer` builtin/prototype

use crate::avm2::function::FunctionArgs;
use swf::Point;
use swf::Twips;

use crate::avm2::activation::Activation;
use crate::avm2::error::{
    Error2006Type, make_error_2006, make_error_2024, make_error_2025, make_error_2094,
    make_error_2150, make_error_2180, make_error_3783,
};
use crate::avm2::globals::slots::flash_geom_point as point_slots;
use crate::avm2::object::{Object, TObject as _};
use crate::avm2::parameters::ParametersExt;
use crate::avm2::value::Value;
use crate::avm2::{ArrayObject, Error};
use crate::avm2_stub_method;
use crate::context::UpdateContext;
use crate::display_object::HitTestOptions;
use crate::display_object::{
    DisplayObject, DisplayObjectContainer, TDisplayObject, TDisplayObjectContainer,
};

/// Validate if we can add a child to a parent at a given index.
///
/// There are several conditions which should cause an add operation to fail:
///
///  * The index is off the end of the child list of the proposed parent.
///  * The child is already a transitive child of the proposed parent.
fn validate_add_operation<'gc>(
    activation: &mut Activation<'_, 'gc>,
    new_parent: DisplayObject<'gc>,
    proposed_child: DisplayObject<'gc>,
    proposed_index: usize,
) -> Result<(), Error<'gc>> {
    let ctr = new_parent
        .as_container()
        .expect("Parent must be a DisplayObjectContainer");

    if let DisplayObject::Stage(_) = proposed_child {
        return Err(make_error_3783(activation));
    }

    if !proposed_child.movie().is_action_script_3() && activation.context.root_swf.version() > 9 {
        return Err(make_error_2180(activation));
    }

    if DisplayObject::ptr_eq(proposed_child, new_parent) {
        return Err(make_error_2024(activation));
    }

    if proposed_index > ctr.num_children() {
        return Err(make_error_2006(activation, Error2006Type::RangeError));
    }

    let mut checking_parent = Some(new_parent);

    while let Some(tp) = checking_parent {
        if DisplayObject::ptr_eq(tp, proposed_child) {
            return Err(make_error_2150(activation));
        }

        checking_parent = tp.parent();
    }

    Ok(())
}

/// Validate if we can remove a child from a given parent.
///
/// There are several conditions which should cause a remove operation to fail:
///
///  * The child is not a child of the parent
fn validate_remove_operation<'gc>(
    activation: &mut Activation<'_, 'gc>,
    old_parent: DisplayObject<'gc>,
    proposed_child: DisplayObject<'gc>,
) -> Result<(), Error<'gc>> {
    let old_ctr = old_parent
        .as_container()
        .expect("Parent must be a DisplayObjectContainer");

    for child in old_ctr.iter_render_list() {
        if DisplayObject::ptr_eq(child, proposed_child) {
            return Ok(());
        }
    }

    Err(make_error_2025(activation))
}

/// Remove an element from it's parent display list.
///
/// Throws error #2094 if the element is already being removed.
fn remove_child_from_displaylist<'gc>(
    activation: &mut Activation<'_, 'gc>,
    child: DisplayObject<'gc>,
) -> Result<(), Error<'gc>> {
    if child.being_removed_by_avm2() {
        return Err(make_error_2094(activation));
    }

    if let Some(parent) = child.parent()
        && let Some(mut ctr) = parent.as_container()
    {
        child.set_placed_by_avm2_script(true);
        child.set_being_removed_by_avm2(true);
        ctr.remove_child(activation.context, child);
        child.set_being_removed_by_avm2(false);
    }

    Ok(())
}

/// Add the `child` to `parent`'s display list.
pub(super) fn add_child_to_displaylist<'gc>(
    context: &mut UpdateContext<'gc>,
    parent: DisplayObject<'gc>,
    child: DisplayObject<'gc>,
    index: usize,
) {
    if let Some(mut ctr) = parent.as_container() {
        child.set_placed_by_avm2_script(true);
        ctr.insert_at_index(context, child, index);
    }
}

/// Implements `DisplayObjectContainer.getChildAt`
pub fn get_child_at<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(dobj) = this
        .as_display_object()
        .and_then(|this| this.as_container())
    {
        let index = args.get_i32(0);
        return if let Some(child) = dobj.child_by_index(index as usize) {
            Ok(child.object2_or_null())
        } else {
            Err(make_error_2006(activation, Error2006Type::RangeError))
        };
    }

    Ok(Value::Null)
}

/// Implements `DisplayObjectContainer.getChildByName`
pub fn get_child_by_name<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(dobj) = this
        .as_display_object()
        .and_then(|this| this.as_container())
    {
        let name = args.get_string_non_null(activation, 0, "name")?;
        if let Some(child) = dobj.child_by_name(&name, true) {
            return Ok(child.object2_or_null());
        } else {
            return Ok(Value::Null);
        }
    }

    Ok(Value::Null)
}

/// Implements `DisplayObjectContainer.addChild`
pub fn add_child<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(parent) = this.as_display_object()
        && let Some(ctr) = parent.as_container()
    {
        let child = args
            .get_object(activation, 0, "child")?
            .as_display_object()
            .expect("Child must be a display object");

        let target_index = ctr.num_children();

        validate_add_operation(activation, parent, child, target_index)?;
        add_child_to_displaylist(activation.context, parent, child, target_index);

        return Ok(child.object2_or_null());
    }

    Ok(Value::Null)
}

/// Implements `DisplayObjectContainer.addChildAt`
pub fn add_child_at<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(parent) = this.as_display_object() {
        let child = args
            .get_object(activation, 0, "child")?
            .as_display_object()
            .expect("Child must be a display object");
        let target_index = args.get_u32(1) as usize;

        validate_add_operation(activation, parent, child, target_index)?;
        add_child_to_displaylist(activation.context, parent, child, target_index);

        return Ok(child.object2_or_null());
    }

    Ok(Value::Null)
}

/// Implements `DisplayObjectContainer.removeChild`
pub fn remove_child<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(parent) = this.as_display_object() {
        let child = args
            .get_object(activation, 0, "child")?
            .as_display_object()
            .expect("Child must be a display object");

        validate_remove_operation(activation, parent, child)?;
        remove_child_from_displaylist(activation, child)?;

        return Ok(child.object2_or_null());
    }

    Ok(Value::Null)
}

/// Implements `DisplayObjectContainer.numChildren`
pub fn get_num_children<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(parent) = this
        .as_display_object()
        .and_then(|this| this.as_container())
    {
        return Ok(Value::from_usize_lossy(parent.num_children()));
    }

    Ok(0.into())
}

/// Implements `DisplayObjectContainer.contains`
pub fn contains<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(parent) = this.as_display_object()
        && parent.as_container().is_some()
        && let Some(child) = args.get_object(activation, 0, "child")?.as_display_object()
    {
        let mut maybe_child_parent = Some(child);
        while let Some(child_parent) = maybe_child_parent {
            if DisplayObject::ptr_eq(child_parent, parent) {
                return Ok(true.into());
            }

            maybe_child_parent = child_parent.parent();
        }
    }

    Ok(false.into())
}

/// Implements `DisplayObjectContainer.getChildIndex`
pub fn get_child_index<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(parent) = this.as_display_object()
        && let Some(ctr) = parent.as_container()
    {
        let target_child = args.get_object(activation, 0, "child")?.as_display_object();

        if let Some(target_child) = target_child {
            for (i, child) in ctr.iter_render_list().enumerate() {
                if DisplayObject::ptr_eq(child, target_child) {
                    return Ok(Value::from_usize_lossy(i));
                }
            }
        }
    }

    Err(make_error_2025(activation))
}

/// Implements `DisplayObjectContainer.removeChildAt`
pub fn remove_child_at<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(parent) = this.as_display_object()
        && let Some(ctr) = parent.as_container()
    {
        let target_child = args.get_i32(0);

        if target_child >= ctr.num_children() as i32 || target_child < 0 {
            return Err(make_error_2006(activation, Error2006Type::RangeError));
        }

        let child = ctr.child_by_index(target_child as usize).unwrap();
        remove_child_from_displaylist(activation, child)?;

        return Ok(child.object2_or_null());
    }

    Ok(Value::Null)
}

/// Implements `DisplayObjectContainer.removeChildren`
pub fn remove_children<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(parent) = this.as_display_object()
        && let Some(ctr) = parent.as_container()
    {
        let from = args.get_i32(0);
        let to = args.get_i32(1);

        if from < 0 {
            return Err(make_error_2006(activation, Error2006Type::RangeError));
        }

        // Flash special-cases `to==i32::MAX` to not throw an error,
        // even if `from` is past the last child
        // https://github.com/ruffle-rs/ruffle/issues/11382

        if from >= ctr.num_children() as i32 && to != i32::MAX {
            return Err(make_error_2006(activation, Error2006Type::RangeError));
        }

        if (to >= ctr.num_children() as i32 || to < 0) && to != i32::MAX {
            return Err(make_error_2006(activation, Error2006Type::RangeError));
        }

        if from > to {
            return Err(make_error_2006(activation, Error2006Type::RangeError));
        }

        // Children are removed one at a time, each with its events dispatched
        // before the next one is removed. Listeners can change the display
        // list in the meantime, so the children to remove are decided up
        // front. Each is removed from its current parent, which can be a
        // different container by then.
        let children: Vec<_> = ctr
            .iter_render_list()
            .take(to as usize + 1)
            .skip(from as usize)
            .collect();

        for child in children {
            remove_child_from_displaylist(activation, child)?;
        }
    }

    Ok(Value::Undefined)
}

/// Implements `DisplayObjectContainer.setChildIndex`
pub fn set_child_index<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(parent) = this.as_display_object()
        && let Some(ctr) = parent.as_container()
    {
        let child = args
            .get_object(activation, 0, "child")?
            .as_display_object()
            .expect("Child must be a display object");
        let target_index = args.get_u32(1) as usize;

        if target_index >= ctr.num_children() {
            return Err(make_error_2006(activation, Error2006Type::RangeError));
        }

        let child_parent = child.parent();
        if child_parent.is_none_or(|child_parent| !DisplayObject::ptr_eq(child_parent, parent)) {
            return Err(make_error_2025(activation));
        }

        validate_add_operation(activation, parent, child, target_index)?;
        add_child_to_displaylist(activation.context, parent, child, target_index);
    }

    Ok(Value::Undefined)
}

/// Implements `DisplayObjectContainer.swapChildrenAt`
pub fn swap_children_at<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(parent) = this.as_display_object()
        && let Some(mut ctr) = parent.as_container()
    {
        let index0 = args.get_i32(0);
        let index1 = args.get_i32(1);
        let bounds = ctr.num_children();

        if index0 < 0 || index0 as usize >= bounds {
            return Err(make_error_2006(activation, Error2006Type::RangeError));
        }

        if index1 < 0 || index1 as usize >= bounds {
            return Err(make_error_2006(activation, Error2006Type::RangeError));
        }

        let child0 = ctr.child_by_index(index0 as usize).unwrap();
        let child1 = ctr.child_by_index(index1 as usize).unwrap();

        child0.set_placed_by_avm2_script(true);
        child1.set_placed_by_avm2_script(true);

        ctr.swap_at_index(activation.context, index0 as usize, index1 as usize);
    }

    Ok(Value::Undefined)
}

/// Implements `DisplayObjectContainer.swapChildren`
pub fn swap_children<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(parent) = this.as_display_object()
        && let Some(mut ctr) = parent.as_container()
    {
        let child0 = args
            .get_object(activation, 0, "child")?
            .as_display_object()
            .expect("Child must be a display object");

        let index0 = ctr
            .iter_render_list()
            .position(|a| DisplayObject::ptr_eq(a, child0))
            .ok_or(make_error_2025(activation))?;

        let child1 = args
            .get_object(activation, 1, "child")?
            .as_display_object()
            .expect("Child must be a display object");

        let index1 = ctr
            .iter_render_list()
            .position(|a| DisplayObject::ptr_eq(a, child1))
            .ok_or(make_error_2025(activation))?;

        child0.set_placed_by_avm2_script(true);
        child1.set_placed_by_avm2_script(true);

        ctr.swap_at_index(activation.context, index0, index1);
    }

    Ok(Value::Undefined)
}

/// Implements `DisplayObjectContainer.stopAllMovieClips`
pub fn stop_all_movie_clips<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(parent) = this.as_display_object()
        && let Some(container) = parent.as_container()
    {
        fn stop_recursive<'gc>(
            context: &mut UpdateContext<'gc>,
            container: DisplayObjectContainer<'gc>,
        ) {
            if let Some(mc) = DisplayObject::from(container).as_movie_clip() {
                mc.stop(context);
            }

            for child in container.iter_render_list() {
                // NOTE: FP segfaults here if `child.object2().is_none()` (i.e.
                // a descendant of the object that `stopAllMovieClips` was
                // initially called on does not yet have its AVM2 object
                // constructed)

                if let Some(child_container) = child.as_container() {
                    stop_recursive(context, child_container);
                }
            }
        }

        stop_recursive(activation.context, container);
    }

    Ok(Value::Undefined)
}

pub fn get_objects_under_point<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let thisobj = this.as_object().unwrap();

    avm2_stub_method!(
        activation,
        "flash.display.DisplayObjectContainer",
        "getObjectsUnderPoint",
        "proper hit-test behavior"
    );

    let point = args.get_object(activation, 0, "point")?;
    let x = point.get_slot(point_slots::X).as_f64();
    let y = point.get_slot(point_slots::Y).as_f64();

    let point = Point {
        x: Twips::from_pixels(x),
        y: Twips::from_pixels(y),
    };

    let mut under_point = Vec::new();
    let mut children = vec![thisobj.as_display_object().unwrap()];
    let options =
        HitTestOptions::SKIP_MASK | HitTestOptions::SKIP_INVISIBLE | HitTestOptions::SKIP_CHILDREN;

    while let Some(child) = children.pop() {
        let obj = child.object2();
        if let Some(obj) = obj {
            let obj: Object<'gc> = obj.into();

            if obj != thisobj && child.hit_test_shape(activation.context, point, options) {
                under_point.push(obj.into());
            }
        }
        if let Some(button) = child.as_avm2_button() {
            if let Some(state) = button.get_state_child(button.state().into())
                && let Some(container) = state.as_container()
            {
                for child in container.iter_render_list().rev() {
                    children.push(child);
                }
            }
        } else if let Some(container) = child.as_container() {
            for child in container.iter_render_list().rev() {
                children.push(child);
            }
        }
    }

    Ok(ArrayObject::from_slice(activation.context, &under_point).into())
}

pub fn are_inaccessible_objects_under_point<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    avm2_stub_method!(
        activation,
        "flash.display.DisplayObjectContainer",
        "areInaccessibleObjectsUnderPoint"
    );
    Ok(false.into())
}

pub fn get_mouse_children<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(dobj) = this
        .as_display_object()
        .and_then(|this| this.as_container())
    {
        return Ok(dobj.raw_container().mouse_children().into());
    }
    Ok(false.into())
}

pub fn set_mouse_children<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(dobj) = this
        .as_display_object()
        .and_then(|this| this.as_container())
    {
        let mouse_children = args.get_bool(0);

        dobj.raw_container_mut(activation.gc())
            .set_mouse_children(mouse_children);
    }
    Ok(Value::Undefined)
}

pub fn get_tab_children<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(obj) = this
        .as_display_object()
        .and_then(|this| this.as_container())
    {
        Ok(Value::Bool(obj.is_tab_children(activation.context)))
    } else {
        Ok(false.into())
    }
}

pub fn set_tab_children<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(obj) = this
        .as_display_object()
        .and_then(|this| this.as_container())
    {
        let value = args.get_bool(0);
        obj.set_tab_children(activation.context, value);
    }

    Ok(Value::Undefined)
}
