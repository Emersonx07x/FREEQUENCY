use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
    sync::Arc,
};

use ::library::{AlbumRow, AlbumView, ArtistView, PlaylistListRow, RadioSeed, Row};
use adw::prelude::*;
use gtk::subclass::prelude::ObjectSubclassIsExt;
use gtk::{CompositeTemplate, TemplateChild, glib, subclass::prelude::*};
use localization::{msgid, tr};
use rufin_core::artwork::ArtworkBinding;
use rufin_core::playback::{QueuePlacement, RadioPlayRequest};
use tracing::warn;

use crate::favorites::{favorite_button_is_active, set_favorite_button_active};
use crate::library::CatalogUi;
use crate::library::route_layout::{
    DETAIL_SHOWCASE_NARROW_WIDTH as NARROW_WIDTH, PRIMARY_ROUTE_MARGIN_END,
    PRIMARY_ROUTE_MARGIN_START, ROUTE_TOP_MARGIN, detail_showcase_cover_size,
};
use crate::menus::media_menus::{CollectionPlay, row_favorite};
use crate::widgets::artwork::{ArtworkTile, CoverGroupProjection};
use crate::widgets::interactions::{ContextMenuOpen, ContextMenuSurface, install_context_menu_openers};
use crate::widgets::layout::{AllocationOwner, width_allocation_owner};
use crate::widgets::localization::bind_label_text_with;
use crate::widgets::media_drag::MediaDragSource;
use crate::widgets::view_model::Rows;
use rufin_core::route::Route;
use rufin_core::settings::app::FreequencyArtistHeader;
use rufin_core::view::PlayTarget;

/// From this width titles take their largest size.
const LARGE_WIDTH: i32 = 840;
const STEP_BUTTON_SIZE: i32 = 34;

fn album_play_action(current: bool, paused: bool) -> (&'static str, &'static str) {
    if current && !paused {
        ("rufin-media-playback-pause-symbolic", "Pause")
    } else if current {
        (crate::widgets::controls::PLAY_ICON, "Resume")
    } else {
        (crate::widgets::controls::PLAY_ICON, "Play")
    }
}


/// Artist-only treatment of the existing band. High contrast uses an opaque
/// neutral backing; economical/reduced-motion mode omits the decorative photo.
fn artist_band_look(
    style: FreequencyArtistHeader,
    reduced: bool,
    high_contrast: bool,
    artwork: [[u8; 3]; 3],
) -> ([[u8; 3]; 3], bool) {
    if high_contrast {
        return ([[16; 3]; 3], false);
    }
    match style {
        FreequencyArtistHeader::Classic => ([[38; 3], [27; 3], [18; 3]], false),
        FreequencyArtistHeader::Cinematic if !reduced => (artwork, true),
        FreequencyArtistHeader::Cinematic | FreequencyArtistHeader::AdaptiveMetallic => {
            // Mix the browsed artist's already darkened colours with a restrained
            // graphite gradient; a brighter middle stop gives the metal finish.
            let graphite = [[42u8, 43, 46], [53, 54, 57], [18, 19, 21]];
            let stops = std::array::from_fn(|index| {
                std::array::from_fn(|channel| {
                    let art = u16::from(artwork[index][channel]);
                    let base = u16::from(graphite[index][channel]);
                    ((art * 3 + base * 2) / 5) as u8
                })
            });
            (stops, false)
        }
    }
}

mod showcase_imp {
    use super::*;

    #[derive(CompositeTemplate, Default)]
    #[template(resource = "/app/rufin/rufin/ui/routes/detail_showcase.ui")]
    pub struct DetailShowcaseView {
        #[template_child]
        pub layers: TemplateChild<gtk::Overlay>,
        #[template_child]
        pub band: TemplateChild<gtk::DrawingArea>,
        #[template_child]
        pub body: TemplateChild<gtk::Box>,
        #[template_child]
        pub cover_host: TemplateChild<gtk::Box>,
        #[template_child]
        pub heading: TemplateChild<gtk::Box>,
        #[template_child]
        pub names: TemplateChild<gtk::Box>,
        #[template_child]
        pub title_stack: TemplateChild<gtk::Stack>,
        #[template_child]
        pub title_fade: TemplateChild<crate::widgets::edge_fade::TextFade>,
        #[template_child]
        pub title_entry: TemplateChild<gtk::Entry>,
        #[template_child]
        pub title_slide: TemplateChild<gtk::ScrolledWindow>,
        #[template_child]
        pub title_viewport: TemplateChild<gtk::Viewport>,
        #[template_child]
        pub title: TemplateChild<gtk::Label>,
        #[template_child]
        pub detail_fade: TemplateChild<crate::widgets::edge_fade::TextFade>,
        #[template_child]
        pub detail_slide: TemplateChild<gtk::ScrolledWindow>,
        #[template_child]
        pub detail_viewport: TemplateChild<gtk::Viewport>,
        #[template_child]
        pub detail: TemplateChild<gtk::Label>,
        #[template_child]
        pub release_category: TemplateChild<gtk::Label>,
        #[template_child]
        pub facts_row: TemplateChild<gtk::Box>,
        #[template_child]
        pub row_stack: TemplateChild<gtk::Stack>,
        #[template_child]
        pub meta: TemplateChild<AllocationOwner>,
        #[template_child]
        pub meta_line: TemplateChild<adw::WrapBox>,
        #[template_child]
        pub genre_more: TemplateChild<gtk::Button>,
        #[template_child]
        pub facts_fade: TemplateChild<crate::widgets::edge_fade::TextFade>,
        #[template_child]
        pub facts_slide: TemplateChild<gtk::ScrolledWindow>,
        #[template_child]
        pub facts_viewport: TemplateChild<gtk::Viewport>,
        #[template_child]
        pub summary: TemplateChild<gtk::Box>,
        #[template_child]
        pub summary_item_0: TemplateChild<gtk::Box>,
        #[template_child]
        pub summary_icon_0: TemplateChild<gtk::Image>,
        #[template_child]
        pub summary_label_0: TemplateChild<gtk::Label>,
        #[template_child]
        pub summary_item_1: TemplateChild<gtk::Box>,
        #[template_child]
        pub summary_icon_1: TemplateChild<gtk::Image>,
        #[template_child]
        pub summary_label_1: TemplateChild<gtk::Label>,
        #[template_child]
        pub summary_item_2: TemplateChild<gtk::Box>,
        #[template_child]
        pub summary_icon_2: TemplateChild<gtk::Image>,
        #[template_child]
        pub summary_label_2: TemplateChild<gtk::Label>,
        #[template_child]
        pub edit_row: TemplateChild<gtk::Box>,
        #[template_child]
        pub external_links: TemplateChild<gtk::Box>,
        #[template_child]
        pub actions_revealer: TemplateChild<gtk::Revealer>,
        #[template_child]
        pub actions: TemplateChild<gtk::Box>,
        #[template_child]
        pub play: TemplateChild<gtk::Button>,
        #[template_child]
        pub play_icon: TemplateChild<gtk::Image>,
        #[template_child]
        pub play_text: TemplateChild<gtk::Label>,
        #[template_child]
        pub radio: TemplateChild<gtk::Button>,
        #[template_child]
        pub radio_text: TemplateChild<gtk::Label>,
        #[template_child]
        pub favorite: TemplateChild<gtk::Button>,
        #[template_child]
        pub edit: TemplateChild<gtk::Button>,
        #[template_child]
        pub create_playlist: TemplateChild<gtk::Button>,
        #[template_child]
        pub download: TemplateChild<gtk::Button>,
        #[template_child]
        pub more: TemplateChild<gtk::Button>,
        #[template_child]
        pub step_previous: TemplateChild<gtk::Button>,
        #[template_child]
        pub step_next: TemplateChild<gtk::Button>,
        /// What the header shows, which its buttons act on.
        pub subject: RefCell<Option<ShowcaseSubject>>,
        pub(crate) shell: RefCell<Weak<CatalogUi>>,
        pub offers_download: Cell<bool>,
        pub album_transport: Cell<bool>,
        /// The cover's Artwork button, under the pointer while the row's picture can change.
        pub artwork_button: RefCell<Option<gtk::Button>>,
        pub artwork_writable: Cell<bool>,
        /// Play's and Radio's widths with their labels, to tell whether the labels fit again.
        pub labelled_play: Cell<i32>,
        pub labelled_radio: Cell<i32>,
        /// The band's gradient stops, from the cover once it shows.
        pub band_stops: Cell<[[u8; 3]; 3]>,
        /// Small, static backing image only for the artist's detail header.
        pub artist_ambience: RefCell<Option<gtk::cairo::ImageSurface>>,
        /// Only an artist's full page opts into the header style.
        pub(super) artist_header: Cell<Option<(FreequencyArtistHeader, bool)>>,
        pub(super) contrast_handler: RefCell<Option<glib::SignalHandlerId>>,
        /// The shape and width last laid out, to fit the text again when it changes.
        pub fitted: Cell<Option<(ShowcaseShape, i32)>>,
        /// Whether the line starts with facts: a summary's, or an artist's counts.
        pub has_facts: Cell<bool>,
        /// The facts and the genres as one line.
        pub(crate) meta_fit: std::cell::OnceCell<Rc<MetaLine>>,
        /// The header as a strip, on a page that scrolls the header away.
        pub(crate) strip: RefCell<Option<DetailStrip>>,
        /// Whether the facts take a row of their own, above the genres'.
        pub facts_own_row: Cell<bool>,
        /// The cover's overlay, which shows the picture editor while the page edits.
        pub cover_overlay: RefCell<Option<gtk::Overlay>>,
        /// The picture editor over the cover while the page edits; None while it does not.
        pub edit_artwork: RefCell<Option<gtk::Widget>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for DetailShowcaseView {
        const NAME: &'static str = "RufinDetailShowcaseView";
        type Type = super::DetailShowcaseView;
        type ParentType = gtk::Box;

        fn class_init(class: &mut Self::Class) {
            AllocationOwner::static_type();
            class.bind_template();
        }

        fn instance_init(instance: &glib::subclass::InitializingObject<Self>) {
            instance.init_template();
        }
    }

