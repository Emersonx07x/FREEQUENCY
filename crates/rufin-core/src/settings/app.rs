use std::path::PathBuf;
use std::sync::Arc;

use crate::downloads::{DownloadRules, SourceDownloadSettings};
use crate::presence::Settings as RichPresenceSettings;
use library::MixKind;
use localization::{default_language_preference, sanitize_language_preference};
use lyrics::Settings as LyricsSettings;
use playback::{
    DEFAULT_AUTO_DJ_REFILL_COUNT, DEFAULT_AUTO_DJ_REFILL_THRESHOLD, MAX_AUTO_DJ_REFILL_COUNT,
    MAX_AUTO_DJ_REFILL_THRESHOLD, MIN_AUTO_DJ_REFILL_COUNT, MIN_AUTO_DJ_REFILL_THRESHOLD,
    PlaybackSettings, QueueRepeatMode,
};
use serde::{Deserialize, Serialize};
use sources::SourceId;

use super::{
    AccentPreference, ContextMenuSettings, LayoutSettings, LibraryListKey, LibraryListSettings,
    LibraryListSettingsEntry, SecretStorageMode, SettingsError, SettingsOwner, SidebarRouteItem,
    SidebarSettings, ThemePreference, default_library_list_settings, sanitized_window_size,
};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
#[cfg_attr(feature = "bindings", derive(uniffi::Record))]
pub struct ActivityOverviewSettings {
    pub autoplay_first_track: bool,
    pub dynamic_background: bool,
    pub background_image: bool,
    pub tracks: bool,
    pub artists: bool,
    pub albums: bool,
    pub genres: bool,
    pub result_count: super::visualizer::PreferenceIndex,
    pub show_comparison: bool,
    pub show_rufin_in_headline: bool,
    pub monthly_enabled: bool,
    pub yearly_enabled: bool,
    pub monthly_days_before_end: u32,
    pub monthly_days_after_end: u32,
    pub yearly_days_before_end: u32,
    pub yearly_days_after_end: u32,
    pub opened_month: Option<String>,
    pub opened_year: Option<i32>,
}

impl Default for ActivityOverviewSettings {
    fn default() -> Self {
        Self {
            autoplay_first_track: true,
            dynamic_background: true,
            background_image: true,
            tracks: true,
            artists: true,
            albums: true,
            genres: true,
            result_count: 3,
            show_comparison: true,
            show_rufin_in_headline: true,
            monthly_enabled: true,
            yearly_enabled: true,
            monthly_days_before_end: 0,
            monthly_days_after_end: 5,
            yearly_days_before_end: 6,
            yearly_days_after_end: 7,
            opened_month: None,
            opened_year: None,
        }
    }
}

/// What the Radio page shows.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
#[cfg_attr(feature = "bindings", derive(uniffi::Record))]
pub struct RadioSettings {
    /// Rufin's stations that are not added, under the added ones.
    pub show_suggested: bool,
    /// The songs heard before the one that plays.
    pub show_heard: bool,
    /// Cards with the name and the channels, without the genres and the description.
    pub compact_cards: bool,
    /// Explicitly allow direct radio logos even when metadata lookups are disabled.
    pub independent_logos: bool,
}

impl Default for RadioSettings {
    fn default() -> Self {
        Self {
            show_suggested: true,
            show_heard: true,
            compact_cards: false,
            independent_logos: false,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(uniffi::Record))]
pub struct ExternalSiteLinkSettings {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub lastfm: bool,
    #[serde(default = "default_true")]
    pub musicbrainz: bool,
    #[serde(default = "default_true")]
    pub server: bool,
}

impl Default for ExternalSiteLinkSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            lastfm: true,
            musicbrainz: true,
            server: true,
        }
    }
}

const DEFAULT_MIX_LIMIT: usize = 100;
const DEFAULT_MIX_ALBUM_LIMIT: usize = 10;
const MIN_MIX_LIMIT: usize = 1;
const MAX_MIX_LIMIT: usize = 500;
const MIN_MIX_YEAR: u16 = 1850;
const MAX_MIX_YEAR: u16 = 2050;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(uniffi::Record))]
pub struct MixGenreSelection {
    pub source_id: SourceId,
    #[serde(default)]
    pub music_folder_id: Option<String>,
    pub genre_id: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
#[cfg_attr(feature = "bindings", derive(uniffi::Record))]
pub struct MixSettings {
    /// Whole albums in place of tracks.
    pub albums: bool,
    pub limit: super::visualizer::PreferenceIndex,
    /// How many albums, when it plays albums.
    pub album_limit: super::visualizer::PreferenceIndex,
    pub min_year: Option<u16>,
    pub max_year: Option<u16>,
    pub genre: Option<MixGenreSelection>,
    /// Saved under the name it had when only plays and additions narrowed Mix.
    #[serde(rename = "played_filter")]
    pub kind: MixKind,
    /// Favorite tracks only, or favorite albums when it plays albums.
    pub favorites: bool,
}

impl Default for MixSettings {
    fn default() -> Self {
        Self {
            albums: false,
            limit: DEFAULT_MIX_LIMIT,
            album_limit: DEFAULT_MIX_ALBUM_LIMIT,
            min_year: None,
            max_year: None,
            genre: None,
            kind: MixKind::All,
            favorites: false,
        }
    }
}

impl MixSettings {
    pub fn selected_genre_id(
        &self,
        source_id: &SourceId,
        music_folder_id: Option<&str>,
    ) -> Option<&str> {
        self.genre.as_ref().and_then(|genre| {
            (&genre.source_id == source_id && genre.music_folder_id.as_deref() == music_folder_id)
                .then_some(genre.genre_id.as_str())
        })
    }

    fn sanitize(&mut self) {
        self.limit = self.limit.clamp(MIN_MIX_LIMIT, MAX_MIX_LIMIT);
        self.album_limit = self.album_limit.clamp(MIN_MIX_LIMIT, MAX_MIX_LIMIT);
        self.min_year = self
            .min_year
            .map(|year| year.clamp(MIN_MIX_YEAR, MAX_MIX_YEAR));
        self.max_year = self
            .max_year
            .map(|year| year.clamp(MIN_MIX_YEAR, MAX_MIX_YEAR));
    }
}

pub use library::{HomeBlockKind, HomeSectionKind};

/// Whether, and how much of the library, Rufin measures from its audio: loudness, tempo,
/// seekbar outlines and the rest of what one decode finds. A feature that uses a measurement
/// asks for a form when it turns on while this is off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(uniffi::Enum))]
pub enum AnalysisForm {
    /// Nothing is measured; what is stored stays in use.
    #[default]
    Off,
    /// The playing track and the next few of the queue.
    AsYouPlay,
    /// Every track of the selected library, in the background.
    WholeLibrary,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "bindings", derive(uniffi::Enum))]
pub enum RecentSearchKind {
    Track,
    Album,
    Artist,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(uniffi::Record))]
pub struct RecentSearchResult {
    pub kind: RecentSearchKind,
    pub media_uri: String,
    pub title: String,
    pub subtitle: String,
    pub artwork_binding: Option<Vec<u8>>,
}

/// Whose queue Rufin offers or restores when it starts: this device's own, the newest another
/// device of the Connect profile left, one device's, or the queue a server keeps.
#[derive(Clone, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[cfg_attr(feature = "bindings", derive(uniffi::Enum))]
pub enum StartQueue {
    Own,
    #[default]
    Newest,
    Device {
        device: String,
    },
    Server {
        source: String,
    },
}

/// Whether that queue is offered, restored paused by itself, or neither: Off only stops the
/// offers, and the queue history keeps every queue to bring back.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "bindings", derive(uniffi::Enum))]
pub enum StartRestore {
    Off,
    #[default]
    Ask,
    Automatic,
}

/// Where Search looks.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "bindings", derive(uniffi::Enum))]
pub enum SearchScope {
    /// The selected source: its server finds tracks, albums and artists, and Rufin's library
    /// the rest, or all of them while the server does not answer.
    #[default]
    Live,
    /// Rufin's library of every source.
    Full,
}

impl SearchScope {
    pub const ALL: [Self; 2] = [Self::Live, Self::Full];
}

