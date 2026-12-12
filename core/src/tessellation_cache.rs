use ruffle_render::backend::{ShapeHandle, ShapeHandleImpl};
use ruffle_render::matrix::Matrix;
use ruffle_render::shape_utils::{
    DistilledShape, DrawCommand, DrawPath, TessellationScale, stroke_uses_tessellation_stretch,
};
use smallvec::SmallVec;
use std::collections::HashMap;
use std::sync::{Arc, Weak};

/// The scale ratio threshold beyond which a graphic or a drawing will be retessellated.
const RETESSELLATION_SCALE_THRESHOLD: f32 = 2.0;

/// The stretch threshold beyond which a graphic or a drawing will be retessellated.
///
/// Thin strokes are tessellated with their width on screen, so reusing a tessellation
/// made for a different aspect ratio would visibly stretch them.
const RETESSELLATION_STRETCH_THRESHOLD: f32 = 1.1;

/// The maximum number of retessellated shapes to cache per original shape.
const RETESSELLATION_CACHE_SIZE: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TessellationMode {
    FillOnly,
    Scale,
    Stretch,
}

impl TessellationMode {
    pub(crate) fn from_shape(shape: &DistilledShape<'_>) -> Self {
        let mut mode = Self::FillOnly;
        for path in &shape.paths {
            if let DrawPath::Stroke {
                style, commands, ..
            } = path
                && commands
                    .iter()
                    .any(|cmd| !matches!(cmd, DrawCommand::MoveTo(_)))
            {
                if stroke_uses_tessellation_stretch(style) {
                    return Self::Stretch;
                }
                mode = Self::Scale;
            }
        }
        mode
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TessellationKey {
    Scale(f32),
    Stretch(TessellationScale),
}

impl TessellationKey {
    pub(crate) fn from_matrix(matrix: &Matrix, uses_stretch: bool) -> Self {
        if uses_stretch {
            Self::Stretch(TessellationScale::from_matrix(matrix))
        } else {
            Self::Scale(TessellationScale::scalar_from_matrix(matrix))
        }
    }

    pub(crate) fn scale(self) -> TessellationScale {
        match self {
            Self::Scale(scale) => TessellationScale::uniform(scale),
            Self::Stretch(scale) => scale,
        }
    }

    pub(crate) fn exact_stretch_key(self) -> Option<[u32; 3]> {
        match self {
            Self::Scale(_) => None,
            Self::Stretch(stretch) => stretch.exact_key(),
        }
    }

    fn deviation(self, target: Self) -> Option<f32> {
        if self == target {
            return Some(0.0);
        }

        match (self, target) {
            (Self::Scale(cached), Self::Scale(target)) => {
                let ratio = (target / cached).abs();
                let threshold = RETESSELLATION_SCALE_THRESHOLD;
                (1.0 / threshold..=threshold)
                    .contains(&ratio)
                    .then(|| (ratio - 1.0).abs())
            }
            (Self::Stretch(cached), Self::Stretch(target)) => {
                let distortion = cached.distortion(&target);
                (distortion.scale <= RETESSELLATION_SCALE_THRESHOLD
                    && distortion.stretch <= RETESSELLATION_STRETCH_THRESHOLD)
                    .then_some(distortion.scale * distortion.stretch - 1.0)
            }
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Tessellation {
    pub(crate) key: TessellationKey,
    pub(crate) handle: ShapeHandle,
}

/// Exact lookup for meshes evicted from the LRU that can still be held by instances.
pub(crate) struct LiveTessellations {
    entries: HashMap<[u32; 3], Weak<dyn ShapeHandleImpl>>,
    next_prune: usize,
}

impl LiveTessellations {
    pub(crate) fn new() -> Self {
        Self {
            entries: HashMap::new(),
            next_prune: 8,
        }
    }

    pub(crate) fn find(&mut self, key: TessellationKey) -> Option<Tessellation> {
        let bits = key.exact_stretch_key()?;
        if let Some(handle) = self.entries.get(&bits)?.upgrade() {
            Some(Tessellation {
                key,
                handle: ShapeHandle(handle),
            })
        } else {
            self.entries.remove(&bits);
            None
        }
    }

    pub(crate) fn insert(&mut self, bits: [u32; 3], handle: &ShapeHandle) {
        if self.entries.len() >= self.next_prune {
            self.entries.retain(|_, handle| handle.strong_count() != 0);
            self.next_prune = self.entries.len().saturating_mul(2).max(8);
            // `retain` scans every bucket. Reduce the cost of future sweeps after a large drop.
            if self.entries.capacity() > self.next_prune.saturating_mul(2) {
                self.entries.shrink_to(self.next_prune);
            }
        }
        self.entries.insert(bits, Arc::downgrade(&handle.0));
    }
}

#[derive(Clone, Debug)]
pub(crate) struct TessellationCache {
    entries: SmallVec<[Tessellation; RETESSELLATION_CACHE_SIZE]>,
}

/// A cache for tessellated shapes at different scales, using a simple LRU eviction policy.
/// (LRU index: 0, MRU index: len - 1)
///
/// The cache stores a fixed number of entries, and when it is full, the least recently
/// used entry is evicted to make room for new entries.
///
/// This is used to avoid retessellating shapes at similar scales multiple times, which can be expensive.
impl TessellationCache {
    /// Creates a new, empty tessellation cache.
    pub(crate) fn new() -> Self {
        Self {
            entries: SmallVec::new(),
        }
    }

    /// Finds the mesh with the closest scale, including a mesh retained by an instance.
    ///
    /// If the closest scale is NOT within the retessellation thresholds,
    /// then `None` is returned, indicating that the shape should be retessellated at the target scale.
    pub(crate) fn find_near_and_touch(
        &mut self,
        target: TessellationKey,
        retained: Option<&Tessellation>,
    ) -> Option<Tessellation> {
        let retained = retained.and_then(|entry| Some((entry, entry.key.deviation(target)?)));
        let mut best_index = None;
        let mut best_deviation = retained.map_or(f32::INFINITY, |(_, deviation)| deviation);

        for (index, entry) in self.entries.iter().enumerate() {
            if let Some(deviation) = entry.key.deviation(target)
                && deviation < best_deviation
            {
                best_deviation = deviation;
                best_index = Some(index);
            }
        }

        // If we found a suitable cached entry, move it to the most recently used position.
        best_index
            .map(|index| self.touch_entry(index))
            .or_else(|| retained.map(|(entry, _)| entry.clone()))
    }

    /// Looks for an exact match before reusing a previously chosen approximate mesh.
    pub(crate) fn find_exact_and_touch(&mut self, target: TessellationKey) -> Option<Tessellation> {
        let index = self.entries.iter().position(|entry| entry.key == target)?;
        Some(self.touch_entry(index))
    }

    /// Inserts a new cached shape handle with the given scale.
    ///
    /// If the cache is full, the least recently used entry will be evicted to make room for the new entry.
    /// We assume that the caller has already checked that the new entry is not too similar to existing entries.
    pub(crate) fn insert(&mut self, entry: Tessellation) -> Option<Tessellation> {
        let evicted =
            (self.entries.len() == RETESSELLATION_CACHE_SIZE).then(|| self.entries.remove(0));
        self.entries.push(entry);
        evicted
    }

    /// Returns the number of cached entries currently stored in the cache.
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    /// Moves the entry at the given index to the most recently used position and returns its shape handle.
    fn touch_entry(&mut self, index: usize) -> Tessellation {
        let most_recent = self.entries.len() - 1;
        if index != most_recent {
            self.entries[index..].rotate_left(1);
        }
        self.entries[most_recent].clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ruffle_render::backend::ShapeHandleImpl;
    use std::sync::Arc;

    #[derive(Debug)]
    struct TestShape;

    impl ShapeHandleImpl for TestShape {}

    #[test]
    fn scalar_keys_reuse_differently_stretched_shapes() {
        let horizontal = Matrix::scale(8.0, 1.0);
        let vertical = Matrix::scale(1.0, 8.0);
        let mut cache = TessellationCache::new();
        for uses_stretch in [false, true] {
            let horizontal = TessellationKey::from_matrix(&horizontal, uses_stretch);
            let vertical = TessellationKey::from_matrix(&vertical, uses_stretch);
            cache.insert(Tessellation {
                key: horizontal,
                handle: ShapeHandle(Arc::new(TestShape)),
            });

            assert_eq!(
                cache.find_near_and_touch(vertical, None).is_some(),
                !uses_stretch
            );
        }
    }

    #[test]
    fn reused_tessellation_keeps_its_original_key() {
        let key = TessellationKey::Stretch(TessellationScale::IDENTITY);
        let mut cache = TessellationCache::new();
        cache.insert(Tessellation {
            key,
            handle: ShapeHandle(Arc::new(TestShape)),
        });

        let requested = TessellationKey::Stretch(TessellationScale::uniform(1.5));
        let matched = cache.find_near_and_touch(requested, None).unwrap();
        assert_eq!(matched.key, key);
        let beyond_original = TessellationKey::Stretch(TessellationScale::uniform(2.5));
        assert!(matched.key.deviation(beyond_original).is_none());
    }

    #[test]
    fn live_tessellations_prune_dead_handles() {
        let mut live = LiveTessellations::new();
        for scale in 1..=64 {
            let key = TessellationKey::Stretch(TessellationScale::uniform(scale as f32));
            let handle = ShapeHandle(Arc::new(TestShape));
            live.insert(key.exact_stretch_key().unwrap(), &handle);
        }
        assert!(live.entries.len() <= 8);

        let last = TessellationKey::Stretch(TessellationScale::uniform(64.0));
        assert!(live.find(last).is_none());
        assert!(
            !live
                .entries
                .contains_key(&last.exact_stretch_key().unwrap())
        );
    }

    #[test]
    fn live_tessellations_release_historical_capacity() {
        let mut live = LiveTessellations::new();
        let handles: Vec<_> = (1..=128)
            .map(|scale| {
                let key = TessellationScale::uniform(scale as f32)
                    .exact_key()
                    .unwrap();
                let handle = ShapeHandle(Arc::new(TestShape));
                live.insert(key, &handle);
                handle
            })
            .collect();
        let peak_capacity = live.entries.capacity();
        drop(handles);

        let key = TessellationScale::uniform(129.0).exact_key().unwrap();
        live.insert(key, &ShapeHandle(Arc::new(TestShape)));
        assert_eq!(live.entries.len(), 1);
        assert!(live.entries.capacity() < peak_capacity / 2);
    }
}
