//! Short-lived scroll interest for pending ordinary thumbnails. One wake per
//! scroller/frame, shared by the mapped cells that actually need it.
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use gtk::glib;
use gtk::prelude::*;

use super::{ArtworkTileWeak, outside_viewport};

const MAX_BUFFERED: usize = 4;

#[derive(Default)]
pub(super) struct ViewportBudget {
    buffered: Rc<Cell<usize>>,
    monitors: RefCell<HashMap<usize, Weak<ScrollMonitor>>>,
}

impl ViewportBudget {
    pub(super) fn watch(&self, widget: &gtk::Overlay) -> Option<ViewportWatch> {
        let (sender, receiver) = async_channel::bounded(1);
        let target = Rc::new(sender);
        let mut monitors = Vec::new();
        let mut cached = self.monitors.borrow_mut();
        cached.retain(|_, monitor| monitor.strong_count() > 0);
        let mut parent = widget.parent();
        while let Some(ancestor) = parent {
            if let Some(scroller) = ancestor.downcast_ref::<gtk::ScrolledWindow>() {
                let id = scroller.as_ptr() as usize;
                let monitor = cached.get(&id).and_then(Weak::upgrade).unwrap_or_else(|| {
                    let monitor = ScrollMonitor::new(scroller);
                    cached.insert(id, Rc::downgrade(&monitor));
                    monitor
                });
                {
                    let mut targets = monitor.targets.borrow_mut();
                    targets.retain(|target| target.strong_count() > 0);
                    targets.push(Rc::downgrade(&target));
                }
                monitors.push(monitor);
            }
            parent = ancestor.parent();
        }
        (!monitors.is_empty()).then_some(ViewportWatch {
            receiver,
            _target: target,
            _monitors: monitors,
        })
    }

    /// Only already mounted neighbors are warmed. No extra model reads,
    /// no new widget construction and no enlargement of the texture budget.
    pub(super) fn reserve(&self, widget: &gtk::Overlay, economical: bool) -> Option<BufferedPermit> {
        if economical || !near_viewport(widget) {
            return None;
        }
        reserve_slot(&self.buffered)
    }
}

pub(super) struct BufferedPermit(Rc<Cell<usize>>);

fn reserve_slot(count: &Rc<Cell<usize>>) -> Option<BufferedPermit> {
    if count.get() >= MAX_BUFFERED {
        return None;
    }
    count.set(count.get() + 1);
    Some(BufferedPermit(Rc::clone(count)))
}

impl Drop for BufferedPermit {
    fn drop(&mut self) {
        self.0.set(self.0.get().saturating_sub(1));
    }
}

pub(super) struct ViewportWatch {
    receiver: async_channel::Receiver<()>,
    _target: Rc<async_channel::Sender<()>>,
    _monitors: Vec<Rc<ScrollMonitor>>,
}

impl ViewportWatch {
    pub(super) async fn wait_until_visible(&self, tile: &ArtworkTileWeak, generation: u64) -> bool {
        loop {
            {
                let Some(tile) = tile.upgrade() else { return false };
                if !tile.area.is_mapped() || !tile.generation_is_current(generation) {
                    return false;
                }
                if !outside_viewport(&tile.area) {
                    return true;
                }
            }
            if self.receiver.recv().await.is_err() {
                return false;
            }
        }
    }
}

struct ScrollMonitor {
    scroller: glib::WeakRef<gtk::ScrolledWindow>,
    handlers: RefCell<Vec<(gtk::Adjustment, glib::SignalHandlerId)>>,
    targets: RefCell<Vec<Weak<async_channel::Sender<()>>>>,
    scheduled: Cell<bool>,
    tick: RefCell<Option<gtk::TickCallbackId>>,
    geometry_watch: RefCell<Option<glib::SourceId>>,
}

