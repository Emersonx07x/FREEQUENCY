use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gtk::{gdk, glib, prelude::*};

use super::ArtworkTile;

// Limit texture presentation, not source-frame duration. In particular, a
// 60 fps video converted to animated WebP must not become half-speed at 30 fps.
const MOTION_PRESENT_INTERVAL: Duration = Duration::from_micros(33_334);
const MOTION_MAX_LAG: Duration = Duration::from_millis(250);
// A steadily late decoder/UI can otherwise keep dropping every expired frame,
// even though the total timeline lag never crosses MOTION_MAX_LAG.
const MOTION_MAX_PRESENT_GAP: Duration = Duration::from_millis(67);

#[derive(Default)]
struct MotionClock {
    next_frame: Option<Instant>,
    next_presentation: Option<Instant>,
}

impl MotionClock {
    fn advance(&mut self, now: Instant, duration: Duration) -> (bool, Instant) {
        let start = match self.next_frame {
            Some(start) if now.saturating_duration_since(start) <= MOTION_MAX_LAG => start,
            _ => {
                // A long scheduler stall must not cause an unbounded catch-up burst.
                self.next_presentation = None;
                now
            }
        };
        let mut start = start;
        if now >= start + duration
            && self.next_presentation.is_some_and(|due|
                now.saturating_duration_since(due) >= MOTION_MAX_PRESENT_GAP)
        {
            // Recover the visual clock at a decoded frame rather than waiting
            // indefinitely for an on-time frame during continuous input/load.
            // Keep the usual fractional cap for on-time frames.
            start = now;
            self.next_presentation = None;
        }
        let end = start + duration;
        self.next_frame = Some(end);
        let due = self.next_presentation.unwrap_or(start);
        let present = start >= due && now < end;
        if present {
            let next = due + MOTION_PRESENT_INTERVAL;
            self.next_presentation = Some(if next <= start {
                start + MOTION_PRESENT_INTERVAL
            } else {
                next
            });
        }
        (present, end)
    }
}

pub(super) struct Animations {
    sessions: HashMap<rufin_core::artwork::ArtworkKey, Weak<Session>>,
    enabled: bool,
    artist_playing: bool,
}

impl Default for Animations {
    fn default() -> Self {
        Self { sessions: HashMap::new(), enabled: true, artist_playing: false }
    }
}

pub(super) struct Target {
    pub area: glib::WeakRef<gtk::Overlay>,
    pub picture: glib::WeakRef<gtk::Picture>,
    pub generation: Rc<Cell<u64>>,
    pub expected_generation: u64,
    pub artist_motion: Rc<Cell<bool>>,
    pub size: Rc<Cell<i32>>,
    pub scale: Cell<f64>,
    pub presenting_frame: Rc<Cell<bool>>,
    pub animation_mirrors: Rc<RefCell<Vec<glib::WeakRef<gtk::Picture>>>>,
}

pub(super) struct Session {
    bytes: Arc<[u8]>,
    targets: RefCell<Vec<Rc<Target>>>,
    render_size: Cell<u32>,
    enabled: Cell<bool>,
    artist_playing: Cell<bool>,
    wake: RefCell<Option<async_channel::Sender<()>>>,
    poster: gdk::Texture,
    current: RefCell<gdk::Texture>,
    task: RefCell<Option<glib::JoinHandle<()>>>,
}

pub(super) struct Lease {
    pub session: Rc<Session>,
    pub target: Rc<Target>,
}

impl Animations {
    /// Collect live sessions before updating them, outside the manager's RefCell borrow.
    pub fn set_enabled(&mut self, enabled: bool) -> Vec<Rc<Session>> {
        if self.enabled == enabled {
            return Vec::new();
        }
        self.enabled = enabled;
        self.sessions.values().filter_map(Weak::upgrade).collect()
    }

    pub fn set_artist_playing(&mut self, playing: bool) -> Vec<Rc<Session>> {
        if self.artist_playing == playing { return Vec::new(); }
        self.artist_playing = playing;
        self.live_sessions()
    }

