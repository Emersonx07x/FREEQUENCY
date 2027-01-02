use super::icons::*;
use crate::favorites::{favorite_icon_button, set_favorite_button_active};
use crate::ratings::RatingControl;
use crate::shell::shell::Shell;
use crate::widgets::interactions::add_widget_click;
use crate::widgets::media_drag::{MediaDragSource, install_compact_media_drag_source};
use crate::widgets::{
    artwork::ArtworkTile,
    detail_links::DetailLinkBinding,
    layout::{AllocationOwner, allocation_owner},
    localization::{bind_widget_accessible_label, bind_widget_tooltip},
    scale::{
        install_pointer_value_bubble_at, install_scale_fill_updates, install_value_bubble_dismissal,
        scale_value_at,
    },
    swipe::{SWIPE_ACTION_DISTANCE, SwipeAxis, install_touch_swipe},
};
use adw::prelude::*;
use gtk::glib;
use localization::{msgid, tr, tr_with};
use playback::{
    CurrentMediaId, PlaybackOutput, PlaybackView, QueueRepeatMode, RemoteOutput,
    RemoteOutputProtocol, TransportStatus,
};
use rufin_core::settings::layout::{DockInstrumentMemory, DockInstrumentMode};
use std::time::Duration;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
pub const BOTTOM_PLAYER_HEIGHT: i32 = 90;
const FREEQUENCY_FLOATING_PLAYER_HEIGHT: i32 = 100;
// A compact desktop dock must not stretch across an ultrawide screen.
// Reserve two rows without shrinking cover artwork or the transport buttons.
const FREEQUENCY_DOCK_MAX_WIDTH: i32 = 1200;
const FREEQUENCY_DOCK_HEIGHT: i32 = 120;
const FREEQUENCY_DOCK_MONITOR_WIDTH: i32 = 240;
const FREEQUENCY_DOCK_EQ_WIDTH: i32 = FREEQUENCY_DOCK_MONITOR_WIDTH;
const FREEQUENCY_FLOATING_PLAYER_MARGIN: i32 = 14;
const FREEQUENCY_FLOATING_PLAYER_BOTTOM_MARGIN: i32 = 10;
pub const BOTTOM_PLAYER_COVER_START_INSET: i32 = 12;
pub const BOTTOM_PLAYER_COVER_SIZE: i32 = 72;
pub const BOTTOM_PLAYER_EDGE_PADDING: i32 = 8;
pub const BOTTOM_PLAYER_HORIZONTAL_PADDING: i32 =
    BOTTOM_PLAYER_COVER_START_INSET - BOTTOM_PLAYER_EDGE_PADDING;
pub const BOTTOM_PLAYER_NOW_PLAYING_SPACING: i32 = 10;
// Six side buttons and the play button, with the same gap between all of them.
pub const BOTTOM_PLAYER_TRANSPORT_WIDTH: i32 = BOTTOM_PLAYER_SIDE_BUTTON_SIZE * 6
    + BOTTOM_PLAYER_PLAY_BUTTON_SIZE
    + BOTTOM_PLAYER_BUTTON_GAP * 6;
pub const BOTTOM_PLAYER_PROGRESS_WIDTH: i32 = 320;
pub const BOTTOM_PLAYER_PROGRESS_MIN_WIDTH: i32 = 140;
pub const BOTTOM_PLAYER_BUTTON_ROW_HEIGHT: i32 = 58;
pub const BOTTOM_PLAYER_SIDE_BUTTON_SIZE: i32 = 36;
pub const BOTTOM_PLAYER_PLAY_BUTTON_SIZE: i32 = 44;
const DOCK_PLAY_BUTTON_WIDTH: i32 = 52;
const DOCK_TRANSPORT_FRAME_HEIGHT: i32 = 52;
const DOCK_TRANSPORT_FRAME_INSET: i32 = 3;
// Keeps the refill ring, 4px outside the play button, inside the button row.
pub const BOTTOM_PLAYER_BUTTON_OFFSET_Y: f64 = 3.0;
pub const BOTTOM_PLAYER_BUTTON_GAP: i32 = 8;
pub const BOTTOM_PLAYER_WAVEFORM_HEIGHT: i32 = 24;
pub const BOTTOM_PLAYER_ACTION_BUTTON_SIZE: i32 = 32;
pub const BOTTOM_PLAYER_TITLE_MENU_BUTTON_SIZE: i32 = 18;
pub const BOTTOM_PLAYER_TITLE_ROW_HEIGHT: i32 = 20;
pub const BOTTOM_PLAYER_META_ROW_HEIGHT: i32 = 18;
pub const BOTTOM_PLAYER_ACTION_SPACING: i32 = 2;
pub const BOTTOM_PLAYER_ACTION_ROW_OFFSET_Y: i32 = 5;
pub const BOTTOM_PLAYER_RATING_WIDTH: i32 = 85;
pub const BOTTOM_PLAYER_RATING_HEIGHT: i32 = 24;
pub const BOTTOM_PLAYER_PROGRESS_SPACING: i32 = 6;
pub const BOTTOM_PLAYER_VOLUME_SPACING: i32 = BOTTOM_PLAYER_ACTION_SPACING;
pub const BOTTOM_PLAYER_VOLUME_SLOT_WIDTH: i32 = 95;
const FREEQUENCY_METER_SLOT_HEIGHT: i32 = 56;
pub const BOTTOM_PLAYER_VOLUME_SLOT_LAYOUT_WIDTH: i32 = BOTTOM_PLAYER_VOLUME_SLOT_WIDTH;
pub const OUTPUT_DISCOVERY_REFRESH_INTERVAL: Duration = Duration::from_secs(5);
pub const BOTTOM_PLAYER_IDENTITY_MIN_WIDTH: i32 = 120;
pub const BOTTOM_PLAYER_IDENTITY_COMPACT_MIN_WIDTH: i32 = BOTTOM_PLAYER_EDGE_PADDING * 2
    + BOTTOM_PLAYER_TRANSPORT_WIDTH
    + (BOTTOM_PLAYER_HORIZONTAL_PADDING
        + BOTTOM_PLAYER_COVER_SIZE
        + BOTTOM_PLAYER_NOW_PLAYING_SPACING
        + BOTTOM_PLAYER_IDENTITY_MIN_WIDTH)
        * 2;
pub const BOTTOM_PLAYER_VOLUME_GROUP_MIN_WIDTH: i32 = BOTTOM_PLAYER_ACTION_BUTTON_SIZE * 6
    + BOTTOM_PLAYER_VOLUME_SPACING * 6
    + BOTTOM_PLAYER_VOLUME_SLOT_LAYOUT_WIDTH;
pub const BOTTOM_PLAYER_ACTIONS_COMPACT_MIN_WIDTH: i32 = BOTTOM_PLAYER_EDGE_PADDING * 2
    + BOTTOM_PLAYER_TRANSPORT_WIDTH
    + BOTTOM_PLAYER_VOLUME_GROUP_MIN_WIDTH * 2;
pub const BOTTOM_PLAYER_COMPACT_MIN_WIDTH: i32 =
    if BOTTOM_PLAYER_IDENTITY_COMPACT_MIN_WIDTH > BOTTOM_PLAYER_ACTIONS_COMPACT_MIN_WIDTH {
        BOTTOM_PLAYER_IDENTITY_COMPACT_MIN_WIDTH
    } else {
        BOTTOM_PLAYER_ACTIONS_COMPACT_MIN_WIDTH
    };
/// Below this width the bar uses its narrow layouts.
pub const BOTTOM_PLAYER_NARROW_WIDTH: i32 = BOTTOM_PLAYER_COMPACT_MIN_WIDTH;
/// Shuffle, previous, play, next and repeat.
pub const BOTTOM_PLAYER_CONTROLS_TRANSPORT_WIDTH: i32 = BOTTOM_PLAYER_SIDE_BUTTON_SIZE * 4
    + BOTTOM_PLAYER_PLAY_BUTTON_SIZE
    + BOTTOM_PLAYER_BUTTON_GAP * 4;
/// The strip's button row: just tall enough for the play button.
const BOTTOM_PLAYER_STRIP_ROW_HEIGHT: i32 = BOTTOM_PLAYER_PLAY_BUTTON_SIZE;
/// The strip: the seek bar over one row of buttons.
pub const BOTTOM_PLAYER_STRIP_HEIGHT: i32 =
    BOTTOM_PLAYER_WAVEFORM_HEIGHT + 3 + BOTTOM_PLAYER_STRIP_ROW_HEIGHT + 4;
/// Volume and favorite beside the controls layout's seek bar, small enough to keep its height.
const BOTTOM_PLAYER_SEEK_BUTTON_SIZE: i32 = 28;
/// The narrowest seek bar the controls layout keeps beside its buttons.
const BOTTOM_PLAYER_CONTROLS_SEEK_MIN_WIDTH: i32 = 60;
/// The slider the narrow layouts' volume button opens.
const BOTTOM_PLAYER_VOLUME_POPOVER_HEIGHT: i32 = 120;
/// Volume, previous, play, next and favorite in the compact layout.
const BOTTOM_PLAYER_COMPACT_TRANSPORT_WIDTH: i32 = BOTTOM_PLAYER_SIDE_BUTTON_SIZE * 4
    + BOTTOM_PLAYER_PLAY_BUTTON_SIZE
    + BOTTOM_PLAYER_BUTTON_GAP * 4;
/// The compact layout centers its buttons on the cover.
const BOTTOM_PLAYER_COMPACT_BUTTON_CENTER_Y: f64 = BOTTOM_PLAYER_BUTTON_ROW_HEIGHT as f64 / 2.0;
/// The narrowest bar: five transport buttons over the seek bar.
pub const BOTTOM_PLAYER_CONTROLS_MIN_WIDTH: i32 =
    BOTTOM_PLAYER_EDGE_PADDING * 2 + BOTTOM_PLAYER_CONTROLS_TRANSPORT_WIDTH;
const BOTTOM_PLAYER_PROGRESS_CENTER_PERCENT: i32 = 95;
const BOTTOM_PLAYER_LAYOUT_COLUMNS: i32 = 3;
pub const VOLUME_PERSIST_DELAY: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BottomPlayerLayout {
    /// The desktop row: what is playing, the transport over the seek bar, and the actions.
    Desktop,
    /// Narrow windows, such as phones: what is playing beside previous, play and next, with a thin
    /// seek bar along the top edge. The other controls stay in the fullscreen player.
    Compact,
    /// The tall mini player, and narrow windows under the fullscreen player: the transport over
    /// the seek bar, with volume and favorite at its ends. The fullscreen player shows the cover.
    Controls,
    /// The thinnest bar, for short mini players: the plain seek bar over volume, previous, play,
    /// next and repeat.
    Strip,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BottomPlayerActions {
    Volume,
    Favorite,
    Queue,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct DockPanels {
    monitor: bool,
    equalizer: bool,
}

impl DockPanels {
    fn from_memory(memory: DockInstrumentMemory) -> (Self, Self) {
        let requested = Self {
            monitor: memory.monitor != DockInstrumentMode::Closed,
            equalizer: memory.equalizer != DockInstrumentMode::Closed,
        };
        let expanded = Self {
            monitor: memory.monitor == DockInstrumentMode::Expanded,
            equalizer: memory.equalizer == DockInstrumentMode::Expanded,
        };
        (requested, expanded)
    }

    #[cfg(test)]
    fn with(self, equalizer: bool, enabled: bool) -> Self {
        if equalizer {
            Self { equalizer: enabled, ..self }
        } else {
            Self { monitor: enabled, ..self }
        }
    }

    fn contains(self, equalizer: bool) -> bool {
        if equalizer { self.equalizer } else { self.monitor }
    }

    fn intersection(self, other: Self) -> Self {
        Self {
            monitor: self.monitor && other.monitor,
            equalizer: self.equalizer && other.equalizer,
        }
    }

    fn union(self, other: Self) -> Self {
        Self { monitor: self.monitor || other.monitor, equalizer: self.equalizer || other.equalizer }
    }

    fn without(self, other: Self) -> Self {
        Self {
            monitor: self.monitor && !other.monitor,
            equalizer: self.equalizer && !other.equalizer,
        }
    }

    fn width(self) -> i32 {
        (if self.monitor { FREEQUENCY_DOCK_MONITOR_WIDTH } else { 0 })
            + if self.equalizer { FREEQUENCY_DOCK_EQ_WIDTH } else { 0 }
    }
}

/// Density is an internal presentation policy, not a separate preference or
/// layout tree. The existing desktop and compact transport hosts are reused.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum DockDensity {
    Complete,
    Balanced,
    Compact,
    Essential,
}

impl DockDensity {
    fn for_core(width: i32) -> Self {
        if width >= BOTTOM_PLAYER_NARROW_WIDTH + 120 {
            Self::Complete
        } else if width >= BOTTOM_PLAYER_NARROW_WIDTH {
            Self::Balanced
        } else if width >= 600 {
            Self::Compact
        } else {
            Self::Essential
        }
    }

    fn identity_spacing(self) -> i32 {
        match self {
            Self::Complete => BOTTOM_PLAYER_NOW_PLAYING_SPACING,
            Self::Balanced => 8,
            Self::Compact => 6,
            Self::Essential => 4,
        }
    }

    fn shows_album(self, live: bool) -> bool {
        live || self != Self::Essential
    }
}

pub struct PlayerControls {
    pub root: AllocationOwner,
    pub width: Cell<i32>,
    pub(crate) height: Cell<i32>,
    /// Logical start/end reservations computed from the current shell panes.
    pub(crate) library_insets: Cell<(i32, i32)>,
    /// Width of the core after both sidebar and floating dock reservations.
    dock_width: Cell<i32>,
    dock_density: Cell<Option<DockDensity>>,
    dock_core: gtk::Box,
    dock_monitor: gtk::Overlay,
    dock_monitor_body: gtk::Box,
    dock_monitor_button: gtk::Button,
    dock_monitor_expand: gtk::Button,
    dock_monitor_host: gtk::ScrolledWindow,
    dock_equalizer: gtk::Overlay,
    dock_eq_host: gtk::ScrolledWindow,
    dock_eq_compact: gtk::Box,
    dock_spectrum_home: gtk::Box,
    dock_float_hosts: [gtk::ScrolledWindow; 2],
    dock_float_bodies: [gtk::Box; 2],
    dock_details: [gtk::Box; 2],
    dock_detail_requested: Cell<DockPanels>,
    dock_eq_button: gtk::Button,
    dock_right_tools: gtk::Box,
    dock_eq_expand: gtk::Button,
    dock_expanded_visible: Cell<DockPanels>,
    dock_popovers: [RefCell<Option<gtk::Popover>>; 2],
    // Queue and physical output keep their original content and lifecycle.
    dock_aux_popovers: [RefCell<Option<glib::WeakRef<gtk::Popover>>>; 2],
    dock_reflow_queued: Cell<bool>,
    dock_visible: Cell<DockPanels>,
    dock_meter_sync: RefCell<Option<Rc<dyn Fn()>>>,
    dock_eq_refresh: RefCell<Option<Rc<dyn Fn()>>>,
    /// The bar's own controls, over the backdrop: what the fullscreen player's idle fade dims.
    pub bar: gtk::Box,
    /// The fullscreen player's background behind the bar.
    pub backdrop: crate::player::fullscreen_background::FullscreenBackground,
    edge: gtk::Overlay,
    pub layout: Cell<BottomPlayerLayout>,
    pub cover: ArtworkTile,
    pub title: gtk::Label,
    pub menu_button: gtk::Button,
    pub video_toggle: gtk::ToggleButton,
    pub artist: gtk::Label,
    pub artist_links: RefCell<Option<DetailLinkBinding>>,
    artist_fade: crate::widgets::edge_fade::TextFade,
    pub album: gtk::Label,
    pub album_links: RefCell<Option<DetailLinkBinding>>,
    album_fade: crate::widgets::edge_fade::TextFade,
    album_slide: gtk::ScrolledWindow,
    /// Live, at the end of the last row.
    live: gtk::Label,
    station_icon: gtk::Image,
    /// A radio station plays.
    live_stream: Cell<bool>,
    radio_status: gtk::Label,
    pub now_playing_wall: gtk::Box,
    /// What is playing: the cover and its text.
    now_playing: gtk::Box,
    identity_actions: gtk::Box,
    format_badge: gtk::Label,
    /// Holds the fullscreen player's Close and Lyrics, in the place of what is playing.
    view_seat: gtk::Box,
    pub left_slot: gtk::Overlay,
    pub right_slot: gtk::Overlay,
    pub transport: gtk::Box,
    pub transport_slot: gtk::Box,
    pub transport_buttons: gtk::Fixed,
    transport_cluster: gtk::Box,
    pub mix_button: gtk::Button,
    pub previous_button: gtk::Button,
    pub play_button: gtk::Button,
    pub play_icon: gtk::Image,
    pub play_ring: crate::player::refill_ring::RefillRing,
    pub next_button: gtk::Button,
    pub shuffle_button: gtk::Button,
    pub repeat_button: gtk::Button,
    pub dj_button: gtk::Button,
    pub queue_button: gtk::Button,
    /// Library queue access, independent of the fullscreen player controls.
    pub(super) library_queue_button: gtk::Button,
    pub favorite_button: gtk::Button,
    pub rating: RatingControl,
    pub progress_row: gtk::Box,
    pub elapsed: gtk::Label,
    pub progress_stack: gtk::Stack,
    pub progress: gtk::Scale,
    pub waveform: WaveformSeekBar,
    seek_hover: SeekHover,
    pub waveform_key: RefCell<Option<CurrentMediaId>>,
    pub waveform_peaks: RefCell<Option<Arc<Vec<f64>>>>,
    pub duration: gtk::Label,
    pub actions: gtk::Overlay,
    pub action_buttons: gtk::Box,
    pub mute_button: gtk::Button,
    pub mute_icon: gtk::Image,
    pub mute_icon_state: Rc<Cell<VolumeIcon>>,
    pub volume_group: gtk::Box,
    pub volume_slot: gtk::Overlay,
    pub volume_button: gtk::MenuButton,
    pub volume_button_icon: gtk::Image,
    pub volume_popover_box: gtk::Box,
    pub volume: gtk::Scale,
    volume_preview: gtk::Popover,
    pub sleep_timer: Rc<crate::player::sleep_timer::SleepTimerControl>,
    pub settings_button: gtk::MenuButton,
    pub quick_equalizer_button: gtk::MenuButton,
    pub local_output_button: gtk::Button,
    pub output_button: gtk::Button,
    pub output_icon: gtk::Image,
}

pub struct NowPlayingControls {
    pub root: gtk::Box,
    pub identity_actions: gtk::Box,
    pub format_badge: gtk::Label,
    pub cover: ArtworkTile,
    pub title: gtk::Label,
    pub menu_button: gtk::Button,
    pub video_toggle: gtk::ToggleButton,
    pub artist: gtk::Label,
    artist_fade: crate::widgets::edge_fade::TextFade,
    pub album: gtk::Label,
    album_fade: crate::widgets::edge_fade::TextFade,
    album_slide: gtk::ScrolledWindow,
    live: gtk::Label,
    station_icon: gtk::Image,
}

pub struct TransportControls {
    pub root: gtk::Box,
    pub buttons: gtk::Fixed,
    transport_cluster: gtk::Box,
    pub mix_button: gtk::Button,
    pub previous_button: gtk::Button,
    pub play_button: gtk::Button,
    pub play_icon: gtk::Image,
    pub play_ring: crate::player::refill_ring::RefillRing,
    pub next_button: gtk::Button,
    pub shuffle_button: gtk::Button,
    pub repeat_button: gtk::Button,
    pub dj_button: gtk::Button,
    pub progress_row: gtk::Box,
    pub elapsed: gtk::Label,
    pub progress_stack: gtk::Stack,
    pub progress: gtk::Scale,
    pub waveform: WaveformSeekBar,
    seek_hover: SeekHover,
    pub duration: gtk::Label,
}

struct SeekHover {
    popover: gtk::Popover,
    frame: gtk::Picture,
    time: gtk::Label,
    lyrics: gtk::Label,
}

pub struct PlayerActionControls {
    pub root: gtk::Overlay,
    pub buttons: gtk::Box,
    pub queue_button: gtk::Button,
    pub favorite_button: gtk::Button,
    pub rating: RatingControl,
    pub mute_button: gtk::Button,
    pub mute_icon: gtk::Image,
    pub mute_icon_state: Rc<Cell<VolumeIcon>>,
    pub volume_group: gtk::Box,
    pub volume_slot: gtk::Overlay,
    pub volume_button: gtk::MenuButton,
    pub volume_button_icon: gtk::Image,
    pub volume_popover_box: gtk::Box,
    pub volume: gtk::Scale,
    volume_preview: gtk::Popover,
    pub sleep_timer: Rc<crate::player::sleep_timer::SleepTimerControl>,
    pub settings_button: gtk::MenuButton,
    pub quick_equalizer_button: gtk::MenuButton,
    pub local_output_button: gtk::Button,
    pub output_button: gtk::Button,
    pub output_icon: gtk::Image,
}

#[derive(Clone)]
pub struct WaveformSeekBar {
    pub area: gtk::DrawingArea,
    pub peaks: Rc<RefCell<Vec<f64>>>,
    pub position: Rc<Cell<f64>>,
    cached_bars: Rc<RefCell<Option<(u32, Vec<f64>)>>>,
}

impl WaveformSeekBar {
    pub fn new() -> Self {
        let area = gtk::DrawingArea::new();
        area.add_css_class("player-waveform");
        area.set_content_width(BOTTOM_PLAYER_PROGRESS_WIDTH);
        area.set_content_height(BOTTOM_PLAYER_WAVEFORM_HEIGHT);
        area.set_width_request(BOTTOM_PLAYER_PROGRESS_WIDTH);
        area.set_focusable(true);
        area.set_valign(gtk::Align::Center);
        let seek_label = localization::tr(msgid("Seek playback"));
        area.update_property(&[
            gtk::accessible::Property::Label(&seek_label),
            gtk::accessible::Property::ValueMin(0.0),
            gtk::accessible::Property::ValueMax(1.0),
            gtk::accessible::Property::ValueNow(0.0),
        ]);

        let peaks = Rc::new(RefCell::new(Vec::new()));
        let position = Rc::new(Cell::new(0.0));
        let hover_position = Rc::new(Cell::new(None));
        let cached_bars = Rc::new(RefCell::new(None::<(u32, Vec<f64>)>));
        let draw_bars = Rc::clone(&cached_bars);
        let draw_peaks = Rc::clone(&peaks);
        let draw_position = Rc::clone(&position);
        let draw_hover_position = Rc::clone(&hover_position);
        area.set_draw_func(move |area, context, width, height| {
            // The normalized outline depends only on its samples and the number of bars,
            // not on playback position, hover, theme, or the widget's height.
            let count = waveform_bar_count(width);
            let mut cached = draw_bars.borrow_mut();
            if cached.as_ref().is_none_or(|(previous, _)| *previous != count) {
                let bars = rufin_core::runtime::waveform_bars(draw_peaks.borrow().clone(), count);
                *cached = Some((count, bars));
            }
            if let Some((_, bars)) = cached.as_ref() {
                draw_waveform_seekbar(
                    area, context, width, height, bars,
                    draw_position.get(), draw_hover_position.get(),
                );
            }
        });

        let motion = gtk::EventControllerMotion::new();
        let motion_area = area.downgrade();
        let motion_hover = Rc::clone(&hover_position);
        motion.connect_motion(move |_, x, _| {
            if let Some(area) = motion_area.upgrade() {
                motion_hover.set(Some(waveform_fraction_for_x(&area, x)));
                area.queue_draw();
            }
        });
        let leave_area = area.downgrade();
        let leave_hover = Rc::clone(&hover_position);
        motion.connect_leave(move |_| {
            leave_hover.set(None);
            if let Some(area) = leave_area.upgrade() {
                area.queue_draw();
            }
        });
        area.add_controller(motion);

        Self {
            area,
            peaks,
            position,
            cached_bars,
        }
    }

    pub fn widget(&self) -> &gtk::DrawingArea {
        &self.area
    }

    pub fn set_peaks(&self, peaks: Option<&[f64]>) {
        let next = peaks.map(<[f64]>::to_vec).unwrap_or_default();
        *self.peaks.borrow_mut() = next;
        self.cached_bars.borrow_mut().take();
        if self.area.is_mapped() {
            self.area.queue_draw();
        }
    }

    pub fn set_position_fraction(&self, position: f64) {
        let position = position.clamp(0.0, 1.0);
        if self.position.replace(position) == position {
            return;
        }
        self.area
            .update_property(&[gtk::accessible::Property::ValueNow(position)]);
        if self.area.is_mapped() {
            self.area.queue_draw();
        }
    }

    pub fn connect_seek<F, C>(&self, seek: F, commit: C)
    where
        F: Fn(f64) + 'static,
        C: Fn() + 'static,
    {
        let seek = Rc::new(seek);
        let commit = Rc::new(commit);

        let click = gtk::GestureClick::new();
        click.set_button(1);
        let click_area = self.area.clone();
        let click_seek = Rc::clone(&seek);
        click.connect_pressed(move |_, _, x, _| {
            click_area.grab_focus();
            click_seek(waveform_fraction_for_x(&click_area, x));
        });
        self.area.add_controller(click);

        let drag = gtk::GestureDrag::new();
        drag.set_button(1);
        let drag_area = self.area.clone();
        let drag_seek = Rc::clone(&seek);
        drag.connect_drag_begin(move |gesture, x, _| {
            gesture.set_state(gtk::EventSequenceState::Claimed);
            drag_area.grab_focus();
            drag_seek(waveform_fraction_for_x(&drag_area, x));
        });
        let drag_area = self.area.clone();
        let drag_seek = Rc::clone(&seek);
        drag.connect_drag_update(move |gesture, x_offset, _| {
            let Some((start_x, _)) = gesture.start_point() else {
                return;
            };
            gesture.set_state(gtk::EventSequenceState::Claimed);
            drag_seek(waveform_fraction_for_x(&drag_area, start_x + x_offset));
        });
        self.area.add_controller(drag);

        let key = gtk::EventControllerKey::new();
        let key_position = Rc::clone(&self.position);
        let key_seek = Rc::clone(&seek);
        let key_commit = Rc::clone(&commit);
        key.connect_key_pressed(move |_, key, _, _| {
            let delta = match key {
                gtk::gdk::Key::Left => -0.02,
                gtk::gdk::Key::Right => 0.02,
                _ => return glib::Propagation::Proceed,
            };
            key_seek((key_position.get() + delta).clamp(0.0, 1.0));
            key_commit();
            glib::Propagation::Stop
        });
        self.area.add_controller(key);
    }
}

pub fn waveform_fraction_for_x(area: &gtk::DrawingArea, x: f64) -> f64 {
    let width = f64::from(area.width()).max(1.0);
    let fraction = (x / width).clamp(0.0, 1.0);
    if area.direction() == gtk::TextDirection::Rtl {
        1.0 - fraction
    } else {
        fraction
    }
}

fn waveform_bar_count(width: i32) -> u32 {
    ((f64::from(width.max(0)) + 2.0) / 4.0).floor().max(1.0) as u32
}

fn draw_waveform_seekbar(
    area: &gtk::DrawingArea,
    context: &gtk::cairo::Context,
    width: i32,
    height: i32,
    bars: &[f64],
    position: f64,
    hover_position: Option<f64>,
) {
    let width = f64::from(width.max(0));
    let height = f64::from(height.max(0));
    if width <= 0.0 || height <= 0.0 {
        return;
    }

    let is_rtl = area.direction() == gtk::TextDirection::Rtl;
    let position = visual_waveform_fraction(position, is_rtl) * width;
    let hover_position =
        hover_position.map(|value| visual_waveform_fraction(value, is_rtl) * width);
    let color = area.color();
    let center_y = height / 2.0;
    let bar_width = 2.0;
    let gap = 2.0;
    let block = bar_width + gap;
    if bars.is_empty() {
        set_waveform_source(context, &color, 0.32);
        context.rectangle(0.0, center_y - 1.0, width, 2.0);
        let _ = context.fill();
        return;
    }

    for (index, amplitude) in bars.iter().copied().enumerate() {
        let bar_height = (amplitude * height * 0.86).clamp(2.0, height);
        let x = index as f64 * block;
        let center_x = x + bar_width / 2.0;
        let opacity = waveform_bar_opacity(center_x, position, hover_position, is_rtl);
        set_waveform_source(context, &color, opacity);
        context.rectangle(x, center_y - bar_height / 2.0, bar_width, bar_height);
        let _ = context.fill();
    }
}

pub fn visual_waveform_fraction(value: f64, is_rtl: bool) -> f64 {
    let value = value.clamp(0.0, 1.0);
    if is_rtl { 1.0 - value } else { value }
}

pub fn waveform_bar_opacity(
    x: f64,
    position: f64,
    hover_position: Option<f64>,
    is_rtl: bool,
) -> f64 {
    if let Some(hover_position) = hover_position {
        let start = position.min(hover_position);
        let end = position.max(hover_position);
        if (start..=end).contains(&x) {
            return 0.58;
        }
    }
    if (!is_rtl && x <= position) || (is_rtl && x >= position) {
        1.0
    } else {
        0.28
    }
}

pub fn set_waveform_source(context: &gtk::cairo::Context, color: &gtk::gdk::RGBA, opacity: f64) {
    context.set_source_rgba(
        f64::from(color.red()),
        f64::from(color.green()),
        f64::from(color.blue()),
        f64::from(color.alpha()) * opacity,
    );
}

pub fn build_bottom_player(
    visualizer: &crate::player::visualizer::Visualizer,
    dock_spectrum: &crate::player::visualizer::Visualizer,
) -> PlayerControls {
    let resource = "player/bottom.ui";
    let builder = crate::ui_resource::builder(resource);
    crate::objects!(builder, resource, {
        root: gtk::Box,
        now_playing_wall: gtk::Box,
        view_seat: gtk::Box,
        transport_slot: gtk::Box,
    });
    view_seat.set_margin_start(BOTTOM_PLAYER_HORIZONTAL_PADDING);
    root.set_height_request(BOTTOM_PLAYER_HEIGHT);
    transport_slot.set_width_request(BOTTOM_PLAYER_TRANSPORT_WIDTH);

    let NowPlayingControls {
        root: now_playing,
        identity_actions,
        format_badge,
        cover,
        title: track_title,
        menu_button,
        video_toggle,
        artist,
        artist_fade,
        album,
        album_fade,
        album_slide,
        live,
        station_icon,
    } = build_now_playing_controls(&builder, resource);

    let TransportControls {
        root: transport,
        buttons: transport_buttons,
        transport_cluster,
        mix_button,
        previous_button,
        play_button,
        play_icon,
        play_ring,
        next_button,
        shuffle_button,
        repeat_button,
        dj_button,
        progress_row,
        elapsed,
        progress_stack,
        progress,
        waveform,
        seek_hover,
        duration,
    } = build_transport_controls(&builder, resource);

    // Radio is a third presentation of the same progress surface, never a seek control.
    let radio_status = gtk::Label::builder()
        .single_line_mode(true)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .max_width_chars(1)
        .hexpand(true)
        .can_target(false)
        .focusable(false)
        .build();
    radio_status.add_css_class("freequency-radio-status");
    progress_stack.add_named(&radio_status, Some("radio-status"));

    now_playing_wall.append(&now_playing);
    now_playing_wall.append(&view_seat);

    let PlayerActionControls {
        root: actions,
        buttons: action_buttons,
        queue_button,
        favorite_button,
        rating,
        mute_button,
        mute_icon,
        mute_icon_state,
        volume_group,
        volume_slot,
        volume_button,
        volume_button_icon,
        volume_popover_box,
        volume,
        volume_preview,
        sleep_timer,
        settings_button,
        quick_equalizer_button,
        local_output_button,
        output_button,
        output_icon,
    } = build_player_action_controls(&builder, resource);
    let left_slot = bottom_player_allocated_slot(&now_playing_wall, 1, 1);
    left_slot.set_hexpand(true);
    left_slot.set_halign(gtk::Align::Fill);
    left_slot.set_valign(gtk::Align::Fill);
    let right_slot = bottom_player_allocated_slot(&actions, 1, 1);
    right_slot.set_hexpand(true);
    right_slot.set_halign(gtk::Align::Fill);
    right_slot.set_valign(gtk::Align::Fill);

    transport_slot.append(&transport);

    // The legacy layouts keep progress inside transport. The desktop dock can
    // move the very same progress row below this full-width control row.
    let controls_row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    controls_row.set_hexpand(true);
    controls_row.set_vexpand(true);
    controls_row.append(&left_slot);
    controls_row.append(&transport_slot);
    controls_row.append(&right_slot);
    let dock_core = gtk::Box::new(gtk::Orientation::Vertical, 0);
    dock_core.add_css_class("freequency-dock-core");
    dock_core.set_hexpand(true);
    dock_core.set_vexpand(true);
    dock_core.append(&controls_row);

    let dock_monitor_button = gtk::Button::with_label("dB");
    dock_monitor_button.add_css_class("flat");
    dock_monitor_button.add_css_class("freequency-dock-toggle");
    dock_monitor_button.set_size_request(BOTTOM_PLAYER_ACTION_BUTTON_SIZE, BOTTOM_PLAYER_ACTION_BUTTON_SIZE);
    dock_monitor_button.set_valign(gtk::Align::Center);
    dock_monitor_button.set_visible(false);
    bind_widget_tooltip(&dock_monitor_button, msgid("Show/hide audio monitoring"));
    bind_widget_accessible_label(&dock_monitor_button, msgid("Show/hide audio monitoring"));
    let library_queue_button = fullscreen_queue_button("Queue");
    library_queue_button.add_css_class("freequency-dock-toggle");
    library_queue_button.set_size_request(BOTTOM_PLAYER_ACTION_BUTTON_SIZE, BOTTOM_PLAYER_ACTION_BUTTON_SIZE);
    library_queue_button.set_visible(false);
    // Keep Queue and monitoring in one narrow column, even with the monitor expanded.
    let left_tools = gtk::Box::new(gtk::Orientation::Vertical, 2);
    left_tools.set_valign(gtk::Align::Center);
    left_tools.append(&library_queue_button);
    left_tools.append(&dock_monitor_button);
    now_playing_wall.prepend(&left_tools);
    let dock_eq_button = gtk::Button::from_icon_name("rufin-sliders-vertical-symbolic");
    dock_eq_button.add_css_class("flat");
    dock_eq_button.add_css_class("freequency-dock-toggle");
    dock_eq_button.set_size_request(BOTTOM_PLAYER_ACTION_BUTTON_SIZE, BOTTOM_PLAYER_ACTION_BUTTON_SIZE);
    dock_eq_button.set_valign(gtk::Align::Center);
    dock_eq_button.set_visible(false);
    bind_widget_tooltip(&dock_eq_button, msgid("Show/hide equalizer"));
    bind_widget_accessible_label(&dock_eq_button, msgid("Show/hide equalizer"));
    // Mirror the left Queue/dB column. In the desktop dock the headphone
    // button joins it; legacy layouts keep their original volume group.
    let dock_right_tools = gtk::Box::new(gtk::Orientation::Vertical, 2);
    dock_right_tools.set_valign(gtk::Align::Center);
    dock_right_tools.set_visible(false);
    dock_right_tools.append(&dock_eq_button);
    volume_group.append(&dock_right_tools);

    let dock_monitor_content = gtk::Box::new(gtk::Orientation::Vertical, 4);
    dock_monitor_content.add_css_class("freequency-dock-monitor");
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    let monitor_title = gtk::Label::new(Some("dB"));
    monitor_title.set_tooltip_text(Some(&tr(msgid("Audio monitoring"))));
    monitor_title.add_css_class("heading");
    monitor_title.set_xalign(0.0);
    monitor_title.set_hexpand(true);
    let dock_monitor_expand = dock_expand_button(false);
    header.append(&dock_monitor_expand);
    header.append(&monitor_title);
    dock_monitor_content.append(&header);
    let dock_monitor_body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    dock_monitor_body.set_vexpand(true);
    dock_monitor_body.set_valign(gtk::Align::Center);
    dock_monitor_content.append(&dock_monitor_body);
    let monitor_scroll = dock_panel_scroller();
    monitor_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Never);
    monitor_scroll.set_child(Some(&dock_monitor_content));
    let dock_monitor = bottom_player_allocated_slot(&monitor_scroll, FREEQUENCY_DOCK_MONITOR_WIDTH, 1);
    dock_monitor.set_hexpand(false);
    dock_monitor.set_visible(false);
    let dock_eq_host = dock_panel_scroller();
    dock_eq_host.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Never);
    let dock_eq_compact = gtk::Box::new(gtk::Orientation::Vertical, 0);
    dock_eq_host.set_child(Some(&dock_eq_compact));
    let dock_details = std::array::from_fn(|_| {
        let detail = gtk::Box::new(gtk::Orientation::Vertical, 0);
        detail.set_vexpand(true);
        detail.set_visible(false);
        detail
    });
    let dock_float_bodies = std::array::from_fn(|index| {
        let body = gtk::Box::new(gtk::Orientation::Vertical, 4);
        body.append(&dock_details[index]);
        body
    });
    let dock_float_hosts = std::array::from_fn(|index| {
        let host = dock_panel_scroller();
        host.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Never);
        host.set_child(Some(&dock_float_bodies[index]));
        host
    });
    let dock_eq_expand = dock_expand_button(true);
    let dock_equalizer = bottom_player_allocated_slot(&dock_eq_host, FREEQUENCY_DOCK_EQ_WIDTH, 1);
    dock_equalizer.set_hexpand(false);
    dock_equalizer.set_visible(false);

    root.append(&dock_monitor);
    root.append(&dock_core);
    root.append(&dock_equalizer);
    // Bottom-player topology follows the real allocation. Applying it during GTK's tentative
    // height-for-width measurement lets a provisional width and the allocated width alternate,
    // continuously invalidating the shell layout.
    // The compact layout lays its seek bar over the top edge.
    let edge = gtk::Overlay::new();
    edge.set_hexpand(true);
    edge.set_valign(gtk::Align::End);
    let backdrop = crate::player::fullscreen_background::FullscreenBackground::new();
    backdrop.set_visible(false);
    let layers = gtk::Overlay::new();
    layers.set_child(Some(&backdrop));
    // The fullscreen player's visualizer, its part behind the bar's controls.
    layers.add_overlay(visualizer);
    layers.set_measure_overlay(visualizer, false);
    layers.add_overlay(&root);
    layers.set_measure_overlay(&root, true);
    let surface = gtk::Box::new(gtk::Orientation::Vertical, 0);
    surface.append(dock_spectrum);
    surface.append(&layers);
    edge.set_child(Some(&surface));
    let allocation_root = allocation_owner(&edge, |_, _| {});

    PlayerControls {
        root: allocation_root,
        width: Cell::new(0),
        height: Cell::new(0),
        library_insets: Cell::new((0, 0)),
        dock_width: Cell::new(0),
        dock_density: Cell::new(None),
        dock_core,
        dock_monitor,
        dock_monitor_body,
        dock_monitor_button,
        dock_monitor_expand,
        dock_monitor_host: monitor_scroll,
        dock_equalizer,
        dock_eq_host,
        dock_eq_compact,
        dock_spectrum_home: surface,
        dock_float_hosts,
        dock_float_bodies,
        dock_details,
        dock_detail_requested: Cell::new(DockPanels::default()),
        dock_eq_button,
        dock_right_tools,
        dock_eq_expand,
        dock_expanded_visible: Cell::new(DockPanels::default()),
        dock_popovers: [RefCell::new(None), RefCell::new(None)],
        dock_aux_popovers: [RefCell::new(None), RefCell::new(None)],
        dock_reflow_queued: Cell::new(false),
        dock_visible: Cell::new(DockPanels::default()),
        dock_meter_sync: RefCell::new(None),
        dock_eq_refresh: RefCell::new(None),
        bar: root.clone(),
        backdrop,
        edge,
        layout: Cell::new(BottomPlayerLayout::Desktop),
        cover,
        title: track_title,
        menu_button,
        video_toggle,
        artist,
        artist_links: RefCell::new(None),
        artist_fade,
        album,
        album_links: RefCell::new(None),
        album_fade,
        album_slide,
        live,
        station_icon,
        live_stream: Cell::new(false),
        radio_status,
        now_playing_wall,
        now_playing,
        identity_actions,
        format_badge,
        view_seat,
        left_slot,
        right_slot,
        transport,
        transport_slot,
        transport_buttons,
        transport_cluster,
        mix_button,
        previous_button,
        play_button,
        play_icon,
        play_ring,
        next_button,
        shuffle_button,
        repeat_button,
        dj_button,
        queue_button,
        library_queue_button,
        favorite_button,
        rating,
        progress_row,
        elapsed,
        progress_stack,
        progress,
        waveform,
        seek_hover,
        waveform_key: RefCell::new(None),
        waveform_peaks: RefCell::new(None),
        duration,
        actions,
        action_buttons,
        mute_button,
        mute_icon,
        mute_icon_state,
        volume_group,
        volume_slot,
        volume_button,
        volume_button_icon,
        volume_popover_box,
        volume,
        volume_preview,
        sleep_timer,
        settings_button,
        quick_equalizer_button,
        local_output_button,
        output_button,
        output_icon,
    }
}

