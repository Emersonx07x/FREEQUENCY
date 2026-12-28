//! Owners that follow the change feed, and the features that run only while they are wanted.

use parking_lot::Mutex;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Weak};
use std::time::Duration;

use library::{Catalog, Change, Scope};

use crate::modules::{BackgroundModule, ModuleManager, ModuleState, ModuleStatus};
use crate::settings::{SettingsFile, StoredSettings};

/// Runs `pass` on the Catalog's changes (see `Catalog::follow`) while its owner lives.
pub(crate) fn follow<T, Pass, Done>(
    runtime: &tokio::runtime::Handle,
    catalog: &Catalog,
    owner: Weak<T>,
    mut pass: Pass,
) -> tokio::task::AbortHandle
where
    T: Send + Sync + 'static,
    Pass: FnMut(Arc<T>, Option<Vec<Arc<Change>>>) -> Done + Send + 'static,
    Done: Future<Output = ()> + Send,
{
    runtime
        .spawn(catalog.follow(move |changes| {
            let done = owner.upgrade().map(|owner| pass(owner, changes));
            async move {
                let Some(done) = done else {
                    return false;
                };
                done.await;
                true
            }
        }))
        .abort_handle()
}

pub(crate) type Pass = Pin<Box<dyn Future<Output = ()> + Send>>;

/// Work that runs only while the settings and the Catalog want it.
pub(crate) trait Feature: Send + Sync + 'static {
    fn module(&self) -> BackgroundModule;
    /// Whether it runs.
    fn wanted(&self, settings: &StoredSettings, catalog: &Catalog) -> bool;
    /// Whether a change of this scope concerns it: while it runs it hears the change, and the
    /// change may decide again whether it runs.
    fn hears(&self, scope: &Scope) -> bool;
    /// One pass over the changes it hears, or a full one when it starts, after a lag and on
    /// each `period`.
    fn apply(self: Arc<Self>, changes: Option<Vec<Arc<Change>>>) -> Pass;
    /// How often it makes a full pass while it runs.
    fn period(&self) -> Option<Duration> {
        None
    }
    /// Whether a settings change that keeps it wanted starts it again, for a pass that
    /// captured the settings it starts with.
    fn restarts(&self, _previous: &StoredSettings, _current: &StoredSettings) -> bool {
        false
    }
    /// It stopped running.
    fn stopped(&self) {}
}

/// Starts each feature while it is wanted and stops it when it is not. The committed settings
/// and Catalog membership changes decide again; each feature independently hears
/// the data changes it needs for its actual work.
pub(crate) fn run(
    runtime: &tokio::runtime::Handle,
    settings: &SettingsFile,
    catalog: &Catalog,
    features: Vec<Arc<dyn Feature>>,
) -> ModuleManager {
    let (statuses, manager) = ModuleManager::channel();
    let runner = Arc::new(Runner {
        runtime: runtime.clone(),
        settings: settings.clone(),
        catalog: catalog.clone(),
        statuses,
        running: Mutex::new(
            features
                .into_iter()
                .map(|feature| (feature, None))
                .collect(),
        ),
    });
    crate::settings::follow(
        runtime,
        settings,
        Arc::downgrade(&runner),
        |runner, previous, current| {
            runner.decide(
                |feature| feature.module().settings_change_lifecycle(),
                |feature| feature.restarts(previous, current),
            );
            std::future::ready(())
        },
    );
    runtime.spawn(catalog.follow(move |changes| {
        let full = changes.is_none();
        let links_changed = changes.as_deref().is_some_and(|changes| {
            changes.iter().flat_map(|change| &change.scopes).any(|scope| {
                BackgroundModule::LinkedPlaylists.catalog_changes_lifecycle(scope)
            })
        });
        if full || links_changed {
            runner.decide(
                |feature| full || feature.module() == BackgroundModule::LinkedPlaylists,
                |_| false,
            );
        }
        std::future::ready(true)
    }));
    manager
}