macro_rules! preference_group {
    ($(#[$record_attribute:meta])* $name:ident, $group:ident, { $( $(#[$attribute:meta])* $field:ident: $ty:ty = $default:expr $(=> $setter:ident)?; )* }) => {
        #[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
        $(#[$record_attribute])*
        pub struct $name { $( $(#[$attribute])* pub $field: $ty, )* }
        impl Default for $name {
            fn default() -> Self { Self { $( $field: $default, )* } }
        }
        #[cfg_attr(feature = "bindings", uniffi::export)]
        impl SettingsOwner {
            $( $(pub fn $setter(&self, value: $ty) -> Result<(), SettingsError> {
                self.update_preferences(move |ui| {
                    ui.$group.$field = value;
                    Ok(())
                }).map_err(Into::into)
            })? )*
        }
    };
}

/// Limits UI work only; never changes audio or individual visualizer preferences.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum FreequencyPerformanceProfile {
    Economical,
    #[default]
    Balanced,
    Complete,
}

impl FreequencyPerformanceProfile {
    pub const ALL: [Self; 3] = [Self::Economical, Self::Balanced, Self::Complete];

    pub fn resources(self) -> crate::resource_policy::VisualResourcePolicy {
        crate::resource_policy::VisualResourcePolicy::for_profile(self)
    }

    pub fn visualizer_fps(self, configured: u32) -> u32 {
        self.resources().visualizer_fps(configured)
    }

    pub fn reduces_decorative_motion(self) -> bool {
        self.resources().reduces_decorative_motion()
    }
}

impl ApplicationPreferences {
    pub fn decorative_motion_reduced(&self) -> bool {
        self.reduce_motion || self.freequency_performance_profile.reduces_decorative_motion()
    }
}

preference_group!(#[cfg_attr(feature = "bindings", derive(uniffi::Record))] ApplicationPreferences, application, {
    /// The page Rufin opens on.
    #[serde(default = "default_starting_page")]
    starting_page: SidebarRouteItem = default_starting_page() => set_starting_page;
    /// Nothing goes online but the user's own sources: no scrobbles or play reports, no cover,
    /// metadata or lyrics lookups, no update checks and no other downloads. Read through
    /// `Settings::private`, which the first run's setup turns on too.
    private_mode: bool = false => set_private_mode;
    /// Nothing leaves this device: no source, lookup, Connect, room or cast traffic, and pages
    /// show only what plays here. Plays and ratings wait and are sent once it is off. Read
    /// through `Settings::reaches`.
    #[serde(default)]
    offline: bool = false => set_offline;
    /// While the selected source's server doesn't answer, pages show only what plays here.
    #[serde(default)]
    offline_when_unreachable: bool = false => set_offline_when_unreachable;
    /// A cast device gets a server's media through this device, not the server's own address.
    #[serde(default)]
    cast_proxy_enabled: bool = false => set_cast_proxy_enabled;
    /// Covers, artist images, album types and tag suggestions are looked up in external
    /// services. Off keeps to what the sources and files give.
    #[serde(default = "default_true")]
    external_metadata_enabled: bool = true => set_external_metadata_enabled;
    /// The album cover providers asked, by id, in order; those left out are off. Rufin's own
    /// and plugins' alike.
    #[serde(default = "default_cover_providers")]
    cover_providers: Vec<String> = default_cover_providers() => set_cover_providers;
    /// The artist image providers asked, by id, in order; those left out are off.
    #[serde(default = "default_artist_image_providers")]
    artist_image_providers: Vec<String> = default_artist_image_providers() => set_artist_image_providers;
    /// The user's own fanart.tv key, sent beside Rufin's.
    #[serde(default)]
    fanart_api_key: String = String::new() => set_fanart_api_key;
    /// A track shows its own cover where it has one, not its album's.
    #[serde(default)]
    prefer_distinct_track_covers: bool = false => set_prefer_distinct_track_covers;
    /// Artists and albums sort by their sort tags instead of their names.
    #[serde(default)]
    use_sort_tags: bool = false => set_use_sort_tags;
    /// Files without an album artist tag share an album by their folder, not by their first
    /// artist.
    #[serde(default)]
    folder_albums: bool = false => set_folder_albums;
    /// A file's lone artist value names its featured artists as artists of their own.
    #[serde(default = "default_true")]
    split_featured_artists: bool = true => set_split_featured_artists;
    /// Storage's Artwork choice, Download Automatically: the artwork of everything in the
    /// library is fetched ahead of time and kept. Off (Download Lazily) keeps only what was
    /// shown. `source/download.rs` runs it.
    #[serde(default)]
    download_artwork_automatically: bool = false => set_download_artwork_automatically;
    /// Storage's Lyrics choice, Download Automatically: the lyrics of every track in the
    /// library are fetched ahead of time and kept. Off (Download Lazily) keeps only what was
    /// shown. `source/download.rs` runs it.
    #[serde(default)]
    download_lyrics_automatically: bool = false => set_download_lyrics_automatically;
    /// Each download in a folder a person chose gets an LRC file of the lyrics Rufin stores
    /// for it, kept in step with them.
    #[serde(default)]
    copy_lyrics_to_downloads: bool = false => set_copy_lyrics_to_downloads;
    /// The offer to keep a server's lyrics, made in lyrics search while automatic lyrics
    /// downloads are off, was dismissed.
    #[serde(default)]
    lyrics_cache_prompt_dismissed: bool = false => set_lyrics_cache_prompt_dismissed;
    /// Desktop: a notification for the track that starts playing.
    notifications_enabled: bool = false => set_notifications_enabled;
    /// A toast says what a playback control did, such as a new transition mode or output.
    #[serde(default = "default_true")]
    control_notifications_enabled: bool = true => set_control_notifications_enabled;
    /// A notification when a newer Rufin is found.
    #[serde(default = "default_true")]
    release_notifications_enabled: bool = true => set_release_notifications_enabled;
    /// Hours between checks for a newer Rufin; at 0 only a check the user asks for runs.
    #[serde(default = "default_release_check_interval_hours")]
    release_check_interval_hours: u32 = default_release_check_interval_hours() => set_release_check_interval_hours;
    #[serde(default)]
    reduce_motion: bool = false => set_reduce_motion;
    #[serde(default)]
    freequency_performance_profile: FreequencyPerformanceProfile = FreequencyPerformanceProfile::Balanced => set_freequency_performance_profile;
    /// Whose queue Rufin offers or restores when it starts.
    #[serde(default)]
    start_queue: StartQueue = StartQueue::default() => set_start_queue;
    #[serde(default)]
    start_restore: StartRestore = StartRestore::default() => set_start_restore;
    /// The servers this device's queue is saved to as it plays, by source id.
    #[serde(default)]
    server_queue_saves: Vec<String> = Vec::new() => set_server_queue_saves;
    /// Delete permanently on tracks and albums.
    #[serde(default)]
    allow_permanent_delete: bool = false => set_allow_permanent_delete;
    /// Sources that keep whole stars rate in half stars too, rounded up for the source. Set
    /// with `SourceOwner::set_half_stars`, which publishes the sources again.
    #[serde(default)]
    half_stars: bool = false;
    /// A rating or a measured loudness or tempo is written into its file's tags when it
    /// changes, on the sources that keep such values in files. Set with
    /// `SourceOwner::set_tag_writes`, which drops the ratings still waiting when it turns off.
    #[serde(default)]
    write_tags: bool = false;
    #[serde(default)]
    analysis_form: AnalysisForm = AnalysisForm::Off => set_analysis_form;
    /// Android: whether the whole-library analysis waits until the device charges.
    #[serde(default = "default_true")]
    analysis_while_charging: bool = true => set_analysis_while_charging;
    /// Downloaded tracks and albums carry a badge.
    #[serde(default = "default_true")]
    show_downloaded_badges: bool = true => set_show_downloaded_badges;
    /// Grids: a red corner on the covers of favorites.
    #[serde(default = "default_true")]
    grid_favorite_badges: bool = true => set_grid_favorite_badges;
    /// Grids: the rating on a cover under the pointer.
    #[serde(default)]
    grid_star_ratings: bool = false => set_grid_star_ratings;
    /// Covers show whole inside their square frames instead of filling them.
    #[serde(default)]
    fit_covers: bool = false => set_fit_covers;
    /// Android: whether rule downloads run on mobile data too.
    #[serde(default)]
    download_on_mobile_data: bool = false => set_download_on_mobile_data;
    /// Android: the quality streams are asked for on mobile data, in place of every other.
    #[serde(default)]
    mobile_data_stream_quality: Option<library::AudioQuality> = None => set_mobile_data_stream_quality;
    /// Android: how many tracks ahead the stream cache fetches on mobile data.
    #[serde(default = "default_mobile_data_stream_cache_ahead")]
    mobile_data_stream_cache_ahead: u32 = default_mobile_data_stream_cache_ahead() => set_mobile_data_stream_cache_ahead;
    /// Android: whether Rufin stays running, with a notification, while none of its screens shows.
    #[serde(default)]
    keep_running_in_background: bool = false => set_keep_running_in_background;
    /// Auto DJ adds tracks when fewer than this many remain in the queue.
    #[serde(default = "default_auto_dj_refill_threshold")]
    auto_dj_refill_threshold: u8 = DEFAULT_AUTO_DJ_REFILL_THRESHOLD => set_auto_dj_refill_threshold;
    /// How many tracks one Auto DJ refill adds.
    #[serde(default = "default_auto_dj_refill_count")]
    auto_dj_refill_count: u8 = DEFAULT_AUTO_DJ_REFILL_COUNT => set_auto_dj_refill_count;
    /// The percent of radio and Auto DJ picks that are the seed's server's own, spread among
    /// Rufin's; either side fills what the other leaves short, except that at 100 Rufin picks
    /// only where the server answers nothing. Unset until a server that recommends well is
    /// configured or the user chooses; unset reads as none.
    #[serde(default)]
    server_recommendation_share: Option<u8> = None => set_server_recommendation_share;
    /// Whether Rufin's picks ask ListenBrainz for artists similar to the seed's.
    #[serde(default = "default_true")]
    auto_dj_similar_artists: bool = true => set_auto_dj_similar_artists;
    #[serde(default)]
    auto_dj_same_artist: library::SameArtist = library::SameArtist::default() => set_auto_dj_same_artist;
    /// Leaves tracks rated two stars or lower out of radio and Auto DJ.
    #[serde(default)]
    auto_dj_skip_low_rated: bool = false => set_auto_dj_skip_low_rated;
    /// Whether Rufin's radio and Auto DJ picks prefer tracks near the tempo of the track they
    /// follow.
    #[serde(default = "default_true")]
    auto_dj_steady_tempo: bool = true => set_auto_dj_steady_tempo;
    /// The links to external sites that album and artist pages show.
    #[serde(default)]
    external_site_links: ExternalSiteLinkSettings = ExternalSiteLinkSettings::default() => set_external_site_links;
    /// Where Search looks for titles and lyrics.
    #[serde(default)]
    search_scope: SearchScope = SearchScope::Live => set_search_scope;
    /// Search's sections that show, in their order.
    #[serde(default = "default_search_sections")]
    search_sections: Vec<library::SearchSection> = default_search_sections();
    #[serde(default)]
    home_blocks: Vec<HomeBlockKind> = default_home_blocks();
    #[serde(default)]
    home: super::sidebar::HomeSettings = super::sidebar::HomeSettings::default();
    /// Home's Quick mix entries, in their order.
    #[serde(default = "super::quick_mix::default_quick_mix")]
    quick_mix: Vec<super::quick_mix::QuickMixEntry> = super::quick_mix::default_quick_mix();
    /// Which entries item menus show.
    #[serde(default)]
    context_menu: ContextMenuSettings = ContextMenuSettings::default() => set_context_menu;
    #[serde(default)]
    activity_overview: ActivityOverviewSettings = ActivityOverviewSettings::default();
    #[serde(default)]
    radio: RadioSettings = RadioSettings::default() => set_radio;
    #[serde(default)]
    backup: crate::backup::BackupSettings = crate::backup::BackupSettings::default();
    #[serde(default)]
    secret_storage_mode: SecretStorageMode = SecretStorageMode::default();
});

preference_group!(#[cfg_attr(feature = "bindings", derive(uniffi::Record))] PlayerDisplayPreferences, player_display, {
    /// Clearing the queue also drops the track that plays.
    #[serde(default)]
    clear_queue_includes_current: bool = false => set_clear_queue_includes_current;
    #[serde(default = "default_true")]
    fullscreen_dynamic_background: bool = true => set_fullscreen_dynamic_background;
    #[serde(default = "default_lyrics_panel_visible")]
    fullscreen_background_image: bool = true => set_fullscreen_background_image;
    /// How far the cover behind the fullscreen player is blurred: the blur's standard deviation
    /// as a share of the cover's drawn size, so it looks the same on every window and screen.
    #[serde(default = "default_fullscreen_background_blur")]
    fullscreen_background_blur: f64 = default_fullscreen_background_blur() => set_fullscreen_background_blur;
    /// The fullscreen player's views sit in boxes over its background.
    #[serde(default)]
    fullscreen_pane_boxes: bool = false => set_fullscreen_pane_boxes;
    /// The boxes' opacity: a shade away from the text's colour, darker under light text.
    #[serde(default = "default_fullscreen_pane_box_opacity")]
    fullscreen_pane_box_opacity: f64 = default_fullscreen_pane_box_opacity() => set_fullscreen_pane_box_opacity;
    /// The fullscreen player fades its header and bar once the pointer and keys have rested for
    /// `fullscreen_auto_hide_seconds`.
    #[serde(default = "default_true")]
    fullscreen_auto_hide: bool = true;
    #[serde(default = "default_fullscreen_auto_hide_seconds")]
    fullscreen_auto_hide_seconds: f64 = default_fullscreen_auto_hide_seconds();
    #[serde(default = "default_lyrics_panel_visible")]
    fullscreen_lyrics_visible: bool = true => set_fullscreen_lyrics_visible;
    /// Hovering the fullscreen player's lyrics shows only their scrollbar, not their tools.
    #[serde(default)]
    fullscreen_hide_lyrics_controls: bool = false;
    #[serde(default = "default_lyrics_panel_visible")]
    fullscreen_current_lyrics_line_visible: bool = true => set_fullscreen_current_lyrics_line_visible;
    /// The visualizer fills the fullscreen player under everything else.
    #[serde(default)]
    fullscreen_visualizer_visible: bool = false => set_fullscreen_visualizer_visible;
    /// The fullscreen player shows lyrics and the visualizer under the cover, not beside it.
    #[serde(default)]
    fullscreen_lyrics_under_cover: bool = false => set_fullscreen_lyrics_under_cover;
    /// A click on a playing video plays or pauses it (a tap on a touch screen shows its
    /// controls).
    #[serde(default = "default_true")]
    video_click_toggles_playback: bool = true => set_video_click_toggles_playback;
    /// The seek bar draws the track's waveform, which audio analysis measures.
    #[serde(default)]
    seekbar_waveform_enabled: bool = false => set_seekbar_waveform_enabled;
});

/// How strongly artwork colours and decorative illumination affect the interface.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FreequencyIntensity {
    Discreet,
    #[default]
    Balanced,
    Immersive,
}

impl FreequencyIntensity {
    pub const ALL: [Self; 3] = [Self::Discreet, Self::Balanced, Self::Immersive];

    pub const fn title(self) -> &'static str {
        match self {
            Self::Discreet => localization::msgid("Discreet"),
            Self::Balanced => localization::msgid("Balanced"),
            Self::Immersive => localization::msgid("Immersive"),
        }
    }

    pub const fn artwork_share(self) -> f32 {
        match self {
            Self::Discreet => 0.48,
            Self::Balanced => 0.82,
            Self::Immersive => 1.0,
        }
    }

    pub const fn glow_strength(self) -> f64 {
        match self {
            Self::Discreet => 0.40,
            Self::Balanced => 0.72,
            Self::Immersive => 1.0,
        }
    }

    pub const fn surface_tint(self) -> u8 {
        match self {
            Self::Discreet => 4,
            Self::Balanced => 9,
            Self::Immersive => 16,
        }
    }

    pub const fn lyrics_share(self) -> u8 {
        match self {
            Self::Discreet => 62,
            Self::Balanced => 82,
            Self::Immersive => 100,
        }
    }
}

/// Visual treatment of an artist's page header; independent of the cover
/// and Artist Motion selection, and of the currently playing track.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FreequencyArtistHeader {
    Classic,
    Cinematic,
    #[default]
    AdaptiveMetallic,
}