pub fn build_now_playing_controls(builder: &gtk::Builder, resource: &str) -> NowPlayingControls {
    crate::objects!(builder, resource, {
        now_playing: gtk::Box,
        identity: gtk::Box,
        title_row: gtk::Box,
        title_slide: gtk::ScrolledWindow, title_viewport: gtk::Viewport,
        artist_slide: gtk::ScrolledWindow, artist_viewport: gtk::Viewport,
        artist_fade: crate::widgets::edge_fade::TextFade,
        album_slide: gtk::ScrolledWindow, album_viewport: gtk::Viewport,
        album_fade: crate::widgets::edge_fade::TextFade,
        title: gtk::Label,
        menu_button: gtk::Button,
        video_toggle: gtk::ToggleButton,
        artist: gtk::Label,
        album: gtk::Label,
        live: gtk::Label,
        station_icon: gtk::Image,
    });
    now_playing.set_spacing(BOTTOM_PLAYER_NOW_PLAYING_SPACING);
    now_playing.set_margin_start(BOTTOM_PLAYER_HORIZONTAL_PADDING);

    let cover = ArtworkTile::new(BOTTOM_PLAYER_COVER_SIZE);
    cover.set_widest(rufin_core::settings::presentation::BAR_VIDEO_WIDEST);
    cover.widget().set_valign(gtk::Align::Center);
    cover.area.set_cursor_from_name(Some("pointer"));
    let cover_label = tr("Open fullscreen player");
    cover.area.set_tooltip_text(Some(&cover_label));
    cover
        .area
        .update_property(&[gtk::accessible::Property::Label(&cover_label)]);
    now_playing.append(&cover.widget());

    bind_widget_accessible_label(&menu_button, "More actions");
    for button in [
        menu_button.upcast_ref::<gtk::Widget>(),
        video_toggle.upcast_ref(),
    ] {
        button.set_size_request(
            BOTTOM_PLAYER_TITLE_MENU_BUTTON_SIZE,
            BOTTOM_PLAYER_TITLE_MENU_BUTTON_SIZE,
        );
    }
    title_row.set_height_request(BOTTOM_PLAYER_TITLE_ROW_HEIGHT);
    crate::widgets::text_slide::install(&title_slide, &title_viewport, &title);
    crate::widgets::text_slide::install(&artist_slide, &artist_viewport, &artist);
    crate::widgets::text_slide::install(&album_slide, &album_viewport, &album);
    title.set_height_request(BOTTOM_PLAYER_TITLE_ROW_HEIGHT);
    artist.set_height_request(BOTTOM_PLAYER_META_ROW_HEIGHT);
    album.set_height_request(BOTTOM_PLAYER_META_ROW_HEIGHT);
    identity.set_spacing(2);
    let identity_actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    identity_actions.add_css_class("freequency-identity-actions");
    identity_actions.set_halign(gtk::Align::Start);
    identity_actions.set_valign(gtk::Align::Center);
    identity_actions.set_visible(false);
    let format_badge = gtk::Label::new(None);
    format_badge.add_css_class("freequency-player-format");
    format_badge.set_max_width_chars(12);
    format_badge.set_ellipsize(gtk::pango::EllipsizeMode::End);
    format_badge.set_valign(gtk::Align::Center);
    format_badge.set_visible(false);
    identity_actions.append(&format_badge);
    identity.append(&identity_actions);
    now_playing.append(&identity);

    NowPlayingControls {
        root: now_playing,
        identity_actions,
        format_badge,
        cover,
        title,
        menu_button,
        video_toggle,
        artist,
        artist_fade,
        album,
        album_fade,
        album_slide,
        live,
        station_icon,
    }
}

/// Takes a widget out of the box or button row that holds it.
pub(crate) fn remove_from_parent(widget: &impl IsA<gtk::Widget>) {
    let Some(parent) = widget.parent() else {
        return;
    };
    if let Some(row) = parent.downcast_ref::<gtk::Fixed>() {
        row.remove(widget);
    } else if let Some(row) = parent.downcast_ref::<gtk::Box>() {
        row.remove(widget);
    }
}

/// Sets the size an allocated slot requests; its overlaid child is clipped to it.
pub fn set_allocated_slot_size(slot: &gtk::Overlay, width: i32, height: i32) {
    if let Some(measure) = slot.child() {
        measure.set_size_request(width, height);
    }
}

pub fn bottom_player_allocated_slot(
    child: &impl IsA<gtk::Widget>,
    width: i32,
    height: i32,
) -> gtk::Overlay {
    let slot = gtk::Overlay::new();
    let measure = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    measure.set_size_request(width, height);
    measure.set_accessible_role(gtk::AccessibleRole::Presentation);
    slot.set_child(Some(&measure));
    slot.add_overlay(child);
    slot.set_measure_overlay(child, false);
    slot.set_clip_overlay(child, true);
    slot
}

pub fn build_transport_controls(builder: &gtk::Builder, resource: &str) -> TransportControls {
    crate::objects!(builder, resource, {
        transport: gtk::Box,
        transport_buttons: gtk::Fixed,
        progress_row: gtk::Box,
        elapsed: gtk::Label,
        progress_stack: gtk::Stack,
        progress: gtk::Scale,
        duration: gtk::Label,
        seek_preview: gtk::Popover,
        seek_preview_frame: gtk::Picture,
        seek_preview_time: gtk::Label,
        seek_preview_lyrics: gtk::Label,
    });
    transport.set_width_request(BOTTOM_PLAYER_TRANSPORT_WIDTH);
    transport_buttons.set_size_request(
        BOTTOM_PLAYER_TRANSPORT_WIDTH,
        BOTTOM_PLAYER_BUTTON_ROW_HEIGHT,
    );
    progress_row.set_spacing(BOTTOM_PLAYER_PROGRESS_SPACING);
    progress.set_width_request(BOTTOM_PLAYER_PROGRESS_WIDTH);
    // A screen reader says the position as a time, not as a count of seconds.
    progress.connect_value_changed(|progress| {
        progress.update_property(&[gtk::accessible::Property::ValueText(&format_duration(
            progress.value() as u32,
        ))]);
    });
    progress_stack.set_size_request(BOTTOM_PLAYER_PROGRESS_WIDTH, BOTTOM_PLAYER_WAVEFORM_HEIGHT);
    elapsed.set_xalign(1.0);
    duration.set_xalign(0.0);
    // The labels keep their size group alive.
    let timestamp_size_group = gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal);
    timestamp_size_group.add_widget(&elapsed);
    timestamp_size_group.add_widget(&duration);

    let dj_button = auto_dj_icon_button("Auto DJ");
    let previous_button = skip_icon_button(false, "Previous");
    let (play_button, play_icon) = play_icon_button("Play");
    let play_ring = crate::player::refill_ring::RefillRing::new(BOTTOM_PLAYER_PLAY_BUTTON_SIZE);
    let next_button = skip_icon_button(true, "Next");
    let shuffle_button = shuffle_icon_button("Shuffle");
    let repeat_button = repeat_icon_button("Repeat off");
    let mix_button = mix_icon_button("Mix");

    configure_transport_side_button(&dj_button);
    configure_transport_side_button(&shuffle_button);
    configure_transport_side_button(&previous_button);
    configure_play_button(&play_button);
    configure_transport_side_button(&next_button);
    configure_transport_side_button(&repeat_button);
    configure_transport_side_button(&mix_button);

    // Decorative backing only. The original buttons retain their actions, focus
    // order and hit targets. Insert first so the frame is always behind them.
    let transport_cluster = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    transport_cluster.add_css_class("freequency-transport-cluster");
    transport_cluster.set_can_target(false);
    transport_cluster.set_focusable(false);
    transport_cluster.set_visible(false);
    transport_buttons.put(&transport_cluster, 0.0, 0.0);

    put_transport_button(
        &transport_buttons,
        &dj_button,
        BOTTOM_PLAYER_TRANSPORT_WIDTH,
        -3.0,
        BOTTOM_PLAYER_SIDE_BUTTON_SIZE,
    );
    put_transport_button(
        &transport_buttons,
        &shuffle_button,
        BOTTOM_PLAYER_TRANSPORT_WIDTH,
        -2.0,
        BOTTOM_PLAYER_SIDE_BUTTON_SIZE,
    );
    put_transport_button(
        &transport_buttons,
        &previous_button,
        BOTTOM_PLAYER_TRANSPORT_WIDTH,
        -1.0,
        BOTTOM_PLAYER_SIDE_BUTTON_SIZE,
    );
    put_transport_button(
        &transport_buttons,
        &play_ring,
        BOTTOM_PLAYER_TRANSPORT_WIDTH,
        0.0,
        BOTTOM_PLAYER_PLAY_BUTTON_SIZE,
    );
    put_transport_button(
        &transport_buttons,
        &play_button,
        BOTTOM_PLAYER_TRANSPORT_WIDTH,
        0.0,
        BOTTOM_PLAYER_PLAY_BUTTON_SIZE,
    );
    put_transport_button(
        &transport_buttons,
        &next_button,
        BOTTOM_PLAYER_TRANSPORT_WIDTH,
        1.0,
        BOTTOM_PLAYER_SIDE_BUTTON_SIZE,
    );
    put_transport_button(
        &transport_buttons,
        &repeat_button,
        BOTTOM_PLAYER_TRANSPORT_WIDTH,
        2.0,
        BOTTOM_PLAYER_SIDE_BUTTON_SIZE,
    );
    put_transport_button(
        &transport_buttons,
        &mix_button,
        BOTTOM_PLAYER_TRANSPORT_WIDTH,
        3.0,
        BOTTOM_PLAYER_SIDE_BUTTON_SIZE,
    );

    let waveform = WaveformSeekBar::new();
    progress_stack.add_named(&progress, Some("scale"));
    progress_stack.add_named(waveform.widget(), Some("waveform"));
    progress_stack.set_visible_child(&progress);
    install_scale_fill_updates(&progress);
    // The wheel does nothing on the seek bar: GtkRange would seek to the current second.
    let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES);
    wheel.set_propagation_phase(gtk::PropagationPhase::Capture);
    wheel.connect_scroll(|_, _, _| glib::Propagation::Stop);
    progress.add_controller(wheel);

    TransportControls {
        root: transport,
        buttons: transport_buttons,
        transport_cluster,
        mix_button,
        previous_button,
        play_button,
        play_icon,
        play_ring,
        next_button,
        shuffle_button,
        repeat_button,
        dj_button,
        progress_row,
        elapsed,
        progress_stack,
        progress,
        waveform,
        seek_hover: SeekHover {
            popover: seek_preview,
            frame: seek_preview_frame,
            time: seek_preview_time,
            lyrics: seek_preview_lyrics,
        },
        duration,
    }
}

/// Constrain the preview to the available seek row without moving the seek target itself.
fn dock_seek_preview_anchor(x: f64, row_width: f64, preview_width: f64) -> f64 {
    let half = ((preview_width + 24.0) / 2.0).min(row_width / 2.0).max(0.0);
    x.clamp(half, (row_width - half).max(half))
}

fn dock_seek_lyric(lines: &[rufin_core::lyrics::LyricsLine], position: i128) -> Option<&str> {
    let index = rufin_core::lyrics::sung_lyrics_line_index(lines, position)?;
    lines.get(index).map(|line| line.text.trim()).filter(|text| !text.is_empty())
}

fn connect_seek_hover(player: &Rc<crate::player::PlayerUi>) {
    let controls = &player.views.player_controls;
    let hover = &controls.seek_hover;
    let weak_scale = controls.progress.downgrade();
    let weak_player = Rc::downgrade(player);
    let frame = hover.frame.clone();
    let lyric = hover.lyrics.clone();
    install_pointer_value_bubble_at(
        &controls.progress_stack,
        hover.popover.clone(),
        hover.time.clone(),
        move |widget, x, y| {
            let player = weak_player.upgrade()?;
            if player.views.player_controls.live_stream.get()
                || !super::widget_can_render(widget)
            {
                return None;
            }
            let stack = widget.downcast_ref::<gtk::Stack>()?;
            let scale = weak_scale.upgrade()?;
            let child = stack.visible_child().filter(|child| child.is_sensitive())?;
            let point =
                stack.compute_point(&child, &gtk::graphene::Point::new(x as f32, y as f32))?;
            let (seconds, track_center_y) = if child == scale {
                let seconds = scale_value_at(&scale, f64::from(point.x()), f64::from(point.y()));
                scale.set_fill_level(seconds);
                let range = scale.range_rect();
                (seconds, range.y() as f32 + range.height() as f32 / 2.0)
            } else {
                let seconds = waveform_fraction_for_x(
                    child.downcast_ref::<gtk::DrawingArea>()?,
                    f64::from(point.x()),
                ) * scale.adjustment().upper();
                (seconds, child.height() as f32 / 2.0)
            };
            let center = child
                .compute_point(stack, &gtk::graphene::Point::new(point.x(), track_center_y))?;
            let millis = (seconds * 1_000.0).round() as u64;
            crate::video::show_seek_frame(&frame, millis);
            let controls = &player.views.player_controls;
            let dock = controls.bar.has_css_class("freequency-desktop-dock")
                && !player.fullscreen_player_visible()
                && !controls.live_stream.get()
                && !frame.is_visible();
            // Reuse the current ready document, which identity-checks against the current
            // media. No search, I/O, lyric seek, or additional playback clock on hover.
            let preview = &controls.seek_hover.popover;
            if dock != preview.has_css_class("freequency-player-value-preview") {
                if dock {
                    preview.add_css_class("freequency-player-value-preview");
                } else {
                    preview.remove_css_class("freequency-player-value-preview");
                }
            }
            let document = dock.then(|| player.visible_lyrics()).flatten();
            let line = document.as_ref().and_then(|document| {
                dock_seek_lyric(&document.lines, player.lyrics_position_millis(millis))
            });
            if let Some(line) = line
                && lyric.text().as_str() != line
            {
                lyric.set_text(line);
            }
            if lyric.is_visible() != line.is_some() {
                lyric.set_visible(line.is_some());
            }
            // Video frame previews retain their existing placement. A lyric bubble stays
            // inside the progress row, even with both side panels open.
            let anchor = if line.is_some() {
                let (_, natural, _, _) = preview.measure(gtk::Orientation::Horizontal, -1);
                let natural = natural.max(lyric.measure(gtk::Orientation::Horizontal, -1).1);
                dock_seek_preview_anchor(x, f64::from(stack.width()), f64::from(natural))
            } else {
                x
            };
            Some((
                format_duration(seconds.round() as u32),
                f64::from(center.y()),
                anchor,
            ))
        },
    );
    let weak = Rc::downgrade(player);
    controls.progress_stack.connect_unmap(move |_| {
        if let Some(player) = weak.upgrade() {
            player.dismiss_seek_hover();
        }
    });
}

/// The volume preview stays over the range center, independent of level and
/// direction. For the narrow vertical fallback it stays above the range too.
fn dock_volume_preview_anchor(x: i32, y: i32, width: i32) -> (i32, i32) {
    (x + width.max(1) / 2, y - 9)
}

fn dock_volume_percent(value: f64) -> String {
    format!("{:.0}%", value.clamp(0.0, 1.0) * 100.0)
}

fn point_volume_preview(scale: &gtk::Scale, preview: &gtk::Popover) {
    let range = scale.range_rect();
    let (x, y) = dock_volume_preview_anchor(range.x(), range.y(), range.width());
    set_dock_popup_point(preview, x, y);
}

/// Avoid invalidating the native popup geometry when the anchor has not moved.
fn set_dock_popup_point(popover: &gtk::Popover, x: i32, y: i32) {
    let rect = gtk::gdk::Rectangle::new(x, y, 1, 1);
    let (has_anchor, old) = popover.pointing_to();
    if !has_anchor || (old.x(), old.y(), old.width(), old.height()) !=
        (rect.x(), rect.y(), rect.width(), rect.height())
    {
        popover.set_pointing_to(Some(&rect));
    }
}

