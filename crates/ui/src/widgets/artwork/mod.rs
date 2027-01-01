use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use adw::prelude::*;
use gtk::glib;
use rufin_core::artwork::{ArtworkBinding, ArtworkRequest};
use sources::ImageSize;
use tracing::warn;

use crate::widgets::settings::SettingsState;

pub const THUMB_COVER_SIZE: u32 = 96;
mod animation;
pub(crate) mod artist_frame;
mod cover_group;
mod slot;
mod texture_cache;
mod tile;
mod viewport;

pub use cover_group::CoverGroupProjection;
pub use slot::CoverSlot;
use texture_cache::TextureCache;
pub use tile::{ArtworkTile, ArtworkTileWeak, bound_cover, cover_fit, set_fit_covers};

pub fn cover_decode_size(display_size: i32, scale: f64) -> u32 {
    let display_size = f64::from(display_size.max(1));
    let scale = if scale.is_finite() {
        scale.max(1.0)
    } else {
        1.0
    };
    (display_size * scale).ceil().min(f64::from(u32::MAX)) as u32
}

fn cover_fetch_size(render_size: u32) -> u32 {
    match render_size {
        0..=96 => 96,
        97..=256 => 256,
        257..=512 => 512,
        _ => render_size,
    }
}

// Uncertain allocations remain foreground. Only a fully clipped, mapped cell
// in a native scroller is eligible for the existing background worker queue.
fn outside_viewport(widget: &impl IsA<gtk::Widget>) -> bool {
    let widget = widget.as_ref();
    let mut parent = widget.parent();
    while let Some(ancestor) = parent {
        if ancestor.is::<gtk::ScrolledWindow>() || ancestor.is::<gtk::Viewport>() {
            let Some(bounds) = widget.compute_bounds(&ancestor) else {
                return false;
            };
            if fully_outside(
                (bounds.x(), bounds.y(), bounds.width(), bounds.height()),
                (ancestor.width() as f32, ancestor.height() as f32),
            ) {
                return true;
            }
        }
        parent = ancestor.parent();
    }
    false
}

fn fully_outside((x, y, w, h): (f32, f32, f32, f32), (vw, vh): (f32, f32)) -> bool {
    [x, y, w, h, vw, vh].into_iter().all(f32::is_finite)
        && w > 0.0 && h > 0.0 && vw > 0.0 && vh > 0.0
        && (x + w <= 0.0 || y + h <= 0.0 || x >= vw || y >= vh)
}

pub struct ArtworkState {
    service: rufin_core::artwork::Artwork,
    settings: Rc<SettingsState>,
    scale: Box<dyn Fn() -> f64>,
    playback_ready: Box<dyn Fn()>,
    textures: RefCell<TextureCache>,
    animations: RefCell<animation::Animations>,
    viewport: viewport::ViewportBudget,
    last_source_generation: RefCell<String>,
}

impl ArtworkState {
    pub fn new(
        service: rufin_core::artwork::Artwork,
        settings: Rc<SettingsState>,
        scale: Box<dyn Fn() -> f64>,
        playback_ready: Box<dyn Fn()>,
    ) -> Rc<Self> {
        let state = Rc::new(Self {
            service,
            settings,
            scale,
            playback_ready,
            textures: RefCell::new(Default::default()),
            animations: RefCell::new(Default::default()),
            viewport: Default::default(),
            last_source_generation: RefCell::new(String::new()),
        });
        state.refresh_animation_policy();
        if let Some(gtk_settings) = gtk::Settings::default() {
            let weak = Rc::downgrade(&state);
            gtk_settings.connect_gtk_enable_animations_notify(move |_| {
                if let Some(state) = weak.upgrade() {
                    state.refresh_animation_policy();
                }
            });
        }
        state
    }

    pub(crate) fn refresh_animation_policy(&self) {
        let preferences = self.settings.current.borrow();
        let texture_budget = preferences.application.freequency_performance_profile
            .resources().texture_cache;
        let enabled = !preferences.application.decorative_motion_reduced()
            && gtk::Settings::default().is_none_or(|settings| settings.is_gtk_enable_animations());
        drop(preferences);
        self.textures.borrow_mut().set_budget(texture_budget);
        let sessions = self.animations.borrow_mut().set_enabled(enabled);
        for session in sessions {
            session.set_enabled(enabled);
        }
    }