impl FreequencyArtistHeader {
    pub const ALL: [Self; 3] = [Self::Classic, Self::Cinematic, Self::AdaptiveMetallic];

    pub const fn title(self) -> &'static str {
        match self {
            Self::Classic => localization::msgid("Classic"),
            Self::Cinematic => localization::msgid("Cinematic"),
            Self::AdaptiveMetallic => localization::msgid("Adaptive metallic"),
        }
    }
}

/// The artist surfaces share the principal photo and animation. Only explicit
/// overrides are stored; a missing area retains the previous release's behavior.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtistMediaArea {
    Library,
    ArtistPage,
    Lyrics,
}

impl ArtistMediaArea {
    pub const ALL: [Self; 3] = [Self::Library, Self::ArtistPage, Self::Lyrics];
}

#[derive(Clone, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtistMediaOverride {
    Automatic,
    Still(String),
    Motion(String),
}

pub type ArtistMediaAreas = std::collections::BTreeMap<ArtistMediaArea, ArtistMediaOverride>;

/// Presentation only: no crop or effect is written into the source file.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtistMediaFit {
    #[default]
    FollowDefault,
    Fill,
    Contain,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct ArtistMediaFraming {
    pub fit: ArtistMediaFit,
    pub zoom: u16,
    pub horizontal: i16,
    pub vertical: i16,
    pub opacity: u16,
    pub blur: u16,
}

impl Default for ArtistMediaFraming {
    fn default() -> Self {
        Self { fit: ArtistMediaFit::FollowDefault, zoom: 100, horizontal: 0,
            vertical: 0, opacity: 100, blur: 0 }
    }
}

impl ArtistMediaFraming {
    pub fn normalized(self) -> Self {
        Self { fit: self.fit, zoom: self.zoom.clamp(100, 250),
            horizontal: self.horizontal.clamp(-100, 100),
            vertical: self.vertical.clamp(-100, 100),
            opacity: self.opacity.clamp(10, 100), blur: self.blur.min(12) }
    }
}

pub type ArtistMediaFramingAreas = std::collections::BTreeMap<ArtistMediaArea, ArtistMediaFraming>;

/// A track or album can override the artwork in the lyrics surfaces, without
/// changing album/track covers or the artist's gallery associations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArtistMediaScope {
    Track,
    Album,
}

impl ArtistMediaScope {
    fn key(self, uri: &str) -> String {
        format!("{}:{uri}", match self { Self::Track => "track", Self::Album => "album" })
    }
}

/// A gallery entry is a local reference, never an additional media file.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ArtistMediaGalleryEntry {
    pub media: ArtistMediaOverride,
    #[serde(default)]
    pub favorite: bool,
}


preference_group!(#[derive(Eq)] AppearancePreferences, appearance, {
    theme_preference: ThemePreference = ThemePreference::Named("builtin:freequency-premium".to_owned()) => set_theme;
    /// Artwork accent and logo animation are independent from the base theme.
    #[serde(default = "default_true")]
    freequency_dynamic_accent: bool = true;
    #[serde(default)]
    freequency_intensity: FreequencyIntensity = FreequencyIntensity::Balanced;
    #[serde(default = "default_true")]
    freequency_neon: bool = true;
    #[serde(default = "default_true")]
    freequency_neon_animated: bool = true;
    #[serde(default = "default_true")]
    freequency_artist_background: bool = true;
    #[serde(default)]
    freequency_artist_above: bool = false;
    /// Private local image paths, indexed by the library's artist identity.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    freequency_artist_images: std::collections::BTreeMap<String, String> = Default::default();
    /// Optional animated portraits, independent of the artist's still image.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    freequency_artist_motion_images: std::collections::BTreeMap<String, String> = Default::default();
    /// References only, not copies; the old principal maps remain authoritative.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    freequency_artist_media_areas: std::collections::BTreeMap<String, ArtistMediaAreas> = Default::default();
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    freequency_artist_gallery: std::collections::BTreeMap<String, Vec<ArtistMediaGalleryEntry>> = Default::default();
    /// Independent non-destructive presentation preferences, local to this device.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    freequency_artist_framing: std::collections::BTreeMap<String, ArtistMediaFramingAreas> = Default::default();
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    freequency_artist_lyrics_context: std::collections::BTreeMap<String, ArtistMediaOverride> = Default::default();
    /// Opt-in cycling at track boundaries; no background timer.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    freequency_artist_gallery_cycle: std::collections::BTreeSet<String> = Default::default();
    #[serde(default = "default_true")]
    freequency_artist_motion: bool = true;
    #[serde(default)]
    freequency_artist_header: FreequencyArtistHeader = FreequencyArtistHeader::AdaptiveMetallic;
    #[serde(default)]
    accent_preference: AccentPreference = AccentPreference::System => set_accent;
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    theme_accents: std::collections::BTreeMap<String, String> = Default::default();
    /// Each theme's pane style, by theme ID; a theme not listed shows all panes.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    theme_panes: std::collections::BTreeMap<String, super::layout::PaneStyle> = Default::default();
    #[serde(default = "default_language_preference")]
    language: String = default_language_preference() => set_language;
});

/// Exclusive presentation over the existing, rollback-compatible preference pair.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArtistLyricsMode {
    Hidden,
    Above,
    Behind,
}

impl ArtistLyricsMode {
    pub const ALL: [Self; 3] = [Self::Hidden, Self::Above, Self::Behind];

    pub fn title(self) -> &'static str {
        match self {
            Self::Hidden => "Hidden",
            Self::Above => "Above lyrics",
            Self::Behind => "Behind lyrics",
        }
    }
}

impl AppearancePreferences {
    pub fn artist_lyrics_mode(&self) -> ArtistLyricsMode {
        // Legacy profiles with both switches enabled already preferred Above.
        if self.freequency_artist_above { ArtistLyricsMode::Above }
        else if self.freequency_artist_background { ArtistLyricsMode::Behind }
        else { ArtistLyricsMode::Hidden }
    }

    pub fn set_artist_lyrics_mode(&mut self, mode: ArtistLyricsMode) -> bool {
        let above = mode == ArtistLyricsMode::Above;
        let background = mode == ArtistLyricsMode::Behind;
        let changed = self.freequency_artist_above != above
            || self.freequency_artist_background != background;
        self.freequency_artist_above = above;
        self.freequency_artist_background = background;
        changed
    }


    pub fn set_artist_gallery_cycle(&mut self, identity: &str, enabled: bool) -> bool {
        if enabled { self.freequency_artist_gallery_cycle.insert(identity.to_owned()) }
        else { self.freequency_artist_gallery_cycle.remove(identity) }
    }

    pub fn artist_context_media(&self, scope: ArtistMediaScope, uri: &str) -> Option<&ArtistMediaOverride> {
        self.freequency_artist_lyrics_context.get(&scope.key(uri))
            .filter(|media| **media != ArtistMediaOverride::Automatic)
    }

    /// Ordered candidates allow an unavailable track image to fall back to the album.
    pub fn artist_lyrics_context(&self, track: &str, album: Option<&str>) -> Vec<ArtistMediaOverride> {
        let mut media = Vec::new();
        if let Some(entry) = self.artist_context_media(ArtistMediaScope::Track, track) {
            media.push(entry.clone());
        }
        if let Some(entry) = album.and_then(|uri| self.artist_context_media(ArtistMediaScope::Album, uri))
            && !media.contains(entry)
        {
            media.push(entry.clone());
        }
        media
    }

    pub fn set_artist_context_media(&mut self, scope: ArtistMediaScope, uri: &str, value: Option<ArtistMediaOverride>) -> bool {
        if uri.is_empty() { return false; }
        let key = scope.key(uri);
        match value.filter(|media| *media != ArtistMediaOverride::Automatic) {
            Some(media) => self.freequency_artist_lyrics_context.insert(key, media.clone()).as_ref() != Some(&media),
            None => self.freequency_artist_lyrics_context.remove(&key).is_some(),
        }
    }

    pub fn artist_framing(&self, identity: &str, area: ArtistMediaArea) -> ArtistMediaFraming {
        self.freequency_artist_framing.get(identity).and_then(|areas| areas.get(&area))
            .copied().unwrap_or_default().normalized()
    }

    pub fn set_artist_framing(&mut self, identity: &str, area: ArtistMediaArea, value: ArtistMediaFraming) -> bool {
        let value = value.normalized();
        if value == self.artist_framing(identity, area) { return false; }
        if value == ArtistMediaFraming::default() {
            if let Some(areas) = self.freequency_artist_framing.get_mut(identity) {
                areas.remove(&area);
                if areas.is_empty() { self.freequency_artist_framing.remove(identity); }
            }
        } else {
            self.freequency_artist_framing.entry(identity.to_owned()).or_default().insert(area, value);
        }
        true
    }

    /// Merge old preferences lazily. Opening a gallery need not write settings.
    pub fn artist_gallery(&self, identity: &str) -> Vec<ArtistMediaGalleryEntry> {
        let mut entries: Vec<ArtistMediaGalleryEntry> = Vec::new();
        let mut positions = std::collections::HashMap::<ArtistMediaOverride, usize>::new();
        let mut add = |media: ArtistMediaOverride, favorite: bool| {
            if media == ArtistMediaOverride::Automatic { return; }
            if let Some(&index) = positions.get(&media) {
                entries[index].favorite |= favorite;
            } else {
                positions.insert(media.clone(), entries.len());
                entries.push(ArtistMediaGalleryEntry { media, favorite });
            }
        };
        if let Some(stored) = self.freequency_artist_gallery.get(identity) {
            for entry in stored { add(entry.media.clone(), entry.favorite); }
        }
        if let Some(path) = self.freequency_artist_images.get(identity) {
            add(ArtistMediaOverride::Still(path.clone()), false);
        }
        if let Some(path) = self.freequency_artist_motion_images.get(identity) {
            add(ArtistMediaOverride::Motion(path.clone()), false);
        }
        if let Some(areas) = self.freequency_artist_media_areas.get(identity) {
            for media in areas.values() { add(media.clone(), false); }
        }
        entries.sort_by_key(|entry| !entry.favorite);
        entries
    }

    /// Snapshot previous associations before editing them, in the same settings transaction.
    pub fn remember_artist_gallery(&mut self, identity: &str) -> bool {
        let entries = self.artist_gallery(identity);
        if entries.is_empty() { return false; }
        self.freequency_artist_gallery.insert(identity.to_owned(), entries.clone()).as_ref() != Some(&entries)
    }

    /// Import a reference without changing any principal or scoped selection.
    pub fn add_artist_gallery_media(&mut self, identity: &str, media: ArtistMediaOverride) -> bool {
        let mut entries = self.artist_gallery(identity);
        if media == ArtistMediaOverride::Automatic || entries.iter().any(|entry| entry.media == media) {
            return false;
        }
        entries.push(ArtistMediaGalleryEntry { media, favorite: false });
        self.freequency_artist_gallery.insert(identity.to_owned(), entries);
        true
    }

    pub fn set_artist_gallery_favorite(&mut self, identity: &str, media: &ArtistMediaOverride, favorite: bool) -> bool {
        let mut entries = self.artist_gallery(identity);
        let Some(entry) = entries.iter_mut().find(|entry| &entry.media == media) else { return false; };
        if entry.favorite == favorite { return false; }
        entry.favorite = favorite;
        self.freequency_artist_gallery.insert(identity.to_owned(), entries);
        true
    }
}

/// Which of the fullscreen player's panes were open when it was left, so it opens the same way.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct FullscreenPaneSettings {
    pub lyrics: bool,
    pub queue: bool,
}

impl Default for FullscreenPaneSettings {
    fn default() -> Self {
        Self {
            lyrics: true,
            queue: true,
        }
    }
}

impl FullscreenPaneSettings {
    /// The pane state as it was saved before the player could show its panes together: one view
    /// (Lyrics, Queue, Related or Equalizer) beside the cover, and lyrics shown under it.
    pub(crate) fn from_legacy(legacy: &serde_json::Value) -> Self {
        let view = legacy.get("view").and_then(serde_json::Value::as_str);
        let under = legacy
            .get("lyrics_under_shown")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        Self {
            lyrics: view == Some("lyrics") || under,
            queue: view == Some("queue"),
        }
    }
}