pub fn build_player_action_controls(
    builder: &gtk::Builder,
    resource: &str,
) -> PlayerActionControls {
    crate::objects!(builder, resource, {
        actions: gtk::Overlay,
        action_buttons: gtk::Box,
        output_button: gtk::Button,
        output_icon: gtk::Image,
        settings_button: gtk::MenuButton,
        sleep_button: gtk::MenuButton,
        volume_group: gtk::Box,
        volume_button: gtk::MenuButton,
        volume_button_icon: gtk::Image,
        volume_popover_box: gtk::Box,
        volume: gtk::Scale,
        volume_preview: gtk::Popover,
        volume_preview_level: gtk::Label,
    });
    let root = actions;
    let buttons = action_buttons;
    buttons.set_spacing(BOTTOM_PLAYER_ACTION_SPACING);
    let rating = RatingControl::new(None, true);
    rating
        .widget()
        .set_size_request(BOTTOM_PLAYER_RATING_WIDTH, BOTTOM_PLAYER_RATING_HEIGHT);
    rating.widget().set_halign(gtk::Align::End);
    rating.widget().set_valign(gtk::Align::Start);
    rating.widget().set_margin_top(5);
    rating.widget().set_margin_end(15);
    rating.widget().set_visible(false);
    root.add_overlay(rating.widget());
    root.set_measure_overlay(rating.widget(), false);

    bind_widget_accessible_label(&output_button, msgid("Choose playback output"));
    bind_widget_tooltip(&settings_button, "Settings");
    let sleep_timer = crate::player::sleep_timer::SleepTimerControl::new(&sleep_button);
    volume_button.add_css_class("player-seek-button");
    volume_button.set_size_request(
        BOTTOM_PLAYER_ACTION_BUTTON_SIZE,
        BOTTOM_PLAYER_ACTION_BUTTON_SIZE,
    );
    bind_widget_accessible_label(&settings_button, "Settings");
    volume_group.set_spacing(BOTTOM_PLAYER_VOLUME_SPACING);
    volume_group.set_valign(gtk::Align::Center);
    let favorite_button = favorite_icon_button("Favorite");
    favorite_button.add_css_class("player-favorite-button");
    favorite_button.add_css_class("player-seek-button");
    configure_player_action_button(&favorite_button);
    volume_group.append(&favorite_button);
    let queue_button = fullscreen_queue_button("Queue");
    configure_player_action_button(&queue_button);
    queue_button.set_visible(false);
    volume_group.append(&queue_button);
    // Quick access to the actual equalizer, separate from playback settings and device selection.
    let quick_equalizer_button = gtk::MenuButton::builder()
        .icon_name("rufin-sliders-vertical-symbolic")
        .direction(gtk::ArrowType::Up)
        .css_classes(["flat", "freequency-quick-eq-button"])
        .valign(gtk::Align::Center)
        .build();
    quick_equalizer_button.set_size_request(
        BOTTOM_PLAYER_ACTION_BUTTON_SIZE,
        BOTTOM_PLAYER_ACTION_BUTTON_SIZE,
    );
    bind_widget_accessible_label(&quick_equalizer_button, msgid("Equalizer"));
    bind_widget_tooltip(&quick_equalizer_button, msgid("Equalizer"));
    volume_group.append(&quick_equalizer_button);
    // Local hardware output and network casting have different selectors. This one lives
    // directly beside mute; the existing casting button and its popover are unchanged.
    let local_output_button = gtk::Button::builder()
        .icon_name("rufin-audio-headphones-symbolic")
        .build();
    local_output_button.add_css_class("icon-button");
    local_output_button.add_css_class("flat");
    local_output_button.add_css_class("freequency-local-output-button");
    local_output_button.set_size_request(BOTTOM_PLAYER_ACTION_BUTTON_SIZE, BOTTOM_PLAYER_ACTION_BUTTON_SIZE);
    configure_player_action_button(&local_output_button);
    bind_widget_accessible_label(&local_output_button, msgid("Audio output"));
    bind_widget_tooltip(&local_output_button, msgid("Audio output"));
    volume_group.append(&local_output_button);
    let (mute_button, mute_icon, mute_icon_state) = volume_icon_button("Mute");
    mute_button.add_css_class("player-mute-button");
    configure_player_action_button(&mute_button);
    volume_group.append(&mute_button);
    let volume_slot = bottom_player_allocated_slot(&volume, BOTTOM_PLAYER_VOLUME_SLOT_WIDTH, FREEQUENCY_METER_SLOT_HEIGHT);
    volume_slot.add_css_class("volume-slider-slot");
    volume_slot.set_valign(gtk::Align::Fill);
    volume_group.append(&volume_slot);
    install_scale_fill_updates(&volume);
    volume_preview.set_parent(&volume);
    volume_preview.set_offset(0, 0);
    volume
        .adjustment()
        .bind_property("value", &volume_preview_level, "label")
        .transform_to(|_, value: f64| Some(dock_volume_percent(value)))
        .sync_create()
        .build();
    let preview = volume_preview.downgrade();
    volume.connect_value_changed(move |scale| {
        if let Some(preview) = preview.upgrade().filter(|preview| preview.is_visible()) {
            point_volume_preview(scale, &preview);
        }
    });
    let motion = gtk::EventControllerMotion::new();
    motion.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak_volume = volume.downgrade();
    let weak_slot = volume_slot.downgrade();
    let preview = volume_preview.downgrade();
    let show_preview = Rc::new(move |x: f64, y: f64| {
        if let (Some(volume), Some(slot), Some(preview)) = (
            weak_volume.upgrade(),
            weak_slot.upgrade(),
            preview.upgrade(),
        ) {
            if !volume.is_sensitive() || !super::widget_can_render(&volume)
                || !slot.contains(x, y)
            {
                preview.popdown();
                return;
            }
            let Some(point) =
                slot.compute_point(&volume, &gtk::graphene::Point::new(x as f32, y as f32))
            else {
                preview.popdown();
                return;
            };
            volume.set_fill_level(scale_value_at(
                &volume,
                f64::from(point.x()),
                f64::from(point.y()),
            ));
            point_volume_preview(&volume, &preview);
            if !preview.is_visible() {
                preview.popup();
            }
        }
    });
    let enter_preview = Rc::clone(&show_preview);
    motion.connect_enter(move |_, x, y| enter_preview(x, y));
    motion.connect_motion(move |_, x, y| show_preview(x, y));
    install_value_bubble_dismissal(&motion, &volume_preview);
    volume_slot.add_controller(motion);
    // A popup must not survive a layout transition, hidden control or fixed level.
    let preview = volume_preview.downgrade();
    volume.connect_unmap(move |_| {
        if let Some(preview) = preview.upgrade() { preview.popdown(); }
    });
    let preview = volume_preview.downgrade();
    volume.connect_notify_local(Some("orientation"), move |_, _| {
        if let Some(preview) = preview.upgrade() { preview.popdown(); }
    });
    let preview = volume_preview.downgrade();
    volume.connect_sensitive_notify(move |scale| {
        if !scale.is_sensitive() {
            if let Some(preview) = preview.upgrade() { preview.popdown(); }
        }
    });
    let preview = volume_preview.clone();
    volume.connect_destroy(move |_| preview.unparent());
    PlayerActionControls {
        root,
        buttons,
        queue_button,
        favorite_button,
        rating,
        mute_button,
        mute_icon,
        mute_icon_state,
        volume_group,
        volume_slot,
        volume_button,
        volume_button_icon,
        volume_popover_box,
        volume,
        volume_preview,
        sleep_timer,
        settings_button,
        quick_equalizer_button,
        local_output_button,
        output_button,
        output_icon,
    }
}

pub fn configure_transport_side_button(button: &gtk::Button) {
    button.add_css_class("player-transport-button");
    button.set_size_request(
        BOTTOM_PLAYER_SIDE_BUTTON_SIZE,
        BOTTOM_PLAYER_SIDE_BUTTON_SIZE,
    );
}

pub fn configure_play_button(button: &gtk::Button) {
    button.add_css_class("player-transport-button");
    button.add_css_class("player-play-button");
    button.set_size_request(
        BOTTOM_PLAYER_PLAY_BUTTON_SIZE,
        BOTTOM_PLAYER_PLAY_BUTTON_SIZE,
    );
}

pub fn configure_player_action_button(button: &gtk::Button) {
    button.set_valign(gtk::Align::Center);
}

pub fn bottom_player_action_count(actions: BottomPlayerActions) -> i32 {
    match actions {
        BottomPlayerActions::Volume => 0,
        BottomPlayerActions::Favorite => 1,
        BottomPlayerActions::Queue => 2,
    }
}

/// Layouts without the action row retain access through their volume popup.
fn bottom_player_settings_in_volume(layout: BottomPlayerLayout) -> bool {
    matches!(layout, BottomPlayerLayout::Compact | BottomPlayerLayout::Strip)
}

pub fn bottom_player_action_min_width(actions: BottomPlayerActions) -> i32 {
    let visible_action_count = bottom_player_action_count(actions);
    BOTTOM_PLAYER_VOLUME_GROUP_MIN_WIDTH
        + BOTTOM_PLAYER_ACTION_BUTTON_SIZE * visible_action_count
        + BOTTOM_PLAYER_ACTION_SPACING * visible_action_count
}

pub fn bottom_player_side_width(player_width: i32) -> i32 {
    bottom_player_content_width(player_width).saturating_sub(BOTTOM_PLAYER_TRANSPORT_WIDTH) / 2
}

pub fn bottom_player_content_width(player_width: i32) -> i32 {
    (player_width - BOTTOM_PLAYER_EDGE_PADDING * 2).max(1)
}

pub fn bottom_player_progress_width(player_width: i32) -> i32 {
    let extra_width = player_width
        .saturating_sub(BOTTOM_PLAYER_COMPACT_MIN_WIDTH)
        .max(0);
    // The seekbar takes 95% of a one-third center column. Apply that
    // share to width beyond Rufin's compact layout so the bar grows smoothly.
    BOTTOM_PLAYER_PROGRESS_MIN_WIDTH
        + extra_width * BOTTOM_PLAYER_PROGRESS_CENTER_PERCENT / (100 * BOTTOM_PLAYER_LAYOUT_COLUMNS)
}

pub fn centered_progress_width(
    desired_width: i32,
    content_width: i32,
    action_width: i32,
    progress_row_fixed_width: i32,
) -> i32 {
    let symmetric_capacity = content_width
        .saturating_sub(action_width.saturating_mul(2))
        .saturating_sub(progress_row_fixed_width)
        .max(1);
    desired_width.min(symmetric_capacity)
}

pub fn widget_natural_width(widget: &impl IsA<gtk::Widget>) -> i32 {
    let (_, natural, _, _) = widget.measure(gtk::Orientation::Horizontal, -1);
    natural
}

pub fn bottom_player_actions(player_width: i32) -> BottomPlayerActions {
    let side_width = bottom_player_side_width(player_width);
    if side_width >= bottom_player_action_min_width(BottomPlayerActions::Favorite) {
        BottomPlayerActions::Favorite
    } else {
        BottomPlayerActions::Volume
    }
}

fn floating_player_margin(
    window_width: i32,
    fullscreen_visible: bool,
    mini: crate::player::MiniPlayer,
) -> i32 {
    if mini == crate::player::MiniPlayer::Off
        && !fullscreen_visible
        && window_width >= BOTTOM_PLAYER_NARROW_WIDTH + 2 * FREEQUENCY_FLOATING_PLAYER_MARGIN
    {
        FREEQUENCY_FLOATING_PLAYER_MARGIN
    } else {
        0
    }
}

/// Return the base floating margin for other packages and special layouts;
/// otherwise center a dock no wider than the compact desktop design.
fn freequency_dock_margin(window_width: i32, base_margin: i32, installer: bool) -> i32 {
    if base_margin == 0 || !installer {
        base_margin
    } else {
        base_margin.max((window_width.saturating_sub(FREEQUENCY_DOCK_MAX_WIDTH) + 1) / 2)
    }
}

/// Keep the core centered and independent of which instruments are open.
fn freequency_dock_panels(window_width: i32, dock: bool, requested: DockPanels) -> DockPanels {
    let spare = window_width - 2 * FREEQUENCY_FLOATING_PLAYER_MARGIN - BOTTOM_PLAYER_NARROW_WIDTH;
    if dock && spare >= FREEQUENCY_DOCK_MONITOR_WIDTH + FREEQUENCY_DOCK_EQ_WIDTH {
        requested
    } else {
        DockPanels::default()
    }
}

/// Symmetric reserve grows continuously with available width. Only the actual
/// instrument takes its reserved side; the other side remains outside the bar.
fn freequency_centered_dock_geometry(available: i32, base_margin: i32, panels: DockPanels) -> (i32, i32, i32) {
    let reserve = ((available - 2 * base_margin - BOTTOM_PLAYER_NARROW_WIDTH) / 2)
        .clamp(0, FREEQUENCY_DOCK_MONITOR_WIDTH);
    let core = (available - 2 * (base_margin + reserve)).min(FREEQUENCY_DOCK_MAX_WIDTH);
    let left = (available - core) / 2;
    let start = left - if panels.monitor { FREEQUENCY_DOCK_MONITOR_WIDTH } else { 0 };
    (start, available - core - panels.width() - start, core)
}

/// Allocate compact projections first. An explicitly expanded instrument
/// keeps that projection and adds its complementary floating detail. If the
/// slot cannot fit, its compact projection joins the floating detail.
fn freequency_dock_presentations(
    width: i32, dock: bool, requested: DockPanels, remembered_expanded: DockPanels,
) -> (DockPanels, DockPanels) {
    if !dock {
        return (DockPanels::default(), DockPanels::default());
    }
    let compact = freequency_dock_panels(width, true, requested);
    (compact, requested.without(compact).union(requested.intersection(remembered_expanded)))
}

/// Coordinates are relative to the popover parent; they can be negative.
/// Center an arrowless popup so its body aligns with the physical dock edge.
fn freequency_dock_popup_center(left: i32, dock_width: i32, popup_width: i32, right: bool) -> i32 {
    let half = popup_width.min(dock_width).max(1) / 2;
    if right { left + dock_width - half } else { left + half }
}

fn dock_panel_scroller() -> gtk::ScrolledWindow {
    gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Automatic)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .propagate_natural_width(false)
        .propagate_natural_height(false)
        .hexpand(true)
        .vexpand(true)
        .build()
}

fn dock_expand_button(equalizer: bool) -> gtk::Button {
    let button = gtk::Button::from_icon_name("rufin-go-up-symbolic");
    button.add_css_class("flat");
    button.add_css_class("circular");
    sync_dock_expand_button(&button, equalizer, false);
    button
}

fn sync_dock_expand_button(button: &gtk::Button, equalizer: bool, expanded: bool) {
    let icon = if expanded { "rufin-go-down-symbolic" } else { "rufin-go-up-symbolic" };
    let label = match (equalizer, expanded) {
        (false, false) => tr(msgid("Expand audio monitoring")),
        (false, true) => tr(msgid("Return audio monitoring to compact mode")),
        (true, false) => tr(msgid("Expand equalizer")),
        (true, true) => tr(msgid("Return equalizer to compact mode")),
    };
    if button.icon_name().as_deref() != Some(icon) {
        button.set_icon_name(icon);
    }
    if button.tooltip_text().as_deref() != Some(label.as_str()) {
        button.set_tooltip_text(Some(&label));
        button.update_property(&[gtk::accessible::Property::Label(&label)]);
    }
}

pub fn bottom_player_layout(
    player_width: i32,
    fullscreen_visible: bool,
    mini: crate::player::MiniPlayer,
) -> BottomPlayerLayout {
    use crate::player::MiniPlayer;
    match mini {
        MiniPlayer::Tall => BottomPlayerLayout::Controls,
        MiniPlayer::Short => BottomPlayerLayout::Strip,
        MiniPlayer::Off if player_width >= BOTTOM_PLAYER_NARROW_WIDTH => {
            BottomPlayerLayout::Desktop
        }
        MiniPlayer::Off if fullscreen_visible => BottomPlayerLayout::Controls,
        MiniPlayer::Off => BottomPlayerLayout::Compact,
    }
}

/// Where the button row's buttons are centered: low enough in the desktop row to leave room for the
/// seek bar under it, and in the middle of the strip's row.
const BOTTOM_PLAYER_BUTTON_CENTER_Y: f64 =
    BOTTOM_PLAYER_BUTTON_ROW_HEIGHT as f64 / 2.0 + BOTTOM_PLAYER_BUTTON_OFFSET_Y;
const BOTTOM_PLAYER_STRIP_BUTTON_CENTER_Y: f64 = BOTTOM_PLAYER_STRIP_ROW_HEIGHT as f64 / 2.0;

pub fn put_transport_button(
    buttons: &gtk::Fixed,
    button: &impl IsA<gtk::Widget>,
    width: i32,
    slot: f64,
    size: i32,
) {
    let (x, y) = transport_button_position(width, BOTTOM_PLAYER_BUTTON_CENTER_Y, slot, size);
    buttons.put(button, x, y);
}

pub fn move_transport_button(
    buttons: &gtk::Fixed,
    button: &impl IsA<gtk::Widget>,
    width: i32,
    center_y: f64,
    slot: f64,
    size: i32,
) {
    let (x, y) = transport_button_position(width, center_y, slot, size);
    buttons.move_(button, x, y);
}

/// How many extras join the controls layout's five on its button row, a pair at a time so the
/// row stays symmetric, and the gap there: the usual one, narrower where the row is tight.
fn controls_row(width: i32) -> (usize, f64) {
    let gap = |extras: i32| {
        let count = 5 + extras;
        let buttons = BOTTOM_PLAYER_SIDE_BUTTON_SIZE * (count - 1) + BOTTOM_PLAYER_PLAY_BUTTON_SIZE;
        (f64::from(width - buttons) / f64::from(count - 1)).min(f64::from(BOTTOM_PLAYER_BUTTON_GAP))
    };
    [6, 4, 2]
        .into_iter()
        .find(|extras| gap(*extras) >= 0.0)
        .map_or((0, gap(0).max(0.0)), |extras| {
            (extras as usize, gap(extras))
        })
}

pub fn transport_button_position(width: i32, center_y: f64, slot: f64, size: i32) -> (f64, f64) {
    // Edges, not centers, are spaced evenly, so the larger play button keeps the same gap.
    let gap = f64::from(BOTTOM_PLAYER_BUTTON_GAP);
    let offset = if slot == 0.0 {
        0.0
    } else {
        slot.signum()
            * (f64::from(BOTTOM_PLAYER_PLAY_BUTTON_SIZE + BOTTOM_PLAYER_SIDE_BUTTON_SIZE) / 2.0
                + gap
                + (slot.abs() - 1.0) * (f64::from(BOTTOM_PLAYER_SIDE_BUTTON_SIZE) + gap))
    };
    let center_x = f64::from(width) / 2.0 + offset;
    let radius = f64::from(size) / 2.0;
    (center_x - radius, center_y - radius)
}

/// Frame bounds share the existing transport geometry; shuffle/repeat stay outside.
fn dock_transport_frame(width: i32, center_y: f64) -> (f64, f64, i32, i32) {
    let side = BOTTOM_PLAYER_SIDE_BUTTON_SIZE;
    let (left, _) = transport_button_position(width, center_y, -1.0, side);
    let (right, _) = transport_button_position(width, center_y, 1.0, side);
    let inset = f64::from(DOCK_TRANSPORT_FRAME_INSET);
    (
        left - inset,
        center_y - f64::from(DOCK_TRANSPORT_FRAME_HEIGHT) / 2.0,
        (right - left) as i32 + side + 2 * DOCK_TRANSPORT_FRAME_INSET,
        DOCK_TRANSPORT_FRAME_HEIGHT,
    )
}

use crate::player::{progress::seekbar_target_seconds, state::NowPlayingPresentation};
use crate::widgets::controls::set_active;
use rufin_core::route::Route;
use rufin_core::settings::presentation::format_duration;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
impl crate::player::PlayerUi {
    pub fn update_bottom_player(self: &Rc<Self>) {
        let player = self.selected_playback().as_deref().cloned();
        let presentation =
            NowPlayingPresentation::new(player.as_ref(), self.controls.restoring.get());
        self.update_bottom_player_view(player.as_ref(), Some(&presentation));
    }

    pub fn update_bottom_player_with(
        self: &Rc<Self>,
        player: &PlaybackView,
        presentation: &NowPlayingPresentation,
    ) {
        self.update_bottom_player_view(Some(player), Some(presentation));
    }

    pub fn update_bottom_player_transport(self: &Rc<Self>) {
        let player = self.selected_playback().as_deref().cloned();
        self.update_bottom_player_view(player.as_ref(), None);
    }

    pub fn update_bottom_player_position(&self) {
        let (position_seconds, duration_seconds) = self
            .selected_playback()
            .as_deref()
            .map(|player| {
                (
                    (player.transport.position_millis / 1_000).min(u64::from(u32::MAX)) as u32,
                    (player.transport.duration_millis / 1_000).min(u64::from(u32::MAX)) as u32,
                )
            })
            .unwrap_or_default();
        let controls = &self.views.player_controls;
        let displayed_seconds = self.seek_preview_seconds().unwrap_or(position_seconds);
        self.controls.updating_controls.set(true);
        let live = controls.live_stream.get();
        apply_bottom_seek_position(controls, live, displayed_seconds, duration_seconds);
        self.controls.updating_controls.set(false);
    }

    fn update_bottom_player_view(
        self: &Rc<Self>,
        player: Option<&PlaybackView>,
        presentation: Option<&NowPlayingPresentation>,
    ) {
        let Some(shell) = self.shell() else {
            return;
        };
        let current = player.and_then(|player| player.transport.current.as_ref());
        let state = player
            .map(|player| player.transport.effective_state())
            .unwrap_or(TransportStatus::Stopped);
        shell.artwork.set_artist_playing(state == TransportStatus::Playing);
        let duration_seconds = player
            .map(|player| {
                (player.transport.duration_millis / 1_000).min(u64::from(u32::MAX)) as u32
            })
            .unwrap_or_default();
        let position_seconds = player
            .map(|player| {
                (player.transport.position_millis / 1_000).min(u64::from(u32::MAX)) as u32
            })
            .unwrap_or_default();
        let repeat_mode = player
            .map(|player| player.controls.repeat_mode)
            .unwrap_or(QueueRepeatMode::Off);
        let controls = &self.views.player_controls;
        self.controls.updating_controls.set(true);
        let live = current.is_some_and(|media| media.live.is_some());
        let live_changed = controls.live_stream.replace(live) != live;
        if live_changed && live {
            self.dismiss_seek_hover();
            self.controls.seek_pointer_active.set(false);
            self.set_seek_preview_seconds(None);
        }
        if let Some(stream) = current.and_then(|media| media.live.as_ref()) {
            let state_text = tr(radio_status_message(state));
            let details = radio_stream_details(stream.codec.as_deref(), stream.bitrate);
            let text = if details.is_empty() { state_text.clone() } else {
                format!("{state_text} · {details}")
            };
            set_label_text_if_changed(&controls.radio_status, &text);
            set_label_text_if_changed(&controls.live, &state_text);
            if state == TransportStatus::Playing {
                controls.radio_status.add_css_class("on-air");
                controls.live.add_css_class("player-live");
            } else {
                controls.radio_status.remove_css_class("on-air");
                controls.live.remove_css_class("player-live");
            }
            if controls.live.tooltip_text().as_deref() != Some(text.as_str()) {
                controls.live.set_tooltip_text(Some(&text));
            }
        }

        if let Some(presentation) = presentation {
            let format = current.filter(|media| media.live.is_none())
                .and_then(|media| media.row.track.metadata.source_format.as_deref())
                .unwrap_or_default();
            crate::library::columns::bind_format_badge(&controls.format_badge, format);
            self.update_freequency_artist(player);
            self.apply_bottom_now_playing(presentation);
        }
        // Station navigation is available only inside the saved favorite sequence.
        let radio_step = self.radio_step_allowed(current);
        controls.favorite_button.set_sensitive(current.is_some());
        // A room's Auto DJ is its host's to turn on and off.
        controls.dj_button.set_sensitive((self.room.borrow().as_ref()).is_none_or(|room| room.hosting));
        let ruled = (self.room.borrow().clone()).filter(|room| !room.can_control);
        controls.previous_button.set_sensitive((!live || radio_step) && ruled.is_none());
        controls.next_button.set_sensitive(!live || (radio_step && ruled.is_none()));
        show_skip_vote(&controls.next_button, if live { None } else { ruled.as_ref() });
        for (button, label) in [
            (&controls.previous_button, if live { msgid("Previous favorite station") } else { msgid("Previous") }),
            (&controls.next_button, if live { msgid("Next favorite station") } else { msgid("Next") }),
        ] {
            if live || ruled.is_none() {
                let label = tr(label);
                if button.tooltip_text().as_deref() != Some(label.as_str()) {
                    button.set_tooltip_text(Some(&label));
                    button.update_property(&[gtk::accessible::Property::Label(&label)]);
                }
            }
        }

        let active = transport_is_active(state);
        let refilling = player.is_some_and(|player| player.transport.refilling());
        let transport_label = if live {
            let icon = if active { "rufin-media-playback-stop-symbolic" } else {
                "rufin-media-playback-start-symbolic"
            };
            if controls.play_icon.icon_name().as_deref() != Some(icon) {
                controls.play_icon.set_icon_name(Some(icon));
            }
            controls.play_ring.set_refilling(refilling);
            tr(if active { "Stop" } else { "Play" })
        } else {
            set_play_icon(&controls.play_icon, &controls.play_ring, active, refilling);
            playback_state_label(state)
        };
        controls.play_button.set_tooltip_text(Some(&transport_label));
        controls.play_button.update_property(&[gtk::accessible::Property::Label(&transport_label)]);

        let shuffle_enabled = player.is_some_and(|player| player.controls.shuffle_enabled);
        let auto_dj_enabled = player.is_some_and(|player| player.controls.auto_dj_enabled);
        set_active(&controls.shuffle_button, shuffle_enabled);
        set_active(&controls.repeat_button, repeat_mode != QueueRepeatMode::Off);
        set_repeat_button_icon(&controls.repeat_button, repeat_mode);
        set_active(&controls.dj_button, auto_dj_enabled);
        controls
            .sleep_timer
            .update(player.and_then(|player| player.controls.sleep_timer));
        controls.dj_button.set_tooltip_text(Some(&tr("Auto DJ")));
        controls
            .repeat_button
            .set_tooltip_text(Some(&repeat_label(repeat_mode)));

        let preview_seconds = self.seek_preview_seconds();
        let displayed_seconds = preview_seconds.unwrap_or(position_seconds);
        let max = f64::from(duration_seconds.max(1));
        let adjustment = controls.progress.adjustment();
        if adjustment.lower() != 0.0 || adjustment.upper() != max {
            controls.progress.set_range(0.0, max);
        }
        let can_seek = !live && ruled.is_none()
            && player.is_some_and(|player| player.transport.can_seek && duration_seconds > 0);
        if !can_seek && controls.progress.is_sensitive() {
            self.dismiss_seek_hover();
        }
        controls.progress.set_sensitive(can_seek);
        controls.waveform.widget().set_sensitive(can_seek);
        apply_bottom_seek_position(controls, live, displayed_seconds, duration_seconds);
        let waveform_enabled = shell
            .settings
            .current
            .borrow()
            .player_display
            .seekbar_waveform_enabled;
        let waveform = self.waveform().unwrap_or_default();
        let current_media_id = current.map(|media| &media.id);
        let waveform_matches = waveform_enabled
            && !live
            && waveform.media_id.as_ref() == current_media_id
            && waveform
                .peaks
                .as_ref()
                .is_some_and(|peaks| !peaks.is_empty());
        let waveform_key = waveform_matches
            .then(|| waveform.media_id.clone())
            .flatten();
        let waveform_peaks = waveform_matches.then(|| waveform.peaks.clone()).flatten();
        let waveform_key_changed = controls.waveform_key.borrow().as_ref() != waveform_key.as_ref();
        let peaks_changed = match (&*controls.waveform_peaks.borrow(), &waveform_peaks) {
            (Some(previous), Some(next)) => !Arc::ptr_eq(previous, next),
            (None, None) => false,
            _ => true,
        };
        if waveform_key_changed || peaks_changed {
            controls.waveform.set_peaks(waveform_peaks.as_deref().map(Vec::as_slice));
            *controls.waveform_key.borrow_mut() = waveform_key;
            *controls.waveform_peaks.borrow_mut() = waveform_peaks;
        }
        self.show_bottom_player_seekbar();
        if !live {
            set_label_text_if_changed(&controls.duration, &format_duration(duration_seconds));
        }

        let (muted, volume) = player
            .map(|player| (player.controls.muted, player.controls.volume))
            .unwrap_or((false, 1.0));
        let volume_icon = volume_icon_state(muted, volume);
        if controls.mute_icon_state.get() != volume_icon {
            controls.mute_icon_state.set(volume_icon);
            set_volume_icon(&controls.mute_icon, volume_icon);
            set_volume_icon(&controls.volume_button_icon, volume_icon);
        }
        controls.volume.set_value(volume);
        // A held output with no level of its own plays at its fixed level; mute still silences it.
        let fixed_volume = current
            .and_then(|current| current.stream.as_ref())
            .is_some_and(|stream| stream.fixed_volume);
        controls.volume.set_sensitive(!fixed_volume);
        controls
            .volume_slot
            .set_tooltip_text(fixed_volume.then(|| tr("Fixed level")).as_deref());
        let output = player
            .map(|player| &player.controls.playback_output)
            .cloned()
            .unwrap_or_default();
        set_output_icon_active(&controls.output_icon, output != PlaybackOutput::Local);
        crate::player::outputs::update_local_output_button(&shell);
        controls
            .output_button
            .set_tooltip_text(Some(&playback_output_label(&output)));
        self.controls.updating_controls.set(false);
        if live_changed {
            // Live is wider than a duration, and the compact layout gives its seek bar up.
            self.apply_bottom_player_layout();
        }
        self.show_bottom_player_live();
    }

    pub(crate) fn radio_step_allowed(&self, current: Option<&playback::CurrentMedia>) -> bool {
        let Some(shell) = self.shell() else { return false; };
        let settings = shell.settings.current.borrow();
        matches!(shell.products.playback.playback_output(), playback::PlaybackOutput::Local)
            && self.room.borrow().is_none()
            && settings.freequency_radio_favorites.len() >= 2
            && current.filter(|media| media.live.is_some())
                .and_then(|media| library::station_stream(&media.id.media_uri))
                .is_some_and(|stream| settings.freequency_radio_favorites
                    .contains(&rufin_core::stations::favorite_identity(&stream)))
    }

    /// Radio keeps the same transport geometry. Its status replaces the seek row,
    /// or follows the station name in the legacy compact layout.
    fn show_bottom_player_live(&self) {
        let controls = &self.views.player_controls;
        let live = controls.live_stream.get();
        for widget in [
            controls.duration.upcast_ref::<gtk::Widget>(),
            controls.progress.upcast_ref(),
        ] {
            if live {
                widget.add_css_class("player-live");
            } else {
                widget.remove_css_class("player-live");
            }
        }
        if live {
            controls.elapsed.set_visible(false);
            controls.duration.set_visible(false);
            for button in [&controls.shuffle_button, &controls.repeat_button,
                &controls.dj_button, &controls.mix_button] {
                button.set_visible(false);
                button.set_sensitive(false);
            }
        } else {
            for button in [&controls.shuffle_button, &controls.repeat_button, &controls.mix_button] {
                button.set_sensitive(true);
            }
        }
        // A station without a picture shows the radio icon on the fallback tile.
        for cover in [&controls.cover, &self.views.fullscreen_player.cover] {
            if live {
                cover.area.add_css_class("station-cover");
            } else {
                cover.area.remove_css_class("station-cover");
            }
        }
        // A station row has no menu of its own, and its name leads to the Radio page.
        controls.menu_button.set_visible(!live);
        self.views.fullscreen_player.more_button.set_visible(!live);
        controls
            .station_icon
            .set_visible(live && !controls.album.text().is_empty());
        let beside_station = live && !controls.progress_stack.is_visible();
        controls.live.set_visible(beside_station);
        if beside_station {
            controls.live.set_ellipsize(gtk::pango::EllipsizeMode::End);
            controls.live.set_max_width_chars(14);
        }
        // The station's name takes its own width, so Live follows it.
        controls.album_fade.set_hexpand(!beside_station);
        controls.album_slide.set_hexpand(!beside_station);
        controls
            .album_slide
            .set_propagate_natural_width(beside_station);
        // A track on no album or by no one shows no line for them.
        controls
            .artist_fade
            .set_visible(!controls.artist.text().is_empty());
        controls
            .album_fade
            .set_visible(!controls.album.text().is_empty()
                && controls.dock_density.get().is_none_or(|density| density.shows_album(live)));
    }