    /// Source notices can leave virtualized rows mounted with the same artwork binding.
    /// Walk registered tiles only when a cache epoch or the artwork policy actually changes.
    pub(crate) fn refresh_source_artwork(self: &Rc<Self>) {
        let generation = self.service.generation(&self.settings.current.borrow().artwork_policy());
        if *self.last_source_generation.borrow() == generation {
            return;
        }
        self.last_source_generation.replace(generation);
        tile::refresh_registered_tiles(self);
    }

    /// Follow the selected playback transport, without pausing ordinary album art.
    pub(crate) fn set_artist_playing(&self, playing: bool) {
        let sessions = self.animations.borrow_mut().set_artist_playing(playing);
        for session in sessions {
            session.set_artist_playing(playing);
        }
    }

    /// Recheck native-surface visibility on minimize/restore without reloading covers.
    pub(crate) fn refresh_animation_visibility(&self) {
        let sessions = self.animations.borrow().live_sessions();
        for session in sessions {
            session.refresh();
        }
    }

    fn artwork_scale(&self) -> f64 {
        (self.scale)()
    }

    pub fn bind_artwork_tile(
        self: &Rc<Self>,
        tile: &ArtworkTile,
        artwork: ArtworkBinding,
        render_size: i32,
    ) {
        self.bind_artwork_tile_request(tile, artwork, render_size, false, false);
    }

    /// A drag preview must never schedule artwork loads or animation sessions.
    /// Prefer a texture already on screen or in the decoded cache.
    pub(crate) fn drag_preview_texture(&self, binding: &ArtworkBinding) -> Option<gtk::gdk::Texture> {
        if binding.stable_identity().is_empty() {
            return None;
        }
        let policy = self.settings.current.borrow().artwork_policy();
        for display_size in [36, 32, 40, 48, 64, 96] {
            let render_size = cover_decode_size(display_size, self.artwork_scale());
            let request = ArtworkRequest {
                fetch_size: ImageSize::Thumbnail(cover_fetch_size(render_size)),
                ..ArtworkRequest::new(binding.clone(), render_size)
            }.with_external(policy.clone());
            let key = self.service.key(&request);
            if let Some((texture, _)) = self.textures.borrow_mut().cached_texture(&key) {
                return Some(texture);
            }
        }
        // An already prepared low-resolution preview is safe when no full texture is resident.
        self.service
            .preview_with_policy(binding.clone(), &cache_only_artwork_external_policy())
            .and_then(|preview| texture_cache::texture_from_preview(preview.image.clone()))
    }

    pub fn bind_cache_only_artwork_tile(
        self: &Rc<Self>,
        tile: &ArtworkTile,
        artwork: ArtworkBinding,
        render_size: i32,
    ) {
        self.bind_artwork_tile_request(tile, artwork, render_size, false, true);
    }

    pub fn bind_playback_artwork_tile(
        self: &Rc<Self>,
        tile: &ArtworkTile,
        artwork: ArtworkBinding,
        render_size: i32,
    ) {
        self.bind_artwork_tile_request(tile, artwork, render_size, true, false);
    }

    fn bind_artwork_tile_request(
        self: &Rc<Self>,
        tile: &ArtworkTile,
        artwork: ArtworkBinding,
        render_size: i32,
        refresh_desktop_on_ready: bool,
        cache_only: bool,
    ) {
        tile.set_animation_scale(self.artwork_scale());
        if artwork.stable_identity().is_empty() {
            tile.cancel_artwork_request();
            tile.bind_missing();
            return;
        }
        let display_size = render_size;
        let render_size = cover_decode_size(render_size, self.artwork_scale());
        let external = if cache_only {
            cache_only_artwork_external_policy()
        } else {
            self.settings.current.borrow().artwork_policy()
        };
        let request = if refresh_desktop_on_ready || tile.is_animated() {
            ArtworkRequest::original(artwork, render_size)
        } else {
            ArtworkRequest {
                fetch_size: ImageSize::Thumbnail(cover_fetch_size(render_size)),
                ..ArtworkRequest::new(artwork, render_size)
            }
        }
        .with_external(external);
        let request = if cache_only {
            request.cache_only()
        } else {
            request
        };
        let key = self.service.key(&request);
        tile.bind_artwork_request(
            Rc::downgrade(self),
            key,
            request,
            refresh_desktop_on_ready,
            display_size,
        );
    }