/// Windows window visibility preference. The legacy minimize flag is retained on disk.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FreequencyWindowBehavior {
    Standard,
    MinimizeToTray,
    TrayOnly,
}

impl FreequencyWindowBehavior {
    pub const ALL: [Self; 3] = [Self::Standard, Self::MinimizeToTray, Self::TrayOnly];

    pub fn index(self) -> u32 {
        match self {
            Self::Standard => 0,
            Self::MinimizeToTray => 1,
            Self::TrayOnly => 2,
        }
    }
}

/// Local desktop sleep timer editor preferences, never an armed timer.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct FreequencySleepTimerPreferences {
    pub minutes: u32,
    pub tracks: u32,
    pub tracks_mode: bool,
    pub finish_track: bool,
    pub fade: bool,
    pub custom_minutes: Vec<u32>,
    pub custom_tracks: Vec<u32>,
}

impl Default for FreequencySleepTimerPreferences {
    fn default() -> Self {
        Self {
            minutes: 30, tracks: 1, tracks_mode: false, finish_track: false, fade: true,
            custom_minutes: Vec::new(), custom_tracks: Vec::new(),
        }
    }
}

impl FreequencySleepTimerPreferences {
    pub const MAX_CUSTOM_PRESETS: usize = 8;

    pub fn sanitize(&mut self) {
        use crate::playback::{SLEEP_TIMER_MINUTES, SLEEP_TIMER_TRACKS,
            SLEEP_TIMER_MOST_MINUTES, SLEEP_TIMER_MOST_TRACKS};
        self.minutes = self.minutes.clamp(1, SLEEP_TIMER_MOST_MINUTES);
        self.tracks = self.tracks.clamp(1, SLEEP_TIMER_MOST_TRACKS);
        for (values, builtins, max) in [
            (&mut self.custom_minutes, SLEEP_TIMER_MINUTES.as_slice(), SLEEP_TIMER_MOST_MINUTES),
            (&mut self.custom_tracks, SLEEP_TIMER_TRACKS.as_slice(), SLEEP_TIMER_MOST_TRACKS),
        ] {
            values.retain(|value| (1..=max).contains(value) && !builtins.contains(value));
            values.sort_unstable();
            values.dedup();
            values.truncate(Self::MAX_CUSTOM_PRESETS);
        }
    }

    pub fn custom_presets(&self, tracks: bool) -> &[u32] {
        if tracks { &self.custom_tracks } else { &self.custom_minutes }
    }

    /// Toggle only a user preset. Built-ins stay immutable.
    pub fn toggle_preset(&mut self, tracks: bool, value: u32) {
        use crate::playback::{SLEEP_TIMER_MINUTES, SLEEP_TIMER_TRACKS,
            SLEEP_TIMER_MOST_MINUTES, SLEEP_TIMER_MOST_TRACKS};
        let (values, builtins, max) = if tracks {
            (&mut self.custom_tracks, SLEEP_TIMER_TRACKS.as_slice(), SLEEP_TIMER_MOST_TRACKS)
        } else {
            (&mut self.custom_minutes, SLEEP_TIMER_MINUTES.as_slice(), SLEEP_TIMER_MOST_MINUTES)
        };
        if let Some(index) = values.iter().position(|saved| *saved == value) {
            values.remove(index);
        } else if (1..=max).contains(&value) && !builtins.contains(&value)
            && values.len() < Self::MAX_CUSTOM_PRESETS
        {
            values.push(value);
        }
        self.sanitize();
    }
}

/// A discovery is only supplied media metadata, not a playable identity or a
/// fingerprint. Keep it independent of listening history and Connect records.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct FreequencyDiscovery {
    pub title: String,
    pub artist: String,
    pub album: String,
}

impl FreequencyDiscovery {
    fn sanitize(&mut self) -> bool {
        for value in [&mut self.title, &mut self.artist, &mut self.album] {
            let clean = value.trim().chars().take(2048).map(|ch| if ch.is_control() { ' ' } else { ch })
                .collect::<String>();
            let trimmed = clean.split_whitespace().collect::<Vec<_>>().join(" ");
            *value = trimmed.chars().take(512).collect();
        }
        !self.title.is_empty()
    }

    /// Use the catalog's conservative case/whitespace comparison, with all
    /// three fields required to agree. Missing album is not a wildcard here.
    pub fn same_metadata(&self, other: &Self) -> bool {
        library::recognition_text_equal(&self.title, &other.title)
            && library::recognition_text_equal(&self.artist, &other.artist)
            && library::recognition_text_equal(&self.album, &other.album)
    }

    pub fn matches_search(&self, query: &str) -> bool {
        let text = format!("{} {} {}", self.title, self.artist, self.album).to_lowercase();
        query.split_whitespace().all(|term| text.contains(&term.to_lowercase()))
    }
}

pub const FREEQUENCY_DISCOVERY_LIMIT: usize = 50;
pub const FREEQUENCY_RECOGNITION_CLOSE_OPTIONS: [u32; 5] = [0, 10, 15, 30, 60];

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct FreequencyRecognitionPreferences {
    pub auto_close_seconds: u32,
    pub history: Vec<FreequencyDiscovery>,
}

impl Default for FreequencyRecognitionPreferences {
    fn default() -> Self {
        Self { auto_close_seconds: 15, history: Vec::new() }
    }
}

impl FreequencyRecognitionPreferences {
    pub fn sanitize(&mut self) {
        if !FREEQUENCY_RECOGNITION_CLOSE_OPTIONS.contains(&self.auto_close_seconds) {
            self.auto_close_seconds = Self::default().auto_close_seconds;
        }
        let mut unique = Vec::new();
        for mut entry in self.history.drain(..) {
            if entry.sanitize() && !unique.iter().any(|saved: &FreequencyDiscovery| saved.same_metadata(&entry)) {
                unique.push(entry);
                if unique.len() == FREEQUENCY_DISCOVERY_LIMIT { break; }
            }
        }
        self.history = unique;
    }

    pub fn contains_discovery(&self, discovery: &FreequencyDiscovery) -> bool {
        self.history.iter().any(|entry| entry.same_metadata(discovery))
    }

    pub fn remove_discovery(&mut self, discovery: &FreequencyDiscovery) -> bool {
        let before = self.history.len();
        self.history.retain(|entry| !entry.same_metadata(discovery));
        self.history.len() != before
    }

    /// One operation per completed attempt, newest first, bounded and deduplicated.
    pub fn remember(&mut self, discoveries: Vec<FreequencyDiscovery>) -> bool {
        let previous = self.history.clone();
        for mut discovery in discoveries.into_iter().rev() {
            if !discovery.sanitize() { continue; }
            self.history.retain(|entry| !entry.same_metadata(&discovery));
            self.history.insert(0, discovery);
        }
        self.history.truncate(FREEQUENCY_DISCOVERY_LIMIT);
        previous != self.history
    }
}

/// Local folder navigation: scoped to the source and the selected music-folder root.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct FolderNavigationMemory {
    pub tree: bool,
    pub paths: Vec<RememberedFolderPath>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RememberedFolderPath {
    pub source: SourceId,
    pub scope: Option<String>,
    pub path: Vec<crate::route::FolderPathItem>,
}

impl FolderNavigationMemory {
    const MAX_SCOPES: usize = 32;

    fn valid_path(path: &[crate::route::FolderPathItem]) -> bool {
        !path.is_empty() && path.len() <= 128
            && path.iter().all(|entry| !entry.id.is_empty() && !entry.name.is_empty())
    }

    pub fn path(&self, source: &SourceId, scope: Option<&str>) -> Option<&[crate::route::FolderPathItem]> {
        self.paths.iter().find(|saved| &saved.source == source && saved.scope.as_deref() == scope)
            .filter(|saved| Self::valid_path(&saved.path))
            .map(|saved| saved.path.as_slice())
    }

    /// Empty means intentionally navigating to the root; never substitute another scope.
    pub fn remember(&mut self, source: &SourceId, scope: Option<&str>, path: &[crate::route::FolderPathItem]) -> bool {
        if !path.is_empty() && !Self::valid_path(path) {
            return false;
        }
        if self.path(source, scope).unwrap_or_default() == path {
            return false;
        }
        self.paths.retain(|saved| &saved.source != source || saved.scope.as_deref() != scope);
        if !path.is_empty() {
            self.paths.insert(0, RememberedFolderPath {
                source: source.clone(), scope: scope.map(str::to_owned), path: path.to_vec(),
            });
        }
        self.paths.truncate(Self::MAX_SCOPES);
        true
    }

    pub fn sanitize(&mut self) {
        let mut seen = std::collections::HashSet::new();
        self.paths.retain(|saved| Self::valid_path(&saved.path)
            && seen.insert((saved.source.clone(), saved.scope.clone())));
        self.paths.truncate(Self::MAX_SCOPES);
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Settings {
    #[serde(flatten)]
    pub appearance: AppearancePreferences,
    #[serde(flatten)]
    pub application: ApplicationPreferences,
    #[serde(flatten)]
    pub player_display: PlayerDisplayPreferences,
    /// The first run's setup is still open: nothing goes online until it ends.
    #[serde(skip)]
    pub setup_pending: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recent_search_results: Vec<RecentSearchResult>,
    #[serde(default)]
    pub folder_navigation: FolderNavigationMemory,
    #[serde(default)]
    pub web_controller: crate::settings::ControllerSettings,
    #[serde(default)]
    pub layout: LayoutSettings,
    #[serde(default)]
    pub sidebar: SidebarSettings,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cast_network_interface: Option<String>,
    /// UPnP renderers added by address, as the user typed them: a description URL, an IP address
    /// or a host name. Discovery can't find them; Rufin reaches them directly.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cast_renderers: Vec<String>,
    /// The UPnP renderers that play the engine's own stream, by output id: "Play through Rufin".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cast_live_renderers: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_notification_seen_version: Option<String>,
    #[serde(default)]
    pub automatic_updates_enabled: bool,
    /// The log records every detail of Rufin's own work, from the start of each session.
    #[serde(default)]
    pub debug_logging: bool,
    #[serde(flatten)]
    pub lyrics: LyricsSettings,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub downloads: Vec<SourceDownloadSettings>,
    #[serde(default)]
    pub show_bottom_bar_rating: bool,
    /// Percent of the volume range one wheel notch or volume shortcut moves.
    #[serde(default = "default_volume_step")]
    pub volume_step: u8,
    #[serde(default)]
    pub tray_enabled: bool,
    #[serde(default)]
    pub symbolic_tray_icon: bool,
    #[serde(default)]
    pub keep_running_after_close: bool,
    #[serde(default)]
    pub start_minimized: bool,
    /// Windows minimize-to-tray preference; kept under its original serialized key.
    #[serde(default)]
    pub freequency_minimize_to_tray: bool,
    /// Windows tray-only preference; kept under its original serialized key.
    #[serde(default)]
    pub freequency_tray_only: bool,
    /// Start the main desktop window maximized, not fullscreen.
    #[serde(default = "default_start_maximized")]
    pub freequency_start_maximized: bool,
    #[serde(default = "default_true")]
    pub type_to_search_enabled: bool,
    #[serde(default)]
    pub input: super::shortcuts::InputSettings,
    #[serde(flatten)]
    pub rich_presence: RichPresenceSettings,
    #[serde(default)]
    pub now_playing_files: crate::presence::files::Settings,
    #[serde(default)]
    pub lastfm_api_key: String,
    #[serde(default = "default_true")]
    pub auto_dj_enabled: bool,
    #[serde(default)]
    pub shuffle_enabled: bool,
    #[serde(default)]
    pub repeat_mode: QueueRepeatMode,
    #[serde(default)]
    pub playback: PlaybackSettings,
    #[serde(default)]
    pub mix: MixSettings,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_width: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_height: Option<i32>,
    #[serde(default = "default_lyrics_panel_visible")]
    pub lyrics_panel_visible: bool,
    #[serde(default)]
    pub visualizer_panel_visible: bool,
    #[serde(default)]
    pub visualizer: super::visualizer::VisualizerSettings,
    #[serde(default)]
    pub queue_lyrics_height: Option<i32>,
    #[serde(default)]
    pub right_panel: super::right_panel::RightPanelSettings,
    #[serde(default)]
    pub fullscreen_pane: FullscreenPaneSettings,
    #[serde(default)]
    pub library_lists: Vec<LibraryListSettingsEntry>,
    /// Local discography presentation; never writes to audio tags.
    #[serde(default)]
    pub freequency_album_categories: std::sync::Arc<library::DiscographyOverrides>,
    /// Radio favorites are local preferences, not favorites of library tracks.
    #[serde(default)]
    pub freequency_radio_favorites: std::collections::BTreeSet<String>,
    #[serde(default)]
    pub freequency_sleep_timer: FreequencySleepTimerPreferences,
    #[serde(default)]
    pub freequency_recognition: FreequencyRecognitionPreferences,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            appearance: AppearancePreferences::default(),
            application: ApplicationPreferences::default(),
            player_display: PlayerDisplayPreferences::default(),
            setup_pending: false,
            recent_search_results: Vec::new(),
            folder_navigation: FolderNavigationMemory::default(),
            web_controller: crate::settings::ControllerSettings::default(),
            layout: LayoutSettings {
                preferred_right_sidebar_width: 400,
                ..LayoutSettings::default()
            },
            sidebar: SidebarSettings::default(),
            cast_network_interface: None,
            cast_live_renderers: Vec::new(),
            cast_renderers: Vec::new(),
            release_notification_seen_version: None,
            automatic_updates_enabled: false,
            debug_logging: false,
            lyrics: LyricsSettings::default(),
            downloads: Vec::new(),
            show_bottom_bar_rating: false,
            volume_step: DEFAULT_VOLUME_STEP,
            tray_enabled: false,
            symbolic_tray_icon: false,
            keep_running_after_close: false,
            start_minimized: false,
            freequency_minimize_to_tray: false,
            freequency_tray_only: false,
            freequency_start_maximized: default_start_maximized(),
            type_to_search_enabled: true,
            input: super::shortcuts::InputSettings::default(),
            rich_presence: RichPresenceSettings::default(),
            now_playing_files: crate::presence::files::Settings::default(),
            lastfm_api_key: String::new(),
            auto_dj_enabled: true,
            shuffle_enabled: false,
            repeat_mode: QueueRepeatMode::Off,
            playback: PlaybackSettings::default(),
            mix: MixSettings::default(),
            window_width: None,
            window_height: None,
            lyrics_panel_visible: true,
            visualizer_panel_visible: false,
            visualizer: super::visualizer::VisualizerSettings::default(),
            queue_lyrics_height: None,
            right_panel: super::right_panel::RightPanelSettings::default(),
            fullscreen_pane: FullscreenPaneSettings::default(),
            library_lists: default_library_list_settings(),
            freequency_album_categories: Default::default(),
            freequency_radio_favorites: Default::default(),
            freequency_sleep_timer: Default::default(),
            freequency_recognition: Default::default(),
        }
    }
}