    fn apply_bottom_now_playing(self: &Rc<Self>, presentation: &NowPlayingPresentation) {
        let Some(shell) = self.shell() else {
            return;
        };
        let controls = &self.views.player_controls;
        let window_title = crate::player::state::playback_window_title(
            presentation.current.then_some(presentation.title.as_str()),
            presentation.current.then_some(presentation.artist.as_str()),
        );
        shell.chrome.window.set_title(Some(&window_title));
        if presentation.current {
            shell.artwork.bind_playback_artwork_tile(
                &controls.cover,
                presentation.artwork.clone(),
                BOTTOM_PLAYER_COVER_SIZE,
            );
        } else {
            shell.artwork.clear_artwork_tile(&controls.cover);
        }
        controls.title.set_text(&presentation.title);
        if let Some(artist_links) = controls.artist_links.borrow().as_ref() {
            artist_links.bind(presentation.artist_links.clone());
        } else {
            controls.artist.set_text(&presentation.artist);
        }
        if let Some(album_links) = controls.album_links.borrow().as_ref() {
            album_links.bind(presentation.album_links.clone());
        } else {
            controls.album.set_text(&presentation.album);
        }
        controls.title.set_sensitive(presentation.current);
        controls.menu_button.set_sensitive(presentation.current);
        (self.views.fullscreen_player.more_button).set_sensitive(presentation.current);
        controls
            .artist
            .set_sensitive(presentation.current && !presentation.artist.is_empty());
        controls
            .album
            .set_sensitive(presentation.current && !presentation.album.is_empty());
        shell
            .chrome
            .topbar
            .set_now_playing(&presentation.title, &presentation.artist);
        self.show_bottom_player_live();
        self.sync_bottom_player_rating();
        self.refresh_current_controls();
    }

    pub fn navigate_current_track_album(self: &Rc<Self>) {
        let Some(current) = self
            .selected_playback()
            .as_deref()
            .and_then(|player| player.transport.current.as_ref())
            .cloned()
        else {
            return;
        };
        if current.live.is_some() {
            self.navigate(Route::Radio);
        } else if let Some(album) = &current.row.track.links.album_media_uri {
            self.navigate(Route::AlbumDetail(album.clone()));
        }
    }

    /// Dismiss transient hover bubbles without changing the pending seek or volume.
    pub(crate) fn dismiss_player_value_previews(&self) {
        self.dismiss_seek_hover();
        let preview = &self.views.player_controls.volume_preview;
        if preview.is_visible() {
            preview.popdown();
        }
    }

    pub(crate) fn dismiss_seek_hover(&self) {
        let hover = &self.views.player_controls.seek_hover;
        if hover.popover.is_visible() {
            hover.popover.popdown();
        }
        if hover.lyrics.is_visible() {
            hover.lyrics.set_visible(false);
        }
        if !hover.lyrics.text().is_empty() {
            hover.lyrics.set_text("");
        }
    }

    pub fn maybe_clear_player_seek_preview(&self, player: &PlaybackView, track_changed: bool) {
        if track_changed || player.transport.current.is_none() || !player.transport.can_seek {
            self.dismiss_seek_hover();
        }
        let Some(target_seconds) = self.seek_preview_seconds() else {
            return;
        };
        if should_clear_seek_preview(
            target_seconds,
            player.transport.position_millis,
            track_changed,
            player.transport.current.is_some(),
            player.transport.can_seek,
            self.controls.seek_pointer_active.get(),
        ) {
            self.clear_player_seek_preview();
        }
    }

    fn clear_player_seek_preview(&self) {
        self.controls.seek_pointer_active.set(false);
        self.set_seek_preview_seconds(None);
    }
}

fn should_clear_seek_preview(
    target_seconds: u32,
    position_millis: u64,
    track_changed: bool,
    has_current: bool,
    can_seek: bool,
    pointer_active: bool,
) -> bool {
    track_changed
        || !has_current
        || !can_seek
        || (!pointer_active
            && rufin_core::playback::seek_preview_matches_position(
                u64::from(target_seconds) * 1_000,
                position_millis,
            ))
}

/// The times' width: a track's from its duration, a station's from the time listened.
fn time_width_chars(live: bool, displayed_seconds: u32, duration_seconds: u32) -> i32 {
    let longest = if live {
        displayed_seconds
    } else {
        duration_seconds
    };
    ((longest / 60).checked_ilog10().unwrap_or(0) + 4) as i32
}

fn set_label_text_if_changed(label: &gtk::Label, text: &str) {
    if label.text().as_str() != text {
        label.set_text(text);
    }
}

fn waveform_position_fraction(displayed_seconds: u32, duration_seconds: u32) -> f64 {
    if duration_seconds == 0 {
        0.0
    } else {
        f64::from(displayed_seconds.min(duration_seconds)) / f64::from(duration_seconds)
    }
}

/// Both the transport tick and full view update use the same presentation.
fn apply_bottom_seek_position(
    controls: &PlayerControls,
    live: bool,
    displayed_seconds: u32,
    duration_seconds: u32,
) {
    // A station has no user-seekable position. Don't update hidden time widgets on its clock.
    if live { return; }
    let time_chars = time_width_chars(live, displayed_seconds, duration_seconds);
    if controls.elapsed.width_chars() != time_chars {
        controls.elapsed.set_width_chars(time_chars);
    }
    if controls.duration.width_chars() != time_chars {
        controls.duration.set_width_chars(time_chars);
    }
    set_label_text_if_changed(&controls.elapsed, &format_duration(displayed_seconds));
    let value = progress_value(live, displayed_seconds, duration_seconds);
    if controls.progress.value() != value {
        controls.progress.set_value(value);
    }
    controls.waveform.set_position_fraction(waveform_position_fraction(
        displayed_seconds,
        duration_seconds,
    ));
}

/// The file seek bar's position. Live streams never present a progress fraction.
fn progress_value(live: bool, displayed_seconds: u32, duration_seconds: u32) -> f64 {
    if live {
        0.0
    } else {
        f64::from(displayed_seconds.min(duration_seconds))
    }
}

fn transport_is_active(state: TransportStatus) -> bool {
    matches!(state, TransportStatus::Resolving | TransportStatus::Playing | TransportStatus::Buffering)
}

fn radio_status_message(state: TransportStatus) -> &'static str {
    match state {
        TransportStatus::Resolving => "Connecting to radio",
        TransportStatus::Buffering => "Buffering radio",
        TransportStatus::Playing => "LIVE",
        TransportStatus::Paused => "Paused",
        TransportStatus::Stopped => "Radio stopped",
        TransportStatus::Failed => "Unavailable",
    }
}

fn radio_stream_details(codec: Option<&str>, bitrate: Option<u32>) -> String {
    let mut details = Vec::new();
    if let Some(codec) = codec.map(str::trim).filter(|codec| !codec.is_empty()) {
        details.push(codec.chars().take(48).collect::<String>());
    }
    if let Some(bitrate) = bitrate.filter(|rate| *rate >= 1_000) {
        details.push(format!("{} kbps", bitrate / 1_000));
    }
    details.join(" · ")
}

pub(super) fn playback_state_label(state: TransportStatus) -> String {
    match state {
        TransportStatus::Stopped | TransportStatus::Failed => tr("Play"),
        TransportStatus::Paused => tr("Resume"),
        TransportStatus::Resolving | TransportStatus::Buffering | TransportStatus::Playing => {
            tr("Pause")
        }
    }
}

pub(super) fn repeat_label(repeat_mode: QueueRepeatMode) -> String {
    match repeat_mode {
        QueueRepeatMode::Off => tr("Repeat off"),
        QueueRepeatMode::One => tr("Repeat one"),
        QueueRepeatMode::All => tr("Repeat all"),
    }
}

fn playback_output_label(output: &PlaybackOutput) -> String {
    rufin_core::settings::presentation::playback_output_title(output, None)
}

fn set_output_icon_active(icon: &gtk::Image, active: bool) {
    if active {
        icon.add_css_class("active-output");
    } else {
        icon.remove_css_class("active-output");
    }
}

fn same_remote_output(left: &RemoteOutput, right: &RemoteOutput) -> bool {
    left.protocol == right.protocol && left.id == right.id
}

fn remember_remote_output(shell: &crate::player::PlayerUi, remote: &RemoteOutput) {
    let mut cached = shell.controls.remote_output_options.borrow_mut();
    if let Some(existing) = cached
        .iter_mut()
        .find(|existing| same_remote_output(existing, remote))
    {
        *existing = remote.clone();
    } else {
        cached.push(remote.clone());
    }
}

fn replace_discovered_remote_outputs(
    cached: &mut Vec<RemoteOutput>,
    mut discovered: Vec<RemoteOutput>,
    selected: &PlaybackOutput,
) -> bool {
    if let PlaybackOutput::Remote(selected) = selected
        && !discovered
            .iter()
            .any(|output| same_remote_output(output, selected))
    {
        discovered.push(selected.clone());
    }
    if *cached == discovered {
        return false;
    }
    *cached = discovered;
    true
}

#[derive(Clone)]
struct OutputPopoverStatus {
    selection_started: Rc<Cell<bool>>,
    root: gtk::Box,
    spinner: gtk::Spinner,
    label: gtk::Label,
}

impl OutputPopoverStatus {
    fn finish_search(&self, empty: bool) {
        if self.selection_started.get() {
            return;
        }
        self.spinner.stop();
        self.spinner.set_visible(false);
        self.label.remove_css_class("error");
        if empty {
            self.root.set_visible(true);
            self.label.set_text(&tr("No network devices found"));
        } else {
            self.root.set_visible(false);
        }
    }
}

pub fn present_output_popover(anchor: &gtk::Button, shell: &Rc<crate::player::PlayerUi>) {
    let Some(app) = shell.shell() else {
        return;
    };
    let selected = app.products.playback.playback_output();
    let popover = gtk::Popover::new();
    popover.add_css_class("playback-output-popover");
    popover.add_css_class("freequency-connect-child");
    popover.connect_show(crate::widgets::interactions::align_topbar_popup);
    popover.set_autohide(true);
    popover.set_position(gtk::PositionType::Bottom);
    popover.set_parent(anchor);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.set_margin_top(2);
    content.set_margin_bottom(2);
    content.set_margin_start(2);
    content.set_margin_end(2);
    content.set_width_request(300);

    let outputs = adw::PreferencesGroup::new();
    outputs.set_title(&tr("Casting"));
    let searching = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    searching.set_margin_start(8);
    let spinner = gtk::Spinner::new();
    spinner.start();
    searching.append(&spinner);
    let searching_label = gtk::Label::new(Some(&tr("Searching for devices...")));
    searching_label.add_css_class("caption");
    searching_label.add_css_class("dim-label");
    searching.append(&searching_label);
    outputs.set_header_suffix(Some(&searching));
    let status = OutputPopoverStatus {
        selection_started: Rc::new(Cell::new(false)),
        root: searching,
        spinner,
        label: searching_label,
    };
    add_output_row(
        &outputs,
        PlaybackOutput::Local,
        &selected,
        &popover,
        &status,
        shell,
    );
    // The browser pages of the controller that have played, and the one that plays now.
    let mut streams = playback::streams()
        .list()
        .into_iter()
        .map(PlaybackOutput::Stream)
        .collect::<Vec<_>>();
    if matches!(selected, PlaybackOutput::Stream(_)) && !streams.contains(&selected) {
        streams.push(selected.clone());
    }
    for stream in streams {
        add_output_row(&outputs, stream, &selected, &popover, &status, shell);
    }
    content.append(&outputs);

    let mut shown = shell.controls.remote_output_options.borrow().clone();
    if let PlaybackOutput::Remote(selected) = &selected
        && !shown
            .iter()
            .any(|output| same_remote_output(output, selected))
    {
        shown.push(selected.clone());
    }
    let mut remote_rows = Vec::new();
    for output in &shown {
        remote_rows.extend(add_output_row(
            &outputs,
            PlaybackOutput::Remote(output.clone()),
            &selected,
            &popover,
            &status,
            shell,
        ));
    }
    // Renderers added by address that this device can't reach: shown, not chosen.
    let texts = rufin_core::settings::presentation::added_renderer_texts();
    for added in app.products.playback.added_renderers() {
        if added.error.is_none() {
            continue;
        }
        let row = adw::ActionRow::builder()
            .title(glib::markup_escape_text(&added.entry))
            .subtitle(glib::markup_escape_text(&texts.unreachable))
            .sensitive(false)
            .build();
        row.add_css_class("playback-output-row");
        outputs.add(&row);
    }
    let add_renderer = adw::ButtonRow::builder()
        .title(&texts.add_by_address)
        .start_icon_name("rufin-list-add-symbolic")
        .build();
    let (add_shell, add_popover) = (Rc::downgrade(shell), popover.downgrade());
    add_renderer.connect_activated(move |_| {
        if let Some(popover) = add_popover.upgrade() {
            popover.popdown();
        }
        if let Some(app) = add_shell.upgrade().and_then(|shell| shell.shell()) {
            crate::preferences::preferences::renderers::add_renderer(&app);
        }
    });
    outputs.add(&add_renderer);
    let transport = app.products.playback.clone();
    let runtime = app.products.runtime.clone();
    let weak_popover = popover.downgrade();
    let weak_shell = Rc::downgrade(shell);
    let discovery = gtk::glib::spawn_future_local(async move {
        loop {
            // Do not start another network discovery after closing the output picker.
            if !weak_popover.upgrade().is_some_and(|popover| popover.is_visible()) {
                break;
            }
            let transport = transport.clone();
            let Ok(result) = runtime
                .spawn_blocking(move || transport.discover_remote_outputs())
                .await
            else {
                break;
            };
            {
                let (Some(popover), Some(shell)) = (weak_popover.upgrade(), weak_shell.upgrade())
                else {
                    break;
                };
                if !popover.is_visible() {
                    break;
                }
                match result {
                    Ok(discovered) => {
                        status.finish_search(discovered.is_empty());
                        if replace_discovered_remote_outputs(&mut shown, discovered, &selected) {
                            for row in remote_rows.drain(..) {
                                outputs.remove(&row);
                            }
                            for output in &shown {
                                remote_rows.extend(add_output_row(
                                    &outputs,
                                    PlaybackOutput::Remote(output.clone()),
                                    &selected,
                                    &popover,
                                    &status,
                                    &shell,
                                ));
                            }
                            // Add renderer by address stays last.
                            outputs.remove(&add_renderer);
                            outputs.add(&add_renderer);
                            shell.controls.remote_output_options.replace(shown.clone());
                        }
                    }
                    Err(error) => {
                        if !status.selection_started.get() {
                            status.spinner.stop();
                            status.spinner.set_visible(false);
                            status.root.set_visible(true);
                            status.label.add_css_class("error");
                            status.label.set_text(&error);
                        }
                    }
                }
            }
            gtk::glib::timeout_future(OUTPUT_DISCOVERY_REFRESH_INTERVAL).await;
        }
        status.finish_search(shown.is_empty());
    });

    popover.set_child(Some(&content));
    popover.connect_closed(move |popover| {
        discovery.abort();
        popover.unparent();
    });
    popover.popup();
}

fn add_output_row(
    group: &adw::PreferencesGroup,
    output: PlaybackOutput,
    selected: &PlaybackOutput,
    popover: &gtk::Popover,
    status: &OutputPopoverStatus,
    shell: &Rc<crate::player::PlayerUi>,
) -> Vec<gtk::Widget> {
    let name = glib::markup_escape_text(&playback_output_label(&output));
    let title = match rufin_core::settings::presentation::playback_output_kind(&output) {
        Some(kind) => format!(
            "{name}  <span size=\"small\" alpha=\"55%\">{}</span>",
            glib::markup_escape_text(&kind)
        ),
        None => name.to_string(),
    };
    let row = adw::ActionRow::builder()
        .title(title)
        .use_markup(true)
        .activatable(true)
        .build();
    row.add_css_class("playback-output-row");
    if matches!(&output, PlaybackOutput::Remote(remote)
        if remote.protocol == RemoteOutputProtocol::RufinConnect)
    {
        row.add_prefix(&gtk::Image::from_icon_name("rufin-phonelink-symbolic"));
    }
    if selected.shows_as(&output) {
        row.add_css_class("selected-output");
        row.add_suffix(&gtk::Image::from_icon_name("rufin-object-select-symbolic"));
    }
    let row_output = output.clone();
    let row_group = group.downgrade();
    let row_popover = popover.downgrade();
    let row_status = status.clone();
    let row_shell = Rc::downgrade(shell);
    row.connect_activated(move |_| {
        let Some(row_shell) = row_shell.upgrade() else {
            return;
        };
        let Some(row_group) = row_group.upgrade() else {
            return;
        };
        let Some(row_popover) = row_popover.upgrade() else {
            return;
        };
        select_output_async(
            &row_shell,
            &row_group,
            &row_popover,
            &row_status,
            row_output.clone(),
        );
    });
    group.add(&row);
    let mut added = vec![row.upcast::<gtk::Widget>()];
    // The selected UPnP renderer's route: Play through Rufin, as a switch under it.
    if selected.shows_as(&output)
        && let PlaybackOutput::Remote(remote) = &output
        && remote.protocol == RemoteOutputProtocol::Upnp
        && let Some(app) = shell.shell()
    {
        let live = adw::SwitchRow::builder()
            .title(rufin_core::settings::presentation::live_route_title())
            .subtitle(rufin_core::settings::presentation::live_route_subtitle())
            .active(app.products.playback.plays_live_route(remote.clone()))
            .build();
        live.add_css_class("playback-output-live");
        let remote = remote.clone();
        let playback = app.products.playback.clone();
        let runtime = app.products.runtime.clone();
        // A switch put back after a failed change asks for nothing.
        let reverting = Rc::new(Cell::new(false));
        live.connect_active_notify(move |live| {
            if reverting.replace(false) {
                return;
            }
            let (playback, remote, on) = (playback.clone(), remote.clone(), live.is_active());
            let (row, reverting) = (live.downgrade(), Rc::clone(&reverting));
            let chosen = runtime.spawn(playback.choose_live_route(remote, on));
            glib::spawn_future_local(async move {
                if let Ok(Err(error)) = chosen.await {
                    tracing::warn!(%error, "the renderer's route did not change");
                    if let Some(row) = row.upgrade() {
                        reverting.set(true);
                        row.set_active(!on);
                    }
                }
            });
        });
        group.add(&live);
        added.push(live.upcast());
    }
    added
}

fn select_output_async(
    shell: &Rc<crate::player::PlayerUi>,
    outputs: &adw::PreferencesGroup,
    popover: &gtk::Popover,
    status: &OutputPopoverStatus,
    output: PlaybackOutput,
) {
    let Some(app) = shell.shell() else {
        return;
    };
    outputs.set_sensitive(false);
    status.selection_started.set(true);
    status.root.set_visible(true);
    status.spinner.set_visible(true);
    status.spinner.start();
    status.label.remove_css_class("error");
    let device = playback_output_label(&output);
    status.label.set_text(&tr_with(
        "Connecting to {device}...",
        &[("device", device.as_str())],
    ));
    let transport = app.products.playback.clone();
    let selected = output.clone();
    let cancelled = Arc::new(AtomicBool::new(false));
    let closing = Arc::clone(&cancelled);
    popover.connect_closed(move |_| {
        closing.store(true, Ordering::Release);
    });
    let destroying = Arc::clone(&cancelled);
    let _ = popover.add_weak_ref_notify_local(move || {
        destroying.store(true, Ordering::Release);
    });
    let selection_cancelled = Arc::clone(&cancelled);
    let selection = app
        .products
        .runtime
        .spawn_blocking(move || transport.select_playback_output(selected, cancelled));
    let shell = Rc::downgrade(shell);
    let outputs = outputs.downgrade();
    let popover = popover.downgrade();
    let spinner = status.spinner.downgrade();
    let status_label = status.label.downgrade();
    let fail_connection = {
        let spinner = spinner.clone();
        let status_label = status_label.clone();
        move || {
            if let Some(spinner) = spinner.upgrade() {
                spinner.stop();
                spinner.set_visible(false);
            }
            if let Some(label) = status_label.upgrade() {
                label.add_css_class("error");
                label.set_text(&tr("Connection failed"));
            }
        }
    };
    gtk::glib::spawn_future_local(async move {
        let result = selection.await;
        if selection_cancelled.load(Ordering::Acquire) {
            return;
        }
        if let Some(outputs) = outputs.upgrade() {
            outputs.set_sensitive(true);
        }
        match result {
            Ok(Ok(())) => {
                let Some(shell) = shell.upgrade() else {
                    return;
                };
                if let PlaybackOutput::Remote(remote) = &output {
                    remember_remote_output(&shell, remote);
                }
                set_output_icon_active(
                    &shell.views.player_controls.output_icon,
                    output != PlaybackOutput::Local,
                );
                shell
                    .views
                    .player_controls
                    .output_button
                    .set_tooltip_text(Some(&playback_output_label(&output)));
                if let Some(app) = shell.shell() {
                    crate::player::outputs::update_local_output_button(&app);
                }
                let message = match &output {
                    PlaybackOutput::Local => tr("Playing on this device"),
                    _ => tr_with(
                        "Playing on {device}",
                        &[("device", playback_output_label(&output).as_str())],
                    ),
                };
                shell.control_feedback.show_feedback_toast(message.clone());
                if let Some(spinner) = spinner.upgrade() {
                    spinner.stop();
                }
                if let Some(popover) = popover.upgrade() {
                    popover.popdown();
                }
            }
            result => {
                fail_connection();
                if let Ok(Err(error)) = result
                    && let Some(shell) = shell.upgrade()
                {
                    shell.control_feedback.show_feedback_toast(error);
                }
            }
        }
    });
}

pub fn preview_player_seek(shell: &Rc<crate::player::PlayerUi>, seconds: u32) {
    shell.set_seek_preview_seconds(Some(seconds));
    shell
        .views
        .player_controls
        .progress
        .set_value(f64::from(seconds));
    shell
        .views
        .player_controls
        .elapsed
        .set_text(&format_duration(seconds));
    let duration_seconds = shell
        .selected_playback()
        .as_deref()
        .map(|player| (player.transport.duration_millis / 1_000).min(u64::from(u32::MAX)) as u32)
        .unwrap_or_default();
    let position = if duration_seconds == 0 {
        0.0
    } else {
        f64::from(seconds.min(duration_seconds)) / f64::from(duration_seconds)
    };
    shell
        .views
        .player_controls
        .waveform
        .set_position_fraction(position);
}

pub fn preview_player_seek_fraction(shell: &Rc<crate::player::PlayerUi>, position: f64) {
    let duration_seconds = {
        let player = shell.selected_playback();
        let Some(player) = player.as_ref() else {
            return;
        };
        let duration_seconds =
            (player.transport.duration_millis / 1_000).min(u64::from(u32::MAX)) as u32;
        if !player.transport.can_seek || !player.transport.current.as_ref().is_some_and(|media| media.live.is_none()) || duration_seconds == 0 {
            return;
        }
        duration_seconds
    };
    let seconds = seekbar_target_seconds(position * f64::from(duration_seconds), duration_seconds);
    preview_player_seek(shell, seconds);
}

pub fn commit_player_seek_preview_now(shell: &Rc<crate::player::PlayerUi>) {
    let Some(app) = shell.shell() else {
        return;
    };
    let Some(seconds) = shell.seek_preview_seconds() else {
        return;
    };
    if shell.selected_playback().as_deref().is_some_and(|player| {
        player.transport.can_seek && player.transport.current.as_ref().is_some_and(|media| media.live.is_none())
    }) {
        app.products.playback.seek_seconds(seconds);
    }
}

impl crate::player::PlayerUi {
    pub fn apply_user_volume(self: &Rc<Self>, volume: f64) {
        let Some(shell) = self.shell() else {
            return;
        };
        let volume = if volume.is_finite() {
            volume.clamp(0.0, 1.0)
        } else {
            1.0
        };
        shell.products.playback.set_volume(volume);
        let local = self
            .selected_playback()
            .as_deref()
            .map(|player| player.controls.playback_output.is_local())
            .unwrap_or_else(|| shell.products.playback.playback_output().is_local());
        if !local {
            return;
        }
        if let Some(source) = self.controls.volume_persist_source.borrow_mut().take() {
            source.remove();
        }
        let shell = Rc::clone(self);
        let source = glib::timeout_add_local_once(VOLUME_PERSIST_DELAY, move || {
            let Some(app) = shell.shell() else {
                return;
            };
            *shell.controls.volume_persist_source.borrow_mut() = None;
            app.products.playback.persist_volume(volume);
        });
        *self.controls.volume_persist_source.borrow_mut() = Some(source);
    }
}

pub fn connect_bottom_player_scale(shell: &Rc<crate::player::PlayerUi>) {
    let Some(app) = shell.shell() else {
        return;
    };
    {
        let window = app.chrome.window.clone();
        let weak = Rc::downgrade(shell);
        let watch_scale = move |window: &gtk::ApplicationWindow| {
            if let Some(surface) = window.surface() {
                let weak = weak.clone();
                surface.connect_scale_notify(move |_| {
                    if let Some(shell) = weak.upgrade() {
                        shell.dismiss_player_value_previews();
                        shell.update_bottom_player();
                    }
                });
            }
        };
        if window.is_realized() {
            watch_scale(&window);
        }
        window.connect_realize(watch_scale);
        let weak = Rc::downgrade(shell);
        let watch_visibility = move |window: &gtk::ApplicationWindow| {
            if let Some(surface) = window.surface()
                && let Ok(toplevel) = surface.dynamic_cast::<gtk::gdk::Toplevel>()
            {
                let weak = weak.clone();
                toplevel.connect_notify_local(Some("state"), move |_, _| {
                    if let Some(player) = weak.upgrade() {
                        if !super::widget_can_render(&player.views.player_controls.progress_stack) {
                            player.dismiss_player_value_previews();
                        }
                        player.sync_visualizer_state();
                        player.sync_dock_instrument_anchors();
                        if let Some(shell) = player.shell() {
                            shell.artwork.refresh_animation_visibility();
                        }
                    }
                });
            }
        };
        if window.is_realized() {
            watch_visibility(&window);
        }
        window.connect_realize(watch_visibility);
        let weak = Rc::downgrade(shell);
        window.connect_map(move |_| {
            if let Some(player) = weak.upgrade() {
                player.sync_visualizer_state();
                player.sync_dock_instrument_anchors();
                if let Some(shell) = player.shell() {
                    shell.artwork.refresh_animation_visibility();
                }
            }
        });
        let weak = Rc::downgrade(shell);
        window.connect_unmap(move |_| {
            if let Some(player) = weak.upgrade() {
                player.dismiss_player_value_previews();
                player.sync_visualizer_state();
                if let Some(shell) = player.shell() {
                    shell.artwork.refresh_animation_visibility();
                }
            }
        });
        let weak = Rc::downgrade(shell);
        gtk::prelude::GtkWindowExt::connect_is_active_notify(&window, move |window| {
            if !gtk::prelude::GtkWindowExt::is_active(window)
                && let Some(player) = weak.upgrade()
            {
                player.dismiss_player_value_previews();
            }
        });
        for area in [
            &shell.views.visualizer.fullscreen_area,
            &shell.views.visualizer.sidebar_area,
            &shell.views.visualizer.dock_area,
        ] {
            let weak = Rc::downgrade(shell);
            let sync = move |_: &super::visualizer::Visualizer| {
                if let Some(player) = weak.upgrade() {
                    player.sync_visualizer_state();
                }
            };
            area.connect_map(sync.clone());
            area.connect_unmap(sync);
        }
    }
}

impl Drop for PlayerControls {
    fn drop(&mut self) {
        for popup in &mut self.dock_popovers {
            if let Some(popover) = popup.get_mut().take() {
                popover.popdown();
                popover.set_child(None::<&gtk::Widget>);
                if popover.parent().is_some() {
                    popover.unparent();
                }
            }
        }
    }
}

impl PlayerControls {
    /// Close and Lyrics stand in the place of what is playing.
    pub(crate) fn view_seat_shown(&self) -> bool {
        self.view_seat.is_visible()
    }
}

impl crate::player::PlayerUi {
    /// The refined seek rail is limited to the normal desktop installer layout.
    pub(super) fn sync_refined_progress_style(&self) {
        let bar = &self.views.player_controls.bar;
        let enabled = bar.has_css_class("freequency-floating-player")
            && !adw::StyleManager::default().is_high_contrast()
            && self.shell().is_some_and(|shell| {
                shell.products.diagnostics.build().package == "Windows installer"
            });
        if enabled {
            bar.add_css_class("freequency-progress-refined");
        } else {
            bar.remove_css_class("freequency-progress-refined");
        }
    }