    fn load_artwork_tile(
        self: &Rc<Self>,
        tile: &ArtworkTile,
        generation: u64,
        refresh_desktop_on_ready: bool,
        request: ArtworkRequest,
    ) {
        let key = self.service.key(&request);
        let animate = refresh_desktop_on_ready || tile.is_animated();
        if animate {
            let existing =
                self.animations
                    .borrow()
                    .existing(&key, tile, generation, self.artwork_scale());
            if let Some((lease, texture)) = existing {
                if tile.set_texture_if_current(generation, texture) {
                    tile.set_animation(lease);
                }
                return;
            }
        }
        if !refresh_desktop_on_ready {
            let cached = if !animate && !request.cache_only
                && matches!(request.fetch_size, ImageSize::Thumbnail(_))
            {
                self.textures.borrow_mut().cached_thumbnail(&key)
            } else {
                self.textures.borrow_mut().cached_texture(&key)
            };
            if let Some((texture, animation)) = cached {
                if tile.set_texture_if_current(generation, texture.clone())
                    && animate
                    && let Some(bytes) = animation
                {
                    self.animate_tile(tile, generation, key, bytes, texture);
                }
                return;
            }
        }
        let immediate = refresh_desktop_on_ready || tile.has_animation_mirrors() || request.cache_only;
        let load = immediate.then(|| self.service.load(request.clone()));
        if let Some(rufin_core::artwork::ArtworkLoad::Ready(image)) = load.as_ref() {
            self.apply_artwork(
                tile,
                generation,
                rufin_core::artwork::ArtworkOutcome::Ready(Arc::clone(image)),
                animate,
            );
            return;
        }
        // Ordinary grid/list cells can be bound in bursts during a filter change.
        // Reuse only prepared pixels here; the cover workers prepare cold previews.
        let deferred_preview = !immediate && !animate;
        let preview = if deferred_preview {
            self.service
                .preview_if_prepared(&request.binding, &request.external)
        } else {
            self.service
                .preview_with_policy(request.binding.clone(), &request.external)
        };
        if let Some(preview) = preview
            && let Some(texture) = texture_cache::texture_from_preview(preview.image.clone())
        {
            tile.set_preview_if_current(generation, texture);
        }
        let service = self.service.clone();
        let tile_weak = tile.downgrade();
        let shell = Rc::downgrade(self);
        // Let GTK allocation unmap offscreen pooled rows before starting their cover work.
        let priority = if immediate {
            glib::Priority::DEFAULT
        } else {
            glib::Priority::DEFAULT_IDLE
        };
        let request = glib::MainContext::ref_thread_default().spawn_local_with_priority(
            priority,
            async move {
                let fallback =
                    deferred_preview.then(|| (request.binding.clone(), request.external.clone()));
                let mut buffered = None;
                let load = if let Some(load) = load {
                    load
                } else {
                    let Some(tile) = tile_weak.upgrade() else {
                        return;
                    };
                    if !tile.generation_is_current(generation) || !tile.area.is_mapped() {
                        return;
                    }
                    // Classify after GTK has allocated the pooled cells. Playback,
                    // mirrors and cache-only loads retain the existing immediate path.
                    if !animate && outside_viewport(&tile.area) {
                        let Some(owner) = shell.upgrade() else { return };
                        let economical = owner.settings.current.borrow().application
                            .freequency_performance_profile
                            == rufin_core::settings::app::FreequencyPerformanceProfile::Economical;
                        let watch = owner.viewport.watch(&tile.area);
                        let permit = watch.as_ref().and_then(|_| owner.viewport.reserve(&tile.area, economical));
                        // Do not hold a shell or widget alive while a pooled cell waits.
                        drop(owner);
                        drop(tile);
                        match (watch, permit) {
                            (Some(watch), Some(permit)) => {
                                buffered = Some((watch, permit));
                                service.load_buffered(request)
                            }
                            (Some(watch), None) => {
                                // Distant cells and excess neighbors wait for actual demand.
                                if !watch.wait_until_visible(&tile_weak, generation).await {
                                    return;
                                }
                                service.load(request)
                            }
                            // Unobservable geometry must never strand an image.
                            (None, _) => service.load(request),
                        }
                    } else {
                        service.load(request)
                    }
                };
                let outcome = match (load, buffered) {
                    (rufin_core::artwork::ArtworkLoad::Ready(image), _) => {
                        rufin_core::artwork::ArtworkOutcome::Ready(image)
                    }
                    (rufin_core::artwork::ArtworkLoad::Missing, _) => {
                        rufin_core::artwork::ArtworkOutcome::Missing
                    }
                    (rufin_core::artwork::ArtworkLoad::Pending(pending), Some((watch, permit))) => {
                        let promote = pending.promotion();
                        let outcome = pending.finish();
                        tokio::pin!(outcome);
                        let completed = tokio::select! {
                            result = &mut outcome => Some(result),
                            visible = watch.wait_until_visible(&tile_weak, generation) => {
                                if !visible {
                                    return;
                                }
                                None
                            }
                        };
                        drop(watch);
                        drop(permit);
                        if let Some(result) = completed {
                            result
                        } else {
                            promote();
                            outcome.await
                        }
                    }
                    (rufin_core::artwork::ArtworkLoad::Pending(pending), None) => pending.finish().await,
                };
                // If the full image was unavailable, preserve the old behavior of
                // displaying a supplied hash as a fallback, but decode it off GTK.
                let fallback = if matches!(
                    &outcome,
                    rufin_core::artwork::ArtworkOutcome::Missing
                        | rufin_core::artwork::ArtworkOutcome::Failed(_)
                ) && tile_weak.upgrade().is_some_and(|tile| {
                    tile.generation_is_current(generation) && !tile.has_preview(generation)
                }) {
                    if let Some((binding, external)) = fallback {
                        gtk::gio::spawn_blocking(move || {
                            service.preview_with_policy(binding, &external)
                        })
                        .await
                        .ok()
                        .flatten()
                    } else {
                        None
                    }
                } else {
                    None
                };
                let (Some(tile), Some(shell)) = (tile_weak.upgrade(), shell.upgrade()) else {
                    return;
                };
                if !tile.generation_is_current(generation) {
                    return;
                }
                if let Some(preview) = fallback
                    && let Some(texture) = texture_cache::texture_from_preview(preview.image.clone())
                {
                    tile.set_preview_if_current(generation, texture);
                }
                if tile.has_preview(generation)
                    && matches!(
                        outcome,
                        rufin_core::artwork::ArtworkOutcome::Missing
                            | rufin_core::artwork::ArtworkOutcome::Failed(_)
                    )
                {
                    if let rufin_core::artwork::ArtworkOutcome::Failed(error) = outcome {
                        warn!(%error, "cover request failed");
                    }
                    tile.keep_preview();
                    return;
                }
                let ready = shell.apply_artwork(&tile, generation, outcome, animate);
                if ready && refresh_desktop_on_ready {
                    (shell.playback_ready)();
                }
            },
        );
        tile.replace_artwork_request(request);
    }