    pub fn live_sessions(&self) -> Vec<Rc<Session>> {
        self.sessions.values().filter_map(Weak::upgrade).collect()
    }

    pub fn attach(
        &mut self,
        key: rufin_core::artwork::ArtworkKey,
        bytes: Arc<[u8]>,
        tile: &ArtworkTile,
        generation: u64,
        scale: f64,
        poster: gdk::Texture,
    ) -> Lease {
        self.sessions
            .retain(|_, session| session.strong_count() > 0);
        let enabled = self.enabled;
        let artist_playing = self.artist_playing;
        let session = self
            .sessions
            .iter()
            .find_map(|(existing, session)| {
                existing
                    .same_image(&key)
                    .then(|| session.upgrade())
                    .flatten()
            })
            .unwrap_or_else(|| {
                let session = Rc::new(Session {
                    bytes,
                    targets: RefCell::new(Vec::new()),
                    render_size: Cell::new(0),
                    enabled: Cell::new(enabled),
                    artist_playing: Cell::new(artist_playing),
                    wake: RefCell::new(None),
                    poster: poster.clone(),
                    current: RefCell::new(poster),
                    task: RefCell::new(None),
                });
                self.sessions.insert(key, Rc::downgrade(&session));
                session
            });
        session.attach(tile, generation, scale)
    }

    pub fn existing(
        &self,
        key: &rufin_core::artwork::ArtworkKey,
        tile: &ArtworkTile,
        generation: u64,
        scale: f64,
    ) -> Option<(Lease, gdk::Texture)> {
        let session = self.sessions.iter().find_map(|(existing, session)| {
            existing
                .same_image(key)
                .then(|| session.upgrade())
                .flatten()
        })?;
        let texture = session.current.borrow().clone();
        Some((session.attach(tile, generation, scale), texture))
    }
}

impl Session {
    fn attach(self: &Rc<Self>, tile: &ArtworkTile, generation: u64, scale: f64) -> Lease {
        let target = Rc::new(tile.animation_target(generation, scale));
        self.targets.borrow_mut().push(Rc::clone(&target));
        Lease {
            session: Rc::clone(self),
            target,
        }
    }
}

fn target_can_animate(artist_motion: bool, artist_playing: bool) -> bool {
    !artist_motion || artist_playing
}

impl Target {
    fn active(&self, artist_playing: bool) -> bool {
        target_can_animate(self.artist_motion.get(), artist_playing) && self.mapped()
    }

    fn mapped(&self) -> bool {
        self.generation.get() == self.expected_generation
            && (self.area.upgrade().is_some_and(|area| crate::player::widget_can_render(&area))
                || self.animation_mirrors.borrow().iter().any(|picture|
                    picture.upgrade().is_some_and(|picture| crate::player::widget_can_render(&picture))))
    }
}

impl Session {
    pub fn set_artist_playing(self: &Rc<Self>, playing: bool) {
        if self.artist_playing.replace(playing) != playing {
            self.refresh();
        }
    }

    // Temporary reparenting or sidebar hiding must not reset an artist decoder.
    // A live lease owns one bounded lookahead; ordinary cover sessions still
    // release their worker when unmapped, and explicitly disabled motion aborts.
    fn park_artist_decoder(&self) -> bool {
        self.enabled.get() && self.targets.borrow().iter().any(|target|
            target.artist_motion.get() && target.generation.get() == target.expected_generation)
    }

    fn has_active_target(&self) -> bool {
        self.targets.borrow().iter().any(|target| target.active(self.artist_playing.get()))
    }

    pub fn set_enabled(self: &Rc<Self>, enabled: bool) {
        if self.enabled.replace(enabled) == enabled {
            return;
        }
        if !enabled {
            self.current.replace(self.poster.clone());
            self.present(&self.poster, true);
        }
        self.refresh();
    }