    /// Arranges the bar for its size, the fullscreen player and the mini player.
    pub fn apply_bottom_player_layout(&self) {
        let player = &self.views.player_controls;
        let window_width = player.width.get();
        if window_width <= 0 {
            return;
        }
        let fullscreen = self.fullscreen_player_visible();
        let mini = self.mini.get();
        let installer = self.shell().is_some_and(|shell| {
            shell.products.diagnostics.build().package == "Windows installer"
        });
        // Only the library's Windows installer dock follows the central pane.
        // The mini player and cover-focused fullscreen keep the full window.
        let adaptive = installer && !fullscreen && mini == super::MiniPlayer::Off;
        let (start, end) = if adaptive { player.library_insets.get() } else { (0, 0) };
        let available_width = (window_width - start - end).max(1);
        let base_margin = floating_player_margin(available_width, fullscreen, mini);
        let floating = base_margin != 0;
        let dock = floating && installer;
        // A desktop dock always offers both buttons. A compact slot that
        // cannot fit temporarily becomes floating, without changing the
        // user's remembered presentation.
        let memory = self.shell().map_or_else(DockInstrumentMemory::default, |shell| {
            shell.settings.current.borrow().layout.dock_instruments
        });
        let (requested, remembered) = DockPanels::from_memory(memory);
        let (compact_panels, expanded) = freequency_dock_presentations(
            available_width, dock, requested, remembered,
        );
        let panels = if dock { requested } else { DockPanels::default() };
        let (left_margin, right_margin, width) = if dock {
            freequency_centered_dock_geometry(available_width, base_margin, compact_panels)
        } else {
            let margin = freequency_dock_margin(available_width, base_margin, installer);
            (margin, margin, available_width - 2 * margin)
        };
        player.dock_visible.set(panels);
        player.dock_expanded_visible.set(expanded);
        player.dock_detail_requested.set(panels.intersection(remembered));
        player.dock_monitor_button.set_visible(dock);
        player.dock_eq_button.set_visible(dock);
        if !dock {
            self.close_dock_aux_popovers();
        }
        self.place_dock_right_tools(dock);
        set_active(&player.dock_monitor_button, panels.monitor);
        set_active(&player.dock_eq_button, panels.equalizer);
        if panels.equalizer && player.dock_eq_refresh.borrow().is_none() {
            if let Some(shell) = self.shell() {
                let (editor, refresh, detail) = super::quick_equalizer::dock_editor(
                    &shell, player.dock_eq_expand.clone(),
                );
                player.dock_eq_compact.prepend(&editor);
                player.dock_details[1].append(&detail);
                *player.dock_eq_refresh.borrow_mut() = Some(refresh);
            }
        }
        self.sync_dock_instrument(false, compact_panels.monitor, expanded.monitor);
        self.sync_dock_instrument(true, compact_panels.equalizer, expanded.equalizer);
        // Expand/collapse remains a user action even when the compact
        // surface has temporarily floated. It never changes the DSP.
        player.dock_monitor_expand.set_sensitive(panels.monitor);
        player.dock_eq_expand.set_sensitive(panels.equalizer);
        self.place_dock_spectrum(panels.equalizer);
        self.refresh_dock_equalizer();
        // The overlay's allocation, rather than an invisible full-window
        // surface, limits hit testing to the floating controls.
        let overlay = adaptive && dock;
        player.root.set_margin_start(if overlay { start + left_margin } else { 0 });
        player.root.set_margin_end(if overlay { end + right_margin } else { 0 });
        player.edge.set_margin_start(if overlay { 0 } else { start + left_margin });
        player.edge.set_margin_end(if overlay { 0 } else { end + right_margin });
        player.edge.set_margin_bottom(if floating && !overlay {
            FREEQUENCY_FLOATING_PLAYER_BOTTOM_MARGIN
        } else {
            0
        });
        if floating {
            player.bar.add_css_class("freequency-floating-player");
        } else {
            player.bar.remove_css_class("freequency-floating-player");
        }
        if dock {
            player.bar.add_css_class("freequency-desktop-dock");
        } else {
            player.bar.remove_css_class("freequency-desktop-dock");
        }
        self.sync_refined_progress_style();
        player.dock_width.set(width);
        let density = adaptive.then(|| DockDensity::for_core(width));
        if player.dock_density.replace(density) != density {
            player.now_playing.set_spacing(density.map_or(
                BOTTOM_PLAYER_NOW_PLAYING_SPACING, DockDensity::identity_spacing,
            ));
        }
        let layout = bottom_player_layout(width, self.fullscreen_player_visible(), self.mini.get());
        player.layout.set(layout);
        let desktop = layout == BottomPlayerLayout::Desktop;
        // The moon replaces Extras on the reference desktop dock. The
        // original settings shortcut remains in other layouts.
        if dock && desktop {
            player.settings_button.popdown();
        }
        player.settings_button.set_visible(!(dock && desktop));
        let compact = layout == BottomPlayerLayout::Compact;
        let strip = layout == BottomPlayerLayout::Strip;
        player.bar.set_height_request(if strip {
            BOTTOM_PLAYER_STRIP_HEIGHT
        } else if dock {
            FREEQUENCY_DOCK_HEIGHT
        } else if floating {
            FREEQUENCY_FLOATING_PLAYER_HEIGHT
        } else {
            BOTTOM_PLAYER_HEIGHT
        });
        // Only the desktop row and the compact layout show what is playing; the fullscreen player
        // and the mini players show it themselves.
        player.left_slot.set_visible(desktop || compact);
        // An open fullscreen player shows what is playing itself: Close and Lyrics take that
        // seat in the desktop row, and a row of their own above the narrow bar.
        let player_open =
            self.fullscreen_player_visible() && self.mini.get() == super::MiniPlayer::Off;
        let seat = desktop && player_open;
        player.now_playing.set_visible(!seat);
        player.view_seat.set_visible(seat);
        // The library retains a direct queue action in desktop and compact layouts.
        // Mini and fullscreen keep their existing controls.
        player.library_queue_button.set_visible(!self.fullscreen_player_visible()
            && self.mini.get() == super::MiniPlayer::Off);
        self.views
            .fullscreen_player
            .host_toggles(seat.then_some(&player.view_seat));
        // The player's end keeps Favorite and Queue: where it cannot hold them beside the
        // volume slider, the slider folds into the volume button's popover.
        let tight = seat
            && bottom_player_side_width(width)
                < bottom_player_action_min_width(BottomPlayerActions::Queue);
        // The controls layout and the strip keep volume and favorite next to their controls, and
        // the compact layout leaves them to the fullscreen player, so only the desktop row keeps
        // the action surface.
        player.right_slot.set_visible(desktop);
        if seat {
            self.apply_bottom_player_actions(BottomPlayerActions::Queue);
            if tight {
                // The folded slider leaves its room to the sleep timer.
                player.sleep_timer.set_spare_width(
                    bottom_player_side_width(width)
                        - bottom_player_action_min_width(BottomPlayerActions::Queue)
                        + BOTTOM_PLAYER_VOLUME_SLOT_LAYOUT_WIDTH,
                );
            }
        } else if desktop {
            self.apply_bottom_player_actions(bottom_player_actions(width));
        } else {
            player.favorite_button.set_visible(matches!(
                layout,
                BottomPlayerLayout::Controls | BottomPlayerLayout::Compact
            ));
            player.queue_button.set_visible(false);
            player.sleep_timer.set_spare_width(0);
        }
        self.place_bottom_player_volume(!desktop || tight);
        if let Some(sync) = player.dock_meter_sync.borrow().as_ref() {
            sync();
        }
        self.update_right_panel_button();
        self.sync_bottom_player_rating();

        let transport_width = match layout {
            BottomPlayerLayout::Desktop => BOTTOM_PLAYER_TRANSPORT_WIDTH,
            BottomPlayerLayout::Compact => BOTTOM_PLAYER_COMPACT_TRANSPORT_WIDTH,
            BottomPlayerLayout::Controls | BottomPlayerLayout::Strip => {
                bottom_player_content_width(width).max(BOTTOM_PLAYER_CONTROLS_TRANSPORT_WIDTH)
            }
        };
        let (row_height, center_y) = if strip {
            (
                BOTTOM_PLAYER_STRIP_ROW_HEIGHT,
                BOTTOM_PLAYER_STRIP_BUTTON_CENTER_Y,
            )
        } else if compact {
            (
                BOTTOM_PLAYER_BUTTON_ROW_HEIGHT,
                BOTTOM_PLAYER_COMPACT_BUTTON_CENTER_Y,
            )
        } else {
            (
                BOTTOM_PLAYER_BUTTON_ROW_HEIGHT,
                BOTTOM_PLAYER_BUTTON_CENTER_Y,
            )
        };
        player.transport.set_width_request(transport_width);
        player.transport_slot.set_width_request(transport_width);
        player
            .transport_buttons
            .set_size_request(transport_width, row_height);
        player.now_playing_wall.set_width_request(1);
        player.transport_slot.set_hexpand(!desktop && !compact);
        let (up, gap) = if layout == BottomPlayerLayout::Controls {
            controls_row(transport_width)
        } else {
            (0, 0.0)
        };
        self.place_bottom_player_seek_buttons(layout, up);
        let controls = layout == BottomPlayerLayout::Controls;
        let all_buttons =
            controls || !strip && !compact && transport_width >= BOTTOM_PLAYER_TRANSPORT_WIDTH;
        let side = BOTTOM_PLAYER_SIDE_BUTTON_SIZE;
        for (button, slot, visible) in [
            (
                player.dj_button.upcast_ref::<gtk::Widget>(),
                -3.0,
                all_buttons,
            ),
            (player.shuffle_button.upcast_ref(), -2.0, !strip && !compact),
            (player.volume_button.upcast_ref(), -2.0, strip || compact),
            (player.favorite_button.upcast_ref(), 2.0, compact),
            (player.previous_button.upcast_ref(), -1.0, true),
            (player.next_button.upcast_ref(), 1.0, true),
            (player.repeat_button.upcast_ref(), 2.0, !compact),
            (player.mix_button.upcast_ref(), 3.0, all_buttons),
        ] {
            if button.parent().as_ref() != Some(player.transport_buttons.upcast_ref()) {
                continue;
            }
            button.set_visible(visible);
            if visible {
                move_transport_button(
                    &player.transport_buttons,
                    button,
                    transport_width,
                    center_y,
                    slot,
                    side,
                );
            }
        }
        let play = BOTTOM_PLAYER_PLAY_BUTTON_SIZE;
        for button in [
            player.play_ring.upcast_ref::<gtk::Widget>(),
            player.play_button.upcast_ref(),
        ] {
            move_transport_button(
                &player.transport_buttons,
                button,
                transport_width,
                center_y,
                0.0,
                play,
            );
        }
        // Keep the integrated transport in the reference layout without
        // changing the width budget, seek row or the original button centers.
        let grouped = dock && desktop;
        if player.play_button.has_css_class("freequency-transport-member") != grouped {
            player.transport_cluster.set_visible(grouped);
            for button in [&player.previous_button, &player.next_button, &player.play_button] {
                if grouped {
                    button.add_css_class("freequency-transport-member");
                } else {
                    button.remove_css_class("freequency-transport-member");
                }
            }
            let play_width = if grouped { DOCK_PLAY_BUTTON_WIDTH } else { play };
            player.play_button.set_size_request(play_width, play);
            player.play_ring.set_size_request(play_width, play);
        }
        if grouped {
            let (x, y, frame_width, frame_height) = dock_transport_frame(transport_width, center_y);
            player.transport_cluster.set_size_request(frame_width, frame_height);
            player.transport_buttons.move_(&player.transport_cluster, x, y);
            let x = (f64::from(transport_width) - f64::from(DOCK_PLAY_BUTTON_WIDTH)) / 2.0;
            let y = center_y - f64::from(play) / 2.0;
            player.transport_buttons.move_(&player.play_button, x, y);
            player.transport_buttons.move_(&player.play_ring, x, y);
        }
        // The controls layout's row: its five and the extras that went up, centered and evenly
        // apart, in the seek bar's row's order. The extras that stayed down show there.
        if controls {
            let extras = self.controls_extras();
            for button in &extras {
                button.set_visible(true);
            }
            let [dj, mix, sleep, settings, volume, favorite] = &extras;
            let up_here = |button: &gtk::Widget| {
                extras[..up]
                    .contains(button)
                    .then(|| (button.clone(), side))
            };
            let row: Vec<(gtk::Widget, i32)> = [sleep, volume, dj]
                .into_iter()
                .filter_map(|button| up_here(button))
                .chain([
                    (player.shuffle_button.clone().upcast(), side),
                    (player.previous_button.clone().upcast(), side),
                    (player.play_button.clone().upcast(), play),
                    (player.next_button.clone().upcast(), side),
                    (player.repeat_button.clone().upcast(), side),
                ])
                .chain(
                    [mix, favorite, settings]
                        .into_iter()
                        .filter_map(|button| up_here(button)),
                )
                .collect();
            let gaps = (row.len() - 1) as f64;
            let row_width = row.iter().map(|(_, size)| f64::from(*size)).sum::<f64>() + gaps * gap;
            let mut center = (f64::from(transport_width) - row_width + f64::from(side)) / 2.0;
            let mut previous_radius = None;
            for (button, size) in &row {
                let radius = f64::from(*size) / 2.0;
                if let Some(previous) = previous_radius {
                    center += previous + gap + radius;
                }
                previous_radius = Some(radius);
                button.set_visible(true);
                let (x, y) = (center - radius, center_y - radius);
                player.transport_buttons.move_(button, x, y);
                if button == player.play_button.upcast_ref::<gtk::Widget>() {
                    player.transport_buttons.move_(&player.play_ring, x, y);
                }
            }
        }

        self.place_bottom_player_progress(compact, dock);
        // The seek bar's row keeps its buttons: the seek bar and its times give way to them.
        let seek_bar = !controls || {
            let down = 6 - up as i32;
            let spacing = BOTTOM_PLAYER_PROGRESS_SPACING;
            transport_width
                >= down * (BOTTOM_PLAYER_SEEK_BUTTON_SIZE + spacing)
                    + widget_natural_width(&player.elapsed)
                    + widget_natural_width(&player.duration)
                    + 2 * spacing
                    + BOTTOM_PLAYER_CONTROLS_SEEK_MIN_WIDTH
        };
        // A station has no position for the compact layout's bare seek bar to show, and its
        // Live stays where the controls layout's buttons took the seek bar's room.
        let live = player.live_stream.get();
        player
            .progress_stack
            .set_visible(seek_bar && !(compact && live));
        player.elapsed.set_visible(seek_bar && !compact && !live);
        player
            .duration
            .set_visible(seek_bar && !compact && !live);
        // The strip puts the seek bar above its single row of buttons.
        if strip {
            player.progress_row.add_css_class("above-controls");
            player
                .transport
                .reorder_child_after(&player.progress_row, None::<&gtk::Widget>);
        } else if !compact {
            player.progress_row.remove_css_class("above-controls");
            if !dock {
                player
                    .transport
                    .reorder_child_after(&player.progress_row, Some(&player.transport_buttons));
            }
        }
        self.show_bottom_player_seekbar();
        player.actions.set_visible(desktop);
        // The dock stretches the seek row across its own width. The legacy desktop
        // transport keeps its centered rail; the other layouts preserve their hosts.
        player.progress_row.set_halign(if dock {
            gtk::Align::Fill
        } else if desktop || !seek_bar {
            gtk::Align::Center
        } else {
            gtk::Align::Fill
        });
        player.progress_row.set_hexpand(dock);
        player.progress_stack.set_hexpand(dock || !desktop);
        let progress_width = if desktop && !dock {
            // Keep the action surface inside its equal side allocation. The progress row yields
            // when necessary so the two side slots remain the same width around the transport.
            centered_progress_width(
                bottom_player_progress_width(width),
                bottom_player_content_width(width),
                widget_natural_width(&player.actions),
                widget_natural_width(&player.elapsed)
                    + widget_natural_width(&player.duration)
                    + BOTTOM_PLAYER_PROGRESS_SPACING * 2,
            )
        } else {
            1
        };
        player.progress.set_width_request(progress_width);
        player.progress_stack.set_size_request(
            progress_width,
            if compact {
                -1
            } else {
                BOTTOM_PLAYER_WAVEFORM_HEIGHT
            },
        );
        player.waveform.widget().set_width_request(progress_width);
        player.waveform.widget().set_content_width(progress_width);
        self.show_bottom_player_live();
        self.sync_dock_spectrum_visibility();
        if let Some(shell) = self.shell() {
            shell.sync_library_dock_layer(overlay);
        }
        self.sync_dock_instrument_anchors();
    }

    pub(super) fn refresh_dock_equalizer(&self) {
        if let Some(refresh) = self.views.player_controls.dock_eq_refresh.borrow().as_ref() {
            refresh();
        }
    }

    /// Do not leave a pending expansion when the relevant control is unavailable.
    pub(crate) fn toggle_dock_panel_shortcut(&self, equalizer: bool) {
        let controls = &self.views.player_controls;
        let button = if equalizer {
            &controls.dock_eq_button
        } else {
            &controls.dock_monitor_button
        };
        if button.is_mapped() && button.is_sensitive() {
            self.toggle_dock_panel(equalizer);
        }
    }

    pub(crate) fn refresh_dock_shortcut_tooltips(&self, input: &rufin_core::settings::shortcuts::InputSettings) {
        use crate::shell::shell::shortcuts::shortcut_tooltip;
        use rufin_core::settings::shortcuts::ShortcutAction;
        let controls = &self.views.player_controls;
        for (button, action) in [
            (&controls.library_queue_button, ShortcutAction::ToggleQueue),
            (&controls.queue_button, ShortcutAction::ToggleQueue),
            (&controls.dock_eq_button, ShortcutAction::ToggleDockEqualizer),
            (&controls.dock_monitor_button, ShortcutAction::ToggleDockMonitor),
        ] {
            let mut tooltip = shortcut_tooltip(input, action);
            if matches!(action, ShortcutAction::ToggleDockEqualizer | ShortcutAction::ToggleDockMonitor) {
                tooltip.push_str("\n");
                tooltip.push_str(&tr("View modes: right click or Shift+F10"));
            }
            button.set_tooltip_text(Some(&tooltip));
        }
    }

    /// Save only explicit presentation changes. Width, route, and map changes
    /// project the remembered modes but never write them to preferences.
    fn update_dock_mode(&self, equalizer: bool, change: impl FnOnce(DockInstrumentMode) -> DockInstrumentMode) {
        let Some(shell) = self.shell() else { return };
        shell.settings.update_app_settings("dock instrument mode", |settings| {
            let mode = settings.layout.dock_instruments.mode_mut(equalizer);
            let next = change(*mode);
            let changed = *mode != next;
            *mode = next;
            changed
        });
        self.apply_bottom_player_layout();
    }

    fn toggle_dock_panel(&self, equalizer: bool) {
        if self.quad_dock_active() {
            self.update_dock_mode(equalizer, DockInstrumentMode::toggled);
        }
    }

    fn toggle_dock_expansion(&self, equalizer: bool) {
        if self.views.player_controls.dock_visible.get().contains(equalizer) {
            self.update_dock_mode(equalizer, DockInstrumentMode::toggled_expansion);
        }
    }

    /// Keep a single compact host and a single complementary detail per
    /// instrument. Only the compact host moves, and only when width requires it.
    fn sync_dock_instrument(&self, equalizer: bool, compact: bool, expanded: bool) {
        let player = &self.views.player_controls;
        let index = if equalizer { 1 } else { 0 };
        let (slot, host, anchor, arrow) = if equalizer {
            (&player.dock_equalizer, &player.dock_eq_host, &player.dock_eq_button, &player.dock_eq_expand)
        } else {
            (&player.dock_monitor, &player.dock_monitor_host, &player.dock_monitor_button, &player.dock_monitor_expand)
        };
        let popup = &player.dock_popovers[index];
        let body = &player.dock_float_bodies[index];
        let float_host = &player.dock_float_hosts[index];
        let detail = &player.dock_details[index];
        let detail_requested = player.dock_detail_requested.get().contains(equalizer);
        sync_dock_expand_button(arrow, equalizer, detail_requested);
        let float_compact = expanded && !compact;
        let in_slot = host.parent().as_ref() == Some(slot.upcast_ref());
        if float_compact == in_slot {
            host.set_visible(false);
            if in_slot {
                slot.remove_overlay(host);
                body.append(host);
            } else {
                body.remove(host);
                slot.add_overlay(host);
                slot.set_measure_overlay(host, false);
                slot.set_clip_overlay(host, true);
            }
            host.set_visible(true);
        }
        slot.set_visible(compact);
        if expanded && popup.borrow().is_none() {
            let popover = gtk::Popover::builder()
                .autohide(false)
                .has_arrow(false)
                .position(gtk::PositionType::Top)
                .css_classes(["freequency-dock-instrument-popover"])
                .build();
            popover.set_parent(anchor);
            popover.set_child(Some(float_host));
            *popup.borrow_mut() = Some(popover.clone());
            detail.set_visible(detail_requested);
            if let Some(shell) = self.shell() {
                let weak = Rc::downgrade(&shell.player_ui);
                popover.connect_closed(move |popover| {
                    if popover.has_css_class("freequency-dock-dialog-suspended")
                        || popover.has_css_class("freequency-dock-space-suspended")
                        || !popover.parent().is_some_and(|anchor| super::widget_can_render(&anchor))
                    {
                        return;
                    }
                    let weak = weak.clone();
                    let dismissed = popover.clone();
                    glib::idle_add_local_once(move || {
                        let Some(player) = weak.upgrade() else { return };
                        let controls = &player.views.player_controls;
                        let current = controls.dock_popovers[index].borrow().as_ref()
                            .is_some_and(|p| *p == dismissed);
                        if !current || !super::widget_can_render(&controls.root)
                            || dismissed.has_css_class("freequency-dock-space-suspended")
                            || dismissed.is_mapped()
                        {
                            return;
                        }
                        // Escape closes a temporary floating compact; a detail
                        // above an inline compact collapses back to that compact.
                        let inline = if equalizer { &controls.dock_equalizer } else { &controls.dock_monitor };
                        if inline.is_visible() && controls.dock_detail_requested.get().contains(equalizer) {
                            player.toggle_dock_expansion(equalizer);
                        } else {
                            player.toggle_dock_panel(equalizer);
                        }
                    });
                });
                let weak = Rc::downgrade(&shell.player_ui);
                glib::idle_add_local_once(move || {
                    let Some(player) = weak.upgrade() else { return };
                    let controls = &player.views.player_controls;
                    if controls.dock_popovers[index].borrow().as_ref().is_some_and(|p| *p == popover)
                        && super::widget_can_render(&controls.root)
                    {
                        player.reflow_dock_popovers();
                    }
                });
            }
        } else if !expanded && let Some(popover) = popup.take() {
            detail.set_visible(false);
            popover.popdown();
            popover.set_child(None::<&gtk::Widget>);
            if popover.parent().is_some() {
                popover.unparent();
            }
        }
    }

    /// Move the already-running spectrum, never create a second visualizer
    /// or analysis subscriber. Its normal visibility rules remain unchanged.
    fn place_dock_spectrum(&self, equalizer_open: bool) {
        let player = &self.views.player_controls;
        let spectrum = &self.views.visualizer.dock_area;
        let target = if equalizer_open { &player.dock_eq_compact } else { &player.dock_spectrum_home };
        if spectrum.parent().as_ref() == Some(target.upcast_ref()) { return; }
        if let Some(parent) = spectrum.parent().and_downcast::<gtk::Box>() {
            parent.remove(spectrum);
        }
        if equalizer_open {
            spectrum.set_margin_start(8);
            spectrum.set_margin_end(8);
            target.append(spectrum);
        } else {
            spectrum.set_margin_start(16);
            spectrum.set_margin_end(16);
            target.prepend(spectrum);
        }
    }

    /// Keep the approved symmetric action columns without duplicating any
    /// controls or moving the legacy output button into the desktop dock.
    fn place_dock_right_tools(&self, dock: bool) {
        let player = &self.views.player_controls;
        let in_column = player.local_output_button.parent().as_ref()
            == Some(player.dock_right_tools.upcast_ref());
        if dock != in_column {
            if dock {
                player.volume_group.remove(&player.local_output_button);
                player.dock_right_tools.prepend(&player.local_output_button);
                player.local_output_button.add_css_class("freequency-dock-toggle");
            } else {
                player.local_output_button.remove_css_class("freequency-dock-toggle");
                player.dock_right_tools.remove(&player.local_output_button);
                player.volume_group.insert_child_after(&player.local_output_button, Some(&player.quick_equalizer_button));
            }
        }
        player.dock_right_tools.set_visible(dock);
    }

    /// Align the floating surface to the allocated playback bar, not to the
    /// center of its toggle. The same anchor policy can serve Queue and Output.
    fn align_dock_instrument(&self, popover: &gtk::Popover, right: bool) {
        self.align_dock_popup_at(popover, Some(right), 0);
    }

    fn align_dock_popup_at(&self, popover: &gtk::Popover, side: Option<bool>, offset: i32) {
        let player = &self.views.player_controls;
        if !player.bar.has_css_class("freequency-desktop-dock") {
            return;
        }
        let Some(parent) = popover.parent() else { return };
        let Some(bounds) = player.bar.compute_bounds(&parent) else { return };
        if bounds.width() <= 1.0 {
            return;
        }
        let width = popover.measure(gtk::Orientation::Horizontal, -1).1.max(
            popover.child().map_or(1, |child| widget_natural_width(&child) + 18),
        );
        let x = side.map_or_else(
            || {
                player.dock_core.compute_bounds(&parent).map_or_else(
                    || (bounds.x() + bounds.width() / 2.0).round() as i32,
                    |core| (core.x() + core.width() / 2.0).round() as i32,
                )
            },
            |right| freequency_dock_popup_center(
                bounds.x().round() as i32, bounds.width().round() as i32, width, right,
            ),
        );
        // Anchor vertically above the whole surface, including the spectrum.
        let top = player.root.compute_bounds(&parent).map_or(bounds.y(), |root| root.y());
        set_dock_popup_point(popover, x, top.round() as i32 - super::dock_layout::GAP - offset);
    }

    pub(super) fn quad_dock_active(&self) -> bool {
        self.views.player_controls.bar.has_css_class("freequency-desktop-dock")
    }

    /// The timer follows the stable core center, not its trigger button.
    fn align_dock_timer(&self, popover: &gtk::Popover) {
        if !self.quad_dock_active() {
            popover.set_pointing_to(None);
            return;
        }
        self.align_dock_popup_at(popover, None, 0);
    }

    fn visible_dock_timer(&self) -> Option<gtk::Popover> {
        self.views.player_controls.sleep_timer.button().popover()
            .filter(|popup| self.quad_dock_active() && popup.is_visible())
    }

    fn quad_dock_room(&self) -> Option<i32> {
        let shell = self.shell()?;
        let bounds = self.views.player_controls.root.compute_bounds(&shell.chrome.window)?;
        // Leave the top bar and the gap above the spectrum free.
        Some((bounds.y().floor() as i32 - 40 - super::dock_layout::GAP).max(1))
    }

    pub(super) fn dock_aux_popover(&self, right: bool) -> Option<gtk::Popover> {
        self.views.player_controls.dock_aux_popovers[if right { 1 } else { 0 }]
            .borrow().as_ref().and_then(|weak| weak.upgrade())
            .filter(|popover| popover.parent().is_some())
    }

    /// Wrap only the desktop dock auxiliaries. Their existing internal list
    /// scrollers remain in place; this outer one is a fallback at small heights.
    pub(super) fn dock_aux_host(child: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
        let scroller = dock_panel_scroller();
        scroller.set_min_content_width(super::dock_layout::AUX_WIDTH);
        scroller.set_max_content_width(super::dock_layout::AUX_WIDTH);
        scroller.set_child(Some(child));
        scroller
    }