    fn apply_artwork(
        self: &Rc<Self>,
        tile: &ArtworkTile,
        generation: u64,
        outcome: rufin_core::artwork::ArtworkOutcome,
        animate: bool,
    ) -> bool {
        match outcome {
            rufin_core::artwork::ArtworkOutcome::Ready(loaded) => {
                let key = loaded.key().clone();
                if let Some(texture) = self.texture_for_decoded(Arc::clone(&loaded)) {
                    let current = tile.set_texture_if_current(generation, texture.clone());
                    if current
                        && animate
                        && let Some(bytes) = loaded.animation_bytes()
                    {
                        self.animate_tile(tile, generation, key, Arc::clone(bytes), texture);
                    }
                    current
                } else {
                    tile.set_fallback_if_current(generation);
                    false
                }
            }
            rufin_core::artwork::ArtworkOutcome::Missing => {
                tile.set_missing_if_current(generation);
                false
            }
            rufin_core::artwork::ArtworkOutcome::Failed(error) => {
                warn!(%error, "artwork request failed");
                tile.set_fallback_if_current(generation);
                false
            }
        }
    }

    fn animate_tile(
        &self,
        tile: &ArtworkTile,
        generation: u64,
        key: rufin_core::artwork::ArtworkKey,
        bytes: Arc<[u8]>,
        poster: gtk::gdk::Texture,
    ) {
        let lease = self.animations.borrow_mut().attach(
            key,
            bytes,
            tile,
            generation,
            self.artwork_scale(),
            poster,
        );
        tile.set_animation(lease);
    }

    pub fn clear_artwork_tile(self: &Rc<Self>, tile: &ArtworkTile) {
        tile.cancel_artwork_request();
        tile.clear_image();
    }