    pub fn refresh(self: &Rc<Self>) {
        let current = self.current.borrow().clone();
        self.present(&current, !self.enabled.get());
        if let Some(wake) = self.wake.borrow().as_ref() {
            let _ = wake.try_send(());
        }
        let size = if self.enabled.get() {
            self.targets
                .borrow()
                .iter()
                .filter(|target| target.mapped())
                .map(|target| super::cover_decode_size(target.size.get(), target.scale.get()))
                .max()
                .unwrap_or(0)
        } else {
            0
        };
        let previous_size = self.render_size.replace(size);
        if size == 0 {
            if !self.park_artist_decoder() {
                if let Some(task) = self.task.borrow_mut().take() {
                    task.abort();
                }
                self.wake.borrow_mut().take();
            }
            return;
        }
        if previous_size == size {
            return;
        }
        if self
            .task
            .borrow()
            .as_ref()
            .is_some_and(|task| !task.source().is_destroyed())
        {
            return;
        }
        self.task.borrow_mut().take();

        let (wake_tx, wake_rx) = async_channel::bounded::<()>(1);
        self.wake.replace(Some(wake_tx));
        let (request_tx, request_rx) = async_channel::bounded::<u32>(1);
        let (frame_tx, frame_rx) = async_channel::bounded(1);
        let bytes = Arc::clone(&self.bytes);
        std::thread::spawn(move || {
            let Ok(mut size) = request_rx.recv_blocking() else {
                return;
            };
            let mut animation = match rufin_core::artwork::Animation::new(bytes, size) {
                Ok(Some(animation)) => animation,
                Ok(None) => return,
                Err(error) => {
                    tracing::warn!(%error, "cover animation could not be opened");
                    return;
                }
            };
            loop {
                animation.set_render_size(size);
                match animation.next_frame() {
                    Ok(Some(frame)) => {
                        if frame_tx.send_blocking(frame).is_err() {
                            break;
                        }
                    }
                    Ok(None) => break,
                    Err(error) => {
                        tracing::warn!(%error, "cover animation could not be decoded");
                        break;
                    }
                }
                let Ok(next_size) = request_rx.recv_blocking() else {
                    break;
                };
                size = next_size;
            }
        });
        let session = Rc::downgrade(self);
        self.task.replace(Some(glib::spawn_future_local(async move {
            let mut motion_clock = MotionClock::default();
            // When the only mapped consumers are paused artist surfaces,
            // park the decoder without polling. A mixed session may continue
            // for ordinary art. Preserve the existing one-frame lookahead.
            let Some((size, _)) = wait_for_animation_target(&session, &wake_rx).await
                else { return; };
            if request_tx.send(size).await.is_err() { return; }
            loop {
                let Ok(frame) = frame_rx.recv().await else {
                    break;
                };
                let Some((_, resumed)) = wait_for_animation_target(&session, &wake_rx).await
                    else { break; };
                if resumed { motion_clock = MotionClock::default(); }
                let duration = if frame.duration.is_zero() {
                    Duration::from_millis(100)
                } else {
                    frame.duration
                };
                let (size, deadline, artist_motion) = {
                    let Some(session) = session.upgrade() else {
                        break;
                    };
                    let artist_motion = session.targets.borrow().iter().any(|target|
                        target.artist_motion.get() && target.active(session.artist_playing.get()));
                    let (present, deadline) = if artist_motion {
                        motion_clock.advance(Instant::now(), duration)
                    } else {
                        motion_clock = MotionClock::default();
                        (true, Instant::now() + duration)
                    };
                    if present {
                        let width = frame.pixels.width() as i32;
                        let height = frame.pixels.height() as i32;
                        let bytes = glib::Bytes::from_owned(frame.pixels);
                        let texture: gdk::Texture = gdk::MemoryTexture::new(
                            width,
                            height,
                            gdk::MemoryFormat::R8g8b8a8,
                            &bytes,
                            width as usize * 4,
                        )
                        .upcast();
                        session.current.replace(texture.clone());
                        session.present(&texture, false);
                    }
                    (session.render_size.get(), deadline, artist_motion)
                };
                if request_tx.send(size).await.is_err() { break; }
                let wait = if artist_motion {
                    deadline.saturating_duration_since(Instant::now())
                } else {
                    duration
                };
                // Even if late, yield to the UI instead of monopolizing it while
                // decoding the next frame. The worker queue remains bounded.
                glib::timeout_future(wait.max(Duration::from_millis(1))).await;
            }
        })));
    }

