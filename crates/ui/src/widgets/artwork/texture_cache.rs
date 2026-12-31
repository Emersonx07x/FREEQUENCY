use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Weak};

use gtk::gdk;
use gtk::glib;
use gtk::prelude::{Cast, ObjectExt};
use rufin_core::artwork::{ArtworkKey, DecodedImage};

use rufin_core::resource_policy::TextureBudget;
use rufin_core::settings::app::FreequencyPerformanceProfile;

// Amortize weak-index cleanup across insertions, rather than walking the
// entire catalogue of live textures for every decoded cover.
const LIVE_SWEEP_INTERVAL: usize = 128;

pub struct TextureCache {
    entries: HashMap<ArtworkKey, TextureEntry>,
    live_textures: HashMap<ArtworkKey, LiveTexture>,
    // Retained entries only: keep the secondary index within the same byte/count
    // budget, with no duplicate GTK textures or alias entries.
    image_keys: HashMap<String, BTreeSet<ArtworkKey>>,
    order: BTreeSet<TextureAccess>,
    bytes: usize,
    insertions_since_sweep: usize,
    next_access: u64,
    max_textures: usize,
    max_bytes: usize,
}

#[derive(Clone)]
struct LiveTexture {
    texture: glib::WeakRef<gdk::Texture>,
    // The texture itself owns the DecodedImage (and therefore its animation).
    // A weak index must not independently keep compressed frames alive.
    animation: Option<Weak<[u8]>>,
    bytes: usize,
}

struct TextureEntry {
    texture: gdk::Texture,
    /// The animated image the texture is the first frame of.
    animation: Option<Arc<[u8]>>,
    bytes: usize,
    last_used: u64,
}

/// A cover's texture, and its animated image when it has one.
pub(super) type CachedTexture = (gdk::Texture, Option<Arc<[u8]>>);

#[derive(Clone, Eq, Ord, PartialEq, PartialOrd)]
struct TextureAccess {
    last_used: u64,
    key: ArtworkKey,
}

struct TexturePixels(Arc<DecodedImage>);

impl AsRef<[u8]> for TexturePixels {
    fn as_ref(&self) -> &[u8] {
        self.0.rgba()
    }
}

impl TextureCache {
    fn with_limits(max_textures: usize, max_bytes: usize) -> Self {
        Self {
            entries: HashMap::new(),
            live_textures: HashMap::new(),
            image_keys: HashMap::new(),
            order: BTreeSet::new(),
            bytes: 0,
            insertions_since_sweep: 0,
            next_access: 0,
            max_textures,
            max_bytes,
        }
    }

    /// Limit retained textures, not the resolution or lifetime of visible covers.
    pub(super) fn set_budget(&mut self, budget: TextureBudget) {
        let (max_textures, max_bytes) = (budget.entries, budget.bytes);
        if (self.max_textures, self.max_bytes) == (max_textures, max_bytes) {
            return;
        }
        self.max_textures = max_textures;
        self.max_bytes = max_bytes;
        self.evict_to_limits();
        self.sweep_live_textures();
    }

    fn sweep_live_textures(&mut self) {
        self.live_textures.retain(|_, entry| entry.texture.upgrade().is_some());
        self.insertions_since_sweep = 0;
    }

    fn get(&mut self, key: &ArtworkKey) -> Option<CachedTexture> {
        let last_used = self.next_access();
        let (previous_access, cached) = {
            let entry = self.entries.get_mut(key)?;
            let previous_access = TextureAccess {
                last_used: entry.last_used,
                key: key.clone(),
            };
            entry.last_used = last_used;
            (
                previous_access,
                (entry.texture.clone(), entry.animation.clone()),
            )
        };
        self.order.remove(&previous_access);
        self.order.insert(TextureAccess {
            last_used,
            key: key.clone(),
        });
        Some(cached)
    }