fn hears(feature: &dyn Feature, changes: &[Arc<Change>]) -> bool {
    changes
        .iter()
        .flat_map(|change| &change.scopes)
        .any(|scope| feature.hears(scope))
}

type Running = Vec<(Arc<dyn Feature>, Option<tokio::task::AbortHandle>)>;

struct Runner {
    runtime: tokio::runtime::Handle,
    settings: SettingsFile,
    catalog: Catalog,
    running: Mutex<Running>,
    statuses: tokio::sync::watch::Sender<Vec<ModuleStatus>>,
}

impl Drop for Runner {
    fn drop(&mut self) {
        // Abort handles do not cancel their tasks when dropped. Explicitly
        // stop the remaining feature followers when the supervisor exits.
        for (feature, task) in self.running.get_mut() {
            if let Some(task) = task.take() {
                task.abort();
                feature.stopped();
            }
        }
    }
}

impl Runner {
    /// Decides again for the features `concerned` names, and starts those `restart` names
    /// again.
    fn decide(
        &self,
        concerned: impl Fn(&dyn Feature) -> bool,
        restart: impl Fn(&dyn Feature) -> bool,
    ) {
        let mut running = self.running.lock();
        // Most Catalog events update data, not feature availability. Avoid even
        // taking a settings snapshot if no lifecycle depends on the event.
        if !running.iter().any(|(feature, _)| concerned(feature.as_ref())) {
            return;
        }
        let settings = self.settings.load();
        let mut next = self.statuses.borrow().clone();
        for (feature, task) in running.iter_mut() {
            if !concerned(feature.as_ref()) {
                continue;
            }
            let wanted = feature.wanted(&settings, &self.catalog);
            if task.is_some()
                && (!wanted
                    || restart(feature.as_ref())
                    || task.as_ref().is_some_and(|task| task.is_finished()))
            {
                task.take().into_iter().for_each(|task| task.abort());
                feature.stopped();
            }
            if wanted && task.is_none() {
                *task = Some(self.start(Arc::clone(feature)));
            }
            if let Some(status) = next.iter_mut().find(|status| status.module == feature.module()) {
                status.state = if task.is_some() {
                    ModuleState::Listening
                } else {
                    feature.module().unavailable_state()
                };
            }
        }
        // Keep publications ordered with the lifecycle decisions; do not wake
        // the Module Manager when nothing changed.
        self.statuses.send_if_modified(|current| {
            if *current == next {
                false
            } else {
                *current = next;
                true
            }
        });
    }

    fn start(&self, feature: Arc<dyn Feature>) -> tokio::task::AbortHandle {
        let period = feature.period();
        let heard = Arc::clone(&feature);
        // The file-link timer and change feed share one gate. A periodic full
        // refresh must not overlap an automatic save triggered by an edit.
        // Other features have no timer and need no extra synchronization.
        let gate = period.map(|_| Arc::new(tokio::sync::Mutex::new(())));
        let follow_gate = gate.clone();
        let follow = self.catalog.follow(move |changes| {
            let feature = changes
                .as_deref()
                .is_none_or(|changes| hears(heard.as_ref(), changes))
                .then(|| Arc::clone(&heard));
            let gate = follow_gate.clone();
            async move {
                if let Some(feature) = feature {
                    apply_pass(feature, changes, gate.as_deref()).await;
                }
                true
            }
        });
        self.runtime
            .spawn(async move {
                let Some((period, gate)) = period.zip(gate) else {
                    return follow.await;
                };
                let ticks = async {
                    let mut interval =
                        tokio::time::interval_at(tokio::time::Instant::now() + period, period);
                    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                    loop {
                        interval.tick().await;
                        apply_pass(Arc::clone(&feature), None, Some(&gate)).await;
                    }
                };
                // If the Catalog closes, its periodic work must end as well.
                tokio::select! {
                    _ = follow => {},
                    _ = ticks => {},
                }
            })
            .abort_handle()
    }
}