    /// Register without overwriting the user's instrument presentation.
    pub(super) fn register_dock_aux(self: &Rc<Self>, popover: &gtk::Popover, right: bool) {
        let index = if right { 1 } else { 0 };
        let player = &self.views.player_controls;
        popover.set_autohide(false);
        popover.set_has_arrow(false);
        popover.add_css_class("freequency-dock-instrument-popover");
        player.dock_aux_popovers[index].replace(Some(popover.downgrade()));
        // Hardware output styling follows its map/unmap lifecycle.
        let weak = Rc::downgrade(self);
        let forget = move |popover: &gtk::Popover| {
            if popover.has_css_class("freequency-dock-dialog-suspended") { return; }
            if let Some(player) = weak.upgrade() {
                player.forget_dock_aux(popover, right);
            }
        };
        popover.connect_closed(forget.clone());
        popover.connect_unmap(forget);
        let keys = gtk::EventControllerKey::new();
        let weak = popover.downgrade();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key == gtk::gdk::Key::Escape && let Some(popover) = weak.upgrade() {
                popover.popdown();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        popover.add_controller(keys);
        // In case the window leaves the desktop topology before the first
        // map, release the weak registration and its pressed state.
        let weak_player = Rc::downgrade(self);
        let weak_popup = popover.downgrade();
        glib::idle_add_local_once(move || {
            if let (Some(player), Some(popover)) = (weak_player.upgrade(), weak_popup.upgrade())
                && !popover.is_mapped()
            {
                player.forget_dock_aux(&popover, right);
            }
        });
        self.reflow_dock_popovers();
    }

    fn forget_dock_aux(&self, popover: &gtk::Popover, right: bool) {
        let player = &self.views.player_controls;
        let slot = &player.dock_aux_popovers[if right { 1 } else { 0 }];
        let matches = slot.borrow().as_ref().and_then(|weak| weak.upgrade())
            .is_some_and(|current| current == *popover);
        if matches {
            slot.take();
            if right {
                set_active(&player.local_output_button, false);
            }
            self.sync_dock_instrument_anchors();
        }
    }

    pub(super) fn close_dock_aux(&self, right: bool) {
        if let Some(popover) = self.dock_aux_popover(right) {
            self.forget_dock_aux(&popover, right);
            popover.popdown();
        }
    }

    pub(super) fn close_dock_aux_popovers(&self) {
        self.close_dock_aux(false);
        self.close_dock_aux(true);
    }

    fn set_dock_popup_height(scroller: &gtk::ScrolledWindow, total: i32) {
        let content = (total - super::dock_layout::FRAME).max(1);
        if scroller.min_content_height() != content || scroller.max_content_height() != content {
            scroller.set_min_content_height(-1);
            scroller.set_max_content_height(content);
            scroller.set_min_content_height(content);
        }
    }

    /// Coordinate both columns using the real allocation. No playback tick
    /// or permanent frame callback is involved.
    fn reflow_dock_popovers(&self) {
        if !self.quad_dock_active()
            || !super::widget_can_render(&self.views.player_controls.root)
        {
            return;
        }
        if let Some(popover) = self.visible_dock_timer() {
            self.align_dock_timer(&popover);
            // The relative anchor can stay identical on a height-only resize.
            // Refresh the viewport budget even in that case.
            popover.notify("pointing-to");
        }
        let Some(room) = self.quad_dock_room() else { return };
        let player = &self.views.player_controls;
        for (index, host) in player.dock_float_hosts.iter().enumerate() {
            let right = index == 1;
            let instrument = player.dock_popovers[index].borrow().as_ref().cloned();
            let aux = self.dock_aux_popover(right);
            let inline = if right { &player.dock_equalizer } else { &player.dock_monitor };
            let float_compact = !inline.is_visible();
            let requested = player.dock_detail_requested.get().contains(right);
            let detail = &player.dock_details[index];
            let width = (player.bar.width() / 2 - super::dock_layout::GAP).clamp(320, 440);
            let compact_host = if right { &player.dock_eq_host } else { &player.dock_monitor_host };
            let compact_min = if float_compact {
                compact_host.child().map_or(0, |child| child.measure(gtk::Orientation::Vertical, width).0)
            } else { 0 };
            let detail_min = detail.first_child().map_or(0, |child|
                child.measure(gtk::Orientation::Vertical, width).0);
            let required = super::dock_layout::FRAME + detail_min + compact_min
                + if float_compact { super::dock_layout::GAP } else { 0 };
            let mut detail_budget = super::dock_layout::detail_budget(room, float_compact, requested, right)
                && room >= required;
            let mut plan = super::dock_layout::projection_column(
                room, instrument.is_some() && float_compact,
                instrument.is_some() && detail_budget, aux.is_some(), right,
            );
            if detail_budget && plan.instrument < required {
                detail_budget = false;
                plan = super::dock_layout::projection_column(
                    room, instrument.is_some() && float_compact, false, aux.is_some(), right,
                );
            }
            if instrument.is_some() && float_compact && !detail_budget
                && plan.instrument < compact_min + super::dock_layout::FRAME
                && aux.is_some()
            {
                plan = super::dock_layout::projection_column(room, false, false, true, right);
            }
            let show_instrument = instrument.is_some() && plan.instrument > 0
                && (float_compact || detail_budget);
            let mut offset = plan.offset();
            let arrow = if right { &player.dock_eq_expand } else { &player.dock_monitor_expand };
            sync_dock_expand_button(arrow, right, requested);
            if requested && !detail_budget {
                let label = tr("Expanded view returns when space is available");
                arrow.set_tooltip_text(Some(&label));
                arrow.update_property(&[gtk::accessible::Property::Description(&label)]);
            } else {
                arrow.update_property(&[gtk::accessible::Property::Description("")]);
            }
            if let Some(instrument) = instrument.as_ref() {
                if !show_instrument {
                    detail.set_visible(false);
                    instrument.add_css_class("freequency-dock-space-suspended");
                    if instrument.is_mapped() { instrument.popdown(); }
                } else {
                    // A competing auxiliary may only receive space left after
                    // the readable detail. Preserve the requested state on resize.
                    let show_detail = detail_budget && plan.instrument >= required;
                    if detail.is_visible() != show_detail { detail.set_visible(show_detail); }
                    instrument.remove_css_class("freequency-dock-space-suspended");
                    if host.min_content_width() != width || host.max_content_width() != width {
                        host.set_min_content_width(-1);
                        host.set_max_content_width(width);
                        host.set_min_content_width(width);
                    }
                    Self::set_dock_popup_height(host, plan.instrument);
                    self.align_dock_instrument(instrument, right);
                    if !instrument.is_mapped()
                        && !instrument.has_css_class("freequency-dock-dialog-suspended")
                        && instrument.parent().is_some_and(|anchor| super::widget_can_render(&anchor))
                    {
                        instrument.popup();
                    }
                }
                if show_instrument && aux.is_some() {
                    let width = instrument.measure(gtk::Orientation::Horizontal, -1).1;
                    let measured = instrument.measure(gtk::Orientation::Vertical, width.max(1)).1;
                    offset = offset.max(measured + super::dock_layout::GAP);
                }
            }
            if let Some(aux) = aux {
                // The actual native minimum can exceed the estimated budget.
                // Suspend only the instrument projection, not the auxiliary or memory.
                if show_instrument && room - offset < super::dock_layout::AUX_MINIMUM {
                    if let Some(instrument) = instrument.as_ref() {
                        instrument.add_css_class("freequency-dock-space-suspended");
                        if instrument.is_mapped() { instrument.popdown(); }
                    }
                    offset = 0;
                    plan = super::dock_layout::projection_column(room, false, false, true, right);
                }
                let height = plan.auxiliary.min((room - offset).max(1)).max(1);
                if aux.has_css_class("freequency-local-output-popover") {
                    super::outputs::fit_local_output_popover(&aux, height);
                } else if let Some(scroller) = aux.child().and_downcast::<gtk::ScrolledWindow>() {
                    let width = super::dock_layout::AUX_WIDTH.min(
                        (player.bar.width() / 2 - super::dock_layout::GAP - super::dock_layout::FRAME).max(1),
                    );
                    if scroller.min_content_width() != width || scroller.max_content_width() != width {
                        scroller.set_min_content_width(-1);
                        scroller.set_max_content_width(width);
                        scroller.set_min_content_width(width);
                    }
                    Self::set_dock_popup_height(&scroller, height);
                }
                self.align_dock_popup_at(&aux, Some(right), offset);
            }
        }
    }

    /// Defer geometry changes out of GTK allocation, and coalesce all
    /// sidebar, window, content and toggle events into a single idle.
    pub(crate) fn sync_dock_instrument_anchors(&self) {
        let player = &self.views.player_controls;
        let legacy_output = !self.quad_dock_active() && self.controls.local_output_picker.borrow().is_some();
        if !super::widget_can_render(&player.root)
            || (!legacy_output && (!self.quad_dock_active()
                || (player.dock_popovers.iter().all(|popup| popup.borrow().is_none())
                    && self.dock_aux_popover(false).is_none() && self.dock_aux_popover(true).is_none()
                    && self.visible_dock_timer().is_none())))
            || player.dock_reflow_queued.replace(true)
        {
            return;
        }
        let Some(shell) = self.shell() else {
            player.dock_reflow_queued.set(false);
            return;
        };
        let weak = Rc::downgrade(&shell.player_ui);
        glib::idle_add_local_once(move || {
            if let Some(player) = weak.upgrade() {
                player.views.player_controls.dock_reflow_queued.set(false);
                super::outputs::fit_legacy_local_output(&player);
                player.reflow_dock_popovers();
            }
        });
    }

    /// Height-only resizes use the same two-column budget after allocation.
    pub(crate) fn fit_dock_popovers(&self, _window_height: i32) {
        self.sync_dock_instrument_anchors();
    }

    /// The controls layout's buttons beside its five: the order they go up to the button row in,
    /// a pair at a time as the width allows. The rest sit at the ends of the seek bar's row.
    fn controls_extras(&self) -> [gtk::Widget; 6] {
        let player = &self.views.player_controls;
        [
            player.dj_button.clone().upcast(),
            player.mix_button.clone().upcast(),
            player.sleep_timer.button().clone().upcast(),
            player.settings_button.clone().upcast(),
            player.volume_button.clone().upcast(),
            player.favorite_button.clone().upcast(),
        ]
    }

    /// Volume and favorite sit in the action surface on the desktop row, beside previous and next
    /// in the compact layout, and the strip puts volume in shuffle's place. The controls layout hides no button: the first `up` of its extras join
    /// its button row and the rest sit at the ends of the seek bar's row.
    fn place_bottom_player_seek_buttons(&self, layout: BottomPlayerLayout, up: usize) {
        let player = &self.views.player_controls;
        let controls = layout == BottomPlayerLayout::Controls;
        let transport_buttons = player.transport_buttons.upcast_ref::<gtk::Widget>();
        let extras = self.controls_extras();
        let [dj, mix, sleep, settings, volume, favorite] = &extras;
        let identity = layout == BottomPlayerLayout::Desktop && !player.view_seat_shown();
        // The fullscreen player's desktop row whose volume slider folded into its popover:
        // Favorite and Queue leave the volume group for the row, and volume ends it.
        let tight = layout == BottomPlayerLayout::Desktop
            && player.volume_group.parent().as_ref()
                == Some(player.volume_popover_box.upcast_ref());
        for (index, button) in extras.iter().enumerate() {
            let host: &gtk::Widget = if identity && button == favorite {
                player.identity_actions.upcast_ref()
            } else if controls && index < up {
                transport_buttons
            } else if controls {
                player.progress_row.upcast_ref()
            } else if (button == sleep || button == settings)
                && bottom_player_settings_in_volume(layout)
            {
                player.volume_popover_box.upcast_ref()
            } else if button == dj
                || button == mix
                || button == volume && layout == BottomPlayerLayout::Strip
                || (button == volume || button == favorite) && layout == BottomPlayerLayout::Compact
            {
                transport_buttons
            } else if button == favorite && !tight {
                player.volume_group.upcast_ref()
            } else {
                player.action_buttons.upcast_ref()
            };
            if button.parent().as_ref() == Some(host) {
                continue;
            }
            if button == sleep { player.sleep_timer.button().popdown(); }
            if button == settings { player.settings_button.popdown(); }
            remove_from_parent(button);
            let size = if host == player.volume_popover_box.upcast_ref::<gtk::Widget>() {
                player.volume_popover_box.append(button);
                -1
            } else if identity && button == favorite {
                player.identity_actions.append(button);
                BOTTOM_PLAYER_TITLE_MENU_BUTTON_SIZE + 2
            } else if host == transport_buttons {
                player.transport_buttons.put(button, 0.0, 0.0);
                BOTTOM_PLAYER_SIDE_BUTTON_SIZE
            } else if controls {
                player.progress_row.append(button);
                BOTTOM_PLAYER_SEEK_BUTTON_SIZE
            } else if button == favorite && !tight {
                player.volume_group.prepend(button);
                -1
            } else if button == favorite {
                player.action_buttons.append(button);
                -1
            } else if button == volume {
                player.action_buttons.prepend(button);
                BOTTOM_PLAYER_ACTION_BUTTON_SIZE
            } else {
                // The desktop row: the sleep timer, then settings, after volume.
                let after = if button == settings { sleep } else { volume };
                let after = (after.parent().as_ref() == Some(host)).then_some(after);
                player.action_buttons.insert_child_after(button, after);
                -1
            };
            button.set_size_request(size, size);
        }
        if layout == BottomPlayerLayout::Desktop {
            let queue = player.queue_button.upcast_ref::<gtk::Widget>();
            if tight {
                // Sleep timer, Playback settings, Favorite, Queue, then volume.
                let row = &player.action_buttons;
                let mut previous = Some(settings);
                for button in [favorite, queue, volume] {
                    if identity && button == favorite {
                        continue;
                    }
                    if button.parent().as_ref() == Some(row.upcast_ref()) {
                        row.reorder_child_after(button, previous);
                    } else {
                        remove_from_parent(button);
                        row.insert_child_after(button, previous);
                    }
                    previous = Some(button);
                }
            } else {
                if queue.parent().as_ref() != Some(player.volume_group.upcast_ref()) {
                    remove_from_parent(queue);
                    player
                        .volume_group
                        .insert_child_after(queue, if identity { None } else { Some(favorite) });
                }
                player
                    .action_buttons
                    .reorder_child_after(volume, None::<&gtk::Widget>);
            }
        }
        if !controls {
            return;
        }
        // Both rows keep one order: the sleep timer, volume and Auto DJ before the times, Play
        // mix, favorite and settings after them.
        let row = player.progress_row.upcast_ref::<gtk::Widget>();
        let mut previous: Option<&gtk::Widget> = None;
        for button in [sleep, volume, dj] {
            if button.parent().as_ref() == Some(row) {
                player.progress_row.reorder_child_after(button, previous);
                previous = Some(button);
            }
        }
        let mut previous = player.duration.upcast_ref::<gtk::Widget>();
        for button in [mix, favorite, settings] {
            if button.parent().as_ref() == Some(row) {
                player
                    .progress_row
                    .reorder_child_after(button, Some(previous));
                previous = button;
            }
        }
    }

    /// Reuse one seek row (including its popover, labels and waveform) in all
    /// layouts. The desktop dock has a separate row; compact uses the edge;
    /// special/legacy layouts keep the row in the transport.
    fn place_bottom_player_progress(&self, compact: bool, dock: bool) {
        let player = &self.views.player_controls;
        player.elapsed.set_visible(!compact);
        player.duration.set_visible(!compact);
        // The waveform's height would hold the plain bar open.
        player.progress_stack.set_vhomogeneous(!compact);
        player.progress_row.set_valign(if compact {
            gtk::Align::Start
        } else {
            gtk::Align::Center
        });
        let host: &gtk::Widget = if compact {
            player.edge.upcast_ref()
        } else if dock {
            player.dock_core.upcast_ref()
        } else {
            player.transport.upcast_ref()
        };
        if player.progress_row.parent().as_ref() == Some(host) {
            return;
        }
        self.dismiss_player_value_previews();
        if player.progress_row.parent().as_ref() == Some(player.edge.upcast_ref()) {
            player.edge.remove_overlay(&player.progress_row);
        } else {
            remove_from_parent(&player.progress_row);
        }
        player.progress_row.remove_css_class("edge");
        player.progress_row.remove_css_class("above-controls");
        if compact {
            player.progress_row.add_css_class("edge");
            player.edge.add_overlay(&player.progress_row);
        } else if dock {
            player.dock_core.append(&player.progress_row);
        } else {
            player.transport.append(&player.progress_row);
        }
    }

    /// The seek bar shows the waveform when one is ready, except in the strip and the compact
    /// layout's edge, which keep the plain bar.
    fn show_bottom_player_seekbar(&self) {
        let controls = &self.views.player_controls;
        let target: &gtk::Widget = if controls.live_stream.get() {
            controls.radio_status.upcast_ref()
        } else if controls.waveform_key.borrow().is_some()
            && !matches!(
                controls.layout.get(),
                BottomPlayerLayout::Strip | BottomPlayerLayout::Compact
            )
        {
            controls.waveform.widget().upcast_ref()
        } else {
            controls.progress.upcast_ref()
        };
        if controls.progress_stack.visible_child().as_ref() != Some(target) {
            controls.progress_stack.set_visible_child(target);
        }
    }

    /// Outside the desktop row, and in the fullscreen player's desktop row short of room, the
    /// volume button opens the slider, standing upright above the mute button, in a popover.
    fn place_bottom_player_volume(&self, popover: bool) {
        let player = &self.views.player_controls;
        // The compact layout still offers audio output in Playback Settings; avoid a
        // second nested popover inside the narrow volume slider and avoid extra width.
        player.local_output_button.set_visible(!popover);
        player.quick_equalizer_button.set_visible(!popover && !player.dock_eq_button.is_visible());
        let host = if popover {
            &player.volume_popover_box
        } else {
            &player.action_buttons
        };
        if player.volume_group.parent().as_ref() == Some(host.upcast_ref()) {
            return;
        }
        if let Some(parent) = player.volume_group.parent().and_downcast::<gtk::Box>() {
            parent.remove(&player.volume_group);
        }
        let orientation = if popover {
            gtk::Orientation::Vertical
        } else {
            gtk::Orientation::Horizontal
        };
        player.volume_button.set_visible(popover);
        player.volume_group.set_orientation(orientation);
        player.volume.set_orientation(orientation);
        player.volume.set_inverted(popover);
        player.volume.set_hexpand(!popover);
        player.volume.set_vexpand(popover);
        if popover {
            player.volume_slot.add_css_class("volume-column");
            player.volume.set_halign(gtk::Align::Center);
            player.volume.set_valign(gtk::Align::Fill);
            player
                .volume_group
                .reorder_child_after(&player.volume_slot, None::<&gtk::Widget>);
            set_allocated_slot_size(
                &player.volume_slot,
                BOTTOM_PLAYER_ACTION_BUTTON_SIZE,
                BOTTOM_PLAYER_VOLUME_POPOVER_HEIGHT,
            );
            player.volume_popover_box.append(&player.volume_group);
        } else {
            player.volume_slot.remove_css_class("volume-column");
            player.volume.set_halign(gtk::Align::Fill);
            player.volume.set_valign(gtk::Align::Center);
            player
                .volume_group
                .reorder_child_after(&player.volume_slot, Some(&player.mute_button));
            set_allocated_slot_size(&player.volume_slot, BOTTOM_PLAYER_VOLUME_SLOT_WIDTH, FREEQUENCY_METER_SLOT_HEIGHT);
            host.append(&player.volume_group);
        }
    }

    fn sync_bottom_player_rating(&self) {
        let Some(shell) = self.shell() else {
            return;
        };
        let controls = &self.views.player_controls;
        let visible = controls.layout.get() == BottomPlayerLayout::Desktop
            && !controls.live_stream.get()
            && shell.settings.current.borrow().show_bottom_bar_rating
            && self
                .selected_playback()
                .is_some_and(|player| player.transport.current.is_some());
        let identity = controls.layout.get() == BottomPlayerLayout::Desktop
            && !controls.view_seat_shown();
        let rating = controls.rating.widget();
        if identity {
            if rating.parent().as_ref() != Some(controls.identity_actions.upcast_ref()) {
                controls.actions.remove_overlay(rating);
                controls.identity_actions.prepend(rating);
            }
            // Ratings start at the same left edge as title/artist/album.
            controls.identity_actions.reorder_child_after(rating, None::<&gtk::Widget>);
            rating.set_halign(gtk::Align::Start);
            rating.set_valign(gtk::Align::Center);
            rating.set_margin_top(0);
            rating.set_margin_end(0);
            rating.set_size_request(BOTTOM_PLAYER_RATING_WIDTH, 20);
        } else {
            if rating.parent().as_ref() == Some(controls.identity_actions.upcast_ref()) {
                controls.identity_actions.remove(rating);
                controls.actions.add_overlay(rating);
                controls.actions.set_measure_overlay(rating, false);
            }
            rating.set_halign(gtk::Align::End);
            rating.set_valign(gtk::Align::Start);
            rating.set_margin_top(5);
            rating.set_margin_end(15);
            rating.set_size_request(BOTTOM_PLAYER_RATING_WIDTH, BOTTOM_PLAYER_RATING_HEIGHT);
        }
        controls.identity_actions.set_visible(
            identity && self.selected_playback().is_some_and(|player| player.transport.current.is_some()),
        );
        controls.format_badge.set_visible(
            identity && !controls.live_stream.get() && !controls.format_badge.text().is_empty()
                && bottom_player_side_width(controls.dock_width.get()) >= 330,
        );
        if identity {
            controls.favorite_button.set_visible(true);
            if controls.favorite_button.parent().as_ref() == Some(controls.identity_actions.upcast_ref()) {
                controls.identity_actions.reorder_child_after(
                    &controls.format_badge, Some(&controls.favorite_button),
                );
            }
        }
        rating.set_visible(visible);
        controls
            .rating
            .widget()
            .set_sensitive(visible && !controls.live_stream.get());
        controls.action_buttons.set_margin_top(if visible && !identity {
            BOTTOM_PLAYER_ACTION_ROW_OFFSET_Y * 2
        } else {
            0
        });
    }

    /// A sideways swipe over what is playing steps through the queue like the skip buttons.
    pub fn swipe_track(&self, dx: f64) {
        let controls = &self.views.player_controls;
        if controls.live_stream.get() { return; }
        if (dx < 0.0) != (controls.root.direction() == gtk::TextDirection::Rtl) {
            controls.next_button.emit_clicked();
        } else {
            controls.previous_button.emit_clicked();
        }
    }

    fn apply_bottom_player_actions(&self, actions: BottomPlayerActions) {
        let player = &self.views.player_controls;
        player.favorite_button.set_visible(matches!(
            actions,
            BottomPlayerActions::Favorite | BottomPlayerActions::Queue
        ));
        player
            .queue_button
            .set_visible(matches!(actions, BottomPlayerActions::Queue));
        player.sleep_timer.set_spare_width(
            bottom_player_side_width(player.dock_width.get()) - bottom_player_action_min_width(actions)
                + if self.quad_dock_active() { BOTTOM_PLAYER_ACTION_BUTTON_SIZE + BOTTOM_PLAYER_ACTION_SPACING } else { 0 },
        );
    }
}

#[cfg(test)]
mod tests {
    use playback::{PlaybackOutput, RemoteOutput, RemoteOutputProtocol};

    #[test]
    fn freequency_dock_settings_fallback_is_limited_to_rows_without_actions() {
        use super::BottomPlayerLayout::*;
        assert!(super::bottom_player_settings_in_volume(Compact));
        assert!(super::bottom_player_settings_in_volume(Strip));
        assert!(!super::bottom_player_settings_in_volume(Desktop));
        assert!(!super::bottom_player_settings_in_volume(Controls));
    }

    #[test]
    fn freequency_dock_seek_presentation_preserves_time_width_and_positions() {
        for seconds in [0, 59, 60, 599, 600, 3599, 3600, 5999, 6000, u32::MAX] {
            let expected = (super::format_duration(seconds).chars().count() as i32).max(4);
            assert_eq!(super::time_width_chars(true, seconds, 0), expected);
            assert_eq!(super::time_width_chars(false, 0, seconds), expected);
        }
        assert_eq!(super::progress_value(false, 80, 60), 60.0);
        assert_eq!(super::progress_value(true, 80, 0), 0.0);
        assert_eq!(super::waveform_position_fraction(30, 60), 0.5);
        assert_eq!(super::waveform_position_fraction(80, 60), 1.0);
        assert_eq!(super::waveform_position_fraction(80, 0), 0.0);
    }

    #[test]
    fn freequency_radio_mode_uses_observed_state_and_real_stream_details() {
        use playback::TransportStatus::*;
        for (state, text, active) in [
            (Resolving, "Connecting to radio", true),
            (Buffering, "Buffering radio", true),
            (Playing, "LIVE", true),
            (Paused, "Paused", false),
            (Stopped, "Radio stopped", false),
            (Failed, "Unavailable", false),
        ] {
            assert_eq!(super::radio_status_message(state), text);
            assert_eq!(super::transport_is_active(state), active);
        }
        assert_eq!(super::radio_stream_details(Some(" AAC "), Some(128_000)), "AAC · 128 kbps");
        assert_eq!(super::radio_stream_details(None, Some(0)), "");
        assert_eq!(super::radio_stream_details(Some(" "), Some(64_000)), "64 kbps");
        assert_eq!(super::radio_stream_details(Some("MP3"), None), "MP3");
    }

    fn remote_output(id: &str) -> RemoteOutput {
        RemoteOutput {
            id: id.to_string(),
            name: id.to_string(),
            protocol: RemoteOutputProtocol::Upnp,
        }
    }

    #[test]
    fn discovery_replaces_stale_devices_but_keeps_the_selected_output() {
        let kodi = remote_output("kodi");
        let mut cached = vec![kodi.clone()];

        super::replace_discovered_remote_outputs(&mut cached, Vec::new(), &PlaybackOutput::Local);
        assert!(cached.is_empty());

        super::replace_discovered_remote_outputs(
            &mut cached,
            Vec::new(),
            &PlaybackOutput::Remote(kodi.clone()),
        );
        assert_eq!(cached, vec![kodi]);
    }

    #[test]
    fn floating_player_leaves_enough_width_and_preserves_special_layouts() {
        use crate::player::MiniPlayer;
        let threshold =
            super::BOTTOM_PLAYER_NARROW_WIDTH + 2 * super::FREEQUENCY_FLOATING_PLAYER_MARGIN;
        for width in [320, threshold - 1, threshold, 1920, 3440, 7680] {
            let margin = super::floating_player_margin(width, false, MiniPlayer::Off);
            if width >= threshold {
                assert_eq!(margin, super::FREEQUENCY_FLOATING_PLAYER_MARGIN);
                assert_eq!(
                    super::bottom_player_layout(width - 2 * margin, false, MiniPlayer::Off),
                    super::BottomPlayerLayout::Desktop,
                );
            } else {
                assert_eq!(margin, 0);
            }
            assert_eq!(super::floating_player_margin(width, true, MiniPlayer::Off), 0);
            assert_eq!(super::floating_player_margin(width, false, MiniPlayer::Tall), 0);
            assert_eq!(super::floating_player_margin(width, false, MiniPlayer::Short), 0);
        }
    }

    #[test]
    fn freequency_dock_seek_lyrics_respect_timing_and_blank_gaps() {
        use rufin_core::lyrics::LyricsLine;
        let line = |text: &str, start_millis, end_millis| LyricsLine {
            text: text.to_owned(),
            start_millis,
            end_millis,
            cue_lines: Vec::new(),
        };
        let lines = vec![
            line("First test line", Some(1_000), Some(2_000)),
            line("Second test line", Some(3_000), None),
            line("", Some(4_000), None),
            line("Third test line", Some(5_000), None),
        ];
        assert_eq!(super::dock_seek_lyric(&lines, 999), None);
        assert_eq!(super::dock_seek_lyric(&lines, 1_000), Some("First test line"));
        assert_eq!(super::dock_seek_lyric(&lines, 2_000), None);
        assert_eq!(super::dock_seek_lyric(&lines, 3_500), Some("Second test line"));
        assert_eq!(super::dock_seek_lyric(&lines, 4_500), None);
        assert_eq!(super::dock_seek_lyric(&lines, 5_000), Some("Third test line"));
        assert_eq!(super::dock_seek_lyric(&lines, -100), None);
        assert_eq!(super::dock_seek_lyric(&[line("Untimed", None, None)], 8_000), None);
    }

    #[test]
    fn freequency_dock_volume_preview_is_centered_and_percent_is_bounded() {
        assert_eq!(super::dock_volume_preview_anchor(4, 12, 100), (54, 3));
        assert_eq!(super::dock_volume_preview_anchor(4, 12, 20), (14, 3));
        assert_eq!(super::dock_volume_preview_anchor(0, 0, 0), (0, -9));
        for (value, expected) in [(-0.2, "0%"), (0.0, "0%"), (0.42, "42%"), (1.0, "100%"), (1.2, "100%")] {
            assert_eq!(super::dock_volume_percent(value), expected);
        }
    }

    #[test]
    fn freequency_dock_seek_preview_anchor_is_bounded() {
        assert_eq!(super::dock_seek_preview_anchor(0.0, 900.0, 300.0), 162.0);
        assert_eq!(super::dock_seek_preview_anchor(900.0, 900.0, 300.0), 738.0);
        assert_eq!(super::dock_seek_preview_anchor(450.0, 900.0, 300.0), 450.0);
        assert_eq!(super::dock_seek_preview_anchor(5.0, 100.0, 300.0), 50.0);
    }

    #[test]
    fn freequency_dock_centers_without_breaking_the_desktop_width_budget() {
        use crate::player::MiniPlayer;
        let threshold =
            super::BOTTOM_PLAYER_NARROW_WIDTH + 2 * super::FREEQUENCY_FLOATING_PLAYER_MARGIN;
        for width in 320..=7680 {
            let base = super::floating_player_margin(width, false, MiniPlayer::Off);
            let margin = super::freequency_dock_margin(width, base, true);
            assert_eq!(super::freequency_dock_margin(width, base, false), base);
            if width < threshold {
                assert_eq!(margin, 0);
                continue;
            }
            let dock_width = width - 2 * margin;
            assert!(margin >= super::FREEQUENCY_FLOATING_PLAYER_MARGIN);
            assert!(dock_width <= super::FREEQUENCY_DOCK_MAX_WIDTH);
            assert!(dock_width >= super::BOTTOM_PLAYER_NARROW_WIDTH);
            assert_eq!(
                super::bottom_player_layout(dock_width, false, MiniPlayer::Off),
                super::BottomPlayerLayout::Desktop,
            );
            assert!(
                super::bottom_player_action_min_width(super::bottom_player_actions(dock_width))
                    <= super::bottom_player_side_width(dock_width)
            );
            assert!(
                super::bottom_player_side_width(dock_width)
                    >= super::BOTTOM_PLAYER_IDENTITY_MIN_WIDTH
                        + super::BOTTOM_PLAYER_HORIZONTAL_PADDING
                        + super::BOTTOM_PLAYER_COVER_SIZE
                        + super::BOTTOM_PLAYER_NOW_PLAYING_SPACING
            );
        }
    }

    #[test]
    fn freequency_dock_transport_frame_keeps_neighbors_and_progress_clear() {
        use super::*;
        let width = BOTTOM_PLAYER_TRANSPORT_WIDTH;
        let center = BOTTOM_PLAYER_BUTTON_CENTER_Y;
        let (x, y, w, h) = dock_transport_frame(width, center);
        let side = BOTTOM_PLAYER_SIDE_BUTTON_SIZE;
        let (shuffle, _) = transport_button_position(width, center, -2.0, side);
        let (repeat, _) = transport_button_position(width, center, 2.0, side);
        let (previous, _) = transport_button_position(width, center, -1.0, side);
        let (next, _) = transport_button_position(width, center, 1.0, side);
        let play_left = f64::from(width - DOCK_PLAY_BUTTON_WIDTH) / 2.0;
        assert!(shuffle + f64::from(side) < x);
        assert!(x + f64::from(w) < repeat);
        assert!(x < previous && next + f64::from(side) < x + f64::from(w));
        assert!(previous + f64::from(side) < play_left);
        assert!(play_left + f64::from(DOCK_PLAY_BUTTON_WIDTH) < next);
        assert_eq!(x + f64::from(w) / 2.0, f64::from(width) / 2.0);
        assert!(y >= 0.0 && y + f64::from(h) <= f64::from(BOTTOM_PLAYER_BUTTON_ROW_HEIGHT));
    }