    fn insert(&mut self, key: ArtworkKey, (texture, animation): CachedTexture, bytes: usize) {
        self.remove(&key);
        self.live_textures.insert(
            key.clone(),
            LiveTexture {
                texture: texture.downgrade(),
                animation: animation.as_ref().map(Arc::downgrade),
                bytes,
            },
        );
        // A cover larger than the whole retained budget can still be shown.
        // Keep only its weak identity; do not flush every smaller cached cover.
        if self.max_textures != 0 && bytes <= self.max_bytes {
            let last_used = self.next_access();
            self.bytes = self.bytes.saturating_add(bytes);
            self.entries.insert(
                key.clone(),
                TextureEntry {
                    texture,
                    animation,
                    bytes,
                    last_used,
                },
            );
            self.image_keys.entry(key.image()).or_default().insert(key.clone());
            self.order.insert(TextureAccess { last_used, key });
            self.evict_to_limits();
        }
        self.insertions_since_sweep += 1;
        if self.insertions_since_sweep >= LIVE_SWEEP_INTERVAL {
            self.sweep_live_textures();
        }
    }

    pub(super) fn cached_texture(&mut self, key: &ArtworkKey) -> Option<CachedTexture> {
        if let Some(cached) = self.get(key) {
            return Some(cached);
        }
        let live = self.live_textures.get(key)?.clone();
        let Some(texture) = live.texture.upgrade() else {
            self.live_textures.remove(key);
            return None;
        };
        let animation = match live.animation {
            Some(animation) => match animation.upgrade() {
                Some(animation) => Some(animation),
                None => {
                    // A partial entry would silently turn animated artwork into
                    // a still. Reload it through the normal artwork path instead.
                    self.live_textures.remove(key);
                    return None;
                }
            },
            None => None,
        };
        let cached = (texture, animation);
        self.insert(key.clone(), cached.clone(), live.bytes);
        Some(cached)
    }

    /// A still thumbnail can use the smallest adequate retained texture directly.
    /// The exact key lookup remains first, and animated/original consumers retain
    /// their existing path. On a cold miss only this image family is examined.
    pub(super) fn cached_thumbnail(&mut self, requested: &ArtworkKey) -> Option<CachedTexture> {
        if let Some(exact) = self.cached_texture(requested) {
            return Some(exact);
        }
        let key = self.image_keys.get(&requested.image())?
            .iter()
            .filter_map(|key| key.compatible_render_size(requested).map(|size| (size, key)))
            .min_by_key(|(size, _)| *size)
            .map(|(_, key)| key.clone())?;
        self.get(&key)
    }

    fn remove(&mut self, key: &ArtworkKey) -> Option<TextureEntry> {
        let entry = self.entries.remove(key)?;
        let family = key.image();
        if let Some(keys) = self.image_keys.get_mut(&family) {
            keys.remove(key);
            if keys.is_empty() {
                self.image_keys.remove(&family);
            }
        }
        self.order.remove(&TextureAccess {
            last_used: entry.last_used,
            key: key.clone(),
        });
        self.bytes = self.bytes.saturating_sub(entry.bytes);
        Some(entry)
    }

    fn next_access(&mut self) -> u64 {
        self.next_access = self.next_access.wrapping_add(1).max(1);
        self.next_access
    }

    fn evict_to_limits(&mut self) {
        let previous_bytes = self.bytes;
        while self.entries.len() > self.max_textures || self.bytes > self.max_bytes {
            let Some(key) = self.order.first().map(|access| access.key.clone()) else {
                break;
            };
            self.remove(&key);
            if self.live_textures.get(&key).is_some_and(|entry| entry.texture.upgrade().is_none()) {
                self.live_textures.remove(&key);
            }
        }
        if self.bytes < previous_bytes {
            process_memory::request_reclaim();
        }
    }