/// A gated pass is constructed and polled under the same lock; constructing a
/// feature's future may itself queue work. Ungated features keep their old path.
async fn apply_pass(
    feature: Arc<dyn Feature>,
    changes: Option<Vec<Arc<Change>>>,
    gate: Option<&tokio::sync::Mutex<()>>,
) {
    let _guard = match gate {
        Some(gate) => Some(gate.lock().await),
        None => None,
    };
    feature.apply(changes).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Probe {
        passes: async_channel::Sender<()>,
        active: AtomicUsize,
        stopped: AtomicUsize,
    }

    impl Feature for Probe {
        fn module(&self) -> BackgroundModule {
            BackgroundModule::AutomaticAssets
        }

        fn wanted(&self, settings: &StoredSettings, _: &Catalog) -> bool {
            settings.automatic_downloads() != (false, false)
        }

        fn hears(&self, _: &Scope) -> bool {
            false
        }

        fn apply(self: Arc<Self>, _: Option<Vec<Arc<Change>>>) -> Pass {
            Box::pin(async move {
                assert_eq!(self.active.fetch_add(1, Ordering::SeqCst), 0);
                tokio::task::yield_now().await;
                self.active.fetch_sub(1, Ordering::SeqCst);
                self.passes.send(()).await.unwrap();
            })
        }

        fn stopped(&self) {
            self.stopped.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn probe() -> (Arc<Probe>, async_channel::Receiver<()>) {
        let (passes, receiver) = async_channel::unbounded();
        (Arc::new(Probe {
            passes,
            active: AtomicUsize::new(0),
            stopped: AtomicUsize::new(0),
        }), receiver)
    }

    #[tokio::test]
    async fn freequency_modules_periodic_and_change_passes_do_not_overlap() {
        let (probe, passes) = probe();
        let gate = tokio::sync::Mutex::new(());
        let a: Arc<dyn Feature> = probe.clone();
        let b: Arc<dyn Feature> = probe.clone();
        tokio::join!(apply_pass(a, None, Some(&gate)), apply_pass(b, None, Some(&gate)));
        assert_eq!(passes.len(), 2);
        assert_eq!(probe.active.load(Ordering::SeqCst), 0);
    }

    async fn wait_for_state(
        statuses: &mut tokio::sync::watch::Receiver<Vec<ModuleStatus>>,
        expected: ModuleState,
    ) {
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                if statuses.borrow_and_update().iter().any(|status|
                    status.module == BackgroundModule::AutomaticAssets && status.state == expected)
                {
                    return;
                }
                statuses.changed().await.unwrap();
            }
        }).await.expect("module should follow the committed setting");
    }

    #[tokio::test]
    async fn freequency_modules_supervisor_follows_existing_settings() {
        let root = tempfile::tempdir().unwrap();
        let catalog = Catalog::open(root.path().join("modules.sqlite")).await.unwrap();
        let settings = SettingsFile::memory();
        let (probe, passes) = probe();
        let feature: Arc<dyn Feature> = probe.clone();
        let manager = run(
            &tokio::runtime::Handle::current(),
            &settings,
            &catalog,
            vec![feature],
        );
        let mut statuses = manager.subscribe();
        wait_for_state(&mut statuses, ModuleState::Disabled).await;
        assert!(passes.is_empty());

        for _ in 0..2 {
            settings.update(|stored| {
                stored.ui.application.download_artwork_automatically = true;
                Ok(())
            }).unwrap();
            wait_for_state(&mut statuses, ModuleState::Listening).await;
            tokio::time::timeout(Duration::from_secs(10), passes.recv()).await.unwrap().unwrap();
            settings.update(|stored| {
                stored.ui.application.download_artwork_automatically = false;
                Ok(())
            }).unwrap();
            wait_for_state(&mut statuses, ModuleState::Disabled).await;
        }
        assert_eq!(probe.stopped.load(Ordering::SeqCst), 2);
        assert!(!settings.load().ui.application.download_lyrics_automatically);
    }
}