impl Settings {
    pub fn window_behavior(&self) -> FreequencyWindowBehavior {
        if !self.tray_enabled {
            FreequencyWindowBehavior::Standard
        } else if self.freequency_tray_only {
            FreequencyWindowBehavior::TrayOnly
        } else if self.freequency_minimize_to_tray {
            FreequencyWindowBehavior::MinimizeToTray
        } else {
            FreequencyWindowBehavior::Standard
        }
    }

    pub fn set_window_behavior(&mut self, mode: FreequencyWindowBehavior) -> bool {
        let before = (self.tray_enabled, self.freequency_minimize_to_tray, self.freequency_tray_only);
        self.tray_enabled = mode != FreequencyWindowBehavior::Standard;
        self.freequency_minimize_to_tray = self.tray_enabled;
        self.freequency_tray_only = mode == FreequencyWindowBehavior::TrayOnly;
        before != (self.tray_enabled, self.freequency_minimize_to_tray, self.freequency_tray_only)
    }

    pub fn set_discography_category(
        &mut self, uri: &str, category: Option<library::DiscographyCategory>,
    ) -> bool {
        if !library::source_entity_parts(uri).is_some_and(|(_, kind, _)| kind == "album")
            || self.freequency_album_categories.get(uri).copied() == category
        {
            return false;
        }
        let manual = std::sync::Arc::make_mut(&mut self.freequency_album_categories);
        if let Some(category) = category {
            manual.insert(uri.to_owned(), category);
        } else {
            manual.remove(uri);
        }
        true
    }

    /// Keep opened or played results in recency order, identified by their media URI.
    pub fn remember_search_result(&mut self, result: RecentSearchResult) -> bool {
        if self.recent_search_results.first() == Some(&result) {
            return false;
        }
        self.recent_search_results
            .retain(|recent| recent.media_uri != result.media_uri || recent.kind != result.kind);
        self.recent_search_results.insert(0, result);
        self.recent_search_results.truncate(20);
        true
    }

    /// What one volume step moves the volume by, as a fraction of its range.
    pub fn volume_step_fraction(&self) -> f64 {
        f64::from(self.volume_step) / 100.0
    }

    pub fn allows_notifications(&self) -> bool {
        self.application.notifications_enabled
    }

    /// The percent of radio and Auto DJ picks that are the seed's server's own.
    pub fn server_recommendation_share(&self) -> u8 {
        self.application
            .server_recommendation_share
            .unwrap_or_default()
    }

    /// Whether plays are told to nobody: private mode is on, or the first run's setup is open.
    /// Plays then owe no scrobbles or server reports, now or later.
    pub fn private(&self) -> bool {
        self.application.private_mode || self.setup_pending
    }

    /// Whether nothing but the user's own sources may be asked: private, or offline, where not
    /// even they are.
    pub fn no_third_parties(&self) -> bool {
        self.private() || self.application.offline
    }

    /// Why a lookup or download beyond the sources may not go online now, while
    /// [`Self::no_third_parties`] holds.
    pub fn blocked_online(&self) -> Option<String> {
        if self.application.offline {
            Some(localization::tr("Rufin is offline"))
        } else {
            self.private()
                .then(|| localization::tr("Private mode is on"))
        }
    }

    pub fn allows_external_metadata_lookup(&self) -> bool {
        self.application.external_metadata_enabled && !self.no_third_parties()
    }

    /// What artwork reads may use beyond the source: cached and online covers as these
    /// settings allow.
    pub fn artwork_policy(&self) -> artwork::ExternalPolicy {
        artwork::ExternalPolicy::new(
            self.application.external_metadata_enabled,
            self.allows_external_metadata_lookup(),
            self.lookup_policy(),
        ).with_station_logos(
            self.application.radio.independent_logos,
            self.application.radio.independent_logos && !self.no_third_parties(),
        )
    }

    /// The cover and artist image providers, in order, with their keys.
    pub fn lookup_policy(&self) -> metadata_lookup::LookupPolicy {
        metadata_lookup::LookupPolicy {
            covers: self.application.cover_providers.clone(),
            artist_images: self.application.artist_image_providers.clone(),
            fanart_api_key: self.application.fanart_api_key.clone(),
        }
    }

    pub fn sanitize(&mut self) {
        self.folder_navigation.sanitize();
        if !self.application.starting_page.is_library_route() {
            self.application.starting_page = default_starting_page();
        }
        self.recent_search_results.truncate(20);
        if ![0, 1, 6, 12, 24].contains(&self.application.release_check_interval_hours) {
            self.application.release_check_interval_hours = default_release_check_interval_hours();
        }
        self.rich_presence.sanitize();
        self.playback.sanitize();
        self.freequency_sleep_timer.sanitize();
        self.freequency_recognition.sanitize();
        self.mix.sanitize();
        self.lyrics.sanitize();
        self.application.auto_dj_refill_threshold = self
            .application
            .auto_dj_refill_threshold
            .clamp(MIN_AUTO_DJ_REFILL_THRESHOLD, MAX_AUTO_DJ_REFILL_THRESHOLD);
        if let Some(share) = &mut self.application.server_recommendation_share {
            *share = (*share).min(100);
        }
        self.application.auto_dj_refill_count = self
            .application
            .auto_dj_refill_count
            .clamp(MIN_AUTO_DJ_REFILL_COUNT, MAX_AUTO_DJ_REFILL_COUNT);
        self.volume_step = self.volume_step.clamp(MIN_VOLUME_STEP, MAX_VOLUME_STEP);
        self.lastfm_api_key = self.lastfm_api_key.trim().to_string();
        self.application.fanart_api_key = self.application.fanart_api_key.trim().to_string();
        dedupe(&mut self.application.cover_providers);
        dedupe(&mut self.application.artist_image_providers);
        self.cast_network_interface = self
            .cast_network_interface
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_string);
        self.appearance.language = sanitize_language_preference(&self.appearance.language);
        self.release_notification_seen_version = self
            .release_notification_seen_version
            .as_deref()
            .map(str::trim)
            .filter(|version| !version.is_empty())
            .map(str::to_string);
        self.layout.sanitize();
        self.sidebar.sanitize();
        self.right_panel.sanitize();
        self.application.context_menu.sanitize();
        self.sanitize_tray_preferences(cfg!(target_os = "windows"));
        if let Some((width, height)) = sanitized_window_size(self.window_width, self.window_height)
        {
            self.window_width = Some(width);
            self.window_height = Some(height);
        } else {
            self.window_width = None;
            self.window_height = None;
        }
        sanitize_home_blocks(&mut self.application.home_blocks);
        sanitize_search_sections(&mut self.application.search_sections);
        self.application.home.sanitize();
        sanitize_downloads(&mut self.downloads);
    }

    // On Windows the access mode is independent of closing the application.
    // Retain explicit legacy access choices, but always close the process on X.
    fn sanitize_tray_preferences(&mut self, windows: bool) {
        if windows {
            let mode = self.window_behavior();
            self.set_window_behavior(mode);
            self.keep_running_after_close = false;
            self.start_minimized = false;
            return;
        }
        if self.keep_running_after_close {
            self.tray_enabled = true;
        }
        if !self.tray_enabled {
            self.start_minimized = false;
            self.freequency_minimize_to_tray = false;
            self.freequency_tray_only = false;
        } else if self.freequency_tray_only {
            self.freequency_minimize_to_tray = true;
        }
    }

    pub fn library_list(&self, key: LibraryListKey) -> LibraryListSettings {
        self.library_lists
            .iter()
            .find(|entry| entry.key == key)
            .map(|entry| entry.settings.clone())
            .unwrap_or_else(|| LibraryListSettings::for_key(key))
    }

    /// The size Home and every list share; none when a page has its own.
    pub fn page_size(&self) -> Option<super::layout::DisplaySize> {
        let size = self.application.home.size;
        LibraryListKey::all()
            .into_iter()
            .all(|key| self.library_list(key).display.size == size)
            .then_some(size)
    }

    pub fn download_rules(&self, source_id: &SourceId) -> DownloadRules {
        self.download_settings(source_id).rules
    }

    pub fn download_directory(&self, source_id: &SourceId) -> Option<PathBuf> {
        self.download_settings(source_id)
            .directory
            .and_then(|directory| directory.native().map(PathBuf::from))
    }

    pub fn download_settings(&self, source_id: &SourceId) -> SourceDownloadSettings {
        self.downloads
            .iter()
            .find(|entry| &entry.source_id == source_id)
            .cloned()
            .unwrap_or_else(|| SourceDownloadSettings::for_source(source_id.clone()))
    }

    pub fn set_download_rules(&mut self, source_id: SourceId, rules: DownloadRules) -> bool {
        self.update_download_settings(source_id, |settings| settings.rules = rules)
    }

    pub fn set_download_quality(
        &mut self,
        source_id: SourceId,
        quality: sources::AudioQuality,
    ) -> bool {
        self.update_download_settings(source_id, |settings| settings.quality = quality)
    }

    /// The quality streams are asked for: the one for mobile data while the network is
    /// metered, else the one set in playback settings.
    pub fn stream_quality(&self, metered: bool) -> library::AudioQuality {
        self.application
            .mobile_data_stream_quality
            .filter(|_| metered)
            .unwrap_or(self.playback.stream_quality)
    }

    /// The most the stream cache may take, in bytes; 0 while it is off.
    pub fn stream_cache_limit(&self) -> u64 {
        let playback = &self.playback;
        if !playback.stream_cache_enabled {
            return 0;
        }
        u64::from(playback.stream_cache_gigabytes) << 30
    }

    /// How many tracks after the playing one the stream cache fetches: the count for mobile
    /// data while the network is metered, three on any other, and none while the cache is
    /// off. Three covers a slow server or a short drop; a trip is what downloads are for.
    pub fn stream_cache_ahead(&self, metered: bool) -> usize {
        if self.stream_cache_limit() == 0 {
            0
        } else if metered {
            self.application.mobile_data_stream_cache_ahead as usize
        } else {
            3
        }
    }

    pub fn set_download_directory(
        &mut self,
        source_id: SourceId,
        directory: Option<PathBuf>,
    ) -> bool {
        self.set_download_location(
            source_id,
            directory.map(crate::downloads::DownloadDirectory::Native),
        )
    }

    pub fn set_download_location(
        &mut self,
        source_id: SourceId,
        directory: Option<crate::downloads::DownloadDirectory>,
    ) -> bool {
        self.update_download_settings(source_id, |settings| settings.directory = directory)
    }

    fn update_download_settings(
        &mut self,
        source_id: SourceId,
        update: impl FnOnce(&mut SourceDownloadSettings),
    ) -> bool {
        let previous = self.download_settings(&source_id);
        let mut next = previous.clone();
        update(&mut next);
        if previous == next {
            return false;
        }
        self.downloads.retain(|entry| entry.source_id != source_id);
        if !next.is_default() {
            self.downloads.push(next);
            self.downloads
                .sort_by(|left, right| left.source_id.cmp(&right.source_id));
        }
        true
    }
}