    #[cfg(test)]
    fn assert_consistent(&self) {
        let bytes = self
            .entries
            .values()
            .map(|entry| entry.bytes)
            .sum::<usize>();
        assert_eq!(self.bytes, bytes);
        assert!(self.bytes <= self.max_bytes);
        assert!(self.order.len() <= self.max_textures);
        assert_eq!(self.order.len(), self.entries.len());
        assert_eq!(self.image_keys.values().map(BTreeSet::len).sum::<usize>(), self.entries.len());
        for (family, keys) in &self.image_keys {
            assert!(!keys.is_empty());
            assert!(keys.iter().all(|key| key.image() == *family && self.entries.contains_key(key)));
        }
        for (key, entry) in &self.entries {
            let access = TextureAccess {
                last_used: entry.last_used,
                key: key.clone(),
            };
            assert!(self.order.contains(&access));
        }
    }
}

impl Default for TextureCache {
    fn default() -> Self {
        let budget = FreequencyPerformanceProfile::default().resources().texture_cache;
        Self::with_limits(budget.entries, budget.bytes)
    }
}

impl TextureCache {
    pub fn texture(&mut self, image: Arc<DecodedImage>) -> Option<gdk::Texture> {
        let identity = image.key().clone();
        if let Some((texture, _)) = self.cached_texture(&identity) {
            return Some(texture);
        }
        let animation = image.animation_bytes().cloned();
        let bytes = image.rgba().len() + animation.as_ref().map_or(0, |bytes| bytes.len());
        let texture = texture_from_decoded(image)?;
        self.insert(identity, (texture.clone(), animation), bytes);
        Some(texture)
    }
}

fn texture_from_decoded(image: Arc<DecodedImage>) -> Option<gdk::Texture> {
    let width = i32::try_from(image.width()).ok()?;
    let height = i32::try_from(image.height()).ok()?;
    let row_stride = usize::try_from(image.row_stride()).ok()?;
    let bytes = glib::Bytes::from_owned(TexturePixels(image));
    Some(
        gdk::MemoryTexture::new(
            width,
            height,
            gdk::MemoryFormat::R8g8b8a8,
            &bytes,
            row_stride,
        )
        .upcast(),
    )
}

pub(super) fn texture_from_preview(image: rufin_core::artwork::RgbaImage) -> Option<gdk::Texture> {
    let width = i32::try_from(image.width()).ok()?;
    let height = i32::try_from(image.height()).ok()?;
    let row_stride = usize::try_from(image.row_stride()).ok()?;
    let bytes = glib::Bytes::from_owned(image);
    Some(
        gdk::MemoryTexture::new(
            width,
            height,
            gdk::MemoryFormat::R8g8b8a8,
            &bytes,
            row_stride,
        )
        .upcast(),
    )
}

#[cfg(test)]
mod tests {
    use gtk::prelude::ObjectType;
    use proptest::prelude::*;

    use super::*;

    fn texture(value: u8) -> gdk::Texture {
        let bytes = glib::Bytes::from_owned([value, value, value, 255]);
        gdk::MemoryTexture::new(1, 1, gdk::MemoryFormat::R8g8b8a8, &bytes, 4).upcast()
    }

