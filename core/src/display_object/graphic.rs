use crate::avm1::Object as Avm1Object;
use crate::avm2::{
    Activation as Avm2Activation, Avm2, ClassObject as Avm2ClassObject,
    StageObject as Avm2StageObject,
};
use crate::context::{RenderContext, UpdateContext};
use crate::display_object::{BoundsMode, DisplayObjectBase, HitTestOptions, TDisplayObject};
use crate::drawing::Drawing;
use crate::library::MovieLibrarySource;
use crate::tag_utils::SwfMovie;
use crate::tessellation_cache::{
    LiveTessellations, Tessellation, TessellationCache, TessellationKey, TessellationMode,
};
use crate::vminterface::Instantiator;
use core::fmt;
use gc_arena::barrier::unlock;
use gc_arena::lock::Lock;
use gc_arena::{Collect, Gc, Mutation};
use ruffle_common::utils::HasPrefixField;
use ruffle_render::backend::ShapeHandle;
use ruffle_render::commands::CommandHandler;
use ruffle_render::matrix::Matrix;
use ruffle_render::shape_utils::{DistilledShape, TessellationScale};
use std::cell::{OnceCell, RefCell, RefMut};
use std::sync::Arc;
use swf::{CharacterId, Point, Rectangle, Twips};

#[derive(Clone, Collect, Copy)]
#[collect(no_drop)]
pub struct Graphic<'gc>(Gc<'gc, GraphicData<'gc>>);

impl fmt::Debug for Graphic<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Graphic")
            .field("ptr", &Gc::as_ptr(self.0))
            .finish()
    }
}

#[derive(Clone, Collect, HasPrefixField)]
#[collect(no_drop)]
#[repr(C, align(8))]
pub struct GraphicData<'gc> {
    base: DisplayObjectBase<'gc>,
    shared: Lock<Gc<'gc, GraphicShared<'gc>>>,
    class: Lock<Option<Avm2ClassObject<'gc>>>,
    avm2_object: Lock<Option<Avm2StageObject<'gc>>>,
    /// This is lazily allocated on demand, to make `GraphicData` smaller in the common case.
    #[collect(require_static)]
    drawing: OnceCell<Box<RefCell<Drawing>>>,
    /// A live stretch-sensitive instance can keep its mesh past shared cache eviction.
    #[collect(require_static)]
    last_tessellation: OnceCell<Box<RefCell<Option<InstanceTessellation>>>>,
}

#[derive(Clone)]
struct InstanceTessellation {
    requested_key: TessellationKey,
    mesh: Tessellation,
}

impl<'gc> Graphic<'gc> {
    /// Construct a `Graphic` from it's associated `Shape` tag.
    pub fn from_swf_tag(
        context: &mut UpdateContext<'gc>,
        swf_shape: swf::Shape,
        movie: SwfMovie<'gc>,
    ) -> Self {
        Self::new(context.gc(), swf_shape, movie)
    }

    fn new(mc: &Mutation<'gc>, swf_shape: swf::Shape, movie: SwfMovie<'gc>) -> Self {
        let shared = GraphicShared {
            id: swf_shape.id,
            shape_bounds: swf_shape.shape_bounds,
            edge_bounds: swf_shape.edge_bounds,
            shape: swf_shape,
            movie,
            scaled_handle: RefCell::new(TessellationCache::new()),
            live_tessellations: OnceCell::new(),
            uses_stretch: OnceCell::new(),
        };

        Graphic(Gc::new(
            mc,
            GraphicData {
                base: Default::default(),
                shared: Lock::new(Gc::new(mc, shared)),
                class: Lock::new(None),
                avm2_object: Lock::new(None),
                drawing: OnceCell::new(),
                last_tessellation: OnceCell::new(),
            },
        ))
    }

    /// Construct an empty `Graphic`.
    pub fn empty(context: &mut UpdateContext<'gc>) -> Self {
        Self::new(
            context.gc(),
            swf::Shape {
                version: 32,
                id: 0,
                shape_bounds: Default::default(),
                edge_bounds: Default::default(),
                flags: swf::ShapeFlag::empty(),
                styles: swf::ShapeStyles {
                    fill_styles: Vec::new(),
                    line_styles: Vec::new(),
                },
                shape: Vec::new(),
            },
            *context.root_swf,
        )
    }

    pub fn instantiate(self, mc: &Mutation<'gc>) -> Self {
        Self(Gc::new(mc, (*self.0).clone()))
    }