    #[test]
    fn freequency_dock_instrument_modes_are_independent_and_remembered() {
        use super::{DockPanels, DockInstrumentMemory, DockInstrumentMode};
        use DockInstrumentMode::{Closed, Compact, Expanded};
        let none = DockPanels::default();
        let mut memory = DockInstrumentMemory { monitor: Expanded, equalizer: Compact };
        let (requested, expanded) = DockPanels::from_memory(memory);
        assert_eq!(requested, none.with(false, true).with(true, true));
        assert_eq!(expanded, none.with(false, true));
        memory.monitor = memory.monitor.toggled();
        assert_eq!(memory.monitor, Closed);
        assert_eq!(DockPanels::from_memory(memory), (none.with(true, true), none));
        memory.monitor = memory.monitor.toggled();
        assert_eq!(memory.monitor, Compact);
        assert_eq!(DockPanels::from_memory(memory), (requested, none));
        memory.monitor = memory.monitor.toggled_expansion();
        // Topology fallback projects, rather than overwrites, the persisted choice.
        let hidden = super::freequency_dock_presentations(0, false, requested, expanded);
        assert_eq!(hidden, (none, none));
        assert_eq!(DockPanels::from_memory(memory), (requested, expanded));
    }

    #[test]
    fn freequency_dock_floating_fallback_preserves_buttons_and_preference() {
        use super::{DockPanels, FREEQUENCY_DOCK_MONITOR_WIDTH, FREEQUENCY_DOCK_EQ_WIDTH,
            FREEQUENCY_FLOATING_PLAYER_MARGIN, BOTTOM_PLAYER_NARROW_WIDTH};
        let none = DockPanels::default();
        let both = DockPanels { monitor: true, equalizer: true };
        let monitor = none.with(false, true);
        let eq = none.with(true, true);
        let base = BOTTOM_PLAYER_NARROW_WIDTH + 2 * FREEQUENCY_FLOATING_PLAYER_MARGIN;
        let full = base + FREEQUENCY_DOCK_MONITOR_WIDTH + FREEQUENCY_DOCK_EQ_WIDTH;
        let layout = super::freequency_dock_presentations;
        assert_eq!(layout(base, true, both, none), (none, both));
        assert_eq!(layout(base + FREEQUENCY_DOCK_EQ_WIDTH, true, both, none), (none, both));
        assert_eq!(layout(full, true, both, none), (both, none));
        assert_eq!(layout(full, true, both, monitor), (both, monitor));
        assert_eq!(layout(full, false, both, monitor), (none, none));
        for width in base..=full {
            for requested in [none, monitor, eq, both] {
                for mode in [none, monitor, eq, both] {
                    let (compact, floating) = layout(width, true, requested, mode);
                    assert_eq!(compact.intersection(floating), compact.intersection(mode));
                    assert_eq!(requested.without(compact).union(requested.intersection(mode)), floating);
                    assert!(compact.width() <= width - base);
                }
            }
        }
    }

    #[test]
    fn freequency_dock_popup_centers_follow_allocated_edges() {
        let center = super::freequency_dock_popup_center;
        for left in [-850, -300, 0, 40] {
            for dock in [920, 1200, 1780] {
                for width in [300, 318, 400, 440, 458] {
                    let half = width / 2;
                    assert_eq!(center(left, dock, width, false) - half, left);
                    assert_eq!(center(left, dock, width, true) + half, left + dock);
                }
            }
        }
        assert_eq!(center(-100, 300, 600, false), 50);
        assert_eq!(center(-100, 300, 600, true), 50);
    }

    #[test]
    fn freequency_dock_panels_preserve_center_and_core_budget() {
        use super::{DockPanels, FREEQUENCY_DOCK_MONITOR_WIDTH, FREEQUENCY_DOCK_EQ_WIDTH,
            FREEQUENCY_FLOATING_PLAYER_MARGIN, BOTTOM_PLAYER_NARROW_WIDTH};
        let none = DockPanels::default();
        let both = DockPanels { monitor: true, equalizer: true };
        let base = BOTTOM_PLAYER_NARROW_WIDTH + 2 * FREEQUENCY_FLOATING_PLAYER_MARGIN;
        assert_eq!(super::freequency_dock_panels(base, true, both), none);
        assert_eq!(super::freequency_dock_panels(base + both.width(), true, both), both);
        assert_eq!(super::freequency_dock_panels(7680, false, both), none);
        for width in base..=7680 {
            let (_, _, baseline) = super::freequency_centered_dock_geometry(width, FREEQUENCY_FLOATING_PLAYER_MARGIN, none);
            for requested in [none, none.with(false, true), none.with(true, true), both] {
                let actual = super::freequency_dock_panels(width, true, requested);
                assert_eq!(actual.intersection(requested), actual);
                let (left, right, core) = super::freequency_centered_dock_geometry(width, FREEQUENCY_FLOATING_PLAYER_MARGIN, actual);
                assert_eq!(core, baseline);
                assert!(left >= FREEQUENCY_FLOATING_PLAYER_MARGIN && right >= FREEQUENCY_FLOATING_PLAYER_MARGIN);
                assert_eq!(left + core + actual.width() + right, width);
                let l = left + if actual.monitor { FREEQUENCY_DOCK_MONITOR_WIDTH } else { 0 };
                let r = right + if actual.equalizer { FREEQUENCY_DOCK_EQ_WIDTH } else { 0 };
                assert!((l - r).abs() <= 1);
                assert!(core >= BOTTOM_PLAYER_NARROW_WIDTH && core <= super::FREEQUENCY_DOCK_MAX_WIDTH);
            }
        }
    }

    #[test]
    fn freequency_dock_density_and_panels_restore_when_room_returns() {
        use super::{DockDensity, DockPanels, BOTTOM_PLAYER_NARROW_WIDTH,
            FREEQUENCY_FLOATING_PLAYER_MARGIN, FREEQUENCY_DOCK_EQ_WIDTH};
        use crate::player::MiniPlayer;
        let requested = DockPanels { monitor: true, equalizer: true };
        let geometry = |available: i32| {
            let margin = super::floating_player_margin(available, false, MiniPlayer::Off);
            let panels = super::freequency_dock_panels(available, margin != 0, requested);
            let core = if margin != 0 {
                super::freequency_centered_dock_geometry(available, margin, panels).2
            } else { available };
            assert!(core <= available && core > 0);
            (DockDensity::for_core(core), panels)
        };
        let full = 1200 + requested.width() + 2 * FREEQUENCY_FLOATING_PLAYER_MARGIN;
        assert_eq!(geometry(full), (DockDensity::Complete, requested));
        let balanced = BOTTOM_PLAYER_NARROW_WIDTH + requested.width()
            + 2 * FREEQUENCY_FLOATING_PLAYER_MARGIN;
        assert_eq!(geometry(balanced), (DockDensity::Balanced, requested));
        let (density, panels) = geometry(BOTTOM_PLAYER_NARROW_WIDTH
            + 2 * FREEQUENCY_FLOATING_PLAYER_MARGIN + FREEQUENCY_DOCK_EQ_WIDTH);
        assert_eq!(density, DockDensity::Balanced);
        assert_eq!(panels, DockPanels::default());
        assert_eq!(geometry(700), (DockDensity::Compact, DockPanels::default()));
        assert_eq!(geometry(450), (DockDensity::Essential, DockPanels::default()));
        assert_eq!(geometry(full), (DockDensity::Complete, requested));
        assert!(!DockDensity::Essential.shows_album(false));
        assert!(DockDensity::Essential.shows_album(true));
        assert!(DockDensity::Compact.shows_album(false));
    }

    #[test]
    fn freequency_dock_special_layouts_keep_zero_margin() {
        use crate::player::MiniPlayer;
        for width in [320, 940, 1200, 1920, 3440, 7680] {
            for (fullscreen, mini) in [
                (true, MiniPlayer::Off),
                (false, MiniPlayer::Tall),
                (false, MiniPlayer::Short),
            ] {
                let base = super::floating_player_margin(width, fullscreen, mini);
                assert_eq!(super::freequency_dock_margin(width, base, true), 0);
            }
        }
    }

    #[test]
    fn bottom_player_actions_never_outgrow_their_equal_side() {
        for player_width in super::BOTTOM_PLAYER_NARROW_WIDTH..=4096 {
            let actions = super::bottom_player_actions(player_width);
            let action_width = super::bottom_player_action_min_width(actions);

            assert!(
                action_width <= super::bottom_player_side_width(player_width),
                "actions outgrew their side at player width {player_width}"
            );
        }
    }

    #[test]
    fn desktop_player_preserves_now_playing_identity_width() {
        let fixed_now_playing_width = super::BOTTOM_PLAYER_HORIZONTAL_PADDING
            + super::BOTTOM_PLAYER_COVER_SIZE
            + super::BOTTOM_PLAYER_NOW_PLAYING_SPACING
            + super::BOTTOM_PLAYER_ACTION_BUTTON_SIZE;
        let identity_width = super::bottom_player_side_width(super::BOTTOM_PLAYER_NARROW_WIDTH)
            - fixed_now_playing_width;

        assert!(identity_width >= super::BOTTOM_PLAYER_IDENTITY_MIN_WIDTH);
        let off = crate::player::MiniPlayer::Off;
        assert_eq!(
            super::bottom_player_layout(super::BOTTOM_PLAYER_NARROW_WIDTH - 1, false, off),
            super::BottomPlayerLayout::Compact
        );
        assert_eq!(
            super::bottom_player_layout(super::BOTTOM_PLAYER_NARROW_WIDTH, false, off),
            super::BottomPlayerLayout::Desktop
        );
    }

    #[test]
    fn bottom_player_actions_use_the_available_side_width() {
        let threshold = super::BOTTOM_PLAYER_EDGE_PADDING * 2
            + super::BOTTOM_PLAYER_TRANSPORT_WIDTH
            + super::bottom_player_action_min_width(super::BottomPlayerActions::Favorite) * 2;
        assert_eq!(
            super::bottom_player_actions(threshold - 1),
            super::BottomPlayerActions::Volume
        );
        assert_eq!(
            super::bottom_player_actions(threshold),
            super::BottomPlayerActions::Favorite
        );
        // The library's right-panel control belongs to its own header, not the player.
        assert_eq!(
            super::bottom_player_actions(4096),
            super::BottomPlayerActions::Favorite
        );
    }

    #[test]
    fn bottom_player_progress_width_scales_with_the_center_column() {
        assert_eq!(
            super::bottom_player_progress_width(super::BOTTOM_PLAYER_COMPACT_MIN_WIDTH - 50),
            super::BOTTOM_PLAYER_PROGRESS_MIN_WIDTH
        );
        assert_eq!(
            super::bottom_player_progress_width(super::BOTTOM_PLAYER_COMPACT_MIN_WIDTH),
            super::BOTTOM_PLAYER_PROGRESS_MIN_WIDTH
        );
        assert_eq!(
            super::bottom_player_progress_width(super::BOTTOM_PLAYER_COMPACT_MIN_WIDTH + 300),
            super::BOTTOM_PLAYER_PROGRESS_MIN_WIDTH + 95
        );
        assert!(
            super::bottom_player_progress_width(1024)
                > super::bottom_player_progress_width(super::BOTTOM_PLAYER_COMPACT_MIN_WIDTH)
        );
        assert!(
            super::bottom_player_progress_width(1920) > super::bottom_player_progress_width(1024)
        );
    }