    impl ObjectImpl for DetailShowcaseView {
        fn dispose(&self) {
            if let Some(handler) = self.contrast_handler.take() {
                adw::StyleManager::default().disconnect(handler);
            }
            self.dispose_template();
        }
    }
    impl WidgetImpl for DetailShowcaseView {}
    impl BoxImpl for DetailShowcaseView {}
}

glib::wrapper! {
    pub struct DetailShowcaseView(ObjectSubclass<showcase_imp::DetailShowcaseView>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

/// How a header lays out: Home's, a detail page's or an artist sub-page's.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShowcaseShape {
    /// A detail page's, with its genres and links.
    Detail,
    /// Album detail, with its cover and actions inside the colour band.
    Album,
    /// Home's, with room at the sides for ‹ ›.
    Home,
    /// The band alone.
    Plain,
}

impl ShowcaseShape {
    /// The cover's side at `width`.
    pub fn cover_size(self, width: i32) -> i32 {
        ShowcaseLayout::of(self, width).cover
    }
}

/// A header's geometry at one width.
pub(crate) struct ShowcaseLayout {
    pub(crate) band: i32,
    pub(crate) cover: i32,
    /// The cover's top edge below the band's.
    pub(crate) cover_top: i32,
    pub(crate) inset: i32,
    /// Between the cover and the text.
    pub(crate) gap: i32,
    pub(crate) size_class: &'static str,
}

impl ShowcaseLayout {
    pub(crate) fn of(shape: ShowcaseShape, width: i32) -> Self {
        let narrow = width < NARROW_WIDTH;
        let size_class = if narrow {
            "detail-showcase-small"
        } else if width < LARGE_WIDTH {
            "detail-showcase-medium"
        } else {
            "detail-showcase-large"
        };
        let (band, cover, cover_top, inset, gap) = match (shape, narrow) {
            (ShowcaseShape::Album, false) => {
                let cover = detail_showcase_cover_size(width);
                ((cover + 48).max(232), cover, 24, 24, 24)
            }
            (ShowcaseShape::Album, true) => {
                let cover = detail_showcase_cover_size(width);
                ((cover + 36).max(200), cover, 16, 16, 16)
            }
            (ShowcaseShape::Detail, false) => (196, detail_showcase_cover_size(width), 68, 24, 28),
            (ShowcaseShape::Home, false) => (
                196,
                150 + (width - NARROW_WIDTH).min(200) * 46 / 200,
                52,
                48,
                28,
            ),
            (ShowcaseShape::Detail | ShowcaseShape::Home, true) => {
                (150, detail_showcase_cover_size(width), 38, 16, 16)
            }
            (ShowcaseShape::Plain, false) => (120, 0, 0, 24, 0),
            (ShowcaseShape::Plain, true) => (104, 0, 0, 16, 0),
        };
        Self {
            band,
            cover,
            cover_top,
            inset,
            gap,
            size_class,
        }
    }
}

/// Places a header's `body` over its band at the band's width. GtkOverlay would measure it at its
/// natural width, which a long title makes wider than the band, and its MetaLine would lay the
/// genres out for that width.
pub(crate) fn place_on_band(layers: &gtk::Overlay, body: &gtk::Box) {
    let body = body.clone().upcast::<gtk::Widget>();
    layers.connect_get_child_position(move |layers, child| {
        if child != &body {
            return None;
        }
        let width = layers.width();
        let height = child.measure(gtk::Orientation::Vertical, width).1;
        Some(gtk::gdk::Rectangle::new(0, 0, width, height))
    });
}

/// The facts and the genres as one line. The genres that do not fit it wait behind +n (› when
/// none fits), which opens them onto further lines; ‹ closes them again.
pub(crate) struct MetaLine {
    owner: AllocationOwner,
    line: adw::WrapBox,
    /// What starts the line before the genres, unless they have the line to themselves.
    lead: RefCell<Option<gtk::Widget>>,
    more: gtk::Button,
    /// Each chip with the width it last showed with: a hidden chip measures nothing.
    chips: RefCell<Vec<(gtk::Widget, i32)>>,
    /// What `more` shows, and its width when it last showed.
    face: RefCell<String>,
    more_width: Cell<i32>,
    open: Cell<bool>,
}

const SHOW_GENRES_ICON: &str = "rufin-go-next-symbolic";
const HIDE_GENRES_ICON: &str = "rufin-go-previous-symbolic";

impl MetaLine {
    /// Binds the line in `owner`, which `lead` starts and `more` ends. `resized` runs after +n
    /// opened or closed the genres.
    pub(crate) fn bind(
        owner: &AllocationOwner,
        line: &adw::WrapBox,
        lead: &impl IsA<gtk::Widget>,
        more: &gtk::Button,
        resized: impl Fn() + 'static,
    ) -> Rc<Self> {
        let meta = Rc::new(Self {
            owner: owner.clone(),
            line: line.clone(),
            lead: RefCell::new(Some(lead.clone().upcast())),
            more: more.clone(),
            chips: RefCell::new(Vec::new()),
            face: RefCell::new(String::new()),
            more_width: Cell::new(0),
            open: Cell::new(false),
        });
        let weak = Rc::downgrade(&meta);
        owner.set_width_callback(Some(Rc::new(move |width| {
            if let Some(meta) = weak.upgrade() {
                meta.fit(width);
            }
        })));
        let weak = Rc::downgrade(&meta);
        more.connect_clicked(move |_| {
            let Some(meta) = weak.upgrade() else {
                return;
            };
            meta.open.set(!meta.open.get());
            meta.owner.queue_resize();
            resized();
        });
        meta
    }

    /// Shows `chips` after the facts, closed to one line.
    pub(crate) fn set_chips(&self, chips: impl IntoIterator<Item = gtk::Widget>) {
        for (chip, _) in self.chips.take() {
            self.line.remove(&chip);
        }
        let mut previous = self.lead.borrow().clone();
        let chips = chips
            .into_iter()
            .map(|chip| {
                self.line.insert_child_after(&chip, previous.as_ref());
                previous = Some(chip.clone());
                (chip, 0)
            })
            .collect();
        self.chips.replace(chips);
        self.open.set(false);
        self.owner.queue_resize();
    }

    /// Gives the genres the line to themselves: the lead moves to a row of its own.
    fn release_lead(&self) -> Option<gtk::Widget> {
        let lead = self.lead.take()?;
        self.line.remove(&lead);
        self.owner.queue_resize();
        Some(lead)
    }

    pub(crate) fn has_chips(&self) -> bool {
        !self.chips.borrow().is_empty()
    }

    fn fit(&self, width: i32) {
        let natural = |widget: &gtk::Widget| widget.measure(gtk::Orientation::Horizontal, -1).1;
        let spacing = self.line.child_spacing();
        let mut chips = self.chips.borrow_mut();
        for (chip, shown) in chips.iter_mut() {
            if chip.is_visible() {
                *shown = natural(chip);
            }
        }
        let lead = match self.lead.borrow().as_ref() {
            Some(lead) if lead.is_visible() => natural(lead).min(width) + spacing,
            _ => 0,
        };
        let fits = |count: usize, reserve: i32| {
            let chips: i32 = chips[..count]
                .iter()
                .map(|(_, shown)| shown + spacing)
                .sum();
            lead + chips + reserve <= width + spacing
        };
        let all = fits(chips.len(), 0);
        if all {
            self.open.set(false);
        }
        let open = self.open.get();
        // Closed, the line stays one line: the facts give way to +n. Open, it wraps.
        self.line.set_wrap_policy(if open {
            adw::WrapPolicy::Natural
        } else {
            adw::WrapPolicy::Minimum
        });
        let count = if all || open {
            chips.len()
        } else {
            if self.more_width.get() == 0 {
                self.show_more(&format!("+{}", chips.len()));
                self.more.set_visible(true);
            }
            if self.more.is_visible() {
                self.more_width.set(natural(self.more.upcast_ref()));
            }
            let reserve = self.more_width.get() + spacing;
            (0..chips.len())
                .rev()
                .find(|count| fits(*count, reserve))
                .unwrap_or(0)
        };
        for (index, (chip, _)) in chips.iter().enumerate() {
            chip.set_visible(index < count);
        }
        if open {
            self.show_more(HIDE_GENRES_ICON);
        } else if count == 0 {
            self.show_more(SHOW_GENRES_ICON);
        } else if !all {
            self.show_more(&format!("+{}", chips.len() - count));
        }
        self.more.set_visible(!all);
    }

    /// Shows `face` on `more`: a count as its text, anything else as its icon.
    fn show_more(&self, face: &str) {
        if *self.face.borrow() == face {
            return;
        }
        if face.starts_with('+') {
            self.more.set_label(face);
        } else {
            self.more.set_icon_name(face);
        }
        self.face.replace(face.to_owned());
    }
}

/// The cover a header mounts.
pub enum ShowcaseCover {
    Single(MediaCoverProjection),
    /// A playlist's or a genre's covers; a click opens them.
    Group(CoverGroupProjection, Rc<dyn Fn()>),
}

impl ShowcaseCover {
    fn connect_texture(&self, shown: Rc<dyn Fn(&gtk::gdk::Texture)>) {
        match self {
            Self::Single(cover) => cover.tile.connect_texture(shown),
            Self::Group(cover, _) => cover.connect_texture(shown),
        }
    }

    fn resize(&self, size: i32) {
        match self {
            Self::Single(cover) => cover.resize(size),
            Self::Group(cover, _) => cover.resize(size),
        }
    }

    fn set_animated(&self) {
        match self {
            Self::Single(cover) => cover.tile.set_animated(true),
            Self::Group(cover, _) => cover.set_animated(true),
        }
    }
}

fn append_shuffled_mix(
    surface: &ContextMenuSurface,
    shell: &Rc<CatalogUi>,
    title: &str,
    icon: &str,
    route: Route,
) {
    let weak = Rc::downgrade(shell);
    surface.append_fixed_action(title, icon, move || {
        if let Some(shell) = weak.upgrade() {
            crate::menus::media_menus::play_target(
                shell.shell(), &PlayTarget::Route(route.clone()), QueuePlacement::Now, true,
            );
        }
    });
}

fn mix_decade(year: i64) -> Option<(u16, u16)> {
    // Match the existing Mix year's supported range, with complete decades.
    if !(1850..=2049).contains(&year) {
        return None;
    }
    let first = (year / 10 * 10) as u16;
    Some((first, first + 9))
}

fn play_decade_mix(shell: &CatalogUi, first: u16, last: u16) {
    let settings = rufin_core::settings::MixSettings {
        limit: 20,
        min_year: Some(first),
        max_year: Some(last),
        ..Default::default()
    };
    let queue = Arc::clone(&shell.products.playback);
    let feedback = Rc::clone(&shell.control_feedback);
    glib::spawn_future_local(async move {
        match rufin_core::mix::play_saved_mix(&queue, settings, QueuePlacement::Now).await {
            Ok(true) => feedback.show_feedback_toast(tr("No matching tracks found")),
            Ok(false) => {}
            Err(error) => feedback.show_feedback_toast(error),
        }
    });
}

#[cfg(test)]
mod mix_decade_tests {
    use super::mix_decade;
    #[test]
    fn uses_complete_decades_and_rejects_invalid_years() {
        assert_eq!(mix_decade(2014), Some((2010, 2019)));
        assert_eq!(mix_decade(1990), Some((1990, 1999)));
        assert_eq!(mix_decade(1999), Some((1990, 1999)));
        assert_eq!(mix_decade(0), None);
        assert_eq!(mix_decade(2050), None);
    }
}

/// What a header's buttons act on.
#[derive(Clone)]
pub enum ShowcaseSubject {
    /// A row of the library: an album, an artist, a genre or a saved playlist.
    Row(Row),
    /// A smart playlist and the tracks its page lists: Radio starts from the first of them, as a
    /// playlist's from its first entry.
    Smart(Row, Rows<Row>),
    /// A Quick mix, which is no row of the library: Radio starts from the first track it lists,
    /// Create a playlist offers a playlist `name` of everything it lists, Download takes
    /// everything it lists, and `downloaded` is whether all of it is downloaded.
    QuickMix {
        name: String,
        rows: Rows<Row>,
        downloaded: bool,
    },
}

impl ShowcaseSubject {
    /// The row of the library it is.
    fn row(&self) -> Option<&Row> {
        match self {
            Self::Row(row) | Self::Smart(row, _) => Some(row),
            Self::QuickMix { .. } => None,
        }
    }

    /// The media Download takes.
    fn media(&self) -> Option<MediaDragSource> {
        match self {
            Self::Row(row) | Self::Smart(row, _) => {
                rufin_core::view::PlayTarget::of_row(row).map(MediaDragSource::capture_target)
            }
            Self::QuickMix { rows, .. } => rows.whole_selection().map(MediaDragSource::selection),
        }
    }

    /// Opens library mixes, not the separate Internet radio page. Reuses the existing queue,
    /// catalog filters and recommendation engine instead of adding another playback backend.
    fn open_mix_menu(&self, shell: &Rc<CatalogUi>, anchor: &gtk::Button) {
        let surface = ContextMenuSurface::new(anchor.upcast_ref(), "showcase-mix", None);
        let subject = self.clone();
        let weak = Rc::downgrade(shell);
        let inspired = match self.row() {
            Some(Row::Album(_) | Row::AlbumHeading(_)) => msgid("Mix inspired by album"),
            Some(Row::Artist(_)) => msgid("Mix of similar artists"),
            _ => msgid("Mix inspired by selection"),
        };
        surface.append_fixed_action(inspired, "rufin-mix-symbolic", move || {
            if let Some(shell) = weak.upgrade() {
                subject.play_radio(&shell);
            }
        });

        match self.row() {
            Some(Row::Album(album) | Row::AlbumHeading(album)) => {
                // Expose each credited artist and genre; do not silently select the first one.
                for artist in &album.links.album_artists {
                    let title = format!("{} · {}", tr("Artist mix"), artist.name);
                    append_shuffled_mix(
                        &surface, shell, &title, "rufin-artists-symbolic",
                        Route::AlbumArtistTracks(artist.media_uri.clone()),
                    );
                    let title = format!("{} · {}", tr("Mix of similar artists"), artist.name);
                    let seed = RadioSeed::AlbumArtist(artist.artist_key);
                    let weak = Rc::downgrade(shell);
                    surface.append_fixed_action(&title, "rufin-mix-symbolic", move || {
                        if let Some(shell) = weak.upgrade() {
                            shell.products.playback.play_radio(RadioPlayRequest::now(seed.clone()));
                        }
                    });
                }
                for genre in &album.links.genres {
                    let title = format!("{} · {}", tr("Genre mix"), genre.name);
                    append_shuffled_mix(
                        &surface, shell, &title, "rufin-mix-symbolic",
                        Route::GenreDetail(genre.genre_key),
                    );
                }
                // Era means the decade of the release. Keep the existing source/folder scope,
                // don't invent a year when the album has no year, and don't overwrite Mix presets.
                if let Some((first, last)) = album.year.and_then(mix_decade)
                    && shell.selected_library().is_some_and(|selected| selected.source_key == album.source_key)
                {
                    let title = format!("{} · {first}–{last}", tr("Mix by decade"));
                    let source = album.source_key;
                    let weak = Rc::downgrade(shell);
                    surface.append_fixed_action(&title, "rufin-mix-symbolic", move || {
                        if let Some(shell) = weak.upgrade()
                            && shell.selected_library().is_some_and(|selected| selected.source_key == source)
                        {
                            play_decade_mix(&shell, first, last);
                        }
                    });
                }
            }
            Some(Row::Artist(artist)) => {
                let route = if artist.album_artist {
                    Route::AlbumArtistTracks(artist.media_uri.clone())
                } else {
                    Route::ArtistTracks(artist.media_uri.clone())
                };
                append_shuffled_mix(&surface, shell, &tr("Artist mix"), "rufin-artists-symbolic", route);
            }
            Some(Row::Tag(tag)) if tag.kind == library::TagKind::Genre => {
                append_shuffled_mix(
                    &surface, shell, &tr("Genre mix"), "rufin-mix-symbolic",
                    Route::GenreDetail(library::GenreKey::from_raw(tag.key)),
                );
            }
            _ => {}
        }

        // Auto DJ is an independent playback setting: it continues the current queue and stays
        // on for subsequent mixes. Do not race an asynchronous Radio replacement with a refill.
        if let Some(enabled) = shell.player_ui.selected_playback().map(|view| view.controls.auto_dj_enabled) {
            let weak = Rc::downgrade(shell);
            surface.append_fixed_choice(&tr("Continuous playback (Auto DJ)"), enabled, move || {
                if let Some(shell) = weak.upgrade() {
                    shell.products.playback.set_auto_dj(!enabled);
                }
            });
        }
        surface.popup();
    }

    fn play_radio(&self, shell: &CatalogUi) {
        let playback = Arc::clone(&shell.products.playback);
        let play = move |row: &Row| {
            if let Some(seed) = rufin_core::menu::radio_seed(row) {
                playback.play_radio(RadioPlayRequest::now(seed));
            }
        };
        let rows = match self {
            Self::Row(row) => return play(row),
            Self::Smart(_, rows) | Self::QuickMix { rows, .. } => rows,
        };
        let Some(view) = rows.view() else { return };
        shell.products.runtime.spawn(async move {
            match view.rows(0..1, &::library::ReadCancellation::new()).await {
                Ok(first) => {
                    if let Some(row) = first.first() {
                        play(row);
                    }
                }
                Err(error) => warn!(%error, "could not read the first track"),
            }
        });
    }
}

/// A Quick mix page's menu, core's Quick mix menu, or with `header` its header's buttons, which
/// show every entry: its radio starts from the first of `rows`, the tracks the page lists, and
/// `downloaded` is whether all of them are.
pub(crate) fn quick_mix_menu(
    shell: &CatalogUi,
    rows: &Rows<Row>,
    downloaded: bool,
    header: bool,
) -> rufin_core::menu::Menu {
    let first = match rows.ready(0).as_deref() {
        Some(Row::Track(track) | Row::AlbumTrack { track, .. }) => Some(track.media_uri.clone()),
        _ => None,
    };
    if header {
        rufin_core::menu::quick_mix_swipes(first, Some(downloaded))
    } else {
        rufin_core::menu::quick_mix(&shell.settings.current.borrow(), first, Some(downloaded))
    }
}

/// The parts of a header its page edits.
pub(crate) struct ShowcaseEditParts {
    pub(crate) name: gtk::Entry,
    pub(crate) options: gtk::Box,
}

/// What a mounted header shows and does.
pub struct ShowcaseMount {
    pub shape: ShowcaseShape,
    pub initial_width: i32,
    pub cover: ShowcaseCover,
    pub play: CollectionPlay,
    /// The row's menu, from ⋯, the cover's corner and a secondary click.
    pub menu: ContextMenuOpen,
    /// Whether Download shows when the row offers it; Home's header has none.
    pub download: bool,
}

impl DetailShowcaseView {
    /// A header titled `title`; its band takes the cover's colours once the cover shows.
    pub fn new(title: &str) -> Self {
        let view: Self = glib::Object::new();
        let imp = view.imp();
        crate::favorites::install_favorite_heart(&imp.favorite);
        place_on_band(&imp.layers, &imp.body);
        crate::widgets::text_slide::install(&imp.title_slide, &imp.title_viewport, &*imp.title);
        crate::widgets::text_slide::install(&imp.detail_slide, &imp.detail_viewport, &*imp.detail);
        // The facts slide as the title does when they are wider than the room.
        crate::widgets::text_slide::install(&imp.facts_slide, &imp.facts_viewport, &*imp.summary);
        let weak = view.downgrade();
        let meta = MetaLine::bind(
            &imp.meta,
            &imp.meta_line,
            &*imp.facts_fade,
            &imp.genre_more,
            move || {
                if let Some(view) = weak.upgrade() {
                    view.refit();
                }
            },
        );
        let _ = imp.meta_fit.set(meta);
        imp.band_stops
            .set(rufin_core::artwork::showcase_band(&[], 0, 0, 0));
        let weak = view.downgrade();
        imp.band.set_draw_func(move |_, cairo, width, height| {
            if let Some(view) = weak.upgrade() {
                let (stops, ambience) = view.displayed_band();
                paint_band(cairo, f64::from(width), f64::from(height), stops);
                if ambience
                    && let Some(surface) = &*view.imp().artist_ambience.borrow()
                {
                    paint_artist_ambience(cairo, f64::from(width), f64::from(height), surface);
                }
            }
        });
        view.set_title(title);
        view
    }

    fn displayed_band(&self) -> ([[u8; 3]; 3], bool) {
        let imp = self.imp();
        let stops = imp.band_stops.get();
        imp.artist_header.get().map_or((stops, false), |(style, reduced)| {
            artist_band_look(style, reduced, adw::StyleManager::default().is_high_contrast(), stops)
        })
    }

    fn repaint_artist_header(&self) {
        let imp = self.imp();
        imp.band.queue_draw();
        if let Some(strip) = &*imp.strip.borrow() {
            strip.band.queue_draw();
        }
    }

    fn bind_artist_header(&self, shell: &CatalogUi) {
        let refresh = |view: &Self, settings: &rufin_core::settings::Settings| {
            let look = Some((
                settings.appearance.freequency_artist_header,
                settings.application.decorative_motion_reduced(),
            ));
            if view.imp().artist_header.replace(look) != look {
                view.repaint_artist_header();
            }
        };
        refresh(self, &shell.settings.current.borrow());
        let weak = self.downgrade();
        shell.settings.refresh_while_mapped(self, move |settings| {
            if let Some(view) = weak.upgrade() {
                refresh(&view, settings);
            }
        });
        let weak = self.downgrade();
        let handler = adw::StyleManager::default().connect_high_contrast_notify(move |_| {
            if let Some(view) = weak.upgrade() {
                view.repaint_artist_header();
            }
        });
        self.imp().contrast_handler.replace(Some(handler));
    }

    /// Takes the band's colours from `binding`'s artwork, for a header that shows no cover.
    pub(crate) fn take_band_colours_from(&self, shell: &CatalogUi, binding: ArtworkBinding) {
        let artwork = Rc::clone(&shell.artwork);
        let view = self.downgrade();
        glib::MainContext::ref_thread_default().spawn_local(async move {
            if let Some(texture) = artwork.load_texture(binding, 64).await
                && let Some(view) = view.upgrade()
            {
                view.take_band_colours(&texture);
            }
        });
    }

    /// Takes the band's colours from the texture the cover shows.
    fn take_band_colours(&self, texture: &gtk::gdk::Texture) {
        self.replace_band_stops(band_stops(texture));
    }

    fn replace_band_stops(&self, stops: [[u8; 3]; 3]) {
        let imp = self.imp();
        if imp.band_stops.replace(stops) != stops {
            imp.band.queue_draw();
            if let Some(strip) = &*imp.strip.borrow() {
                strip.band.queue_draw();
            }
        }
    }

    /// Derive the backdrop from the already displayed still, without a second artwork
    /// request, and discard it when the picture is cleared.
    fn take_artist_band(&self, texture: Option<gtk::gdk::Texture>) {
        let imp = self.imp();
        let Some(texture) = texture else {
            imp.artist_ambience.borrow_mut().take();
            imp.band_stops.set(rufin_core::artwork::showcase_band(&[], 0, 0, 0));
            imp.band.queue_draw();
            if let Some(strip) = &*imp.strip.borrow() {
                strip.band.queue_draw();
            }
            return;
        };
        let mut downloader = gtk::gdk::TextureDownloader::new(&texture);
        downloader.set_format(gtk::gdk::MemoryFormat::R8g8b8a8);
        let (pixels, stride) = downloader.download_bytes();
        let width = texture.width().max(0) as usize;
        let height = texture.height().max(0) as usize;
        imp.band_stops.set(rufin_core::artwork::showcase_band(
            &pixels, width as u32, height as u32, stride as u32,
        ));
        imp.artist_ambience.replace(artist_ambience_surface(&pixels, width, height, stride));
        imp.band.queue_draw();
        if let Some(strip) = &*imp.strip.borrow() {
            strip.band.queue_draw();
        }
    }

    pub(crate) fn set_release_category(&self, text: &str) {
        let label = &self.imp().release_category;
        label.set_text(text);
        label.set_visible(!text.is_empty());
        self.refit();
    }

    pub fn set_title(&self, text: &str) {
        let imp = self.imp();
        imp.title.set_text(text);
        if let Some(strip) = &*imp.strip.borrow() {
            strip.title.set_text(text);
        }
        self.refit();
    }

    /// Makes `page`, which holds the mounted header above the list in `list`, scroll as one
    /// with that list. As the header leaves, a strip with the title and Play fades in; the
    /// page goes on leaving until `frame` (the list with its column header) is under it.
    pub fn scrolling_page(
        &self,
        page: &impl IsA<gtk::Widget>,
        (list, frame): (gtk::ScrolledWindow, gtk::Widget),
    ) -> gtk::Widget {
        let imp = self.imp();
        let weak = self.downgrade();
        let strip = DetailStrip::new(
            move || weak.upgrade().map(|view| view.displayed_band().0),
            &imp.play,
        );
        strip.title.set_text(&imp.title.text());
        // A header without buttons has a strip without Play.
        strip.play.set_visible(imp.actions.is_visible());
        let scrolling = super::detail_scroll::detail_scroll(
            page,
            &*imp.body,
            &strip.root,
            Some((&list, &frame)),
        );
        imp.strip.replace(Some(strip));
        scrolling
    }

    /// Shows `text` under the title: an album's artist, or the sub-page an artist's band heads.
    pub fn set_detail(&self, text: &str) -> gtk::Label {
        let imp = self.imp();
        imp.detail.set_text(text);
        imp.detail_fade.set_visible(true);
        imp.detail.clone()
    }

    /// Adds a fact after the summary's: an artist's album and track counts.
    pub fn append_fact(&self, child: &impl IsA<gtk::Widget>) {
        // Buttons (an artist's counts) carry their own boxes; the row around them takes none.
        self.imp().facts_fade.remove_css_class("detail-facts-boxed");
        self.imp().summary.append(child);
        self.imp().has_facts.set(true);
        self.refit();
    }

    pub fn replace_summary(&self, values: &[(&str, String)]) {
        let imp = self.imp();
        let items = [
            (
                &imp.summary_item_0,
                &imp.summary_icon_0,
                &imp.summary_label_0,
            ),
            (
                &imp.summary_item_1,
                &imp.summary_icon_1,
                &imp.summary_label_1,
            ),
            (
                &imp.summary_item_2,
                &imp.summary_icon_2,
                &imp.summary_label_2,
            ),
        ];
        let mut shown_before = false;
        for (index, (item, icon, label)) in items.into_iter().enumerate() {
            let value = values
                .get(index)
                .filter(|(_, text)| summary_value_is_visible(text));
            if let Some((icon_name, text)) = value {
                icon.set_icon_name(Some(icon_name));
                label.set_text(text);
            }
            item.set_visible(value.is_some());
            // A fact after a shown one is divided from it (on Home's band, by a |).
            if shown_before {
                item.add_css_class("detail-fact-follows");
            } else {
                item.remove_css_class("detail-fact-follows");
            }
            shown_before |= value.is_some();
        }
        if shown_before {
            imp.facts_fade.add_css_class("detail-facts-boxed");
        } else {
            imp.facts_fade.remove_css_class("detail-facts-boxed");
        }
        imp.has_facts.set(shown_before);
        self.refit();
    }

    pub fn bind_summary_text_with(&self, index: usize, text: impl Fn() -> String + 'static) {
        let imp = self.imp();
        let labels = [
            &imp.summary_label_0,
            &imp.summary_label_1,
            &imp.summary_label_2,
        ];
        if let Some(label) = labels.get(index) {
            bind_label_text_with(label, text);
        }
    }

    /// Shows `links` in the band's corner: the external sites, or the playlist's source.
    pub fn replace_external_links(&self, links: Option<gtk::Widget>) {
        let host = &self.imp().external_links;
        while let Some(child) = host.first_child() {
            host.remove(&child);
        }
        host.set_visible(links.is_some());
        if let Some(links) = links {
            host.append(&links);
        }
    }

    /// Shows `genres` as chips after the facts; those that do not fit their line go under +n.
    pub(crate) fn set_genres<'a>(
        &self,
        shell: &Rc<CatalogUi>,
        genres: impl IntoIterator<Item = (&'a str, library::GenreKey)>,
    ) {
        let chips = genres
            .into_iter()
            .map(|(name, key)| (name.trim(), key))
            .filter(|(name, _)| !name.is_empty())
            .map(|(name, key)| {
                let chip = genre_chip(name);
                let shell = Rc::downgrade(shell);
                chip.connect_clicked(move |_| {
                    if let Some(shell) = shell.upgrade() {
                        shell.open_route(Route::GenreDetail(key));
                    }
                });
                chip.upcast()
            })
            .collect::<Vec<gtk::Widget>>();
        if let Some(meta) = self.imp().meta_fit.get() {
            meta.set_chips(chips);
        }
        self.refit();
    }

    /// Puts the facts on a row of their own, above the genres': a playlist page's three rows.
    pub(crate) fn give_genres_own_row(&self) {
        let imp = self.imp();
        if let Some(facts) = imp.meta_fit.get().and_then(|meta| meta.release_lead()) {
            imp.facts_row.append(&facts);
            imp.facts_own_row.set(true);
        }
        self.refit();
    }

    /// The name the title shows.
    pub(crate) fn title_text(&self) -> String {
        self.imp().title.text().to_string()
    }

    /// What a playlist page edits in its header: the name's entry, and the row its options
    /// take in the genres' place. They take their places beside the title and the genres, which
    /// keep their rows' heights for them.
    pub(crate) fn edit_parts(&self) -> ShowcaseEditParts {
        let imp = self.imp();
        imp.title_entry.set_visible(true);
        imp.edit_row.set_visible(true);
        ShowcaseEditParts {
            name: imp.title_entry.get(),
            options: imp.edit_row.get(),
        }
    }

    /// Shows the header as its page edits it, with `artwork` (the picture editor) over the
    /// cover and without its buttons, which the page's bar takes over; `None` shows it as it
    /// was.
    pub(crate) fn set_editing(&self, artwork: Option<&gtk::Widget>) {
        let imp = self.imp();
        let editing = artwork.is_some();
        let overlay = imp.cover_overlay.borrow().clone();
        // The picture editor fades in over the cover, and out before it goes.
        if let (Some(previous), Some(overlay)) = (imp.edit_artwork.take(), overlay.as_ref()) {
            let fade = previous
                .downcast::<gtk::Revealer>()
                .expect("edit artwork fade");
            let gone = overlay.downgrade();
            fade.connect_child_revealed_notify(move |fade| {
                if let Some(overlay) = gone.upgrade().filter(|_| !fade.is_child_revealed()) {
                    overlay.remove_overlay(fade);
                }
            });
            fade.set_reveal_child(false);
            if !fade.is_child_revealed() && fade.parent().is_some() {
                overlay.remove_overlay(&fade);
            }
        }
        if let (Some(artwork), Some(overlay)) = (artwork, overlay.as_ref()) {
            let fade = gtk::Revealer::builder()
                .transition_type(gtk::RevealerTransitionType::Crossfade)
                .transition_duration(220)
                .child(artwork)
                .build();
            overlay.add_overlay(&fade);
            fade.set_reveal_child(true);
            imp.edit_artwork.replace(Some(fade.upcast()));
        }
        if editing {
            imp.title_stack.add_css_class("editing");
            imp.title_stack.set_visible_child(&*imp.title_entry);
            imp.row_stack.set_visible_child(&*imp.edit_row);
        } else {
            imp.title_stack.remove_css_class("editing");
            imp.title_stack.set_visible_child(&*imp.title_fade);
            imp.row_stack.set_visible_child(&*imp.meta);
        }
        imp.actions_revealer.set_reveal_child(!editing);
        self.refit();
    }

    fn is_editing(&self) -> bool {
        self.imp().edit_artwork.borrow().is_some()
    }

    /// Mounts the header for `subject`: its cover, with a playlist's picture buttons on hover,
    /// its buttons, and its shape at each width.
    pub(crate) fn mount(
        &self,
        shell: &Rc<CatalogUi>,
        subject: ShowcaseSubject,
        mount: ShowcaseMount,
    ) -> gtk::Widget {
        let ShowcaseMount {
            shape,
            initial_width,
            cover,
            play,
            menu,
            download,
        } = mount;
        cover.set_animated();
        let weak = self.downgrade();
        if let (ShowcaseSubject::Row(Row::Artist(_)), ShowcaseCover::Single(artist)) = (&subject, &cover) {
            self.bind_artist_header(shell);
            artist.tile.connect_static_texture_state(Rc::new(move |texture| {
                if let Some(view) = weak.upgrade() {
                    view.take_artist_band(texture);
                }
            }));
        } else if shape == ShowcaseShape::Album
            && let ShowcaseCover::Single(album) = &cover
        {
            // The browsed album owns its band, even while another album is playing.
            // A cleared cover restores the neutral band; motion frames never recolour it.
            album.tile.connect_static_texture_state(Rc::new(move |texture| {
                if let Some(view) = weak.upgrade() {
                    if let Some(texture) = texture {
                        view.take_band_colours(&texture);
                    } else {
                        view.replace_band_stops(rufin_core::artwork::showcase_band(&[], 0, 0, 0));
                    }
                }
            }));
        } else {
            cover.connect_texture(Rc::new(move |texture| {
                if let Some(view) = weak.upgrade() {
                    view.take_band_colours(texture);
                }
            }));
        }
        let (slot, button) = match &cover {
            ShowcaseCover::Single(cover) => (cover.tile.slot(), cover.button()),
            ShowcaseCover::Group(cover, open) => {
                // The cover a pressed tile's travels to, as a single cover's frame is.
                cover.add_css_class("detail-showcase-cover");
                let button = detail_cover_button();
                let open = Rc::clone(open);
                button.connect_clicked(move |_| open());
                (cover.slot(), button)
            }
        };
        let overlay = gtk::Overlay::new();
        overlay.add_css_class("cover-frame");
        slot.wrap(|frame| {
            button.set_child(Some(frame));
            overlay.set_child(Some(&button));
            overlay.clone().upcast()
        });
        install_context_menu_openers(&overlay, Rc::clone(&menu));
        let middle_play = Rc::clone(&play);
        crate::shell::shell::shortcuts::install_row_middle_click(
            &overlay,
            Rc::downgrade(shell.shell()),
            move |_, placement| middle_play(placement, false),
        );
        self.imp().cover_overlay.replace(Some(overlay.clone()));
        // Home's showcase steps through albums; a row's own cover changes its picture.
        if shape != ShowcaseShape::Home && subject.row().is_some() {
            self.install_artwork_button(&overlay);
        }
        if shape == ShowcaseShape::Album {
            self.install_album_artwork_drop(&overlay);
        }
        self.imp().cover_host.append(&slot);
        self.imp().album_transport.set(shape == ShowcaseShape::Album);
        self.bind_actions(shell, play, menu, download);
        self.show(subject);
        if shape == ShowcaseShape::Album {
            let view = self.downgrade();
            shell.register_current_route_track_selection(Rc::new(move |current| {
                let Some(view) = view.upgrade() else {
                    return false;
                };
                view.refresh_album_playback(current);
                true
            }));
        }
        self.present(shape, initial_width, Some(cover))
    }

    /// Mounts a header with only its band: an artist's sub-page.
    pub fn mount_plain(&self, initial_width: i32) -> gtk::Widget {
        let imp = self.imp();
        imp.cover_host.set_visible(false);
        imp.actions.set_visible(false);
        self.present(ShowcaseShape::Plain, initial_width, None)
    }

    /// Shows `row`'s radio, favorite and downloads in the buttons, which then act on it.
    pub fn show_row(&self, row: Row) {
        self.show(ShowcaseSubject::Row(row));
    }

    /// Shows `subject`'s radio, favorite, edit and downloads in the buttons, which then act on
    /// it.
    pub(crate) fn show(&self, subject: ShowcaseSubject) {
        let imp = self.imp();
        let Some(shell) = imp.shell.borrow().upgrade() else {
            return;
        };
        // A row offers what its swipes do; a Quick mix what its menu does.
        let offered = match &subject {
            ShowcaseSubject::Row(row) | ShowcaseSubject::Smart(row, _) => rufin_core::menu::swipes(
                &shell.products.source,
                &shell.settings.current.borrow(),
                row,
            ),
            ShowcaseSubject::QuickMix {
                rows, downloaded, ..
            } => quick_mix_menu(&shell, rows, *downloaded, true),
        };
        let downloaded = offered.remove_download;
        // A smart playlist's radio starts from the first track it lists, read when it starts.
        let smart = matches!(subject, ShowcaseSubject::Smart(..));
        imp.radio.set_visible(smart || offered.radio.is_some());
        imp.favorite.set_visible(offered.favorite);
        if let Some((_, favorite)) = subject.row().and_then(row_favorite) {
            set_favorite_button_active(&imp.favorite, favorite);
        }
        imp.edit
            .set_visible(offered.edit && subject.row().and_then(playlist_row).is_some());
        imp.create_playlist.set_visible(offered.create_playlist);
        if let Some(row) = subject.row()
            && imp.artwork_button.borrow().is_some()
        {
            self.show_artwork_writable(&shell, row.clone(), offered.edit_metadata);
        }
        imp.download.set_visible(
            imp.offers_download.get() && (offered.download || offered.remove_download),
        );
        if downloaded {
            imp.download.add_css_class("active-toggle");
        } else {
            imp.download.remove_css_class("active-toggle");
        }
        imp.download.set_tooltip_text(Some(&tr(if downloaded {
            msgid("Remove Downloads")
        } else {
            msgid("Download")
        })));
        imp.subject.replace(Some(subject));
        self.refresh_album_playback(shell.current.borrow().as_ref());
        self.refit();
    }

    fn is_current_album(
        &self,
        current: Option<&crate::widgets::mounted_route::RouteCurrentTrack>,
    ) -> bool {
        if !self.imp().album_transport.get() {
            return false;
        }
        let subject = self.imp().subject.borrow();
        matches!(
            (subject.as_ref().and_then(ShowcaseSubject::row), current),
            (Some(Row::Album(album)), Some(current)) if current.belongs_to_album(&album.media_uri)
        )
    }

    fn refresh_album_playback(
        &self,
        current: Option<&crate::widgets::mounted_route::RouteCurrentTrack>,
    ) {
        // Only album headers toggle the existing album; other collection
        // headers retain their original Play action.
        if !self.imp().album_transport.get() {
            return;
        }
        let (icon, label) = album_play_action(
            self.is_current_album(current),
            current.is_some_and(|track| track.paused),
        );
        let imp = self.imp();
        let localized = tr(label);
        if imp.play_icon.icon_name().as_deref() != Some(icon)
            || imp.play_text.text().as_str() != localized.as_str()
        {
            imp.play_icon.set_icon_name(Some(icon));
            imp.play_text.set_text(&localized);
            self.refit();
        }
        crate::widgets::localization::bind_widget_tooltip(&*imp.play, label);
        crate::widgets::localization::bind_widget_accessible_label(&*imp.play, label);
    }

    /// Lays the header out again at its last width, after its text changed.
    fn refit(&self) {
        if let Some((shape, width)) = self.imp().fitted.get() {
            self.apply_layout(&ShowcaseLayout::of(shape, width), shape, width);
        }
    }

    /// The band tall enough that the title, its line, the facts and the genres end above its
    /// edge.
    fn fit_text(&self, layout: &ShowcaseLayout, shape: ShowcaseShape, width: i32) {
        let imp = self.imp();
        let text_width = (width
            - imp.body.margin_start()
            - imp.body.margin_end()
            - layout.cover
            - imp.body.spacing())
        .max(1);
        let text = imp.names.measure(gtk::Orientation::Vertical, text_width).1;
        let bottom = if shape == ShowcaseShape::Album {
            // Reserve the measured controls and breathing room, even when fonts are enlarged.
            (imp.actions.measure(gtk::Orientation::Vertical, text_width).1 + 12).max(60)
        } else {
            12
        };
        let band = layout.band.max(text + bottom + 16);
        imp.band.set_height_request(band);
        imp.heading.set_height_request(band - bottom);
        let step_top = (band - STEP_BUTTON_SIZE) / 2;
        imp.step_previous.set_margin_top(step_top);
        imp.step_next.set_margin_top(step_top);
    }

    /// Shows ‹ › at the band's sides while the pointer is over the header, and steps on a
    /// horizontal touch swipe; both call `step` with whether they go forward.
    pub fn enable_steps(&self, step: Rc<dyn Fn(bool)>) {
        let imp = self.imp();
        for (button, forward) in [(&*imp.step_previous, false), (&*imp.step_next, true)] {
            let step = Rc::clone(&step);
            button.connect_clicked(move |_| step(forward));
        }
        let buttons = [imp.step_previous.downgrade(), imp.step_next.downgrade()];
        let reveal = move |shown: bool| {
            for button in buttons.iter().filter_map(glib::WeakRef::upgrade) {
                button.set_visible(shown);
            }
        };
        let motion = gtk::EventControllerMotion::new();
        let enter = reveal.clone();
        motion.connect_enter(move |_, _, _| enter(true));
        motion.connect_leave(move |_| reveal(false));
        imp.layers.add_controller(motion);
        // A touch drag that is mostly sideways is the header's; a vertical one scrolls Home.
        let swipe = gtk::GestureDrag::new();
        swipe.set_touch_only(true);
        swipe.set_propagation_phase(gtk::PropagationPhase::Capture);
        let sideways = Rc::new(Cell::new(false));
        let decided = Rc::clone(&sideways);
        swipe.connect_drag_begin(move |_, _, _| decided.set(false));
        let decided = Rc::clone(&sideways);
        swipe.connect_drag_update(move |swipe, dx, dy| {
            if !decided.get() && dx.abs().max(dy.abs()) > 12.0 {
                if dx.abs() > dy.abs() * 1.5 {
                    decided.set(true);
                    swipe.set_state(gtk::EventSequenceState::Claimed);
                } else {
                    swipe.set_state(gtk::EventSequenceState::Denied);
                }
            }
        });
        swipe.connect_drag_end(move |_, dx, _| {
            if sideways.get() && dx.abs() > 48.0 {
                step(dx < 0.0);
            }
        });
        imp.layers.add_controller(swipe);
    }

    fn bind_actions(
        &self,
        shell: &Rc<CatalogUi>,
        play: CollectionPlay,
        menu: ContextMenuOpen,
        download: bool,
    ) {
        let imp = self.imp();
        imp.shell.replace(Rc::downgrade(shell));
        imp.offers_download.set(download);
        let view = self.downgrade();
        let play_shell = Rc::downgrade(shell);
        imp.play.connect_clicked(move |_| {
            if let (Some(view), Some(shell)) = (view.upgrade(), play_shell.upgrade()) {
                if view.is_current_album(shell.current.borrow().as_ref()) {
                    shell.products.playback.play_pause();
                } else {
                    play(QueuePlacement::Now, false);
                }
            }
        });
        // The menu hangs from the button row under ⋯: a popover is no child for a button.
        let row = imp.actions.downgrade();
        imp.more.connect_clicked(move |button| {
            let Some(row) = row.upgrade() else {
                return;
            };
            let under = gtk::graphene::Point::new(0.0, button.height() as f32);
            let point = button
                .compute_point(&row, &under)
                .map(|point| (f64::from(point.x()), f64::from(point.y())));
            menu(row.upcast_ref(), point);
        });
        let view = self.downgrade();
        imp.radio.connect_clicked(move |button| {
            if let Some((shell, subject)) = view.upgrade().and_then(|view| view.subject()) {
                subject.open_mix_menu(&shell, button);
            }
        });
        let view = self.downgrade();
        imp.favorite.connect_clicked(move |button| {
            let Some((shell, row)) = view.upgrade().and_then(|view| view.shown()) else {
                return;
            };
            if let Some((target, _)) = row_favorite(&row) {
                shell.set_favorite(target, !favorite_button_is_active(button));
            }
        });
        let view = self.downgrade();
        imp.edit.connect_clicked(move |_| {
            let Some((shell, row)) = view.upgrade().and_then(|view| view.shown()) else {
                return;
            };
            match playlist_row(&row) {
                Some(PlaylistListRow::Playlist(playlist)) => {
                    shell.shell().edit_playlist(playlist.playlist_key)
                }
                Some(PlaylistListRow::SmartPlaylist(playlist)) => {
                    shell.shell().edit_smart_playlist_dialog(playlist.clone())
                }
                _ => {}
            }
        });
        let view = self.downgrade();
        imp.create_playlist
            .set_icon_name(crate::widgets::interactions::ADD_TO_PLAYLIST_ICON);
        imp.create_playlist.connect_clicked(move |_| {
            let Some((shell, ShowcaseSubject::QuickMix { name, rows, .. })) =
                view.upgrade().and_then(|view| view.subject())
            else {
                return;
            };
            if let Some(selection) = rows.whole_selection() {
                shell
                    .shell()
                    .new_playlist_dialog_with(name, selection.input);
            }
        });
        let view = self.downgrade();
        imp.download.connect_clicked(move |button| {
            let Some((shell, subject)) = view.upgrade().and_then(|view| view.subject()) else {
                return;
            };
            if let Some(media) = subject.media() {
                crate::menus::media_menus::download(
                    shell.shell(),
                    &media,
                    button.has_css_class("active-toggle"),
                );
            }
        });
    }

    /// Puts the Artwork button on the cover; it shows under the pointer while the row's picture
    /// can change, and opens the editor that changes it.
    fn install_artwork_button(&self, overlay: &gtk::Overlay) {
        let resource = "routes/cover_artwork.ui";
        let builder = crate::ui_resource::builder(resource);
        crate::objects!(builder, resource, { edit_artwork: gtk::Button });
        overlay.add_overlay(&edit_artwork);
        let hovered = Rc::new(Cell::new(false));
        let menu_open = Rc::new(Cell::new(false));
        let click_hovered = hovered.clone();
        let click_menu_open = menu_open.clone();
        let view = self.downgrade();
        edit_artwork.connect_clicked(move |button| {
            if click_menu_open.get() {
                return;
            }
            if let Some((shell, row)) = view.upgrade().and_then(|view| view.shown()) {
                match row {
                    Row::Artist(artist) => {
                        let popup = gtk::Popover::new();
                        popup.set_parent(button);
                        popup.set_position(gtk::PositionType::Top);
                        popup.add_css_class("freequency-artist-media-dock");
                        popup.set_child(Some(&super::artist_photo::media_dock_content(
                            shell.shell(), &popup, &artist.media_uri, artist.album_artist, &artist.name,
                        )));
                        click_menu_open.set(true);
                        let open = click_menu_open.clone();
                        let hovered = click_hovered.clone();
                        let button = button.downgrade();
                        popup.connect_closed(move |popup| {
                            if popup.parent().is_some() { popup.unparent(); }
                            open.set(false);
                            let (open, hovered, button) = (open.clone(), hovered.clone(), button.clone());
                            glib::idle_add_local_once(move || {
                                if !open.get() && !hovered.get()
                                    && let Some(button) = button.upgrade()
                                {
                                    button.set_visible(false);
                                }
                            });
                        });
                        popup.popup();
                    }
                    row => shell.shell().edit_row_artwork(row),
                }
            }
        });
        let (view, button) = (self.downgrade(), edit_artwork.downgrade());
        let show = Rc::new(move |shown: bool| {
            hovered.set(shown);
            if let (Some(view), Some(button)) = (view.upgrade(), button.upgrade()) {
                button.set_visible((shown || menu_open.get()) && view.imp().artwork_writable.get());
            }
        });
        let motion = gtk::EventControllerMotion::new();
        let entered = Rc::clone(&show);
        motion.connect_enter(move |_, _, _| entered(true));
        motion.connect_leave(move |_| show(false));
        overlay.add_controller(motion);
        self.imp().artwork_button.replace(Some(edit_artwork));
    }

    /// Album cover is an inbound file target only (never a media drag source).
    fn install_album_artwork_drop(&self, overlay: &gtk::Overlay) {
        let view = self.downgrade();
        let anchor = overlay.downgrade();
        crate::editors::metadata::install_artwork_file_drop(overlay, move |file| {
            let Some(view) = view.upgrade().filter(|view| view.is_mapped()) else { return false };
            let Some((shell, row)) = view.shown() else { return false };
            if !view.imp().artwork_writable.get() || view.is_editing() {
                shell.control_feedback.show_feedback_toast(tr("Artwork editing is no longer available"));
                return true;
            }
            let Some(file) = file else {
                shell.control_feedback.show_feedback_toast(tr("Choose a local image file."));
                return true;
            };
            let Some(item @ rufin_core::metadata::MetadataItemId::Album(_)) =
                crate::menus::media_menus::metadata_item(&row) else { return true };
            let view = view.downgrade();
            let anchor = anchor.clone();
            crate::editors::metadata::present_dropped_album_artwork(shell.shell(), item, file, move || {
                anchor.upgrade().is_some_and(|anchor| anchor.is_mapped())
                    && view.upgrade().is_some_and(|view| view.row().is_some_and(|shown| shown == row)
                        && view.imp().artwork_writable.get() && !view.is_editing())
            });
            true
        });
    }

    /// Reads whether `row`'s cover can change its picture.
    fn show_artwork_writable(&self, shell: &CatalogUi, row: Row, edit_metadata: bool) {
        if let Some(button) = self.imp().artwork_button.borrow().as_ref() {
            let label = tr(if matches!(&row, Row::Artist(_)) {
                msgid("Select artist image")
            } else {
                msgid("Artwork")
            });
            button.set_tooltip_text(Some(&label));
            button.update_property(&[gtk::accessible::Property::Label(&label)]);
        }
        if matches!(&row, Row::Artist(_)) {
            // Artist photo settings are writable independently of track tags.
            self.set_artwork_writable(true);
            return;
        }
        self.set_artwork_writable(false);
        let view = self.downgrade();
        let shell = Rc::clone(shell.shell());
        glib::spawn_future_local(async move {
            let writable =
                crate::playlists::artwork::artwork_writable(&shell, &row, edit_metadata).await;
            // A later row's own read decides for it.
            if let Some(view) = view.upgrade()
                && view.row().is_some_and(|shown| shown == row)
            {
                view.set_artwork_writable(writable);
            }
        });
    }

    fn set_artwork_writable(&self, writable: bool) {
        let imp = self.imp();
        imp.artwork_writable.set(writable);
        if !writable && let Some(button) = imp.artwork_button.borrow().as_ref() {
            button.set_visible(false);
        }
    }

    /// The row the header shows.
    pub fn row(&self) -> Option<Row> {
        self.imp().subject.borrow().as_ref()?.row().cloned()
    }

    /// The page and the row the buttons act on.
    fn shown(&self) -> Option<(Rc<CatalogUi>, Row)> {
        Some((self.imp().shell.borrow().upgrade()?, self.row()?))
    }

    /// The page and what the buttons act on.
    fn subject(&self) -> Option<(Rc<CatalogUi>, ShowcaseSubject)> {
        let imp = self.imp();
        Some((imp.shell.borrow().upgrade()?, imp.subject.borrow().clone()?))
    }

    fn present(
        &self,
        shape: ShowcaseShape,
        initial_width: i32,
        cover: Option<ShowcaseCover>,
    ) -> gtk::Widget {
        let view = self.clone();
        let shown = Cell::new(0);
        let apply = move |width: i32| {
            if width <= 1 || shown.replace(width) == width {
                return;
            }
            let layout = ShowcaseLayout::of(shape, width);
            view.apply_layout(&layout, shape, width);
            if let Some(cover) = &cover {
                cover.resize(layout.cover);
            }
        };
        apply(initial_width);
        width_allocation_owner(self, apply).upcast()
    }

    fn apply_layout(&self, layout: &ShowcaseLayout, shape: ShowcaseShape, width: i32) {
        let imp = self.imp();
        for class in [
            "detail-showcase-small",
            "detail-showcase-medium",
            "detail-showcase-large",
        ] {
            if class == layout.size_class {
                self.add_css_class(class);
            } else {
                self.remove_css_class(class);
            }
        }
        imp.band.set_height_request(layout.band);
        let has_facts = imp.has_facts.get();
        let has_genres = imp.meta_fit.get().is_some_and(|meta| meta.has_chips());
        imp.facts_fade.set_visible(has_facts);
        let plain = shape == ShowcaseShape::Plain;
        // While the page edits, its options take the genres' row.
        let editing = self.is_editing();
        if imp.facts_own_row.get() {
            imp.facts_row.set_visible(!plain && has_facts);
            imp.row_stack.set_visible(!plain && (has_genres || editing));
        } else {
            imp.row_stack
                .set_visible(!plain && (has_facts || has_genres));
        }
        imp.cover_host.set_margin_top(layout.cover_top);
        // Album controls sit within the band; other pages retain their overlapping covers.
        let album = shape == ShowcaseShape::Album;
        imp.actions.set_margin_top(if album { 10 } else { 24 });
        let step_top = (layout.band - STEP_BUTTON_SIZE) / 2;
        imp.step_previous.set_margin_top(step_top);
        imp.step_next.set_margin_top(step_top);
        // Room under a cover that hangs over the band's edge, so its shadow is not cut.
        imp.body.set_margin_bottom(if album {
            8
        } else if layout.cover != 0 {
            28
        } else {
            0
        });
        // Play, then Radio, give up their labels while the buttons do not fit their room, so the
        // row stays one row with ⋯ in view.
        let room = width - 2 * layout.inset - layout.cover - layout.gap;
        let pills = [
            (&*imp.play, &*imp.play_text, &imp.labelled_play),
            (&*imp.radio, &*imp.radio_text, &imp.labelled_radio),
        ];
        // The row's width with both labels, and what each pill saves as a circle.
        let mut labelled_width = imp.actions.measure(gtk::Orientation::Horizontal, -1).1;
        let mut savings = [0; 2];
        for (index, (button, text, labelled)) in pills.iter().enumerate() {
            if !button.is_visible() {
                continue;
            }
            let current = button.measure(gtk::Orientation::Horizontal, -1).1;
            if text.is_visible() {
                labelled.set(current);
            }
            labelled_width += labelled.get() - current;
            savings[index] = labelled.get() - button.measure(gtk::Orientation::Vertical, -1).1;
        }
        let play_labelled = labelled_width <= room;
        let radio_labelled = play_labelled || labelled_width - savings[0] <= room;
        // Where even the circles do not fit, the insets and the gap beside the cover give way
        // together, so the row stays one row beside a cover no narrower than its hover controls.
        let overflow = (labelled_width - savings[0] - savings[1] - room).max(0);
        let (inset, gap) = if overflow == 0 {
            (layout.inset, layout.gap)
        } else {
            let spacing = (2 * layout.inset + layout.gap - overflow).max(0) / 3;
            (spacing, spacing)
        };
        imp.body.set_spacing(gap);
        imp.body.set_margin_start(inset);
        imp.body.set_margin_end(inset);
        for ((button, text, _), labelled) in pills.into_iter().zip([play_labelled, radio_labelled])
        {
            text.set_visible(labelled);
            if labelled {
                button.remove_css_class("detail-pill-icon");
            } else {
                button.add_css_class("detail-pill-icon");
            }
        }
        let tooltip = tr("Play");
        imp.play
            .set_tooltip_text((!play_labelled).then_some(tooltip.as_str()));
        imp.fitted.set(Some((shape, width)));
        self.fit_text(layout, shape, width);
    }
}

/// A header as a strip, for a page that scrolls its header away: the header's title on its
/// band, with its Play.
pub(crate) struct DetailStrip {
    pub(crate) root: gtk::Widget,
    pub(crate) band: gtk::DrawingArea,
    pub(crate) title: gtk::Label,
    pub(crate) play: gtk::Button,
    pub(crate) play_icon: gtk::Image,
    pub(crate) play_text: gtk::Label,
}

impl DetailStrip {
    /// A strip whose band paints the header's colours `stops`, and whose Play clicks the
    /// header's own, `header_play`.
    pub(crate) fn new(
        stops: impl Fn() -> Option<[[u8; 3]; 3]> + 'static,
        header_play: &gtk::Button,
    ) -> Self {
        let resource = "routes/detail_strip.ui";
        let builder = crate::ui_resource::builder(resource);
        crate::objects!(builder, resource, {
            root: gtk::Overlay,
            band: gtk::DrawingArea,
            title_host: gtk::Box,
            play: gtk::Button,
            play_icon: gtk::Image,
            play_text: gtk::Label,
        });
        root.set_margin_top(ROUTE_TOP_MARGIN);
        root.set_margin_bottom(ROUTE_TOP_MARGIN);
        root.set_margin_start(PRIMARY_ROUTE_MARGIN_START);
        root.set_margin_end(PRIMARY_ROUTE_MARGIN_END);
        band.set_draw_func(move |_, cairo, width, height| {
            if let Some(stops) = stops() {
                paint_band(cairo, f64::from(width), f64::from(height), stops);
            }
        });
        let (slide, title) = crate::widgets::text_slide::new_label();
        title.add_css_class("detail-title");
        title_host.append(&slide);
        let header_play = header_play.downgrade();
        play.connect_clicked(move |_| {
            if let Some(header_play) = header_play.upgrade() {
                header_play.emit_clicked();
            }
        });
        Self {
            root: root.upcast(),
            band,
            title,
            play,
            play_icon,
            play_text,
        }
    }
}

/// The design's band: a 135° gradient through the cover's colours `stops`, darkening toward
/// the edge the cover overlaps.
pub(crate) fn paint_band(
    cairo: &gtk::cairo::Context,
    width: f64,
    height: f64,
    stops: [[u8; 3]; 3],
) {
    use std::f64::consts::{FRAC_PI_2, PI};
    let radius = 8.0_f64.min(height / 2.0);
    cairo.new_sub_path();
    cairo.arc(width - radius, radius, radius, -FRAC_PI_2, 0.0);
    cairo.arc(width - radius, height - radius, radius, 0.0, FRAC_PI_2);
    cairo.arc(radius, height - radius, radius, FRAC_PI_2, PI);
    cairo.arc(radius, radius, radius, PI, 3.0 * FRAC_PI_2);
    cairo.close_path();
    // CSS places a 135° gradient's ends so the corners are its 0 % and 100 %.
    let reach = (width + height) / 4.0;
    let (x, y) = (width / 2.0, height / 2.0);
    let diagonal = gtk::cairo::LinearGradient::new(x - reach, y - reach, x + reach, y + reach);
    for (offset, [r, g, b]) in [0.0, 0.58, 1.0].into_iter().zip(stops) {
        diagonal.add_color_stop_rgb(
            offset,
            f64::from(r) / 255.0,
            f64::from(g) / 255.0,
            f64::from(b) / 255.0,
        );
    }
    let shade = gtk::cairo::LinearGradient::new(0.0, 0.0, 0.0, height);
    shade.add_color_stop_rgba(0.3, 0.0, 0.0, 0.0, 0.0);
    shade.add_color_stop_rgba(1.0, 0.0, 0.0, 0.0, 0.3);
    for source in [&diagonal, &shade] {
        if cairo.set_source(source).is_err() || cairo.fill_preserve().is_err() {
            return;
        }
    }
    cairo.new_path();
}

/// Cache only a soft thumbnail (at most 40×40 pixels). Averaging neighboring samples
/// and bilinear enlargement give an ambient portrait instead of a costly live blur.
fn artist_ambience_surface(
    pixels: &[u8], width: usize, height: usize, stride: usize,
) -> Option<gtk::cairo::ImageSurface> {
    use gtk::cairo::{Format, ImageSurface};
    if width == 0 || height == 0 || stride < width.checked_mul(4)?
        || pixels.len() < stride.checked_mul(height)?
    {
        return None;
    }
    let longest = width.max(height);
    let w = (width * 40 / longest).max(1).min(width);
    let h = (height * 40 / longest).max(1).min(height);
    let output_stride = Format::ARgb32.stride_for_width(w as u32).ok()?;
    let mut data = vec![0u8; output_stride as usize * h];
    for y in 0..h {
        for x in 0..w {
            let mut sums = [0u32; 4];
            for sy in 0..4 {
                for sx in 0..4 {
                    let px = ((x * 4 + sx) * width / (w * 4)).min(width - 1);
                    let py = ((y * 4 + sy) * height / (h * 4)).min(height - 1);
                    let i = py * stride + px * 4;
                    let a = u32::from(pixels[i + 3]);
                    for channel in 0..3 {
                        sums[channel] += u32::from(pixels[i + channel]) * a / 255;
                    }
                    sums[3] += a;
                }
            }
            let argb = (sums[3] / 16) << 24 | (sums[0] / 16) << 16
                | (sums[1] / 16) << 8 | (sums[2] / 16);
            let i = y * output_stride as usize + x * 4;
            data[i..i + 4].copy_from_slice(&argb.to_ne_bytes());
        }
    }
    ImageSurface::create_for_data(data, Format::ARgb32, w as i32, h as i32, output_stride).ok()
}

/// A softly faded right-side portrait, under the original, legible foreground text.
fn paint_artist_ambience(
    cairo: &gtk::cairo::Context, width: f64, height: f64, surface: &gtk::cairo::ImageSurface,
) {
    use std::f64::consts::{FRAC_PI_2, PI};
    if width <= 0.0 || height <= 0.0 || cairo.save().is_err() {
        return;
    }
    let radius = 8.0_f64.min(height / 2.0).min(width / 2.0);
    cairo.new_sub_path();
    cairo.arc(width - radius, radius, radius, -FRAC_PI_2, 0.0);
    cairo.arc(width - radius, height - radius, radius, 0.0, FRAC_PI_2);
    cairo.arc(radius, height - radius, radius, FRAC_PI_2, PI);
    cairo.arc(radius, radius, radius, PI, 3.0 * FRAC_PI_2);
    cairo.close_path();
    cairo.clip();
    let w = f64::from(surface.width());
    let h = f64::from(surface.height());
    let region = width * 0.62;
    let scale = (region / w).max(height / h);
    let left = width - region / 2.0 - w * scale / 2.0;
    let top = (height - h * scale) * 0.30;
    cairo.translate(left, top);
    cairo.scale(scale, scale);
    if cairo.set_source_surface(surface, 0.0, 0.0).is_ok() {
        cairo.source().set_filter(gtk::cairo::Filter::Bilinear);
        let fade = gtk::cairo::LinearGradient::new(
            (width - region - left) / scale, 0.0, (width - left) / scale, 0.0,
        );
        fade.add_color_stop_rgba(0.0, 0.0, 0.0, 0.0, 0.0);
        fade.add_color_stop_rgba(0.48, 0.0, 0.0, 0.0, 0.15);
        fade.add_color_stop_rgba(1.0, 0.0, 0.0, 0.0, 0.38);
        let _ = cairo.mask(&fade);
    }
    let _ = cairo.restore();
}

/// A band's colours from the texture its cover shows.
pub(crate) fn band_stops(texture: &gtk::gdk::Texture) -> [[u8; 3]; 3] {
    let mut downloader = gtk::gdk::TextureDownloader::new(texture);
    downloader.set_format(gtk::gdk::MemoryFormat::R8g8b8a8);
    let (pixels, stride) = downloader.download_bytes();
    rufin_core::artwork::showcase_band(
        &pixels,
        texture.width().max(0) as u32,
        texture.height().max(0) as u32,
        stride as u32,
    )
}

fn summary_value_is_visible(text: &str) -> bool {
    !text.is_empty()
}

fn genre_chip(label: &str) -> gtk::Button {
    let button = gtk::Button::with_label(label);
    button.add_css_class("flat");
    button.add_css_class("detail-genre-chip");
    button.set_valign(gtk::Align::Center);
    button.set_tooltip_text(Some(label));
    button
}

#[derive(Clone)]
pub struct MediaCoverProjection {
    button: gtk::Button,
    tile: ArtworkTile,
    size: Rc<Cell<i32>>,
    candidates: Rc<RefCell<ArtworkBinding>>,
}

impl MediaCoverProjection {
    pub fn button(&self) -> gtk::Button {
        self.button.clone()
    }

    pub fn resize(&self, size: i32) {
        let size = size.max(1);
        if self.size.replace(size) == size {
            return;
        }
        self.tile.set_square_size(size);
    }

    pub(crate) fn set_artist_animated(&self, animated: bool) {
        self.tile.set_artist_motion(true);
        self.tile.set_animated(animated);
    }

    pub(crate) fn set_artist_framing(&self, framing: rufin_core::settings::app::ArtistMediaFraming) {
        self.tile.set_artist_framing(framing);
    }

    pub(crate) fn replace(&self, shell: &Rc<CatalogUi>, candidates: ArtworkBinding) {
        self.candidates.replace(candidates.clone());
        shell
            .artwork
            .bind_artwork_tile(&self.tile, candidates, detail_cover_render_size());
    }
}

pub fn media_cover_projection(
    shell: &Rc<CatalogUi>,
    candidates: ArtworkBinding,
    size: i32,
    cover_class: &str,
) -> MediaCoverProjection {
    media_cover_projection_with_open(shell, candidates, size, cover_class, |shell, candidates| {
        shell.present_full_artwork(candidates)
    })
}

pub fn home_album_cover_projection(
    shell: &Rc<CatalogUi>,
    album: &AlbumRow,
    size: i32,
) -> MediaCoverProjection {
    let album_uri = album.media_uri.clone();
    media_cover_projection_with_open(
        shell,
        album
            .artwork_binding
            .as_deref()
            .map(ArtworkBinding::opaque)
            .unwrap_or_default(),
        size,
        "",
        move |shell, _| shell.open_route(Route::AlbumDetail(album_uri.clone())),
    )
}

fn media_cover_projection_with_open(
    shell: &Rc<CatalogUi>,
    candidates: ArtworkBinding,
    size: i32,
    cover_class: &str,
    open: impl Fn(&Rc<CatalogUi>, ArtworkBinding) + 'static,
) -> MediaCoverProjection {
    let render_size = detail_cover_render_size();
    let tile = ArtworkTile::new(size);
    shell
        .artwork
        .bind_artwork_tile(&tile, candidates.clone(), render_size);
    tile.area.add_css_class("detail-showcase-cover");
    if !cover_class.is_empty() {
        tile.area.add_css_class(cover_class);
    }

    let button = detail_cover_button();

    let candidates = Rc::new(RefCell::new(candidates));
    let open_candidates = Rc::clone(&candidates);
    let shell = Rc::clone(shell);
    button.connect_clicked(move |_| {
        let candidates = open_candidates.borrow().clone();
        open(&shell, candidates);
    });
    MediaCoverProjection {
        button,
        tile,
        size: Rc::new(Cell::new(size)),
        candidates,
    }
}

/// The playlist or smart playlist `row` is, whose picture and settings its page edits.
fn playlist_row(row: &Row) -> Option<&PlaylistListRow> {
    match row {
        Row::Playlist(
            playlist @ (PlaylistListRow::Playlist(_) | PlaylistListRow::SmartPlaylist(_)),
        ) => Some(playlist),
        _ => None,
    }
}

fn detail_cover_render_size() -> i32 {
    detail_showcase_cover_size(i32::MAX)
}

/// The button a header's cover is; the header puts the cover's frame in it.
fn detail_cover_button() -> gtk::Button {
    let button = gtk::Button::new();
    button.add_css_class("flat");
    button.add_css_class("detail-cover-button");
    button.set_cursor_from_name(Some("pointer"));
    button.update_property(&[gtk::accessible::Property::Label(&tr("Show artwork"))]);
    button
}

/// A playlist's source at the end of its facts: a link to it on its server, or its icon.
pub fn source_link(
    shell: &CatalogUi,
    icon: &gtk::gio::Icon,
    name: &str,
    uri: Option<String>,
) -> gtk::Widget {
    let row = detail_external_link_row();
    let button = detail_link_button(icon, name);
    button.update_property(&[gtk::accessible::Property::Label(name)]);
    match uri {
        Some(uri) => connect_web_link(&button, shell.chrome.window.downgrade(), uri),
        None => button.set_can_target(false),
    }
    row.append(&button);
    row.upcast()
}

#[cfg(test)]
mod tests {
    #[test]
    fn freequency_artist_header_styles_keep_static_and_accessible_fallbacks() {
        use rufin_core::settings::app::FreequencyArtistHeader as Style;
        use super::artist_band_look;

        let art = [[110, 50, 65], [45, 65, 80], [30, 25, 35]];
        let classic = artist_band_look(Style::Classic, false, false, art);
        let metallic = artist_band_look(Style::AdaptiveMetallic, false, false, art);
        assert!(!classic.1 && !metallic.1);
        assert_ne!(classic.0, metallic.0);
        assert_ne!(metallic.0, art);
        assert_eq!(artist_band_look(Style::Cinematic, false, false, art), (art, true));
        assert_eq!(artist_band_look(Style::Cinematic, true, false, art), metallic);
        assert_ne!(
            artist_band_look(Style::AdaptiveMetallic, false, false, [[30; 3]; 3]).0,
            metallic.0
        );
        for style in Style::ALL {
            assert_eq!(artist_band_look(style, false, true, art), ([[16; 3]; 3], false));
            assert!(!artist_band_look(style, true, false, art).1);
        }
    }

    #[test]
    fn artist_ambience_is_bounded_and_handles_missing_artwork() {
        assert!(super::artist_ambience_surface(&[], 0, 0, 0).is_none());
        assert!(super::artist_ambience_surface(&[255; 3], 1, 1, 4).is_none());
        let pixel = super::artist_ambience_surface(&[255, 128, 0, 255], 1, 1, 4).unwrap();
        assert_eq!((pixel.width(), pixel.height()), (1, 1));
        let image = vec![255u8; 200 * 100 * 4];
        let surface = super::artist_ambience_surface(&image, 200, 100, 200 * 4).unwrap();
        assert_eq!((surface.width(), surface.height()), (40, 20));
    }

    use super::*;

    #[test]
    fn responsive_detail_artwork_covers_every_presented_size() {
        let render = detail_cover_render_size();
        for shape in [ShowcaseShape::Detail, ShowcaseShape::Album, ShowcaseShape::Home] {
            for width in [240, 360, 520, 560, 760, 1_200, i32::MAX] {
                assert!(render >= shape.cover_size(width));
            }
        }
    }

    #[test]
    fn freequency_album_playback_actions_reflect_current_and_paused_state() {
        assert_eq!(album_play_action(false, false), (crate::widgets::controls::PLAY_ICON, "Play"));
        assert_eq!(album_play_action(false, true), (crate::widgets::controls::PLAY_ICON, "Play"));
        assert_eq!(album_play_action(true, false), ("rufin-media-playback-pause-symbolic", "Pause"));
        assert_eq!(album_play_action(true, true), (crate::widgets::controls::PLAY_ICON, "Resume"));
    }

    #[test]
    fn freequency_album_showcase_keeps_cover_inside_band() {
        for width in [240, 360, 520, 560, 760, 1200, 3440] {
            let layout = ShowcaseLayout::of(ShowcaseShape::Album, width);
            assert!(layout.cover_top > 0);
            assert!(layout.cover_top + layout.cover <= layout.band);
            assert!(layout.band >= 200);
        }
    }

    #[test]
    fn empty_summary_values_hide_the_icon_and_text() {
        assert!(!summary_value_is_visible(""));
        assert!(summary_value_is_visible("0"));
    }
}

pub fn album_external_links(shell: &Rc<CatalogUi>, album: &AlbumView) -> Option<gtk::Widget> {
    let settings = shell.settings.current.borrow();
    let source = library::source_entity_parts(&album.row.media_uri)
        .and_then(|(source_id, _, _)| shell.products.source.configuration(&source_id));
    detail_external_links(
        shell,
        rufin_core::detail_links::album_external_links(
            &shell.products.plugins,
            &settings.application.external_site_links,
            source.as_ref(),
            album,
        ),
        &album.row.media_uri,
        false,
    )
}

pub fn artist_external_links(
    shell: &Rc<CatalogUi>,
    artist: &ArtistView,
    album_artist: bool,
) -> Option<gtk::Widget> {
    let settings = shell.settings.current.borrow();
    let source = library::source_entity_parts(&artist.row.media_uri)
        .and_then(|(source_id, _, _)| shell.products.source.configuration(&source_id));
    detail_external_links(
        shell,
        rufin_core::detail_links::artist_external_links(
            &shell.products.plugins,
            &settings.application.external_site_links,
            source.as_ref(),
            artist,
        ),
        &artist.row.media_uri,
        album_artist,
    )
}

fn detail_external_links(
    shell: &Rc<CatalogUi>,
    links: Vec<rufin_core::detail_links::DetailLink>,
    media_uri: &str,
    album_artist: bool,
) -> Option<gtk::Widget> {
    let row = detail_external_link_row();
    for link in links {
        if let Some(url) = link.url {
            row.append(&detail_external_link_button(
                shell,
                &link.icon_name,
                &link.title,
                url,
            ));
        } else if let Some(button) = detail_source_button(shell, media_uri, album_artist) {
            row.append(&button);
        }
    }
    row.first_child().is_some().then(|| row.upcast())
}

fn detail_external_link_row() -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    row.add_css_class("detail-external-link-row");
    row
}

fn detail_external_link_button(
    shell: &Rc<CatalogUi>,
    icon_name: &str,
    label: &str,
    url: String,
) -> gtk::Button {
    let button = detail_link_button(&gtk::gio::ThemedIcon::new(icon_name).upcast(), label);
    connect_web_link(&button, shell.chrome.window.downgrade(), url);
    button
}

fn connect_web_link(
    button: &gtk::Button,
    window: glib::WeakRef<gtk::ApplicationWindow>,
    url: String,
) {
    button.connect_clicked(move |_| {
        if let Some(window) = window.upgrade() {
            open_web_link(&window, &url);
        }
    });
}

/// Opens `url` in the browser.
pub(crate) fn open_web_link(window: &gtk::ApplicationWindow, url: &str) {
    let launcher = gtk::UriLauncher::new(url);
    let window = window.clone();
    gtk::glib::spawn_future_local(async move {
        if let Err(error) = launcher.launch_future(Some(&window)).await {
            warn!(%error, "failed to open external detail link");
        }
    });
}

/// A link's button: its icon, or the picture of a plugin's site, told by its label.
fn detail_link_button(icon: &gtk::gio::Icon, label: &str) -> gtk::Button {
    let button = gtk::Button::new();
    button.add_css_class("icon-button");
    button.add_css_class("flat");
    button.add_css_class("circular");
    button.add_css_class("detail-external-link-button");
    button.set_tooltip_text(Some(&tr(label)));
    let image = gtk::Image::new();
    image.set_pixel_size(18);
    crate::widgets::controls::show_icon(&image, icon);
    button.set_child(Some(&image));
    button
}

fn detail_source_button(
    shell: &CatalogUi,
    media_uri: &str,
    album_artist: bool,
) -> Option<gtk::Button> {
    let (source_id, _, _) = library::source_entity_parts(media_uri)?;
    let source = shell.products.source.configuration(&source_id)?;
    let link = rufin_core::detail_links::source_link(&source, media_uri)?;
    let button = detail_link_button(
        &gtk::gio::ThemedIcon::new(&link.icon_name).upcast(),
        &link.title,
    );
    if let Some(uri) = link.url {
        connect_web_link(&button, shell.chrome.window.downgrade(), uri);
        return Some(button);
    }
    let source = shell.products.source.clone();
    let window = shell.chrome.window.downgrade();
    let media_uri = media_uri.to_owned();
    button.connect_clicked(move |button| {
        let Some(window) = window.upgrade() else {
            return;
        };
        button.set_sensitive(false);
        let button = button.downgrade();
        let receiver = source.collection_folder_uri(media_uri.clone(), album_artist);
        glib::spawn_future_local(async move {
            let result = async {
                let uri = receiver.recv().await.map_err(|error| error.to_string())??;
                crate::widgets::folder_launcher::open_folder_uri(&window, &uri).await
            }
            .await;
            if let Some(button) = button.upgrade() {
                button.set_sensitive(true);
            }
            if let Err(error) = result {
                warn!(%error, "failed to open source detail location");
            }
        });
    });
    Some(button)
}