    pub async fn load_texture(
        &self,
        binding: ArtworkBinding,
        display_size: i32,
    ) -> Option<gtk::gdk::Texture> {
        if binding.stable_identity().is_empty() {
            return None;
        }
        let render_size = cover_decode_size(display_size, self.artwork_scale());
        let request = ArtworkRequest {
            fetch_size: ImageSize::Thumbnail(cover_fetch_size(render_size)),
            ..ArtworkRequest::new(binding, render_size)
        }
        .with_external(self.settings.current.borrow().artwork_policy());
        let outcome = match self.service.load(request) {
            rufin_core::artwork::ArtworkLoad::Ready(image) => {
                rufin_core::artwork::ArtworkOutcome::Ready(image)
            }
            rufin_core::artwork::ArtworkLoad::Missing => {
                rufin_core::artwork::ArtworkOutcome::Missing
            }
            rufin_core::artwork::ArtworkLoad::Pending(pending) => pending.finish().await,
        };
        match outcome {
            rufin_core::artwork::ArtworkOutcome::Ready(image) => self.texture_for_decoded(image),
            rufin_core::artwork::ArtworkOutcome::Failed(error) => {
                warn!(%error, "artwork request failed");
                None
            }
            _ => None,
        }
    }

    fn texture_for_decoded(
        &self,
        image: Arc<rufin_core::artwork::DecodedImage>,
    ) -> Option<gtk::gdk::Texture> {
        self.textures.borrow_mut().texture(image)
    }
}

fn cache_only_artwork_external_policy() -> rufin_core::artwork::ExternalPolicy {
    rufin_core::artwork::ExternalPolicy::new(true, false, Default::default())
}

#[cfg(test)]
mod tests {
    use super::{cache_only_artwork_external_policy, cover_decode_size, cover_fetch_size};

    #[test]
    fn artwork_decoding_uses_physical_size() {
        assert_eq!(cover_decode_size(200, 1.0), 200);
        assert_eq!(cover_decode_size(200, 1.25), 250);
        assert_eq!(cover_decode_size(200, 1.5), 300);
        assert_eq!(cover_decode_size(200, 2.0), 400);
        assert_eq!(cover_decode_size(512, 2.0), 1024);
        assert_eq!(cover_decode_size(48, 2.0), 96);
        for (physical, requested) in [(48, 96), (96, 96), (100, 256), (300, 512), (1024, 1024)] {
            assert_eq!(cover_fetch_size(physical), requested);
        }
    }

    #[test]
    fn drag_preview_artwork_never_starts_external_network_work() {
        let policy = cache_only_artwork_external_policy();
        assert!(policy.allow_cached);
        assert!(!policy.allow_network);
        assert!(policy.lookups.covers.is_empty());
    }
}

pub async fn texture_from_image(
    image: Arc<sources::ImageBytes>,
    size: u32,
) -> Result<gtk::gdk::Texture, String> {
    let pixels =
        gtk::gio::spawn_blocking(move || rufin_core::artwork::decode_rgba(&image.bytes, size))
            .await
            .expect("artwork decoder worker completed")
            .map_err(|error| error.to_string())?;
    let width = pixels.width() as i32;
    let height = pixels.height() as i32;
    let stride = pixels.row_stride() as usize;
    Ok(gtk::gdk::MemoryTexture::new(
        width,
        height,
        gtk::gdk::MemoryFormat::R8g8b8a8,
        &gtk::glib::Bytes::from_owned(pixels),
        stride,
    )
    .upcast())
}

#[cfg(test)]
mod viewport_priority_tests {
    use super::fully_outside;

    #[test]
    fn freequency_cover_priority_only_demotes_fully_clipped_allocated_cells() {
        let viewport = (800.0, 600.0);
        assert!(fully_outside((0.0, 600.0, 96.0, 96.0), viewport));
        assert!(fully_outside((-96.0, 20.0, 96.0, 96.0), viewport));
        assert!(!fully_outside((0.0, 599.0, 96.0, 96.0), viewport));
        assert!(!fully_outside((799.0, 20.0, 96.0, 96.0), viewport));
        assert!(!fully_outside((0.0, 650.0, 0.0, 96.0), viewport));
        assert!(!fully_outside((0.0, 650.0, 96.0, 96.0), (0.0, 0.0)));
        assert!(!fully_outside((f32::NAN, 650.0, 96.0, 96.0), viewport));
    }
}