    pub fn drawing_mut(&self) -> RefMut<'_, Drawing> {
        self.0
            .drawing
            .get_or_init(|| {
                self.clear_last_tessellation();
                Default::default()
            })
            .borrow_mut()
    }

    pub fn set_avm2_class(self, mc: &Mutation<'gc>, class: Avm2ClassObject<'gc>) {
        unlock!(Gc::write(mc, self.0), GraphicData, class).set(Some(class));
    }

    fn set_shared(self, mc: &Mutation<'gc>, shared: Gc<'gc, GraphicShared<'gc>>) {
        if Gc::ptr_eq(self.0.shared.get(), shared) {
            return;
        }
        let data = Gc::write(mc, self.0);
        unlock!(data, GraphicData, shared).set(shared);
        self.clear_last_tessellation();
    }

    fn clear_last_tessellation(self) {
        if let Some(tessellation) = self.0.last_tessellation.get() {
            tessellation.borrow_mut().take();
        }
    }

    /// Returns the best shape handle for the current scale, tessellating if necessary.
    ///
    /// Shapes are not tessellated when they are defined: the first draw tessellates
    /// at the scale it is drawn at.
    fn get_or_retessellate_handle(
        self,
        matrix: Option<&Matrix>,
        register: impl FnOnce(DistilledShape<'_>, TessellationScale) -> ShapeHandle,
    ) -> ShapeHandle {
        // Since graphics are created from a shared shape, we may be able to reuse a
        // cached tessellation from another instance at a similar scale.
        let shared = self.0.shared.get();
        let mut distilled = None;
        let key = matrix.map_or(TessellationKey::Scale(1.0), |matrix| {
            let uses_stretch = *shared.uses_stretch.get_or_init(|| {
                let shape = DistilledShape::from(&shared.shape);
                let uses_stretch =
                    TessellationMode::from_shape(&shape) == TessellationMode::Stretch;
                distilled = Some(shape);
                uses_stretch
            });
            TessellationKey::from_matrix(matrix, uses_stretch)
        });

        let cached = {
            let mut last = self.0.last_tessellation.get().map(|last| last.borrow_mut());
            let retained = if let Some(entry) = last.as_deref_mut().and_then(Option::as_mut) {
                if entry.mesh.key == key {
                    entry.requested_key = key;
                    return entry.mesh.handle.clone();
                }
                Some(entry)
            } else {
                None
            };

            let live_match = shared
                .live_tessellations
                .get()
                .and_then(|live| live.borrow_mut().find(key));
            live_match.or_else(|| {
                let mut cache = shared.scaled_handle.borrow_mut();
                if let Some(entry) = retained.as_ref().filter(|entry| entry.requested_key == key) {
                    // An unchanged transform can keep its previous mesh unless there is now
                    // an exact match. Changed transforms compare all compatible candidates.
                    Some(
                        cache
                            .find_exact_and_touch(key)
                            .unwrap_or_else(|| entry.mesh.clone()),
                    )
                } else {
                    cache.find_near_and_touch(key, retained.map(|entry| &entry.mesh))
                }
            })
        };

        let tessellation = cached.unwrap_or_else(|| {
            let handle = register(
                distilled.unwrap_or_else(|| DistilledShape::from(&shared.shape)),
                key.scale(),
            );
            let mut cache = shared.scaled_handle.borrow_mut();
            tracing::debug!(
                "Graphic id={} retessellated: new_scale={:?}, cache_size={}",
                shared.id,
                key,
                cache.len()
            );
            let tessellation = Tessellation { key, handle };
            if let Some(evicted) = cache.insert(tessellation.clone())
                && let Some(bits) = evicted.key.exact_stretch_key()
                && Arc::strong_count(&evicted.handle.0) > 1
            {
                let live = shared
                    .live_tessellations
                    .get_or_init(|| Box::new(RefCell::new(LiveTessellations::new())));
                live.borrow_mut().insert(bits, &evicted.handle);
            }
            tessellation
        });

        let handle = tessellation.handle.clone();
        if matches!(key, TessellationKey::Stretch(_)) {
            let last = self.0.last_tessellation.get_or_init(Default::default);
            last.replace(Some(InstanceTessellation {
                requested_key: key,
                mesh: tessellation,
            }));
        }

        handle
    }
}

