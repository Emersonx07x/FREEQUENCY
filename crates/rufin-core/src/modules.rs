//! Read-only lifecycle projection of the existing background feature supervisor.
//!
//! User controls reuse the existing settings, not a second persisted module
//! registry. Listening means a feature has a scheduled listener, not that it
//! is currently consuming CPU, accessing the network or executing a pass.

use tokio::sync::watch;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BackgroundModule {
    CoverMosaics,
    LinkedPlaylists,
    WholeLibraryAnalysis,
    PendingMetadataWrites,
    AutomaticAssets,
    DownloadRules,
}

impl BackgroundModule {
    pub const ALL: [Self; 6] = [
        Self::CoverMosaics,
        Self::LinkedPlaylists,
        Self::WholeLibraryAnalysis,
        Self::PendingMetadataWrites,
        Self::AutomaticAssets,
        Self::DownloadRules,
    ];

    /// Only linked playlists depend on Catalog membership for their lifecycle.
    /// A change that a feature processes is not necessarily a reason to
    /// recalculate whether that feature should run.
    pub(crate) fn catalog_changes_lifecycle(self, scope: &library::Scope) -> bool {
        self == Self::LinkedPlaylists
            && matches!(
                scope,
                library::Scope::Reload
                    | library::Scope::Playlists
                    | library::Scope::PlaylistLink { .. }
                    // A link's flag may be updated with a playlist record.
                    | library::Scope::Playlist { .. }
            )
    }

    pub(crate) fn settings_change_lifecycle(self) -> bool {
        !matches!(self, Self::CoverMosaics | Self::LinkedPlaylists)
    }

    pub(crate) fn unavailable_state(self) -> ModuleState {
        match self {
            Self::WholeLibraryAnalysis | Self::AutomaticAssets => ModuleState::Disabled,
            _ => ModuleState::Waiting,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ModuleState {
    /// The supervisor has not made its first decision yet.
    Initializing,
    /// Disabled by the existing application settings.
    Disabled,
    /// Waiting for a configured dependency such as a linked playlist.
    Waiting,
    /// The corresponding feature listener has been started.
    Listening,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModuleStatus {
    pub module: BackgroundModule,
    pub state: ModuleState,
}

#[derive(Clone)]
pub struct ModuleManager {
    statuses: watch::Receiver<Vec<ModuleStatus>>,
}

impl ModuleManager {
    pub(crate) fn channel() -> (watch::Sender<Vec<ModuleStatus>>, Self) {
        let initial = BackgroundModule::ALL
            .into_iter()
            .map(|module| ModuleStatus {
                module,
                state: ModuleState::Initializing,
            })
            .collect();
        let (sender, statuses) = watch::channel(initial);
        (sender, Self { statuses })
    }

    pub fn subscribe(&self) -> watch::Receiver<Vec<ModuleStatus>> {
        self.statuses.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use library::Scope;

    #[test]
    fn freequency_modules_lifecycle_only_rechecks_catalog_dependent_features() {
        for module in BackgroundModule::ALL {
            assert_eq!(
                module.catalog_changes_lifecycle(&Scope::Reload),
                module == BackgroundModule::LinkedPlaylists,
            );
            assert!(!module.catalog_changes_lifecycle(&Scope::Display));
            assert_eq!(
                module.settings_change_lifecycle(),
                !matches!(module, BackgroundModule::CoverMosaics | BackgroundModule::LinkedPlaylists)
            );
        }
        assert_eq!(BackgroundModule::AutomaticAssets.unavailable_state(), ModuleState::Disabled);
        assert_eq!(BackgroundModule::WholeLibraryAnalysis.unavailable_state(), ModuleState::Disabled);
        assert_eq!(BackgroundModule::PendingMetadataWrites.unavailable_state(), ModuleState::Waiting);
    }

    #[test]
    fn freequency_modules_initial_observation_does_not_claim_active_services() {
        let (_sender, manager) = ModuleManager::channel();
        let status = manager.subscribe();
        let statuses = status.borrow();
        assert_eq!(statuses.len(), BackgroundModule::ALL.len());
        assert!(statuses.iter().zip(BackgroundModule::ALL).all(|(status, module)|
            status.module == module && status.state == ModuleState::Initializing));
    }
}
