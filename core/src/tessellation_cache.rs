use ruffle_render::backend::ShapeHandle;
use ruffle_render::matrix::Matrix;
use ruffle_render::shape_utils::{DistilledShape, DrawCommand, DrawPath, TessellationScale};
use smallvec::SmallVec;

/// The scale ratio threshold beyond which a fill-only mesh will be retessellated.
const RETESSELLATION_SCALE_THRESHOLD: f32 = 2.0;

/// The scale and stretch threshold for a stroke mesh. Excessive distortion can
/// change the on-screen stroke width and the shape of caps and joins.
const STROKE_RETESSELLATION_THRESHOLD: f32 = 1.1;

/// The maximum number of retessellated shapes to cache per original shape.
const RETESSELLATION_CACHE_SIZE: usize = 4;

pub(crate) fn has_drawable_stroke(shape: &DistilledShape<'_>) -> bool {
    shape.paths.iter().any(|path| {
        matches!(
            path,
            DrawPath::Stroke { commands, .. }
                if commands.iter().any(|cmd| !matches!(cmd, DrawCommand::MoveTo(_)))
        )
    })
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
                (distortion.scale <= STROKE_RETESSELLATION_THRESHOLD
                    && distortion.stretch <= STROKE_RETESSELLATION_THRESHOLD)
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

    /// Finds the mesh with the closest scale, from the shared cache.
    ///
    /// If the closest scale is NOT within the retessellation thresholds,
    /// then `None` is returned, indicating that the shape should be retessellated at the target scale.
    pub(crate) fn find_near_and_touch(&mut self, target: TessellationKey) -> Option<Tessellation> {
        let mut best_index = None;
        let mut best_deviation = f32::INFINITY;

        for (index, entry) in self.entries.iter().enumerate() {
            if let Some(deviation) = entry.key.deviation(target)
                && deviation < best_deviation
            {
                best_deviation = deviation;
                best_index = Some(index);
            }
        }

        // If we found a suitable cached entry, move it to the most recently used position.
        best_index.map(|index| self.touch_entry(index))
    }

    /// Inserts a new cached shape handle with the given scale.
    ///
    /// If the cache is full, the least recently used entry will be evicted to make room for the new entry.
    /// We assume that the caller has already checked that the new entry is not too similar to existing entries.
    pub(crate) fn insert(&mut self, entry: Tessellation) {
        if self.entries.len() == RETESSELLATION_CACHE_SIZE {
            self.entries.remove(0);
        }
        self.entries.push(entry);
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

            assert_eq!(cache.find_near_and_touch(vertical).is_some(), !uses_stretch);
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

        let requested = TessellationKey::Stretch(TessellationScale::uniform(1.08));
        let matched = cache.find_near_and_touch(requested).unwrap();
        assert_eq!(matched.key, key);
        let beyond_original = TessellationKey::Stretch(TessellationScale::uniform(1.15));
        assert!(matched.key.deviation(beyond_original).is_none());
    }
}