impl<'gc> TDisplayObject<'gc> for Graphic<'gc> {
    fn base(self) -> Gc<'gc, DisplayObjectBase<'gc>> {
        HasPrefixField::as_prefix_gc(self.0)
    }

    fn id(self) -> CharacterId {
        self.0.shared.get().id
    }

    fn self_bounds(self, mode: BoundsMode) -> Rectangle<Twips> {
        let include_strokes = mode.includes_strokes();

        if let Some(drawing) = self.0.drawing.get() {
            drawing.borrow().self_bounds(include_strokes)
        } else if include_strokes {
            self.0.shared.get().shape_bounds
        } else {
            self.0.shared.get().edge_bounds
        }
    }

    fn construct_frame(self, context: &mut UpdateContext<'gc>) {
        if self.movie().is_action_script_3() && self.object2().is_none() {
            let class_object = self
                .0
                .class
                .get()
                .unwrap_or_else(|| context.avm2.classes().shape);

            let mut activation = Avm2Activation::from_nothing(context);

            match Avm2StageObject::for_display_object_childless(
                &mut activation,
                self.into(),
                class_object,
            ) {
                Ok(object) => self.set_object2(activation.context, object),
                Err(err) => {
                    Avm2::uncaught_error(
                        &mut activation,
                        Some(self.into()),
                        err,
                        "Error running AVM2 construction for shape",
                    );
                }
            }

            self.on_construction_complete(context);
        }
    }

    fn replace_with(self, context: &mut UpdateContext<'gc>, id: CharacterId) {
        // Static assets like Graphics can replace themselves via a PlaceObject tag with PlaceObjectAction::Replace.
        // This does not create a new instance, but instead swaps out the underlying static data to point to the new art.
        if let Some(new_graphic) = context
            .library
            .library_for_movie_mut(self.movie())
            .get_graphic(id)
        {
            self.set_shared(context.gc(), new_graphic.0.shared.get());
        } else {
            tracing::warn!("PlaceObject: expected Graphic at character ID {}", id);
        }
        self.invalidate_cached_bitmap();
    }

    fn render_self(self, context: &mut RenderContext<'_, 'gc>) {
        if !context.is_offscreen
            && !self
                .world_bounds(BoundsMode::Engine)
                .intersects(&context.stage.view_bounds())
        {
            // Off-screen; culled
            return;
        }

        if let Some(drawing) = self.0.drawing.get() {
            drawing.borrow().render(context);
        } else if !self.0.shared.get().shape.shape.is_empty() {
            let transform = context.transform_stack.transform();

            let matrix = context
                .renderer
                .supports_scaled_shapes()
                .then_some(&transform.matrix);
            let handle = self.get_or_retessellate_handle(matrix, |shape, scale| {
                let library = context
                    .library
                    .library_for_movie(self.movie())
                    .expect("Graphic's movie has a library");
                context.renderer.register_shape_with_scale(
                    shape,
                    &MovieLibrarySource { library },
                    scale,
                )
            });

            context.commands.render_shape(handle, transform)
        }
    }

    fn hit_test_shape(
        self,
        _context: &mut UpdateContext<'gc>,
        point: Point<Twips>,
        options: HitTestOptions,
    ) -> bool {
        // Transform point to local coordinates and test.
        if (!options.contains(HitTestOptions::SKIP_INVISIBLE) || self.visible())
            && self.world_bounds(BoundsMode::Engine).contains(point)
        {
            let Some(local_matrix) = self.global_to_local_matrix() else {
                return false;
            };
            let point = local_matrix * point;
            if let Some(drawing) = self.0.drawing.get() {
                if drawing.borrow().hit_test(point, &local_matrix) {
                    return true;
                }
            } else {
                let shape = &self.0.shared.get().shape;
                return ruffle_render::shape_utils::shape_hit_test(shape, point, &local_matrix);
            }
        }

        false
    }

    fn post_instantiation(
        self,
        context: &mut UpdateContext<'gc>,
        _init_object: Option<Avm1Object<'gc>>,
        _instantiated_by: Instantiator,
        _run_frame: bool,
    ) {
        if self.movie().is_action_script_3() {
            self.set_default_instance_name(context);
        }
    }

    fn movie(self) -> SwfMovie<'gc> {
        self.0.shared.get().movie
    }

    fn object1(self) -> Option<Avm1Object<'gc>> {
        None
    }

    fn object2(self) -> Option<Avm2StageObject<'gc>> {
        self.0.avm2_object.get()
    }

    fn set_object2(self, context: &mut UpdateContext<'gc>, to: Avm2StageObject<'gc>) {
        let mc = context.gc();
        unlock!(Gc::write(mc, self.0), GraphicData, avm2_object).set(Some(to));
    }

    fn as_drawing(&self) -> Option<RefMut<'_, Drawing>> {
        Some(self.drawing_mut())
    }
}