pub type SettingsHandle = Arc<super::SettingsOwner>;

pub fn default_search_sections() -> Vec<library::SearchSection> {
    use library::SearchSection;
    vec![
        SearchSection::Tracks,
        SearchSection::Albums,
        SearchSection::Artists,
        SearchSection::Genres,
        SearchSection::Playlists,
        SearchSection::SmartPlaylists,
    ]
}

/// Keeps the first of each section, and the default ones when none is left.
fn sanitize_search_sections(sections: &mut Vec<library::SearchSection>) {
    dedupe(sections);
    if sections.is_empty() {
        *sections = default_search_sections();
    }
}

pub fn default_home_blocks() -> Vec<HomeBlockKind> {
    HomeBlockKind::all().to_vec()
}

fn default_starting_page() -> SidebarRouteItem {
    SidebarRouteItem::Home
}

fn default_release_check_interval_hours() -> u32 {
    0
}

fn default_mobile_data_stream_cache_ahead() -> u32 {
    1
}

fn default_cover_providers() -> Vec<String> {
    (metadata_lookup::own_cover_providers().iter())
        .map(|provider| provider.id().to_owned())
        .collect()
}

fn default_artist_image_providers() -> Vec<String> {
    (metadata_lookup::own_artist_image_providers().iter())
        .map(|provider| provider.id().to_owned())
        .collect()
}

/// Keeps the first of each provider.
fn dedupe<T: PartialEq + Clone>(providers: &mut Vec<T>) {
    let mut seen = Vec::with_capacity(providers.len());
    providers.retain(|provider| {
        let first = !seen.contains(provider);
        seen.push(provider.clone());
        first
    });
}

/// Where the server share's slider is marked, in percent; it moves in fives.
pub const SERVER_RECOMMENDATION_SHARE_MARKS: [u8; 5] = [0, 25, 50, 75, 100];
pub const SERVER_RECOMMENDATION_SHARE_STEP: u8 = 5;
pub const MIN_VOLUME_STEP: u8 = 1;
pub const MAX_VOLUME_STEP: u8 = 20;
pub const DEFAULT_VOLUME_STEP: u8 = 5;

fn default_volume_step() -> u8 {
    DEFAULT_VOLUME_STEP
}

fn default_start_maximized() -> bool {
    cfg!(target_os = "windows")
}

fn default_true() -> bool {
    true
}

fn default_fullscreen_background_blur() -> f64 {
    0.08
}

fn default_fullscreen_pane_box_opacity() -> f64 {
    0.24
}

fn default_fullscreen_auto_hide_seconds() -> f64 {
    4.0
}

fn default_lyrics_panel_visible() -> bool {
    true
}

fn default_auto_dj_refill_threshold() -> u8 {
    DEFAULT_AUTO_DJ_REFILL_THRESHOLD
}

fn default_auto_dj_refill_count() -> u8 {
    DEFAULT_AUTO_DJ_REFILL_COUNT
}

fn sanitize_home_blocks(blocks: &mut Vec<HomeBlockKind>) {
    let mut seen = Vec::new();
    blocks.retain(|block| {
        if seen.contains(block) {
            false
        } else {
            seen.push(*block);
            true
        }
    });
    if blocks.is_empty() {
        *blocks = default_home_blocks();
    }
}

pub(super) fn migrate_library_lists(lists: &mut Vec<LibraryListSettingsEntry>) {
    if lists.is_empty() {
        *lists = default_library_list_settings();
    }
    for key in LibraryListKey::all() {
        if !lists.iter().any(|entry| entry.key == key) {
            lists.push(LibraryListSettingsEntry {
                key,
                settings: LibraryListSettings::for_key(key),
            });
        }
    }
    lists.retain(|entry| LibraryListKey::all().contains(&entry.key));
    lists.sort_by_key(|entry| {
        LibraryListKey::all()
            .iter()
            .position(|key| *key == entry.key)
            .unwrap_or(usize::MAX)
    });
    for entry in lists {
        entry.settings.sanitize(entry.key);
    }
}

fn sanitize_downloads(downloads: &mut Vec<SourceDownloadSettings>) {
    for entry in downloads.iter_mut() {
        if entry
            .directory
            .as_ref()
            .is_some_and(|directory| match directory {
                crate::downloads::DownloadDirectory::Native(path) => path.as_os_str().is_empty(),
                crate::downloads::DownloadDirectory::Document { uri } => uri.is_empty(),
            })
        {
            entry.directory = None;
        }
    }
    downloads.retain(|entry| !entry.is_default());
    downloads.sort_by(|left, right| left.source_id.cmp(&right.source_id));
    downloads.dedup_by(|left, right| left.source_id == right.source_id);
}

#[cfg(test)]
mod tests {
    use crate::settings::SidebarRouteItem;

    use super::{
        ApplicationPreferences, PlayerDisplayPreferences, RecentSearchKind, RecentSearchResult,
        Settings,
    };

    #[test]
    fn start_maximized_defaults_on_windows_and_keeps_explicit_choices() {
        let mut original = Settings::default();
        assert_eq!(original.freequency_start_maximized, cfg!(target_os = "windows"));
        original.freequency_start_maximized = false;
        original.tray_enabled = true;
        original.start_minimized = true;
        let stored = serde_json::to_value(&original).unwrap();
        let restored: Settings = serde_json::from_value(stored.clone()).unwrap();
        assert!(!restored.freequency_start_maximized);
        assert!(restored.start_minimized);
        let mut old = stored;
        old.as_object_mut().unwrap().remove("freequency_start_maximized");
        let migrated: Settings = serde_json::from_value(old).unwrap();
        assert_eq!(migrated.freequency_start_maximized, cfg!(target_os = "windows"));
        assert!(migrated.start_minimized);
    }

    #[test]
    fn freequency_minimize_to_tray_is_opt_in_and_independent_of_close_and_start() {
        let mut settings = Settings::default();
        assert!(!settings.freequency_minimize_to_tray);
        settings.tray_enabled = true;
        settings.freequency_minimize_to_tray = true;
        settings.keep_running_after_close = false;
        settings.start_minimized = false;
        settings.sanitize_tray_preferences(false);
        assert!(settings.freequency_minimize_to_tray);
        assert!(!settings.keep_running_after_close);
        assert!(!settings.start_minimized);
        let mut stored = serde_json::to_value(&settings).unwrap();
        let mut restored: Settings = serde_json::from_value(stored.clone()).unwrap();
        assert!(restored.freequency_minimize_to_tray);
        restored.tray_enabled = false;
        restored.sanitize_tray_preferences(false);
        assert!(!restored.freequency_minimize_to_tray);
        // Profiles written before this switch keep their old behaviour.
        stored.as_object_mut().unwrap().remove("freequency_minimize_to_tray");
        let old: Settings = serde_json::from_value(stored).unwrap();
        assert!(!old.freequency_minimize_to_tray);
        assert!(old.tray_enabled);
        // Keep-running and start-minimized do not opt into this new feature.
        let mut old = old;
        old.keep_running_after_close = true;
        old.start_minimized = true;
        old.sanitize_tray_preferences(false);
        assert!(!old.freequency_minimize_to_tray);
        assert!(old.tray_enabled && old.start_minimized && old.keep_running_after_close);
    }

    #[test]
    fn freequency_window_behavior_migrates_and_roundtrips() {
        use super::FreequencyWindowBehavior as Mode;
        let mut settings = Settings::default();
        assert_eq!(settings.window_behavior(), Mode::Standard);
        assert!(settings.set_window_behavior(Mode::MinimizeToTray));
        let mut legacy = serde_json::to_value(&settings).unwrap();
        legacy.as_object_mut().unwrap().remove("freequency_tray_only");
        let mut restored: Settings = serde_json::from_value(legacy).unwrap();
        assert_eq!(restored.window_behavior(), Mode::MinimizeToTray);
        assert!(restored.set_window_behavior(Mode::TrayOnly));
        assert!(restored.freequency_minimize_to_tray);
        assert!(!restored.set_window_behavior(Mode::TrayOnly));
        let mut restored: Settings =
            serde_json::from_value(serde_json::to_value(restored).unwrap()).unwrap();
        assert_eq!(restored.window_behavior(), Mode::TrayOnly);
        restored.freequency_minimize_to_tray = false;
        restored.sanitize_tray_preferences(false);
        assert!(restored.freequency_minimize_to_tray);
        restored.tray_enabled = false;
        restored.sanitize_tray_preferences(false);
        assert_eq!(restored.window_behavior(), Mode::Standard);
        assert!(!restored.freequency_tray_only && !restored.freequency_minimize_to_tray);
        assert!(!restored.start_minimized && !restored.keep_running_after_close);
    }

    #[test]
    fn freequency_window_behavior_windows_modes_preserve_access_not_background_lifecycle() {
        use super::FreequencyWindowBehavior as Mode;
        let mut settings = Settings::default();
        assert_eq!(settings.window_behavior(), Mode::Standard);
        for mode in [Mode::TrayOnly, Mode::MinimizeToTray, Mode::Standard] {
            settings.set_window_behavior(mode);
            settings.keep_running_after_close = true;
            settings.start_minimized = true;
            settings.freequency_start_maximized = false;
            settings.sanitize_tray_preferences(true);
            assert_eq!(settings.window_behavior(), mode);
            assert_eq!(settings.tray_enabled, mode != Mode::Standard);
            assert!(!settings.keep_running_after_close && !settings.start_minimized);
            assert!(!settings.freequency_start_maximized);
            let raw = serde_json::to_value(&settings).unwrap();
            let mut restored: Settings = serde_json::from_value(raw.clone()).unwrap();
            restored.sanitize_tray_preferences(true);
            assert_eq!(serde_json::to_value(restored).unwrap(), raw);
        }
    }

    #[test]
    fn performance_profile_limits_and_migrates_without_rewriting_preferences() {
        use super::FreequencyPerformanceProfile as Profile;
        assert_eq!(Profile::Economical.visualizer_fps(120), 20);
        assert_eq!(Profile::Balanced.visualizer_fps(120), 30);
        assert_eq!(Profile::Complete.visualizer_fps(120), 120);
        for profile in Profile::ALL {
            assert_eq!(profile.visualizer_fps(10), 10);
            assert_eq!(profile.visualizer_fps(0), 1);
        }
        assert_eq!(Profile::Complete.visualizer_fps(u32::MAX), 180);

        let mut original = Settings::default();
        original.visualizer.fps_limit = 120;
        original.application.reduce_motion = true;
        let mut old = serde_json::to_value(&original).unwrap();
        old.as_object_mut().unwrap().remove("freequency_performance_profile");
        let mut restored: Settings = serde_json::from_value(old).unwrap();
        assert_eq!(restored.application.freequency_performance_profile, Profile::Balanced);
        for profile in Profile::ALL {
            restored.application.freequency_performance_profile = profile;
            assert!(restored.application.decorative_motion_reduced());
            assert_eq!(restored.visualizer.fps_limit, 120);
        }
        restored.application.reduce_motion = false;
        restored.application.freequency_performance_profile = Profile::Economical;
        assert!(restored.application.decorative_motion_reduced());
        let mut again: Settings = serde_json::from_value(serde_json::to_value(&restored).unwrap()).unwrap();
        assert_eq!(again.application.freequency_performance_profile, Profile::Economical);
        assert_eq!(again.visualizer.fps_limit, 120);
        again.application.freequency_performance_profile = Profile::Complete;
        assert!(!again.application.decorative_motion_reduced());
    }