    fn present(&self, texture: &gdk::Texture, force_poster: bool) {
        let pictures: Vec<_> = self
            .targets
            .borrow()
            .iter()
            .filter(|target| if force_poster { target.mapped() }
                else { target.active(self.artist_playing.get()) })
            .flat_map(|target| {
                let mut pictures: Vec<_> = target.animation_mirrors.borrow().iter()
                    .filter_map(|picture| picture.upgrade())
                    .filter(|picture| crate::player::widget_can_render(picture))
                    .collect();
                if let Some(picture) = target.picture.upgrade()
                    && crate::player::widget_can_render(&picture)
                {
                    pictures.push(picture);
                }
                pictures.into_iter().map(|picture|
                    (picture, Rc::clone(&target.presenting_frame))).collect::<Vec<_>>()
            })
            .collect();
        for (picture, presenting_frame) in pictures {
            // Map/visibility refreshes may send the currently displayed texture.
            // Do not notify GtkPicture or resize its parent in that case.
            if picture.paintable().as_ref() == Some(texture.upcast_ref::<gdk::Paintable>()) {
                continue;
            }
            presenting_frame.set(true);
            picture.set_paintable(Some(texture));
            presenting_frame.set(false);
        }
    }
}

/// Weak session ownership prevents a parked coroutine from keeping itself alive.
/// A bounded wake signal coalesces transport and visibility changes.
async fn wait_for_animation_target(
    session: &Weak<Session>, wake: &async_channel::Receiver<()>,
) -> Option<(u32, bool)> {
    let mut waited = false;
    loop {
        {
            let owner = session.upgrade()?;
            let size = owner.render_size.get();
            if size == 0 {
                if !owner.park_artist_decoder() { return None; }
            } else if owner.has_active_target() {
                return Some((size, waited));
            }
        }
        wake.recv().await.ok()?;
        waited = true;
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        self.session
            .targets
            .borrow_mut()
            .retain(|target| !Rc::ptr_eq(target, &self.target));
        self.session.refresh();
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if let Some(task) = self.task.get_mut().take() {
            task.abort();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freequency_artist_media_pause_is_scoped_to_artist_targets() {
        assert!(!target_can_animate(true, false));
        assert!(target_can_animate(true, true));
        assert!(target_can_animate(false, false));
        assert!(target_can_animate(false, true));
    }

    #[test]
    fn motion_cap_preserves_source_timeline() {
        let origin = Instant::now();
        let frame = Duration::from_millis(10);
        let mut clock = MotionClock::default();
        let mut displayed = 0;
        for index in 0..100 {
            let now = origin + frame * index;
            let (present, end) = clock.advance(now, frame);
            if present { displayed += 1; }
            assert_eq!(end, origin + frame * (index + 1));
        }
        assert_eq!(displayed, 30);
    }

    #[test]
    fn motion_clock_recovers_from_continuously_expired_frames() {
        let origin = Instant::now();
        let frame = Duration::from_millis(10);
        let mut clock = MotionClock::default();
        assert!(clock.advance(origin, frame).0);
        // A stable 90 ms lag stays below the 250 ms stall threshold, but
        // is long enough that all decoded frames would previously expire.
        let late = origin + Duration::from_millis(100);
        assert_eq!(clock.advance(late, frame), (false, origin + frame * 2));
        let next = late + frame;
        assert_eq!(clock.advance(next, frame), (true, next + frame));
        // After rebasing, normal fractional presentation and deadlines return.
        assert_eq!(clock.advance(next + frame, frame), (false, next + frame * 2));
    }

    #[test]
    fn motion_clock_restarts_after_a_long_stall() {
        let origin = Instant::now();
        let frame = Duration::from_millis(20);
        let mut clock = MotionClock::default();
        assert!(clock.advance(origin, frame).0);
        let after_stall = origin + Duration::from_secs(1);
        assert_eq!(clock.advance(after_stall, frame), (true, after_stall + frame));
    }
}