impl ScrollMonitor {
    fn new(scroller: &gtk::ScrolledWindow) -> Rc<Self> {
        let monitor = Rc::new(Self {
            scroller: scroller.downgrade(),
            handlers: RefCell::new(Vec::new()),
            targets: RefCell::new(Vec::new()),
            scheduled: Cell::new(false),
            tick: RefCell::new(None),
            geometry_watch: RefCell::new(None),
        });
        for adjustment in [scroller.hadjustment(), scroller.vadjustment()] {
            let weak = Rc::downgrade(&monitor);
            let value = adjustment.connect_value_changed(move |_| {
                if let Some(monitor) = weak.upgrade() {
                    monitor.schedule();
                }
            });
            let weak = Rc::downgrade(&monitor);
            let changed = adjustment.connect_changed(move |_| {
                if let Some(monitor) = weak.upgrade() {
                    monitor.schedule();
                }
            });
            monitor.handlers.borrow_mut().extend([
                (adjustment.clone(), value),
                (adjustment, changed),
            ]);
        }
        // Resize/reflow may change clipping without changing either adjustment.
        // One low-frequency wake per active scroller, not per cover.
        let weak = Rc::downgrade(&monitor);
        let source = glib::timeout_add_local(std::time::Duration::from_millis(250), move || {
            let Some(monitor) = weak.upgrade() else { return glib::ControlFlow::Break };
            monitor.wake_waiters();
            glib::ControlFlow::Continue
        });
        monitor.geometry_watch.replace(Some(source));
        monitor
    }

    fn wake_waiters(&self) {
        self.targets.borrow_mut().retain(|target| {
            let Some(target) = target.upgrade() else { return false };
            let _ = target.try_send(());
            true
        });
    }

    fn schedule(self: &Rc<Self>) {
        if self.scheduled.replace(true) {
            return;
        }
        let Some(scroller) = self.scroller.upgrade() else {
            self.scheduled.set(false);
            return;
        };
        let weak = Rc::downgrade(self);
        // GTK allocates after the adjustment changes. Wake subscribers once
        // after the next frame's layout, not repeatedly on every scroll event.
        let id = scroller.add_tick_callback(move |_, _| {
            let Some(monitor) = weak.upgrade() else { return glib::ControlFlow::Break };
            monitor.tick.borrow_mut().take();
            let weak = Rc::downgrade(&monitor);
            glib::idle_add_local_once(move || {
                if let Some(monitor) = weak.upgrade() {
                    monitor.scheduled.set(false);
                    monitor.wake_waiters();
                }
            });
            glib::ControlFlow::Break
        });
        self.tick.replace(Some(id));
    }
}

impl Drop for ScrollMonitor {
    fn drop(&mut self) {
        if let Some(id) = self.geometry_watch.get_mut().take() {
            id.remove();
        }
        if let Some(id) = self.tick.get_mut().take() {
            id.remove();
        }
        for (adjustment, handler) in self.handlers.get_mut().drain(..) {
            adjustment.disconnect(handler);
        }
    }
}

fn near_viewport(widget: &gtk::Overlay) -> bool {
    let mut found = false;
    let mut parent = widget.parent();
    while let Some(ancestor) = parent {
        if ancestor.is::<gtk::ScrolledWindow>() || ancestor.is::<gtk::Viewport>() {
            let Some(bounds) = widget.compute_bounds(&ancestor) else { return false };
            if !within_neighbor_band(
                (bounds.x(), bounds.y(), bounds.width(), bounds.height()),
                (ancestor.width() as f32, ancestor.height() as f32),
            ) {
                return false;
            }
            found = true;
        }
        parent = ancestor.parent();
    }
    found
}

fn within_neighbor_band((x, y, w, h): (f32, f32, f32, f32), (vw, vh): (f32, f32)) -> bool {
    [x, y, w, h, vw, vh].into_iter().all(f32::is_finite)
        && w > 0.0 && h > 0.0 && vw > 0.0 && vh > 0.0
        && x + w > -vw && y + h > -vh && x < 2.0 * vw && y < 2.0 * vh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freequency_cover_priority_prefetch_is_bounded_and_releases_slots() {
        let count = Rc::new(Cell::new(0));
        let mut permits: Vec<_> = (0..MAX_BUFFERED).map(|_| reserve_slot(&count).unwrap()).collect();
        assert!(reserve_slot(&count).is_none());
        permits.pop();
        let last = reserve_slot(&count).unwrap();
        drop(last);
        drop(permits);
        assert_eq!(count.get(), 0);
    }

    #[test]
    fn freequency_cover_priority_prefetch_accepts_only_adjacent_geometry() {
        let viewport = (800.0, 600.0);
        assert!(within_neighbor_band((0.0, 600.0, 96.0, 96.0), viewport));
        assert!(within_neighbor_band((0.0, -200.0, 96.0, 96.0), viewport));
        assert!(!within_neighbor_band((0.0, 1200.0, 96.0, 96.0), viewport));
        assert!(!within_neighbor_band((1600.0, 0.0, 96.0, 96.0), viewport));
        assert!(!within_neighbor_band((0.0, 600.0, 96.0, 96.0), (0.0, 0.0)));
    }
}