    fn keys() -> &'static [ArtworkKey; 24] {
        static KEYS: std::sync::OnceLock<[ArtworkKey; 24]> = std::sync::OnceLock::new();
        KEYS.get_or_init(|| {
            let root = tempfile::tempdir().unwrap();
            let runtime = tokio::runtime::Runtime::new().unwrap();
            let catalog = runtime
                .block_on(library::Catalog::open(root.path().join("library.sqlite3")))
                .unwrap();
            let artwork = rufin_core::artwork::Artwork::new(
                root.path().join("covers"),
                runtime.handle().clone(),
                std::sync::Arc::new(catalog),
                |_| None,
            )
            .unwrap();
            std::array::from_fn(|index| {
                let binding = sources::native_artwork_binding(
                    "texture-test",
                    &sources::NativeImageRef::new(index.to_string(), None),
                )
                .unwrap();
                artwork.key(
                    &rufin_core::artwork::ArtworkRequest::new(
                        rufin_core::artwork::ArtworkBinding::opaque(&binding),
                        32,
                    )
                    .cache_only(),
                )
            })
        })
    }

    #[test]
    fn freequency_cache_thumbnail_reuses_smallest_adequate_texture_without_aliases() {
        let root = tempfile::tempdir().unwrap();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let catalog = runtime.block_on(library::Catalog::open(root.path().join("library.sqlite3"))).unwrap();
        let artwork = rufin_core::artwork::Artwork::new(
            root.path().join("covers"), runtime.handle().clone(), Arc::new(catalog), |_| None,
        ).unwrap();
        let binding = sources::native_artwork_binding(
            "texture-test", &sources::NativeImageRef::new("same".to_string(), None),
        ).unwrap();
        let binding = rufin_core::artwork::ArtworkBinding::opaque(&binding);
        let request = |size| rufin_core::artwork::ArtworkRequest::new(binding.clone(), size);
        let small = artwork.key(&request(48));
        let medium = artwork.key(&request(96));
        let large = artwork.key(&request(256));
        let original = artwork.key(&rufin_core::artwork::ArtworkRequest::original(binding.clone(), 48));
        let cache_only = artwork.key(&request(48).cache_only());
        let too_large = artwork.key(&request(512));
        let mut cache = TextureCache::with_limits(2, 8);
        let medium_texture = texture(1);
        let large_texture = texture(2);
        cache.insert(medium.clone(), (medium_texture.clone(), None), 4);
        cache.insert(large.clone(), (large_texture.clone(), None), 4);
        assert_eq!(cache.cached_thumbnail(&small).unwrap().0.as_ptr(), medium_texture.as_ptr());
        assert_eq!(cache.entries.len(), 2);
        assert_eq!(cache.bytes, 8);
        assert!(cache.cached_thumbnail(&original).is_none());
        assert!(cache.cached_thumbnail(&cache_only).is_none());
        assert!(cache.cached_thumbnail(&too_large).is_none());
        cache.remove(&medium);
        assert_eq!(cache.cached_thumbnail(&small).unwrap().0.as_ptr(), large_texture.as_ptr());
        cache.set_budget(TextureBudget { entries: 0, bytes: 0 });
        assert!(cache.image_keys.is_empty());
        cache.assert_consistent();
    }

    #[test]
    fn cache_reuses_one_texture_and_evicts_by_owned_bytes() {
        let mut cache = TextureCache::with_limits(3, 8);
        let keys = keys();
        let first = texture(1);
        let second = texture(2);
        cache.insert(keys[1].clone(), (first.clone(), None), 4);
        cache.insert(keys[2].clone(), (second.clone(), None), 4);
        let reused = cache
            .get(&keys[1])
            .expect("the first texture remains cached");
        assert_eq!(reused.0.as_ptr(), first.as_ptr());

        cache.insert(keys[3].clone(), (texture(3), None), 4);

        assert_eq!(cache.bytes, 8);
        assert!(
            cache.get(&keys[1]).is_some(),
            "the recent texture stays cached"
        );
        assert!(
            cache.get(&keys[2]).is_none(),
            "the older strong entry is evicted"
        );
        let revived = cache
            .cached_texture(&keys[2])
            .expect("a mounted texture remains interned after LRU eviction");
        assert_eq!(revived.0.as_ptr(), second.as_ptr());
        assert_eq!(cache.bytes, 8);
    }

    #[test]
    fn economical_budget_evicts_retained_textures_but_keeps_visible_ones() {
        let keys = keys();
        let visible = texture(1);
        let mut cache = TextureCache::default();
        cache.insert(keys[1].clone(), (visible.clone(), None), 12 * 1024 * 1024);
        cache.insert(keys[2].clone(), (texture(2), None), 12 * 1024 * 1024);
        assert_eq!(cache.bytes, 24 * 1024 * 1024);
        let budget = FreequencyPerformanceProfile::Economical.resources().texture_cache;
        cache.set_budget(budget);
        assert_eq!(cache.max_bytes, budget.bytes);
        assert_eq!(cache.max_textures, budget.entries);
        assert!(cache.get(&keys[1]).is_none());
        assert_eq!(cache.cached_texture(&keys[1]).unwrap().0.as_ptr(), visible.as_ptr());
        cache.assert_consistent();
        let budget = FreequencyPerformanceProfile::Balanced.resources().texture_cache;
        cache.set_budget(budget);
        assert_eq!(cache.max_bytes, budget.bytes);
        assert_eq!(cache.max_textures, budget.entries);
    }

    #[test]
    fn freequency_cache_oversized_texture_does_not_evict_small_covers() {
        let keys = keys();
        let mut cache = TextureCache::with_limits(4, 8);
        let small = texture(1);
        let large = texture(2);
        cache.insert(keys[0].clone(), (small.clone(), None), 4);
        cache.insert(keys[1].clone(), (large.clone(), None), 16);
        assert_eq!(cache.bytes, 4);
        assert!(cache.get(&keys[1]).is_none());
        assert_eq!(cache.cached_texture(&keys[1]).unwrap().0.as_ptr(), large.as_ptr());
        assert_eq!(cache.get(&keys[0]).unwrap().0.as_ptr(), small.as_ptr());
        cache.assert_consistent();
    }

    #[test]
    fn freequency_cache_weak_index_does_not_own_evicted_animation() {
        let keys = keys();
        let mut cache = TextureCache::with_limits(1, 8);
        let animated = texture(1);
        let frames: Arc<[u8]> = Arc::from([1u8, 2, 3, 4]);
        let weak = Arc::downgrade(&frames);
        cache.insert(keys[0].clone(), (animated.clone(), Some(frames.clone())), 8);
        cache.insert(keys[1].clone(), (texture(2), None), 4);
        assert!(cache.get(&keys[0]).is_none());
        assert_eq!(cache.live_textures.len(), 2);
        // In production the texture owns the decoded image; this test keeps
        // the frame bytes alive explicitly to model a visible animation.
        let reused = cache.cached_texture(&keys[0]).unwrap();
        assert!(Arc::ptr_eq(reused.1.as_ref().unwrap(), &frames));
        drop(reused);
        cache.insert(keys[1].clone(), (texture(2), None), 4);
        drop(frames);
        assert!(weak.upgrade().is_none());
        assert!(cache.cached_texture(&keys[0]).is_none());
        cache.assert_consistent();
    }

    #[test]
    fn freequency_cache_live_index_sweeps_dead_references_periodically() {
        let keys = keys();
        let mut cache = TextureCache::with_limits(0, 0);
        for n in 0..LIVE_SWEEP_INTERVAL {
            let key = keys[n % keys.len()].clone();
            cache.insert(key, (texture(n as u8), None), 4);
        }
        // No strong cache entries, and the final sweep cannot retain the
        // already-dropped images from previous insertions.
        assert_eq!(cache.insertions_since_sweep, 0);
        assert!(cache.live_textures.len() <= 1);
        assert!(cache.entries.is_empty());
    }

    #[test]
    fn count_limit_does_not_preempt_the_budget_for_real_cover_sizes() {
        let smallest_cover_bytes = 32 * 32 * 4;
        let budget = FreequencyPerformanceProfile::Balanced.resources().texture_cache;
        assert!(budget.entries * smallest_cover_bytes >= budget.bytes);
    }

    proptest! {
        #[test]
        fn arbitrary_cache_operations_preserve_bounds(
            operations in prop::collection::vec(
                (0u8..6, 0u8..24, 1usize..=24, any::<bool>()),
                1..=96,
            ),
        ) {
            let mut cache = TextureCache::with_limits(16, 64);

            let keys = keys();
            for (operation, value, bytes, _) in operations {
                let key = keys[usize::from(value)].clone();
                match operation {
                    0 | 1 => cache.insert(key, (texture(value), None), bytes),
                    2 => {
                        cache.get(&key);
                    }
                    3 => {
                        cache.remove(&key);
                    }
                    4 => {
                        cache.get(&key);
                    }
                    _ => {
                        cache.cached_texture(&key);
                    }
                }
                cache.assert_consistent();
            }
        }
    }
}