/// Data shared between all instances of a Graphic.
#[derive(Collect)]
#[collect(no_drop)]
struct GraphicShared<'gc> {
    movie: SwfMovie<'gc>,
    id: CharacterId,

    #[collect(require_static)]
    shape: swf::Shape,

    #[collect(require_static)]
    shape_bounds: Rectangle<Twips>,

    #[collect(require_static)]
    edge_bounds: Rectangle<Twips>,

    #[collect(require_static)]
    scaled_handle: RefCell<TessellationCache>,

    #[collect(require_static)]
    live_tessellations: OnceCell<Box<RefCell<LiveTessellations>>>,

    #[collect(require_static)]
    uses_stretch: OnceCell<bool>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tag_utils::SwfMovieData;
    use gc_arena::arena::rootless_mutate;
    use ruffle_render::backend::ShapeHandleImpl;
    use std::cell::Cell;
    use std::sync::Arc;

    #[derive(Debug)]
    struct TestShape;

    impl ShapeHandleImpl for TestShape {}

    #[test]
    fn stretched_graphics_retain_their_mesh_until_the_art_changes() {
        rootless_mutate(|mc| {
            let movie = SwfMovie::new(mc, SwfMovieData::empty(32, None));
            let graphic = |id| {
                Graphic::new(
                    mc,
                    swf::Shape {
                        version: 4,
                        id,
                        shape_bounds: Default::default(),
                        edge_bounds: Default::default(),
                        flags: swf::ShapeFlag::empty(),
                        styles: swf::ShapeStyles {
                            fill_styles: Vec::new(),
                            line_styles: vec![swf::LineStyle::new().with_width(Twips::ZERO)],
                        },
                        shape: vec![
                            swf::ShapeRecord::StyleChange(Box::new(swf::StyleChangeData {
                                move_to: None,
                                fill_style_0: None,
                                fill_style_1: None,
                                line_style: Some(1),
                                new_styles: None,
                            })),
                            swf::ShapeRecord::StraightEdge {
                                delta: swf::PointDelta::new(Twips::from_pixels_i32(4), Twips::ZERO),
                            },
                        ],
                    },
                    movie,
                )
            };
            let symbol = graphic(1);
            let instances: Vec<_> = (0..8)
                .map(|index| {
                    (
                        symbol.instantiate(mc),
                        Matrix::scale(2.0f32.powi(index), 1.0),
                    )
                })
                .collect();
            let registrations = Cell::new(0);
            let register = |_: DistilledShape<'_>, _: TessellationScale| {
                registrations.set(registrations.get() + 1);
                ShapeHandle(Arc::new(TestShape))
            };
            let (first, first_matrix) = instances[0];
            let weak_handle = Arc::downgrade(
                &first
                    .get_or_retessellate_handle(Some(&first_matrix), register)
                    .0,
            );

            for (instance, matrix) in &instances[1..] {
                instance.get_or_retessellate_handle(Some(matrix), register);
            }
            assert_eq!(registrations.get(), instances.len());
            for (instance, matrix) in &instances {
                instance.get_or_retessellate_handle(Some(matrix), register);
            }
            assert_eq!(registrations.get(), instances.len());

            first.set_shared(mc, graphic(2).0.shared.get());
            assert!(weak_handle.upgrade().is_none());
            first.get_or_retessellate_handle(Some(&first_matrix), register);
            assert_eq!(registrations.get(), instances.len() + 1);

            drop(first.drawing_mut());
            assert!(first.0.last_tessellation.get().unwrap().borrow().is_none());

            let symbol = graphic(3);
            let smaller = symbol.instantiate(mc);
            let larger = symbol.instantiate(mc);
            let old = smaller.get_or_retessellate_handle(Some(&Matrix::IDENTITY), register);
            let large_matrix = Matrix::scale(2.1, 2.1);
            let large = larger.get_or_retessellate_handle(Some(&large_matrix), register);
            assert!(!Arc::ptr_eq(&old.0, &large.0));
            let target = Matrix::scale(1.99, 1.99);
            for instance in [smaller, larger] {
                let handle = instance.get_or_retessellate_handle(Some(&target), register);
                assert!(Arc::ptr_eq(&handle.0, &large.0));
            }

            let symbol = graphic(4);
            let cycling_instances: Vec<_> = (0..32).map(|_| symbol.instantiate(mc)).collect();
            let registrations_before_cycling = registrations.get();
            for frame in 0..2 {
                for (index, instance) in cycling_instances.iter().enumerate() {
                    let group = (index + frame * 3) % 8;
                    let matrix = Matrix::scale(2.0f32.powi(group as i32), 1.0);
                    instance.get_or_retessellate_handle(Some(&matrix), register);
                }
                assert_eq!(registrations.get() - registrations_before_cycling, 8);
            }
        });
    }
}
