//! Existing module controls and live supervisor state. Nothing is polled or
//! initialized by this page just to show a status.

use std::rc::Rc;

use adw::prelude::*;
use localization::tr;
use rufin_core::modules::{BackgroundModule, ModuleState};

use crate::shell::shell::Shell;
use crate::widgets::settings::follow_while_mapped;

pub(super) fn add_groups(shell: &Rc<Shell>, page: &adw::PreferencesPage) {
    let controls = adw::PreferencesGroup::builder()
        .title(tr("Modules"))
        .description(tr("Control optional work without removing saved files or changing playback quality."))
        .build();
    let artwork = adw::SwitchRow::builder()
        .title(tr("Automatic artwork downloads"))
        .subtitle(tr("Fetch artwork for the library in the background."))
        .build();
    shell.settings.bind_switch(
        &artwork,
        "automatic artwork download",
        |settings| &mut settings.application.download_artwork_automatically,
        |_| {},
    );
    controls.add(&artwork);
    let lyrics = adw::SwitchRow::builder()
        .title(tr("Automatic lyrics downloads"))
        .subtitle(tr("Fetch lyrics for the library in the background."))
        .build();
    shell.settings.bind_switch(
        &lyrics,
        "automatic lyrics download",
        |settings| &mut settings.application.download_lyrics_automatically,
        |_| {},
    );
    controls.add(&lyrics);
    // Reuse the exact existing actions and saved fields, not separate module
    // flags that could disagree with the General or Theme page.
    controls.add(&super::general::analysis_row(shell));
    controls.add(&super::themes::artist_motion_row(shell));
    let discord = adw::SwitchRow::builder()
        .title(tr("Discord Rich Presence"))
        .build();
    super::integrations::bind_discord_presence_switch(shell, &discord);
    controls.add(&discord);
    let export = adw::SwitchRow::builder()
        .title(tr("Write now playing files"))
        .build();
    super::now_playing_files::bind_export_switch(shell, &export);
    controls.add(&export);
    page.add(&controls);

    let services = adw::PreferencesGroup::builder()
        .title(tr("Background services"))
        .description(tr("Monitoring indicates a scheduled service, not continuous activity."))
        .build();
    let rows = BackgroundModule::ALL.map(|module| {
        let row = adw::ActionRow::builder()
            .title(module_title(module))
            .subtitle(state_label(ModuleState::Initializing))
            .build();
        services.add(&row);
        (module, row.downgrade())
    });
    let manager = shell.products.modules.clone();
    follow_while_mapped(
        &services,
        move || manager.subscribe(),
        move |statuses| {
            for (module, row) in &rows {
                if let Some(row) = row.upgrade()
                    && let Some(status) = statuses.iter().find(|status| status.module == *module)
                {
                    row.set_subtitle(&state_label(status.state));
                }
            }
        },
    );
    page.add(&services);
}

fn module_title(module: BackgroundModule) -> String {
    match module {
        BackgroundModule::CoverMosaics => tr("Automatic cover mosaics"),
        BackgroundModule::LinkedPlaylists => tr("Playlist files"),
        BackgroundModule::WholeLibraryAnalysis => tr("Whole-library analysis"),
        BackgroundModule::PendingMetadataWrites => tr("Pending metadata writes"),
        BackgroundModule::AutomaticAssets => tr("Automatic artwork and lyrics downloads"),
        BackgroundModule::DownloadRules => tr("Download rules"),
    }
}

fn state_label(state: ModuleState) -> String {
    match state {
        ModuleState::Initializing => tr("Initializing"),
        ModuleState::Disabled => tr("Disabled"),
        ModuleState::Waiting => tr("Waiting for dependencies"),
        ModuleState::Listening => tr("Monitoring"),
    }
}