    #[test]
    fn freequency_artist_header_defaults_and_preserves_explicit_choice() {
        use super::FreequencyArtistHeader;

        let mut old = serde_json::to_value(Settings::default()).unwrap();
        old.as_object_mut().unwrap().remove("freequency_artist_header");
        let mut settings: Settings = serde_json::from_value(old).unwrap();
        assert_eq!(
            settings.appearance.freequency_artist_header,
            FreequencyArtistHeader::AdaptiveMetallic
        );
        settings.appearance.freequency_artist_motion = false;
        for style in FreequencyArtistHeader::ALL {
            settings.appearance.freequency_artist_header = style;
            let restored: Settings =
                serde_json::from_value(serde_json::to_value(&settings).unwrap()).unwrap();
            assert_eq!(restored.appearance.freequency_artist_header, style);
            assert!(!restored.appearance.freequency_artist_motion);
        }
    }

    #[test]
    fn radio_favorites_migrate_and_survive_settings_reload() {
        let mut old = serde_json::to_value(Settings::default()).unwrap();
        old.as_object_mut().unwrap().remove("freequency_radio_favorites");
        let mut restored: Settings = serde_json::from_value(old).unwrap();
        assert!(restored.freequency_radio_favorites.is_empty());
        restored.freequency_radio_favorites.insert("listed:fip".into());
        let again: Settings = serde_json::from_value(serde_json::to_value(&restored).unwrap()).unwrap();
        assert_eq!(again.freequency_radio_favorites, restored.freequency_radio_favorites);
    }

    #[test]
    fn recent_search_results_keep_exact_items_in_recency_order_and_round_trip() {
        let mut settings = Settings::default();
        let artist = RecentSearchResult {
            kind: RecentSearchKind::Artist,
            media_uri: "provider://one/artist/1".into(),
            title: "Björk".into(),
            subtitle: String::new(),
            artwork_binding: None,
        };
        let album = RecentSearchResult {
            kind: RecentSearchKind::Album,
            media_uri: "provider://one/album/1".into(),
            ..artist.clone()
        };
        let other_source = RecentSearchResult {
            media_uri: "provider://two/artist/1".into(),
            ..artist.clone()
        };
        assert!(settings.remember_search_result(artist.clone()));
        assert!(!settings.remember_search_result(artist.clone()));
        settings.remember_search_result(album.clone());
        settings.remember_search_result(other_source.clone());
        settings.remember_search_result(artist.clone());
        assert_eq!(
            settings.recent_search_results,
            [artist.clone(), other_source, album]
        );
        for index in 0..25 {
            settings.remember_search_result(RecentSearchResult {
                kind: RecentSearchKind::Track,
                media_uri: format!("provider://one/track/{index}"),
                ..artist.clone()
            });
        }
        assert_eq!(settings.recent_search_results.len(), 20);
        assert_eq!(
            settings.recent_search_results.first().unwrap().media_uri,
            "provider://one/track/24"
        );
        assert_eq!(
            settings.recent_search_results.last().unwrap().media_uri,
            "provider://one/track/5"
        );
        let restored: Settings =
            serde_json::from_slice(&serde_json::to_vec(&settings).unwrap()).unwrap();
        assert_eq!(
            restored.recent_search_results,
            settings.recent_search_results
        );
        let mut saved = serde_json::to_value(settings).unwrap();
        saved
            .as_object_mut()
            .unwrap()
            .remove("recent_search_results");
        saved
            .as_object_mut()
            .unwrap()
            .insert("recent_searches".into(), serde_json::json!(["old query"]));
        assert!(
            serde_json::from_value::<Settings>(saved)
                .unwrap()
                .recent_search_results
                .is_empty()
        );
    }

    #[test]
    fn fullscreen_display_defaults_and_choices_survive_settings_reload() {
        let mut old = serde_json::to_value(Settings::default()).unwrap();
        for key in [
            "fullscreen_lyrics_visible",
            "fullscreen_visualizer_visible",
            "fullscreen_dynamic_background",
            "fullscreen_background_image",
        ] {
            old.as_object_mut().unwrap().remove(key);
        }
        let restored: Settings = serde_json::from_value(old).unwrap();
        assert!(restored.player_display.fullscreen_lyrics_visible);
        assert!(!restored.player_display.fullscreen_visualizer_visible);
        assert!(restored.player_display.fullscreen_dynamic_background);
        for choice in 0..16 {
            let settings = Settings {
                player_display: PlayerDisplayPreferences {
                    fullscreen_lyrics_visible: choice & 1 != 0,
                    fullscreen_visualizer_visible: choice & 2 != 0,
                    fullscreen_dynamic_background: choice & 4 != 0,
                    fullscreen_background_image: choice & 8 != 0,
                    ..Default::default()
                },
                ..Settings::default()
            };
            let restored: Settings =
                serde_json::from_slice(&serde_json::to_vec(&settings).unwrap()).unwrap();
            assert_eq!(
                (
                    restored.player_display.fullscreen_lyrics_visible,
                    restored.player_display.fullscreen_visualizer_visible,
                    restored.player_display.fullscreen_dynamic_background,
                    restored.player_display.fullscreen_background_image
                ),
                (
                    settings.player_display.fullscreen_lyrics_visible,
                    settings.player_display.fullscreen_visualizer_visible,
                    settings.player_display.fullscreen_dynamic_background,
                    settings.player_display.fullscreen_background_image
                )
            );
        }
    }

    #[test]
    fn general_preferences_default_for_existing_settings_and_round_trip_choices() {
        let mut saved = serde_json::to_value(Settings::default()).unwrap();
        saved
            .as_object_mut()
            .unwrap()
            .remove("release_check_interval_hours");
        saved.as_object_mut().unwrap().remove("starting_page");
        let previous: Settings = serde_json::from_value(saved).unwrap();
        assert_eq!(previous.application.release_check_interval_hours, 0);
        assert_eq!(previous.application.starting_page, SidebarRouteItem::Home);

        for page in SidebarRouteItem::library_routes() {
            let mut settings = Settings::default();
            settings.application.starting_page = page;
            settings.sanitize();
            let saved = serde_json::to_vec(&settings).unwrap();
            let restored: Settings = serde_json::from_slice(&saved).unwrap();
            assert_eq!(restored.application.starting_page, page);
        }

        for hours in [0, 1, 6, 12, 24] {
            let mut settings = Settings {
                application: ApplicationPreferences {
                    release_check_interval_hours: hours,
                    ..Default::default()
                },
                ..Settings::default()
            };
            settings.sanitize();
            let saved = serde_json::to_vec(&settings).unwrap();
            let restored: Settings = serde_json::from_slice(&saved).unwrap();
            assert_eq!(restored.application.release_check_interval_hours, hours);
        }
    }
}

#[cfg(test)]
mod freequency_discography_tests {
    use super::*;

    #[test]
    fn category_preferences_round_trip_and_reset_without_album_tags() {
        let source = library::SourceId::new("source");
        let uri = library::source_entity_uri(&source, "album", "album-a");
        let mut settings = Settings::default();
        assert!(settings.freequency_album_categories.is_empty());
        assert!(settings.set_discography_category(&uri, Some(library::DiscographyCategory::Live)));
        assert!(!settings.set_discography_category(&uri, Some(library::DiscographyCategory::Live)));
        let mut encoded = serde_json::to_value(&settings).unwrap();
        let mut restored: Settings = serde_json::from_value(encoded.clone()).unwrap();
        assert_eq!(restored.freequency_album_categories.get(&uri), Some(&library::DiscographyCategory::Live));
        assert!(restored.set_discography_category(&uri, None));
        assert!(restored.freequency_album_categories.is_empty());
        encoded.as_object_mut().unwrap().remove("freequency_album_categories");
        let old: Settings = serde_json::from_value(encoded).unwrap();
        assert!(old.freequency_album_categories.is_empty());
    }
}

#[cfg(test)]
mod freequency_radio_settings_tests {
    use super::*;

    #[test]
    fn radio_logo_opt_in_respects_private_and_offline_and_migrates() {
        let mut settings = Settings::default();
        settings.application.external_metadata_enabled = false;
        assert!(!settings.artwork_policy().allow_station_logos_network);
        settings.application.radio.independent_logos = true;
        assert!(settings.artwork_policy().allow_station_logos_network);
        assert!(!settings.artwork_policy().allow_network);
        settings.application.private_mode = true;
        assert!(!settings.artwork_policy().allow_station_logos_network);
        settings.application.private_mode = false;
        settings.application.offline = true;
        assert!(!settings.artwork_policy().allow_station_logos_network);
        assert!(settings.artwork_policy().allow_station_logos_cached);
        let legacy: RadioSettings = serde_json::from_value(serde_json::json!({
            "show_suggested":true, "show_heard":true, "compact_cards":false
        })).unwrap();
        assert!(!legacy.independent_logos);
    }
}

#[cfg(test)]
mod freequency_sleep_timer_tests {
    use super::*;

    #[test]
    fn freequency_sleep_timer_preferences_round_trip_and_bound_presets() {
        let mut saved: FreequencySleepTimerPreferences = serde_json::from_str("{}").unwrap();
        assert_eq!(saved, FreequencySleepTimerPreferences::default());
        saved.minutes = 0;
        saved.tracks = 999;
        saved.custom_minutes = vec![0, 5, 7, 7, 241, 11, 12, 13, 14, 16, 17, 18, 19];
        saved.custom_tracks = vec![4, 4, 1, 101];
        saved.sanitize();
        assert_eq!(saved.minutes, 1);
        assert_eq!(saved.tracks, 100);
        assert_eq!(saved.custom_minutes.len(), 8);
        assert_eq!(saved.custom_tracks, vec![4]);
        saved.toggle_preset(true, 4);
        saved.toggle_preset(true, 6);
        saved.toggle_preset(true, 1);
        assert_eq!(saved.custom_tracks, vec![6]);
        let restored: FreequencySleepTimerPreferences =
            serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
        assert_eq!(restored, saved);
    }
}

#[cfg(test)]
mod freequency_artist_media_tests {
    use super::*;

    #[test]
    fn freequency_artist_media_context_order_and_scope_isolation() {
        let mut settings = Settings::default();
        let track = ArtistMediaOverride::Still("track.webp".into());
        let album = ArtistMediaOverride::Motion("album.webp".into());
        let a = &mut settings.appearance;
        assert!(a.set_artist_context_media(ArtistMediaScope::Track, "uri", Some(track.clone())));
        assert!(a.set_artist_context_media(ArtistMediaScope::Album, "uri", Some(album.clone())));
        assert_eq!(a.artist_lyrics_context("uri", Some("uri")), vec![track.clone(), album.clone()]);
        assert_eq!(a.artist_lyrics_context("other", Some("uri")), vec![album.clone()]);
        assert!(a.set_artist_context_media(ArtistMediaScope::Track, "uri", None));
        assert_eq!(a.artist_lyrics_context("uri", Some("uri")), vec![album.clone()]);
        assert!(a.set_artist_gallery_cycle("artist:example", true));
        assert!(!a.set_artist_gallery_cycle("artist:example", true));
        let restored: Settings = serde_json::from_value(serde_json::to_value(&settings).unwrap()).unwrap();
        assert_eq!(restored.appearance.artist_lyrics_context("uri", Some("uri")), vec![album]);
        assert!(restored.appearance.artist_lyrics_context("other", None).is_empty());
        assert!(restored.appearance.freequency_artist_gallery_cycle.contains("artist:example"));
    }