    #[test]
    fn centered_progress_budget_preserves_both_side_allocations() {
        for desired_width in (1..=512).step_by(17) {
            for action_width in (0..=320).step_by(11) {
                for fixed_width in (0..=128).step_by(7) {
                    for available_progress in [1, desired_width / 2 + 1, desired_width, 640] {
                        let content_width = action_width * 2 + fixed_width + available_progress;
                        let progress_width = super::centered_progress_width(
                            desired_width,
                            content_width,
                            action_width,
                            fixed_width,
                        );

                        assert!(progress_width <= desired_width);
                        assert!(
                            progress_width + fixed_width + action_width * 2 <= content_width,
                            "center claimed side allocation: content={content_width}, actions={action_width}, fixed={fixed_width}, desired={desired_width}, progress={progress_width}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn player_volume_uses_the_matching_symbolic_icon() {
        assert_eq!(
            super::volume_icon_state(false, 0.0),
            super::VolumeIcon::Muted
        );
        assert_eq!(
            super::volume_icon_state(false, 0.01),
            super::VolumeIcon::Low
        );
        assert_eq!(
            super::volume_icon_state(false, 0.5),
            super::VolumeIcon::Medium
        );
        assert_eq!(
            super::volume_icon_state(false, 0.9),
            super::VolumeIcon::High
        );
        assert_eq!(
            super::volume_icon_state(true, 1.0),
            super::VolumeIcon::Muted
        );
    }

    #[test]
    fn seek_preview_waits_for_backend_acknowledgement() {
        assert!(!super::should_clear_seek_preview(
            19, 5_000, false, true, true, false
        ));
        assert!(super::should_clear_seek_preview(
            19, 19_000, false, true, true, false
        ));
        assert!(super::should_clear_seek_preview(
            19, 5_000, true, true, true, false
        ));
        assert!(super::should_clear_seek_preview(
            19, 5_000, false, false, true, false
        ));
        assert!(super::should_clear_seek_preview(
            19, 5_000, false, true, false, false
        ));
    }

    #[test]
    fn seek_preview_stays_under_the_pointer_until_release() {
        assert!(!super::should_clear_seek_preview(
            19, 19_000, false, true, true, true
        ));
        assert!(super::should_clear_seek_preview(
            19, 19_000, false, true, true, false
        ));
        assert!(super::should_clear_seek_preview(
            19, 5_000, true, true, true, true
        ));
    }
}

/// Makes `scale` a seek bar: it counts seconds, a drag shows where a release would land, and
/// the release seeks there. A key or a click on its trough seeks at once.
pub(super) fn connect_seek_scale(shell: &Rc<crate::player::PlayerUi>, scale: &gtk::Scale) {
    let seek_shell = Rc::downgrade(shell);
    scale.connect_change_value(move |scale, _, value| {
        let Some(seek_shell) = seek_shell.upgrade() else {
            return glib::Propagation::Stop;
        };
        if seek_shell.controls.updating_controls.get() {
            return glib::Propagation::Proceed;
        }
        let duration_seconds = {
            let player = seek_shell.selected_playback();
            let Some(player) = player.as_ref() else {
                return glib::Propagation::Stop;
            };
            let duration_seconds =
                (player.transport.duration_millis / 1_000).min(u64::from(u32::MAX)) as u32;
            if !player.transport.current.as_ref().is_some_and(|media| media.live.is_none())
                || !player.transport.can_seek
                || duration_seconds == 0
            {
                return glib::Propagation::Stop;
            }
            duration_seconds
        };

        let seconds = seekbar_target_seconds(value, duration_seconds);
        preview_player_seek(&seek_shell, seconds);
        scale.set_value(f64::from(seconds));
        if !seek_shell.controls.seek_pointer_active.get() {
            commit_player_seek_preview_now(&seek_shell);
        }
        glib::Propagation::Stop
    });
    watch_seek_release(shell, scale.upcast_ref());
}

/// Seeks to the previewed place when the pointer lets go of `widget`.
fn watch_seek_release(shell: &Rc<crate::player::PlayerUi>, widget: &gtk::Widget) {
    // Observe release even after the scale's own gesture claims the drag.
    let events = gtk::EventControllerLegacy::new();
    events.set_propagation_phase(gtk::PropagationPhase::Capture);
    let seek_shell = Rc::downgrade(shell);
    events.connect_event(move |_, event| {
        let Some(shell) = seek_shell.upgrade() else {
            return glib::Propagation::Proceed;
        };
        match event.event_type() {
            gtk::gdk::EventType::ButtonPress | gtk::gdk::EventType::TouchBegin => {
                shell.controls.seek_pointer_active.set(true);
            }
            gtk::gdk::EventType::ButtonRelease | gtk::gdk::EventType::TouchEnd => {
                if shell.controls.seek_pointer_active.replace(false) {
                    commit_player_seek_preview_now(&shell);
                }
                shell.dismiss_seek_hover();
            }
            gtk::gdk::EventType::TouchCancel | gtk::gdk::EventType::GrabBroken => {
                shell.clear_player_seek_preview();
                shell.dismiss_seek_hover();
            }
            _ => {}
        }
        glib::Propagation::Proceed
    });
    widget.add_controller(events);
}

fn connect_transport_controls(shell: &Rc<crate::player::PlayerUi>) {
    if shell.shell().is_none() { return; }
    connect_bottom_player_scale(shell);
    connect_seek_hover(shell);
    let fullscreen = &shell.views.fullscreen_player;
    for (label, binding) in [
        (&fullscreen.artist, &fullscreen.artist_links),
        (&fullscreen.album, &fullscreen.album_links),
    ] {
        let weak = Rc::downgrade(shell);
        binding.replace(Some(DetailLinkBinding::new(
            label,
            Rc::new(move |route| {
                if let Some(shell) = weak.upgrade() {
                    shell.close_fullscreen_player();
                    shell.navigate(route);
                }
            }),
        )));
    }
    let controls = &shell.views.player_controls;
    controls.artist_links.replace(Some(DetailLinkBinding::new(
        &controls.artist,
        shell.route_navigation(),
    )));
    controls.album_links.replace(Some(DetailLinkBinding::new(
        &controls.album,
        shell.route_navigation(),
    )));
    for (button, next) in [(&shell.views.player_controls.previous_button, false),
        (&shell.views.player_controls.next_button, true)] {
        let weak_player = Rc::downgrade(shell);
        button.connect_clicked(move |_| {
            if let Some(app) = weak_player.upgrade().and_then(|player| player.shell()) {
                app.source_step(next);
            }
        });
    }
    let weak_player = Rc::downgrade(shell);
    shell.views.player_controls.play_button.connect_clicked(move |_| {
        if let Some(app) = weak_player.upgrade().and_then(|player| player.shell()) {
            app.source_play_pause();
        }
    });

    let feedback_shell = Rc::clone(shell);
    shell
        .views
        .player_controls
        .shuffle_button
        .connect_clicked(move |_| {
            let Some(app) = feedback_shell.shell() else {
                return;
            };
            if app.current_radio_id().is_some() { return; }
            let Some(enabled) = feedback_shell
                .selected_playback()
                .as_deref()
                .map(|player| !player.controls.shuffle_enabled)
            else {
                return;
            };
            app.products.playback.set_shuffle(enabled);
        });

    let feedback_shell = Rc::clone(shell);
    shell
        .views
        .player_controls
        .repeat_button
        .connect_clicked(move |_| {
            let Some(app) = feedback_shell.shell() else {
                return;
            };
            if app.current_radio_id().is_some() || feedback_shell.selected_playback().is_none() {
                return;
            }
            app.products.playback.cycle_repeat();
        });

    let feedback_shell = Rc::clone(shell);
    shell
        .views
        .player_controls
        .dj_button
        .connect_clicked(move |_| {
            let Some(app) = feedback_shell.shell() else {
                return;
            };
            if app.current_radio_id().is_some() || feedback_shell.selected_playback().is_none() {
                return;
            }
            app.products.playback.toggle_auto_dj();
        });

    let mute_shell = Rc::clone(shell);
    shell
        .views
        .player_controls
        .mute_button
        .connect_clicked(move |_| {
            let Some(app) = mute_shell.shell() else {
                return;
            };
            let Some(muted) = mute_shell
                .selected_playback()
                .as_deref()
                .map(|player| !player.controls.muted)
            else {
                return;
            };
            app.products.playback.set_muted(muted);
        });
    let output_shell = Rc::clone(shell);
    shell
        .views
        .player_controls
        .output_button
        .connect_clicked(move |button| present_output_popover(button, &output_shell));
    let local_output_shell = Rc::downgrade(shell);
    shell.views.player_controls.local_output_button.connect_clicked(move |button| {
        if let Some(app) = local_output_shell.upgrade().and_then(|player| player.shell()) {
            crate::player::outputs::present_local_output_popover(button, &app);
        }
    });
    connect_seek_scale(shell, &shell.views.player_controls.progress);
    watch_seek_release(
        shell,
        shell.views.player_controls.waveform.widget().upcast_ref(),
    );

    let seek_shell = Rc::downgrade(shell);
    let commit_shell = Rc::downgrade(shell);
    shell.views.player_controls.waveform.connect_seek(
        move |position| {
            if let Some(shell) = seek_shell.upgrade() {
                preview_player_seek_fraction(&shell, position);
            }
        },
        move || {
            if let Some(shell) = commit_shell.upgrade() {
                commit_player_seek_preview_now(&shell);
            }
        },
    );

    let volume_shell = Rc::clone(shell);
    shell
        .views
        .player_controls
        .volume
        .connect_value_changed(move |scale| {
            if volume_shell.controls.updating_controls.get() {
                return;
            }
            volume_shell.apply_user_volume(scale.value());
        });
    shell.sync_volume_step();
}

impl crate::player::PlayerUi {
    /// One wheel notch or Page Up/Down on the volume slider moves it by the volume step.
    pub fn sync_volume_step(&self) {
        if let Some(shell) = self.shell() {
            let step = shell.settings.current.borrow().volume_step_fraction();
            self.views
                .player_controls
                .volume
                .adjustment()
                .set_page_increment(step);
        }
    }

    pub fn set_current_rating_and_favorite(
        &self,
        favorite: bool,
        rating: Option<u8>,
        half_stars: bool,
    ) {
        let controls = &self.views.player_controls;
        set_favorite_button_active(&controls.favorite_button, favorite);
        controls.rating.set_rating(rating, half_stars);
    }
}

impl Shell {
    pub(crate) fn refresh_bottom_player_owner_details(self: &Rc<Self>) {
        let player = self.player_ui.selected_playback();
        let Some(current) = player
            .as_deref()
            .and_then(|player| player.transport.current.as_ref())
        else {
            self.player_ui
                .set_current_rating_and_favorite(false, None, false);
            return;
        };
        if current.live.is_some() {
            let favorite = library::station_stream(&current.id.media_uri).is_some_and(|stream| {
                self.settings.current.borrow().freequency_radio_favorites
                    .contains(&rufin_core::stations::favorite_identity(&stream))
            });
            self.player_ui.set_current_rating_and_favorite(favorite, None, false);
            let button = &self.player_ui.views.player_controls.favorite_button;
            let label = tr(if favorite { "Remove station from favorites" } else { "Favorite station" });
            button.set_tooltip_text(Some(&label));
            button.update_property(&[gtk::accessible::Property::Label(&label)]);
            return;
        }
        let button = &self.player_ui.views.player_controls.favorite_button;
        let label = tr("Favorite");
        button.set_tooltip_text(Some(&label));
        button.update_property(&[gtk::accessible::Property::Label(&label)]);
        let track = &current.row.track;
        self.player_ui.set_current_rating_and_favorite(
            track.state.favorite,
            track
                .state
                .rating
                .and_then(|value| u8::try_from(value).ok()),
            self.half_stars_enabled(&track.media_uri, track.source_id.as_deref()),
        );
    }
}
fn install_now_playing_drag_source(
    target: &impl IsA<gtk::Widget>,
    artwork: &gtk::Picture,
    shell: &Rc<Shell>,
) {
    let drag_shell = Rc::downgrade(shell);
    install_compact_media_drag_source(target, artwork, move || {
        let shell = drag_shell.upgrade()?;
        let player = shell.player_ui.selected_playback()?;
        let current = player.transport.current.as_ref()?;
        let source = MediaDragSource::media_uris([current.row.track.media_uri.clone()]);
        Some((source, current.row.track.metadata.title.clone()))
    });
}
fn peak_meter_wanted(renderable: bool, state: Option<TransportStatus>) -> bool {
    renderable && state == Some(TransportStatus::Playing)
}

#[test]
fn freequency_peak_meter_runs_only_while_renderable_and_playing() {
    assert!(peak_meter_wanted(true, Some(TransportStatus::Playing)));
    assert!(!peak_meter_wanted(false, Some(TransportStatus::Playing)));
    assert!(!peak_meter_wanted(true, Some(TransportStatus::Paused)));
    assert!(!peak_meter_wanted(true, Some(TransportStatus::Buffering)));
    assert!(!peak_meter_wanted(true, None));
}

/// Only the real sample-peak readings from GStreamer are used. 0 dBFS
/// means full scale was reached; it is not an inter-sample true-peak claim.
#[derive(Default)]
struct DockPeakHold {
    output: Option<String>,
    held: [Option<f64>; 2],
}

impl DockPeakHold {
    fn switch_output(&mut self, output: String) -> bool {
        if self.output.as_deref() == Some(output.as_str()) { return false; }
        self.held = [None; 2];
        self.output = Some(output);
        true
    }

    fn sample(&mut self, output: String, current: [Option<f64>; 2], maximum: [Option<f64>; 2], route_changed: bool) -> [Option<f64>; 2] {
        if route_changed { self.reset(); }
        self.switch_output(output);
        for (held, now) in self.held.iter_mut().zip(maximum) {
            if let Some(now) = now {
                *held = Some(held.map_or(now, |previous| previous.max(now)));
            }
        }
        current
    }

    fn reset(&mut self) {
        self.held = [None; 2];
    }
}

fn dbfs_label(db: Option<f64>) -> String {
    db.map_or_else(|| "— dBFS".to_owned(), |v| format!("{v:.1} dBFS"))
}

fn update_retained_peak(value: &gtk::Label, clip: &gtk::Label, held: Option<f64>) {
    set_label_text_if_changed(value, &dbfs_label(held));
    let reached = held.is_some_and(|v| v >= 0.0);
    let label = if reached { tr("CLIP") } else if held.is_some() { tr("OK") } else { "—".into() };
    set_label_text_if_changed(clip, &label);
    if reached { clip.add_css_class("error"); } else { clip.remove_css_class("error"); }
}

#[test]
fn freequency_dock_peak_hold_uses_real_channels_and_resets_on_route_change() {
    let mut state = DockPeakHold::default();
    assert_eq!(state.sample("local:a".into(), [Some(-9.), Some(-3.)], [Some(-9.), Some(-3.)], false), [Some(-9.), Some(-3.)]);
    state.sample("local:a".into(), [Some(-12.), Some(-5.)], [Some(-8.), Some(0.)], false);
    assert_eq!(state.held, [Some(-8.), Some(0.)]);
    assert_eq!(state.sample("local:a".into(), [None; 2], [None; 2], false), [None; 2]);
    assert_eq!(state.held, [Some(-8.), Some(0.)]);
    state.reset();
    assert_eq!(state.held, [None; 2]);
    // A repeated current reading cannot refill a reset peak.
    state.sample("local:a".into(), [Some(-2.), Some(0.)], [None; 2], false);
    assert_eq!(state.held, [None; 2]);
    state.sample("local:a".into(), [Some(-2.), Some(0.)], [Some(-2.), Some(0.)], false);
    assert_eq!(state.sample("local:b".into(), [Some(-18.), None], [Some(-18.), None], false), [Some(-18.), None]);
    assert_eq!(state.held, [Some(-18.), None]);
    // The route can leave and return between visible ticks.
    state.sample("local:b".into(), [None; 2], [None; 2], true);
    assert_eq!(state.held, [None; 2]);
}

/// FREEQUENCY's display is a peak meter in dBFS, not a volume-slider approximation.
const DOCK_METER_SEGMENTS: usize = 30;

fn dock_meter_fraction(db: Option<f64>) -> f64 {
    db.filter(|value| value.is_finite())
        .map_or(0.0, |value| ((value + 60.0) / 60.0).clamp(0.0, 1.0))
}

fn dock_meter_segment_fraction(db: Option<f64>, index: usize) -> f64 {
    (dock_meter_fraction(db) * DOCK_METER_SEGMENTS as f64 - index as f64).clamp(0.0, 1.0)
}

/// One bounded drawing for both channel rails and their shared dBFS scale.
/// No frame clock, new subscription, synthetic signal or independent timer.
fn draw_dock_peak_meter(
    area: &gtk::DrawingArea, cr: &gtk::cairo::Context, width: i32, peaks: [Option<f64>; 2],
) {
    let left = 17.0;
    let right = f64::from(width) - 7.0;
    let span = right - left;
    if span < 12.0 { return; }
    let step = span / DOCK_METER_SEGMENTS as f64;
    let ink = area.color();
    let contrast = adw::StyleManager::default().is_high_contrast();
    let foreground = (f64::from(ink.red()), f64::from(ink.green()), f64::from(ink.blue()));
    cr.set_font_size(10.0);
    for (channel, peak) in peaks.into_iter().enumerate() {
        let y = 4.0 + channel as f64 * 16.0;
        cr.set_source_rgba(foreground.0, foreground.1, foreground.2, 1.0);
        cr.move_to(1.0, y + 9.0);
        let _ = cr.show_text(if channel == 0 { "L" } else { "R" });
        for index in 0..DOCK_METER_SEGMENTS {
            let x = left + index as f64 * step;
            let w = (step - 1.2).max(0.4);
            let zone = if contrast { foreground }
                else if index >= 27 { (0.91, 0.31, 0.34) }
                else if index >= 21 { (0.94, 0.72, 0.30) }
                else { (0.48, 0.75, 0.36) };
            cr.set_source_rgba(zone.0, zone.1, zone.2, 0.20);
            cr.rectangle(x, y, w, 9.0);
            let _ = cr.fill();
            let lit = dock_meter_segment_fraction(peak, index);
            if lit > 0.0 {
                cr.set_source_rgba(zone.0, zone.1, zone.2, 1.0);
                cr.rectangle(x, y, w * lit, 9.0);
                let _ = cr.fill();
            }
        }
    }
    cr.set_font_size(8.0);
    cr.set_source_rgba(foreground.0, foreground.1, foreground.2, 0.85);
    for db in [-60, -48, -36, -24, -12, -6, 0] {
        // Tighter floating layouts drop the intermediate 6 dB marker, not
        // the scale endpoints or the underlying measurement.
        if db == -6 && span < 175.0 { continue; }
        if span < 100.0 && ![-60, -24, 0].contains(&db) { continue; }
        let x = left + span * dock_meter_fraction(Some(f64::from(db)));
        let text = db.to_string();
        let Ok(extents) = cr.text_extents(&text) else { continue };
        let text_x = (x - extents.width() / 2.0 - extents.x_bearing())
            .clamp(0.0, (f64::from(width) - extents.width()).max(0.0));
        cr.move_to(text_x, 46.0);
        let _ = cr.show_text(&text);
    }
}

#[test]
fn freequency_dock_meter_segments_follow_real_dbfs_scale() {
    assert_eq!(dock_meter_fraction(None), 0.0);
    assert_eq!(dock_meter_fraction(Some(f64::NAN)), 0.0);
    assert_eq!(dock_meter_fraction(Some(-80.0)), 0.0);
    assert_eq!(dock_meter_fraction(Some(-30.0)), 0.5);
    assert_eq!(dock_meter_fraction(Some(0.0)), 1.0);
    assert_eq!(dock_meter_segment_fraction(Some(-30.0), 14), 1.0);
    assert_eq!(dock_meter_segment_fraction(Some(-30.0), 15), 0.0);
    assert!((dock_meter_segment_fraction(Some(-29.0), 15) - 0.5).abs() < 1e-9);
    for db in -60..=0 {
        let total: f64 = (0..DOCK_METER_SEGMENTS)
            .map(|index| dock_meter_segment_fraction(Some(f64::from(db)), index)).sum();
        assert!((total / DOCK_METER_SEGMENTS as f64 - dock_meter_fraction(Some(f64::from(db)))).abs() < 1e-9);
    }
}

fn connect_freequency_peak_meter(shell: &Rc<Shell>) {
    let controls = &shell.player_ui.views.player_controls;
    let meter = gtk::Box::new(gtk::Orientation::Vertical, 2);
    meter.add_css_class("freequency-peak-meter");
    meter.set_halign(gtk::Align::Fill);
    meter.set_valign(gtk::Align::End);
    meter.set_margin_end(5);
    meter.set_margin_bottom(2);
    meter.set_can_target(false);
    let left = gtk::ProgressBar::new();
    let right = gtk::ProgressBar::new();
    let label = gtk::Label::new(Some("— dBFS"));
    label.set_single_line_mode(true);
    let legacy_rails = gtk::Box::new(gtk::Orientation::Vertical, 2);
    for (channel, bar) in [("L", &left), ("R", &right)] {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 3);
        let channel = gtk::Label::new(Some(channel));
        channel.add_css_class("freequency-peak-channel");
        channel.set_width_request(10);
        bar.set_hexpand(true);
        bar.set_valign(gtk::Align::Center);
        row.append(&channel);
        row.append(bar);
        legacy_rails.append(&row);
    }
    meter.append(&legacy_rails);
    let segmented = gtk::DrawingArea::new();
    segmented.set_content_height(49);
    segmented.set_hexpand(true);
    segmented.set_visible(false);
    let segment_peaks = Rc::new(Cell::new([None::<f64>; 2]));
    let draw_peaks = segment_peaks.clone();
    segmented.set_draw_func(move |area, context, width, _| {
        draw_dock_peak_meter(area, context, width, draw_peaks.get());
    });
    segmented.update_property(&[gtk::accessible::Property::Label(&tr("Audio monitoring"))]);
    meter.append(&segmented);
    meter.append(&label);

    // Expanded projection: numerical current peak, retained peak and a
    // full-scale indication per channel, without redrawing the compact bars.
    let detail = gtk::Box::new(gtk::Orientation::Vertical, 6);
    detail.add_css_class("freequency-dock-monitor-detail");
    let title = gtk::Label::new(Some(&tr("Audio monitoring")));
    title.add_css_class("heading");
    detail.append(&title);
    let columns = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    columns.set_homogeneous(true);
    let values: [gtk::Label; 2] = std::array::from_fn(|_| gtk::Label::new(Some("— dBFS")));
    let held_values: [gtk::Label; 2] = std::array::from_fn(|_| gtk::Label::new(Some("— dBFS")));
    let clips: [gtk::Label; 2] = std::array::from_fn(|_| gtk::Label::new(Some("—")));
    for (index, channel) in ["L", "R"].into_iter().enumerate() {
        let column = gtk::Box::new(gtk::Orientation::Vertical, 4);
        column.add_css_class("freequency-meter-channel-card");
        let title = gtk::Label::new(Some(channel));
        title.add_css_class("heading");
        column.append(&title);
        let current_label = gtk::Label::new(Some(&tr("Current peak")));
        current_label.add_css_class("dim-label");
        column.append(&current_label);
        values[index].add_css_class("freequency-meter-number");
        column.append(&values[index]);
        let held_label = gtk::Label::new(Some(&tr("Held peak")));
        held_label.add_css_class("dim-label");
        column.append(&held_label);
        column.append(&held_values[index]);
        let clip_hint = tr("Peak reached 0 dBFS; not a true-peak measurement");
        clips[index].set_tooltip_text(Some(&clip_hint));
        clips[index].update_property(&[gtk::accessible::Property::Description(&clip_hint)]);
        column.append(&clips[index]);
        columns.append(&column);
    }
    detail.append(&columns);
    let clear = gtk::Button::with_label(&tr("Reset peaks"));
    clear.set_halign(gtk::Align::Center);
    detail.append(&clear);
    controls.dock_details[0].append(&detail);
    let readout = Rc::new(RefCell::new(DockPeakHold::default()));
    let weak_held = [held_values[0].downgrade(), held_values[1].downgrade()];
    let weak_clips = [clips[0].downgrade(), clips[1].downgrade()];
    let clear_hold = readout.clone();
    // Weak handle: Reset must not keep analysis alive when the timer stops.
    let live_window = Rc::new(RefCell::new(std::sync::Weak::<rufin_core::EqSubscription>::new()));
    let reset_window = live_window.clone();
    clear.connect_clicked(move |_| {
        if let Some(subscription) = reset_window.borrow().upgrade() { subscription.clear_pending_peaks(); }
        clear_hold.borrow_mut().reset();
        for (held, clip) in weak_held.iter().zip(&weak_clips) {
            if let (Some(held), Some(clip)) = (held.upgrade(), clip.upgrade()) {
                update_retained_peak(&held, &clip, None);
            }
        }
    });

    let weak_player = Rc::downgrade(&shell.player_ui);
    let weak_meter = meter.downgrade();
    let weak_segmented = segmented.downgrade();
    let weak_legacy = legacy_rails.downgrade();
    let sync: Rc<dyn Fn()> = Rc::new(move || {
        let (Some(player), Some(meter)) = (weak_player.upgrade(), weak_meter.upgrade()) else { return };
        let controls = &player.views.player_controls;
        let expanded = controls.dock_visible.get().monitor;
        let inline = !expanded && !controls.dock_monitor_button.is_visible()
            && controls.volume.orientation() == gtk::Orientation::Horizontal;
        let host: &gtk::Widget = if expanded {
            controls.dock_monitor_body.upcast_ref()
        } else {
            controls.volume_slot.upcast_ref()
        };
        if meter.parent().as_ref() != Some(host) {
            // Unmap before moving to avoid starting a transient measurement
            // subscription in the old or new host during a layout change.
            meter.set_visible(false);
            if meter.parent().as_ref() == Some(controls.volume_slot.upcast_ref()) {
                controls.volume_slot.remove_overlay(&meter);
            } else {
                remove_from_parent(&meter);
            }
            if expanded {
                controls.dock_monitor_body.append(&meter);
            } else {
                controls.volume_slot.add_overlay(&meter);
                controls.volume_slot.set_measure_overlay(&meter, false);
                controls.volume_slot.set_clip_overlay(&meter, true);
            }
        }
        if let (Some(segmented), Some(legacy)) = (weak_segmented.upgrade(), weak_legacy.upgrade()) {
            segmented.set_visible(expanded);
            legacy.set_visible(!expanded);
        }
        meter.set_margin_end(if expanded { 0 } else { 5 });
        meter.set_margin_bottom(if expanded { 0 } else { 2 });
        meter.set_visible(expanded || inline);
        meter.set_valign(if expanded { gtk::Align::Center } else { gtk::Align::End });
        controls.volume.set_margin_bottom(if inline { 36 } else { 0 });
    });

    // Start the meter only on transport/surface changes, and release both
    // the measurement request and the timer while paused, hidden or minimized.
    let task = Rc::new(RefCell::new(None::<glib::SourceId>));
    let owner = shell.products.playback.clone();
    let weak_player = Rc::downgrade(&shell.player_ui);
    let weak_meter = meter.downgrade();
    let weak_window = shell.chrome.window.downgrade();
    let active = Rc::new(move || {
        let visible = weak_window.upgrade().is_some_and(|window| super::widget_can_render(&window))
            && weak_meter.upgrade().is_some_and(|meter| super::widget_can_render(&meter));
        let state = weak_player.upgrade().and_then(|player|
            player.selected_playback().map(|p| p.transport.effective_state()));
        peak_meter_wanted(visible, state)
    });
    let weak_left = left.downgrade();
    let weak_right = right.downgrade();
    let weak_label = label.downgrade();
    let weak_values = [values[0].downgrade(), values[1].downgrade()];
    let reset_peaks = segment_peaks.clone();
    let reset_segmented = segmented.downgrade();
    let reset = Rc::new(move || {
        reset_peaks.set([None; 2]);
        if let Some(area) = reset_segmented.upgrade() {
            area.queue_draw();
            area.update_property(&[gtk::accessible::Property::Label(&tr("Audio monitoring"))]);
        }
        for bar in [weak_left.upgrade(), weak_right.upgrade()].into_iter().flatten() {
            bar.set_fraction(0.0);
            bar.remove_css_class("clip");
            bar.remove_css_class("hot");
        }
        if let Some(label) = weak_label.upgrade() {
            label.set_text("— dBFS");
        }
        for value in weak_values.iter().filter_map(|value| value.upgrade()) {
            value.set_text("— dBFS");
        }
    });
    let (weak_left, weak_right, weak_label) = (left.downgrade(), right.downgrade(), label.downgrade());
    // Preserve the last partial sampling interval before releasing the
    // existing measurement request on pause, hide or reparent.
    let flush_window = {
        let live_window = live_window.clone();
        let readout = readout.clone();
        let held = [held_values[0].downgrade(), held_values[1].downgrade()];
        let clips = [clips[0].downgrade(), clips[1].downgrade()];
        Rc::new(move || {
            let Some(subscription) = live_window.borrow().upgrade() else { return };
            let Some((output, current, maximum, route_changed)) = subscription.drain_peak_window() else { return };
            readout.borrow_mut().sample(output, current, maximum, route_changed);
            let retained = readout.borrow().held;
            for i in 0..2 {
                if let (Some(held), Some(clip)) = (held[i].upgrade(), clips[i].upgrade()) {
                    update_retained_peak(&held, &clip, retained[i]);
                }
            }
        })
    };
    let stop = {
        let task = Rc::clone(&task);
        let reset = Rc::clone(&reset);
        let flush_window = flush_window.clone();
        Rc::new(move || {
            let previous = task.borrow_mut().take();
            if let Some(previous) = previous {
                flush_window();
                previous.remove();
                reset();
            }
        })
    };
    let stop_inactive = Rc::clone(&stop);
    let weak_values = [values[0].downgrade(), values[1].downgrade()];
    let weak_held = [held_values[0].downgrade(), held_values[1].downgrade()];
    let weak_clips = [clips[0].downgrade(), clips[1].downgrade()];
    let weak_segmented = segmented.downgrade();
    let refresh: Rc<dyn Fn()> = Rc::new(move || {
        if !active() {
            stop_inactive();
            let (output, _) = owner.current_meter_snapshot();
            if readout.borrow_mut().switch_output(output) {
                for (held, clip) in weak_held.iter().zip(&weak_clips) {
                    if let (Some(held), Some(clip)) = (held.upgrade(), clip.upgrade()) {
                        update_retained_peak(&held, &clip, None);
                    }
                }
            }
            return;
        }
        if task.borrow().is_some() {
            return;
        }
        let subscription = owner.clone().subscribe_equalizer(String::new());
        subscription.begin_peak_window();
        subscription.set_measurement(true, false);
        *live_window.borrow_mut() = std::sync::Arc::downgrade(&subscription);
        let active = Rc::clone(&active);
        let reset = Rc::clone(&reset);
        let weak_task = Rc::downgrade(&task);
        let (left, right, label) = (weak_left.clone(), weak_right.clone(), weak_label.clone());
        let values = weak_values.clone();
        let held = weak_held.clone();
        let clips = weak_clips.clone();
        let readout = readout.clone();
        let segmented = weak_segmented.clone();
        let segment_peaks = segment_peaks.clone();
        let flush_window = flush_window.clone();
        let source = glib::timeout_add_local(Duration::from_millis(150), move || {
            let Some(task) = weak_task.upgrade() else {
                return glib::ControlFlow::Break;
            };
            // Defensive check in case a system surface disappears without its
            // normal signal. Clear the stored source before ending ourselves.
            if !active() {
                let _ = task.borrow_mut().take();
                flush_window();
                reset();
                return glib::ControlFlow::Break;
            }
            let (Some(left), Some(right), Some(label)) =
                (left.upgrade(), right.upgrade(), label.upgrade()) else {
                let _ = task.borrow_mut().take();
                return glib::ControlFlow::Break;
            };
            let Some((output, current, maximum, route_changed)) = subscription.drain_peak_window() else {
                let _ = task.borrow_mut().take();
                reset();
                return glib::ControlFlow::Break;
            };
            let current = readout.borrow_mut().sample(output, current, maximum, route_changed);
            let retained = readout.borrow().held;
            if segment_peaks.replace(current) != current {
                if let Some(area) = segmented.upgrade().filter(|area| area.is_mapped()) {
                    area.queue_draw();
                    let accessible = format!("L: {} · R: {}", dbfs_label(current[0]), dbfs_label(current[1]));
                    area.update_property(&[gtk::accessible::Property::Label(&accessible)]);
                }
            }
            for (i, bar) in [&left, &right].into_iter().enumerate() {
                let db = current[i];
                if bar.is_mapped() { bar.set_fraction(dock_meter_fraction(db)); }
                if let Some(value) = values[i].upgrade() {
                    set_label_text_if_changed(&value, &dbfs_label(db));
                }
                if let (Some(held), Some(clip)) = (held[i].upgrade(), clips[i].upgrade()) {
                    update_retained_peak(&held, &clip, retained[i]);
                }
                if bar.is_mapped() {
                    if db.is_some_and(|v| v >= 0.) { bar.add_css_class("clip"); }
                    else { bar.remove_css_class("clip"); }
                    if db.is_some_and(|v| v >= -6. && v < 0.) { bar.add_css_class("hot"); }
                    else { bar.remove_css_class("hot"); }
                }
            }
            let peak = current.into_iter().flatten().reduce(f64::max);
            set_label_text_if_changed(&label, &dbfs_label(peak));
            glib::ControlFlow::Continue
        });
        *task.borrow_mut() = Some(source);
    });
    let mapped = Rc::clone(&refresh);
    meter.connect_map(move |_| mapped());
    meter.connect_unmap(move |_| stop());
    *shell.player_ui.peak_meter_refresh.borrow_mut() = Some(refresh);
    controls.volume_slot.add_overlay(&meter);
    controls.volume_slot.set_measure_overlay(&meter, false);
    controls.volume_slot.set_clip_overlay(&meter, true);
    sync();
    *controls.dock_meter_sync.borrow_mut() = Some(sync);
}

pub(crate) fn connect_player_controls(shell: &Rc<Shell>) {
    let weak = Rc::downgrade(&shell.player_ui);
    let outside = gtk::GestureClick::new();
    outside.set_button(0);
    outside.set_propagation_phase(gtk::PropagationPhase::Capture);
    outside.connect_pressed(move |gesture, _, x, y| {
        let surface = gesture.current_event().and_then(|event| event.surface());
        gesture.set_state(gtk::EventSequenceState::Denied);
        let Some(player) = weak.upgrade() else { return };
        if !player.quad_dock_active() { return; }
        let Some(shell) = player.shell() else { return };
        let window = &shell.chrome.window;
        // Popovers have their own native surfaces: interacting with any of
        // them is not an outside click on the main window.
        if surface != window.surface() {
            return;
        }
        // The native window border is a resize target, not an outside click.
        if x < 8.0 || y < 8.0 || x >= f64::from(window.width()) - 8.0
            || y >= f64::from(window.height()) - 8.0
        {
            return;
        }
        let root = &player.views.player_controls.root;
        let point = gtk::graphene::Point::new(x as f32, y as f32);
        if root.compute_bounds(window).is_some_and(|bounds| bounds.contains_point(&point)) {
            return;
        }
        // Changing either sidebar is a dock layout action, not a dismissal.
        let mut hit = window.pick(x, y, gtk::PickFlags::DEFAULT);
        while let Some(widget) = hit {
            if widget.has_css_class("freequency-panel-toggle")
                || widget.has_css_class("freequency-panel-edge-strip")
                || widget.has_css_class("freequency-panel-resize-handle")
            {
                return;
            }
            hit = widget.parent();
        }
        player.close_dock_aux_popovers();
    });
    shell.chrome.window.add_controller(outside);
    let weak = Rc::downgrade(&shell.player_ui);
    let keys = gtk::EventControllerKey::new();
    // Bubble only: text entries and other focused widgets can handle Escape first.
    keys.connect_key_pressed(move |controller, key, _, _| {
        let Some(player) = weak.upgrade() else { return glib::Propagation::Proceed };
        if key == gtk::gdk::Key::Escape && player.quad_dock_active()
            && (player.dock_aux_popover(false).is_some() || player.dock_aux_popover(true).is_some())
            && player.shell().is_some_and(|shell| {
                controller.current_event().and_then(|event| event.surface()) == shell.chrome.window.surface()
            })
        {
            player.close_dock_aux_popovers();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    shell.chrome.window.add_controller(keys);
    let controls = &shell.player_ui.views.player_controls;
    for (equalizer, button) in [
        (false, &controls.dock_monitor_button),
        (true, &controls.dock_eq_button),
    ] {
        let weak = Rc::downgrade(&shell.player_ui);
        button.connect_clicked(move |_| {
            if let Some(player) = weak.upgrade() {
                player.toggle_dock_panel(equalizer);
            }
        });
    }
    // Shared secondary interaction: direct view selection changes only the
    // existing local presentation memory, never an EQ preset or DSP power.
    for (equalizer, button) in [
        (false, &controls.dock_monitor_button),
        (true, &controls.dock_eq_button),
    ] {
        let weak = Rc::downgrade(&shell.player_ui);
        crate::widgets::interactions::install_control_context_menu(button, Rc::new(move |target, _| {
            use crate::widgets::interactions::ContextMenuSurface;
            let Some(player) = weak.upgrade() else { return };
            if !player.quad_dock_active() { return; }
            let Some(shell) = player.shell() else { return };
            let memory = shell.settings.current.borrow().layout.dock_instruments;
            let current = if equalizer { memory.equalizer } else { memory.monitor };
            let menu = ContextMenuSurface::new(target, "dock-instrument-mode", None);
            for (mode, label) in [
                (DockInstrumentMode::Closed, tr("Close")),
                (DockInstrumentMode::Compact, tr("Compact")),
                (DockInstrumentMode::Expanded, tr("Expanded")),
            ] {
                let weak = Rc::downgrade(&player);
                menu.append_fixed_choice(&label, current == mode, move || {
                    if let Some(player) = weak.upgrade()
                        && player.quad_dock_active()
                    {
                        player.update_dock_mode(equalizer, |_| mode);
                    }
                });
            }
            menu.popup();
        }));
    }
    for (equalizer, button) in [
        (false, &controls.dock_monitor_expand),
        (true, &controls.dock_eq_expand),
    ] {
        let weak = Rc::downgrade(&shell.player_ui);
        button.connect_clicked(move |_| {
            if let Some(player) = weak.upgrade() {
                player.toggle_dock_expansion(equalizer);
            }
        });
    }
    connect_freequency_peak_meter(shell);
    connect_transport_controls(&shell.player_ui);
    let player = Rc::downgrade(&shell.player_ui);
    crate::video::watch_picture(move || {
        if let Some(player) = player.upgrade() {
            player.sync_picture();
        }
    });
    super::video_fullscreen::connect_video_controls(&shell.player_ui);
    let playback = shell.products.playback.clone();
    crate::video::set_seek_frames(move |millis| playback.video_previews()?.frame(millis));
    // Playback knows a picture shows before the first track starts.
    shell.player_ui.sync_picture();
    let controls = &shell.player_ui.views.player_controls;
    let drag_artwork = controls.cover.drag_paintable_source();
    install_now_playing_drag_source(&controls.cover.area, &drag_artwork, shell);
    install_now_playing_drag_source(&controls.title, &drag_artwork, shell);
    let title_shell = Rc::clone(shell);
    add_widget_click(controls.title.upcast_ref(), move || {
        title_shell.player_ui.navigate_current_track_album();
    });
    let station_shell = Rc::clone(shell);
    add_widget_click(controls.station_icon.upcast_ref(), move || {
        station_shell.player_ui.navigate_current_track_album();
    });
    // The fullscreen player's cover and strip open the same menu as the bar's cover.
    let fullscreen = &shell.player_ui.views.fullscreen_player;
    for target in [
        shell
            .player_ui
            .views
            .player_controls
            .cover
            .area
            .upcast_ref::<gtk::Widget>(),
        fullscreen.cover.area.upcast_ref(),
        fullscreen.strip.upcast_ref(),
    ] {
        install_current_track_context_menu(target, shell);
    }
    // More beside the bar's title and among the fullscreen player's buttons.
    for button in [
        &shell.player_ui.views.player_controls.menu_button,
        &shell.player_ui.views.fullscreen_player.more_button,
    ] {
        let menu_shell = Rc::clone(shell);
        button.connect_clicked(move |button| {
            present_current_track_context_menu(button, &menu_shell, None)
        });
    }
    let fullscreen_shell = Rc::clone(shell);
    add_widget_click(
        shell
            .player_ui
            .views
            .player_controls
            .cover
            .area
            .upcast_ref(),
        move || {
            gtk::prelude::ActionGroupExt::activate_action(
                &fullscreen_shell.chrome.window,
                "toggle-fullscreen-player",
                None,
            );
        },
    );
    let claims_shell = Rc::downgrade(shell);
    let release_shell = Rc::downgrade(shell);
    install_touch_swipe(
        &shell.player_ui.views.player_controls.now_playing_wall,
        move |axis, _, dy| {
            // Swiping up opens the fullscreen player, as tapping the cover does.
            axis == SwipeAxis::Horizontal
                || (dy < 0.0
                    && claims_shell.upgrade().is_some_and(|shell| {
                        shell.player_ui.mini.get() == crate::player::MiniPlayer::Off
                            && !shell.player_ui.fullscreen_player_visible()
                    }))
        },
        |_, _, _| {},
        move |axis, dx, dy| {
            let Some(shell) = release_shell.upgrade() else {
                return;
            };
            match axis {
                SwipeAxis::Horizontal if dx.abs() >= SWIPE_ACTION_DISTANCE => {
                    shell.player_ui.swipe_track(dx);
                }
                SwipeAxis::Vertical if dy <= -SWIPE_ACTION_DISTANCE => {
                    shell.player_ui.open_fullscreen_player();
                }
                SwipeAxis::Horizontal | SwipeAxis::Vertical => {}
            }
        },
    );

    let mix_shell = Rc::clone(shell);
    shell
        .player_ui
        .views
        .player_controls
        .mix_button
        .connect_clicked(move |button| {
            crate::shell::player::mix::present_mix_popover(button, &mix_shell)
        });

    let weak = Rc::downgrade(&shell.player_ui);
    shell.player_ui.views.player_controls.library_queue_button.connect_clicked(move |_| {
        if let Some(player) = weak.upgrade() {
            player.toggle_queue_shortcut();
        }
    });

    let queue_shell = Rc::clone(shell);
    shell
        .player_ui
        .views
        .player_controls
        .queue_button
        .connect_clicked(move |_| {
            // This button now belongs exclusively to the fullscreen player's queue.
            if queue_shell.player_ui.fullscreen_player_visible() {
                queue_shell.player_ui.toggle_queue_shortcut();
            }
        });

    let favorite_shell = Rc::clone(shell);
    shell
        .player_ui
        .views
        .player_controls
        .favorite_button
        .connect_clicked(move |_| favorite_shell.toggle_current_track_favorite());

    let rating_shell = Rc::clone(shell);
    shell
        .player_ui
        .views
        .player_controls
        .rating
        .connect_commit(move |rating| rating_shell.set_current_track_rating(rating));

    let timer_preferences = shell.settings.current.borrow().freequency_sleep_timer.clone();
    let settings_shell = Rc::downgrade(shell);
    let warning_shell = Rc::downgrade(shell);
    shell.player_ui.views.player_controls.sleep_timer.bind_preferences(
        timer_preferences,
        move |mut preferences| {
            preferences.sanitize();
            let Some(shell) = settings_shell.upgrade() else { return preferences };
            let _ = shell.settings.set_app_setting("FREEQUENCY sleep timer", preferences,
                |settings| &mut settings.freequency_sleep_timer);
            let mut committed = shell.settings.current.borrow().freequency_sleep_timer.clone();
            committed.sanitize();
            committed
        },
        move || {
            if let Some(shell) = warning_shell.upgrade() {
                shell.control_feedback.show_feedback_toast(tr("Sleep timer is nearly finished"));
            }
        },
    );
    let sleep_shell = Rc::downgrade(shell);
    shell
        .player_ui
        .views
        .player_controls
        .sleep_timer
        .connect_request(move |request| {
            if let Some(shell) = sleep_shell.upgrade() {
                shell.products.playback.set_sleep_timer(request);
            }
        });

    let _ = crate::player::quick_equalizer::configure(
        &shell.player_ui.views.player_controls.quick_equalizer_button,
        shell,
    );
    let weak = Rc::downgrade(&shell.player_ui);
    if let Some(popup) = shell.player_ui.views.player_controls.sleep_timer.button().popover() {
        popup.connect_show(move |popup| {
            if let Some(player) = weak.upgrade() {
                player.align_dock_timer(popup);
            }
        });
    }
    crate::player::playback_settings::install_speed_context(
        &shell.player_ui.views.player_controls.play_button, shell,
    );
    crate::player::playback_settings::configure_playback_settings_popover(
        &shell.player_ui.views.player_controls.settings_button,
        shell,
        true,
    );
}

fn install_current_track_context_menu(target: &impl IsA<gtk::Widget>, shell: &Rc<Shell>) {
    let shell = Rc::clone(shell);
    crate::widgets::interactions::install_context_menu_openers(
        target,
        Rc::new(move |target, position| {
            present_current_track_context_menu(target, &shell, position);
        }),
    );
}

/// The playing track's menu: at the pointer for a right-click or long press, else above
/// the button that opens it.
pub(super) fn present_current_track_context_menu(
    target: &impl IsA<gtk::Widget>,
    shell: &Rc<Shell>,
    position: Option<(f64, f64)>,
) {
    if let Some(entry) = current_entry(shell) {
        crate::menus::media_menus::present_track_menu(
            target.as_ref(),
            shell,
            entry,
            position,
            position.is_none().then_some(gtk::PositionType::Top),
            false,
        );
    }
}

/// The queue row the player plays.
fn current_entry(shell: &Shell) -> Option<Arc<library::QueueRow>> {
    let playback = shell.player_ui.selected_playback()?;
    Some(Arc::clone(&playback.transport.current.as_ref()?.row))
}

/// The next button in a room the listener does not control: a vote to skip, counted on a
/// badge over its icon. Outside such a room it is Next again.
fn show_skip_vote(button: &gtk::Button, room: Option<&rufin_core::room::RoomView>) {
    let overlay = match button.child().and_downcast::<gtk::Overlay>() {
        Some(overlay) => overlay,
        None if room.is_none() => return,
        None => {
            let Some(icon) = button.child() else { return };
            let overlay = gtk::Overlay::new();
            button.set_child(Some(&overlay));
            overlay.set_child(Some(&icon));
            let badge = gtk::Label::builder()
                .halign(gtk::Align::End)
                .valign(gtk::Align::Start)
                .can_target(false)
                .visible(false)
                .css_classes(["room-votes"])
                .build();
            overlay.add_overlay(&badge);
            overlay
        }
    };
    let Some(badge) = overlay.last_child().and_downcast::<gtk::Label>() else {
        return;
    };
    let Some(room) = room else {
        badge.set_visible(false);
        button.remove_css_class("room-voted");
        button.set_tooltip_text(Some(&tr("Next")));
        button.update_property(&[gtk::accessible::Property::Label(&tr("Next"))]);
        return;
    };
    let (votes, needed) = (room.votes.to_string(), room.votes_needed.to_string());
    let counted = [("votes", votes.as_str()), ("needed", needed.as_str())];
    let tip = match room.voted {
        true => tr_with("Take back your vote · {votes} of {needed}", &counted),
        false => tr_with("Vote to skip · {votes} of {needed}", &counted),
    };
    button.set_tooltip_text(Some(&tip));
    button.update_property(&[gtk::accessible::Property::Label(&tip)]);
    badge.set_label(&format!("{votes}/{needed}"));
    badge.set_visible(room.votes > 0);
    if room.voted {
        button.add_css_class("room-voted");
    } else {
        button.remove_css_class("room-voted");
    }
}