    #[test]
    fn freequency_artist_media_framing_is_independent_and_bounded() {
        let identity = "artist:example";
        let mut settings = Settings::default();
        let framing = ArtistMediaFraming { fit: ArtistMediaFit::Contain, zoom: 900,
            horizontal: -300, vertical: 300, opacity: 200, blur: 900 };
        assert!(settings.appearance.set_artist_framing(identity, ArtistMediaArea::Lyrics, framing));
        let bounded = settings.appearance.artist_framing(identity, ArtistMediaArea::Lyrics);
        assert_eq!((bounded.zoom, bounded.horizontal, bounded.vertical, bounded.opacity, bounded.blur),
            (250, -100, 100, 100, 12));
        assert_eq!(settings.appearance.artist_framing(identity, ArtistMediaArea::ArtistPage), ArtistMediaFraming::default());
        assert_eq!(settings.appearance.artist_framing("artist:other", ArtistMediaArea::Lyrics), ArtistMediaFraming::default());
        let mut restored: Settings = serde_json::from_value(serde_json::to_value(&settings).unwrap()).unwrap();
        assert_eq!(restored.appearance.artist_framing(identity, ArtistMediaArea::Lyrics), bounded);
        assert_eq!(ArtistMediaFraming { opacity: 0, zoom: 0, ..Default::default() }.normalized().opacity, 10);
        let mut legacy = serde_json::to_value(&restored).unwrap();
        legacy.as_object_mut().unwrap().remove("freequency_artist_framing");
        let legacy: Settings = serde_json::from_value(legacy).unwrap();
        assert_eq!(legacy.appearance.artist_framing(identity, ArtistMediaArea::Lyrics), ArtistMediaFraming::default());
        assert!(restored.appearance.set_artist_framing(identity, ArtistMediaArea::Lyrics, ArtistMediaFraming::default()));
        assert!(restored.appearance.freequency_artist_framing.is_empty());
    }

    #[test]
    fn freequency_artist_media_drop_adds_reference_without_replacing_associations() {
        let mut settings = Settings::default();
        let identity = "artist:example";
        let original = ArtistMediaOverride::Still("original.png".into());
        let imported = ArtistMediaOverride::Motion("imported.webp".into());
        let appearance = &mut settings.appearance;
        appearance.freequency_artist_images.insert(identity.into(), "original.png".into());
        appearance.freequency_artist_media_areas.entry(identity.into()).or_default()
            .insert(ArtistMediaArea::Lyrics, original.clone());
        assert!(appearance.set_artist_gallery_favorite(identity, &original, true));
        assert!(appearance.add_artist_gallery_media(identity, imported.clone()));
        assert!(!appearance.add_artist_gallery_media(identity, imported.clone()));
        assert!(!appearance.add_artist_gallery_media(identity, original.clone()));
        assert!(!appearance.add_artist_gallery_media(identity, ArtistMediaOverride::Automatic));
        assert_eq!(appearance.freequency_artist_images[identity], "original.png");
        assert_eq!(appearance.freequency_artist_media_areas[identity][&ArtistMediaArea::Lyrics], original);
        assert!(appearance.artist_gallery("album-artist:example").is_empty());
        let restored: Settings = serde_json::from_value(serde_json::to_value(&settings).unwrap()).unwrap();
        let gallery = restored.appearance.artist_gallery(identity);
        assert_eq!(gallery.len(), 2);
        assert!(gallery[0].favorite);
        assert_eq!(gallery[1].media, imported);
    }

    #[test]
    fn freequency_artist_media_gallery_retains_replaced_assets_and_favorites() {
        let mut settings = Settings::default();
        let identity = "artist:example";
        let old = ArtistMediaOverride::Still("old.webp".into());
        let motion = ArtistMediaOverride::Motion("loop.webp".into());
        let appearance = &mut settings.appearance;
        appearance.freequency_artist_images.insert(identity.into(), "old.webp".into());
        appearance.freequency_artist_media_areas.entry(identity.into()).or_default()
            .insert(ArtistMediaArea::Lyrics, old.clone());
        assert_eq!(appearance.artist_gallery(identity).len(), 1);
        assert!(appearance.set_artist_gallery_favorite(identity, &old, true));
        appearance.remember_artist_gallery(identity);
        appearance.freequency_artist_images.insert(identity.into(), "new.webp".into());
        appearance.freequency_artist_media_areas.get_mut(identity).unwrap()
            .insert(ArtistMediaArea::Lyrics, motion.clone());
        appearance.remember_artist_gallery(identity);
        appearance.freequency_artist_media_areas.remove(identity);
        let entries = appearance.artist_gallery(identity);
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].media, old);
        assert!(entries[0].favorite);
        assert!(entries.iter().any(|entry| entry.media == motion));
        assert!(appearance.artist_gallery("album-artist:example").is_empty());
        let restored: Settings = serde_json::from_value(serde_json::to_value(&settings).unwrap()).unwrap();
        assert_eq!(restored.appearance.artist_gallery(identity), entries);
    }

    #[test]
    fn freequency_artist_media_legacy_and_explicit_areas_round_trip() {
        let mut legacy = serde_json::to_value(Settings::default()).unwrap();
        legacy.as_object_mut().unwrap().remove("freequency_artist_media_areas");
        let mut restored: Settings = serde_json::from_value(legacy).unwrap();
        assert!(restored.appearance.freequency_artist_media_areas.is_empty());
        let identity = "artist:example".to_owned();
        restored.appearance.freequency_artist_images.insert(identity.clone(), "main.webp".into());
        restored.appearance.freequency_artist_media_areas.entry(identity.clone()).or_default()
            .insert(ArtistMediaArea::Lyrics, ArtistMediaOverride::Still("other.webp".into()));
        let again: Settings = serde_json::from_value(serde_json::to_value(&restored).unwrap()).unwrap();
        assert_eq!(again.appearance.freequency_artist_images, restored.appearance.freequency_artist_images);
        assert_eq!(again.appearance.freequency_artist_media_areas, restored.appearance.freequency_artist_media_areas);
    }
}


#[cfg(test)]
mod freequency_recognition_history_tests {
    use super::*;

    fn discovery(title: &str) -> FreequencyDiscovery {
        FreequencyDiscovery { title: title.into(), artist: "Artist".into(), album: "Album".into() }
    }

    #[test]
    fn freequency_recognition_history_is_bounded_deduplicated_and_newest_first() {
        let mut prefs = FreequencyRecognitionPreferences::default();
        assert!(prefs.remember((0..60).map(|n| discovery(&n.to_string())).collect()));
        assert_eq!(prefs.history.len(), FREEQUENCY_DISCOVERY_LIMIT);
        assert_eq!(prefs.history[0], discovery("0"));
        assert!(prefs.remember(vec![discovery(" 49 "), discovery("new"), discovery("")]));
        assert_eq!(&prefs.history[..2], &[discovery("49"), discovery("new")]);
        assert_eq!(prefs.history.iter().filter(|entry| entry.title == "49").count(), 1);
        assert!(!prefs.remember(vec![discovery("49"), discovery("new")]));
    }

    #[test]
    fn freequency_recognition_history_normalizes_without_merging_distinct_editions() {
        let mut prefs = FreequencyRecognitionPreferences::default();
        let original = discovery("Été Live");
        let variant = FreequencyDiscovery { title: "  ÉTÉ\tLIVE ".into(), artist: "ARTIST".into(),
            album: "album".into() };
        let other = discovery("Ete Live");
        let missing_album = FreequencyDiscovery { album: String::new(), ..original.clone() };
        assert!(prefs.remember(vec![original.clone(), variant, other.clone(), missing_album.clone()]));
        assert_eq!(prefs.history.len(), 3);
        assert!(prefs.contains_discovery(&original));
        assert!(original.matches_search("artist été"));
        assert!(!other.matches_search("été"));
        assert!(prefs.remove_discovery(&original));
        assert_eq!(prefs.history, vec![other, missing_album]);
        assert!(!prefs.remove_discovery(&original));
    }

    #[test]
    fn freequency_recognition_history_migrates_defaults_and_sanitizes() {
        let mut prefs: FreequencyRecognitionPreferences = serde_json::from_str("{}").unwrap();
        assert_eq!(prefs.auto_close_seconds, 15);
        prefs.auto_close_seconds = u32::MAX;
        prefs.history = vec![discovery(" "), discovery(" a "), discovery("a"), discovery(&"é".repeat(600))];
        prefs.sanitize();
        assert_eq!(prefs.auto_close_seconds, 15);
        assert_eq!(prefs.history.len(), 2);
        assert_eq!(prefs.history[1].title.chars().count(), 512);
        prefs.auto_close_seconds = 0;
        prefs.sanitize();
        let value = serde_json::to_value(&prefs).unwrap();
        assert_eq!(serde_json::from_value::<FreequencyRecognitionPreferences>(value).unwrap(), prefs);
        assert_eq!(prefs.auto_close_seconds, 0);
    }
}

#[cfg(test)]
mod freequency_folder_navigation_tests {
    use super::*;

    fn path(id: &str) -> Vec<crate::route::FolderPathItem> {
        vec![crate::route::FolderPathItem { id: id.into(), name: id.into() }]
    }

    #[test]
    fn freequency_folder_navigation_is_scoped_and_root_is_explicit() {
        let a = SourceId::new("a");
        let b = SourceId::new("b");
        let mut memory = FolderNavigationMemory::default();
        assert!(memory.remember(&a, None, &path("one")));
        assert!(!memory.remember(&a, None, &path("one")));
        assert!(memory.remember(&a, Some("disc"), &path("two")));
        assert!(memory.remember(&b, None, &path("three")));
        assert_eq!(memory.path(&a, None), Some(path("one").as_slice()));
        assert_eq!(memory.path(&a, Some("disc")), Some(path("two").as_slice()));
        assert_eq!(memory.path(&b, None), Some(path("three").as_slice()));
        assert!(memory.path(&b, Some("disc")).is_none());
        assert!(memory.remember(&a, None, &[]));
        assert!(memory.path(&a, None).is_none());
        assert_eq!(memory.path(&a, Some("disc")), Some(path("two").as_slice()));
        assert!(!memory.remember(&a, Some("disc"), &path("")));
        assert_eq!(memory.path(&a, Some("disc")), Some(path("two").as_slice()));
    }

    #[test]
    fn freequency_folder_navigation_migrates_round_trips_and_bounds_state() {
        let mut saved = serde_json::to_value(Settings::default()).unwrap();
        saved.as_object_mut().unwrap().remove("folder_navigation");
        let mut settings: Settings = serde_json::from_value(saved).unwrap();
        assert_eq!(settings.folder_navigation, FolderNavigationMemory::default());
        settings.folder_navigation.tree = true;
        for i in 0..40 {
            assert!(settings.folder_navigation.remember(&SourceId::new(&i.to_string()), None, &path("music")));
        }
        assert_eq!(settings.folder_navigation.paths.len(), 32);
        assert!(settings.folder_navigation.path(&SourceId::new("0"), None).is_none());
        let recent = settings.folder_navigation.paths[0].clone();
        settings.folder_navigation.paths.push(recent);
        settings.folder_navigation.sanitize();
        let restored: Settings = serde_json::from_value(serde_json::to_value(&settings).unwrap()).unwrap();
        assert_eq!(restored.folder_navigation, settings.folder_navigation);
        assert_eq!(restored.folder_navigation.paths.len(), 32);
    }
}


#[cfg(test)]
mod freequency_artist_lyrics_mode_tests {
    use super::*;

    #[test]
    fn freequency_artist_media_exclusive_lyrics_mode_migrates_legacy_pairs() {
        use ArtistLyricsMode::*;
        for (above, behind, expected) in [
            (false, false, Hidden),
            (true, false, Above),
            (false, true, Behind),
            (true, true, Above),
        ] {
            let mut settings = Settings::default();
            let appearance = &mut settings.appearance;
            appearance.freequency_artist_above = above;
            appearance.freequency_artist_background = behind;
            assert_eq!(appearance.artist_lyrics_mode(), expected);
            for mode in ArtistLyricsMode::ALL {
                appearance.set_artist_lyrics_mode(mode);
                assert_eq!(appearance.artist_lyrics_mode(), mode);
                assert!(!(appearance.freequency_artist_above && appearance.freequency_artist_background));
                assert!(!appearance.set_artist_lyrics_mode(mode));
            }
            let persisted: Settings = serde_json::from_value(
                serde_json::to_value(&settings).unwrap()).unwrap();
            assert_eq!(persisted.appearance.artist_lyrics_mode(), Behind);
        }
    }
}
