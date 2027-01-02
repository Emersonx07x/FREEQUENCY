#!/usr/bin/env python3
"""Cross-check version, PT-BR catalog completeness and preserved local identity.
This is a source check, not msgfmt, cargo test, or a Windows build.
"""
from collections import Counter
import codecs
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[2]
VERSION = "0.6.1"
EXE = f"FREEQUENCY-{VERSION}-setup.exe"

def read(path):
    return (ROOT / path).read_text(encoding="utf-8")

cmake = read("CMakeLists.txt")
workflow = read(".github/workflows/freequency-windows.yml")
build = read("scripts/freequency/build-windows.sh")
native = read("cmake/RufinWindows.cmake")
assert f'set(RUFIN_VERSION "{VERSION}")' in cmake
assert "RUFIN_VERSION=${RUFIN_VERSION}" in read("cmake/RufinCargo.cmake")
assert "${RUFIN_PROJECT_NAME}-${RUFIN_VERSION}-setup.exe" in native
assert f"freequency-v{VERSION}" in build and f"dist/{EXE}" in build
assert f"dist/{EXE}" in workflow and f"dist/{EXE}.sha256" in workflow
assert "Get-FileHash" in workflow and "SHA256" in workflow
assert "msgfmt --check --check-format" in workflow
assert "validate-source.py" in workflow and "validate-stage-030.py" in workflow
regressions = read(".github/workflows/freequency-regressions.yml")
for document in (workflow, regressions):
    assert "workflow_dispatch:" in document
    assert "validate-source.py" in document and "validate-stage-030.py" in document
    assert "validate-release-060.py" in document
    assert "msgfmt --check --check-format" in document
    assert "Restore Rust build cache" in document and "Save Rust build cache" in document
assert "run: bash scripts/freequency/test-release-windows.sh" not in workflow and "run_regression_tests" not in workflow
assert "run: bash scripts/freequency/test-release-windows.sh" in regressions
assert "workflow_call:" in regressions
assert "uses: ./.github/workflows/freequency-regressions.yml" in workflow
assert "needs: regressions" in workflow
assert "\n  push:" not in workflow  # Manual build only until the candidate is consolidated.
assert "${{ github.run_attempt }}-installer" in workflow
assert "${{ github.run_attempt }}-regressions" in regressions
assert "Build unsigned installer" not in regressions and "Upload installer" not in regressions
assert workflow.index("Build unsigned installer") < workflow.index("Verify installer and record checksum")
assert workflow.index("Verify installer and record checksum") < workflow.index("Upload installer")
assert workflow.index("Upload installer") < workflow.index("Save Rust build cache")
assert f"FREEQUENCY-{VERSION}-dev-Windows-x64" in workflow
assert "group: freequency-windows-" in workflow and "group: freequency-regressions-" in regressions
assert f"export RUFIN_VERSION={VERSION}" in read("scripts/freequency/test-release-windows.sh")
# CP10-A Fix 4: compile the stable production targets before native test
# selection, without suppressing warnings or changing the regression matrix.
production_runner = read("scripts/freequency/test-release-windows.sh")
for package in ("rufin", "cli"):
    command = f"cargo check --locked --release --package {package}\n"
    assert production_runner.count(command) == 1
    assert production_runner.index(command) < production_runner.index("run_filter library ")
assert 'warnings = "deny"' in read(".cargo/config.toml")
assert "#[cfg(test)]\n    fn with(self, equalizer: bool, enabled: bool) -> Self" in read("crates/ui/src/player/bottom.rs")


identity = read("crates/app-identity/src/lib.rs")
paths = read("crates/rufin-core/src/paths.rs")
schema = read("crates/library/src/schema.rs")
assert 'STABLE_APP_ID: &str = "local.freequency.player"' in identity
assert 'STABLE_PROJECT_NAME: &str = "FREEQUENCY"' in identity
assert '"rufin-library.sqlite"' in paths and '"rufin.toml"' in paths
assert "STORE_VERSION: i64 = 80" in schema and "PRAGMA user_version = 80;" in schema
assert "FREEQUENCY_UPDATES_ENABLED: bool = false" in read("crates/rufin-core/src/release_update.rs")
assert 'pub const DEFAULT_CLIENT_ID: &str = "1584666998837608570";' in read("crates/rufin-core/src/presence/mod.rs")

settings = read("crates/rufin-core/src/settings/file.rs")
for key in (
    "album_categories", "radio_favorites", "dynamic_accent", "intensity",
    "neon", "neon_animated", "artist_background", "artist_above",
    "artist_images", "artist_motion", "artist_motion_images",
):
    assert f'"/freequency_{key}"' in settings, key

def field(block, name):
    """Decode PO strings including gettext's UTF-8 octal escapes in the template."""
    match = re.search(r"^" + re.escape(name) + r' (".*")((?:\n".*")*)', block, re.M)
    if not match:
        return None
    lines = [match[1], *match[2].strip().splitlines()]
    return b"".join(codecs.escape_decode(line[1:-1].encode("utf-8"))[0] for line in lines).decode("utf-8")

def catalog(path):
    entries = {}
    for block in read(path).split("\n\n"):
        key = field(block, "msgid")
        if not key:  # header or obsolete message
            continue
        ident = (field(block, "msgctxt"), key)
        assert ident not in entries, f"Duplicate PO key: {ident}"
        plural = field(block, "msgid_plural")
        values = [field(block, "msgstr")] if plural is None else [
            field(block, "msgstr[0]"), field(block, "msgstr[1]")
        ]
        entries[ident] = (plural, values, bool(re.search(r"^#,.*\bfuzzy\b", block, re.M)))
    return entries

pt = catalog("locales/pt_BR.po")
template = catalog("locales/rufin.pot")
# GNU gettext rejects an obsolete entry sharing a key with an active entry.
# Check the obsolete keys too, without treating obsolete translations as live.
obsolete = set()
for block in read("locales/pt_BR.po").split("\n\n"):
    historical = "\n".join(line[3:] for line in block.splitlines() if line.startswith("#~ "))
    key = field(historical, "msgid")
    if key is None:
        continue
    ident = (field(historical, "msgctxt"), key)
    assert ident not in pt, f"Obsolete PO key conflicts with active entry: {ident}"
    assert ident not in obsolete, f"Duplicate obsolete PO key: {ident}"
    obsolete.add(ident)

assert set(pt) == set(template), (
    "Missing PT-BR entries", set(template) - set(pt), "Extra PT-BR entries", set(pt) - set(template)
)
placeholder = re.compile(r"\{(?:[A-Za-z_][A-Za-z0-9_]*|[0-9]+)?\}")
for key, (plural, values, fuzzy) in pt.items():
    assert not fuzzy, f"Unreviewed active PO entry: {key}"
    assert plural == template[key][0], f"Plural changed: {key}"
    sources = [key[1]] if plural is None else [key[1], plural]
    for source, translation in zip(sources, values):
        assert translation, f"Untranslated active PO entry: {key}"
        assert Counter(placeholder.findall(source)) == Counter(placeholder.findall(translation)), (
            f"Placeholder mismatch: {source}", translation
        )
assert pt[(None, "Time word")][1] == ["Sincronizar palavra"]
assert pt[(None, "Soundtrack")][1] == ["Trilha sonora"]
assert pt[(None, "Rufin Connect")][1] == ["Rufin Connect"]
print(f"PASS: FREEQUENCY {VERSION} package, workflow, unchanged data identity and {len(pt)} active PT-BR messages matched to the checked-in template with no empty/fuzzy entries or placeholder mismatch.")

# Validate the new opt-in palette resources and basic opaque text/accent contrast.
def luminance(hex_color):
    assert re.fullmatch(r"#[0-9a-fA-F]{6}", hex_color), hex_color
    values = [int(hex_color[i:i+2], 16) / 255 for i in (1, 3, 5)]
    values = [v / 12.92 if v <= .04045 else ((v + .055) / 1.055) ** 2.4 for v in values]
    return sum(v * w for v, w in zip(values, (.2126, .7152, .0722)))

def contrast(a, b):
    light, dark = sorted((luminance(a), luminance(b)), reverse=True)
    return (light + .05) / (dark + .05)

themes_rs = read("crates/rufin-core/src/themes.rs")
base = json.loads(read("resources/themes/freequency-premium.json"))
for slug in ("black-chrome", "obsidian", "crimson", "midnight-blue", "amethyst", "champagne"):
    stem = f"freequency-{slug}"
    assert themes_rs.count(f'"{stem}"') == 1, stem
    theme = json.loads(read(f"resources/themes/{stem}.json"))
    assert theme["mode"] == "dark"
    assert theme["name"].startswith("FREEQUENCY ")
    colors = theme["colors"]
    assert set(colors) == set(base["colors"])
    for surface in ("window", "view", "headerbar", "sidebar", "secondary-sidebar", "card",
                    "dialog", "popover", "thumbnail", "overview"):
        assert contrast(colors[f"{surface}-bg-color"], colors[f"{surface}-fg-color"]) >= 4.5, (stem, surface)
    accents = theme["accents"]
    assert len({accent["name"] for accent in accents}) == len(accents)
    for accent in accents:
        assert contrast(accent["color"], accent["foreground"]) >= 4.5, (stem, accent)
    for semantic in ("destructive", "success", "warning"):
        for part in ("bg-color", "fg-color", "color"):
            key = f"{semantic}-{part}"
            assert colors[key] == base["colors"][key], (stem, key)
assert 'ThemePreference::Named("builtin:freequency-premium".to_owned())' in read("crates/rufin-core/src/settings/app.rs")
print("PASS: six opt-in dark palette resources, theme registrations, default unchanged and opaque text/accent contrast >= 4.5:1; not a full rendered accessibility test.")


# Preserve the accent circle and round its underlying box, not just the fill.
css = read("crates/ui/resources/style.css")
play = css.split("\n.player-play-button {", 1)[1].split("}", 1)[0]
focus = css.split("\nbutton.player-play-button:focus-visible {", 1)[1].split("}", 1)[0]
assert "border-radius: 999px;" in play and "radial-gradient(circle closest-side" in play
assert "box-shadow: inset 0 0 0 2px var(--accent-fg-color);" in focus
assert ".freequency-floating-player .player-play-button {" in css
print("PASS: round play/pause box, glow and explicit keyboard focus style; rendered Windows check pending.")


# Both sidebar modes use the persisted order and the same Now Playing action.
from xml.etree import ElementTree as ET
nav = read("crates/ui/src/shell/shell/navigation.rs")
route_descriptor = read("crates/rufin-core/src/route.rs")
sidebar_settings = read("crates/rufin-core/src/settings/sidebar.rs")
assert 'SidebarRouteItem::NowPlaying => SidebarRouteDescriptor' in route_descriptor
assert 'stable_id: "NowPlaying", title: msgid("Now Playing"), icon_name: "rufin-vinyl-symbolic"' in route_descriptor
assert 'selected_icon_name: None, root_route: None' in route_descriptor
assert 'Self::NowPlaying,' in sidebar_settings
assert 'adw::SidebarItem::new(&tr(descriptor.title))' in nav
assert 'rail_button(shell, entry.item)' in nav
assert 'button.set_tooltip_text(Some(&tr(descriptor.title)));' in nav
assert 'activate_sidebar_item(&shell, item)' in nav
assert 'section.append(vinyl)' not in nav
assert 'freequency_sidebar_now_playing_migrates_and_persists_order_and_visibility' in sidebar_settings
assert 'freequency_sidebar_now_playing_follows_reordered_visible_position' in nav
assert 'navigation::activate_sidebar_item(&navigate_shell, item)' in read("crates/ui/src/shell/shell/actions.rs")
assert 'let accessible_label = tr(title);' in nav
assert 'gtk::accessible::Property::Label(&accessible_label)' in nav
assert 'translated.split_whitespace().collect::<Vec<_>>()' in nav
assert 'Some(format!("{}\\n{}", words[0], words[1]))' in nav
assert pt[(None, "Now Playing")][1] == ["Em execução"]
icon = "scalable/actions/rufin-vinyl-symbolic.svg"
icon_svg = read(f"resources/icons/hicolor/{icon}")
root = ET.fromstring(icon_svg)
assert root.attrib["viewBox"] == "0 0 16 16"
assert "currentColor" in icon_svg and "<image" not in icon_svg
assert icon_svg != read("resources/icons/hicolor/scalable/actions/rufin-albums-symbolic.svg")
assert icon in read("crates/ui/src/ui_resource.rs")
print("PASS: Now Playing title, natural two-word compact label, preserved accessible name, configurable action and distinct vinyl icon; Windows layout check pending.")

# The 0.3.1 stabilization defers the vinyl widget itself, not just its visibility. The existing
# sidebar action must still show Cover without changing saved pane preferences.
fullscreen = read("crates/ui/src/player/fullscreen.rs")
assert "const FREEQUENCY_VINYL_ENABLED: bool = false;" in fullscreen
construction = fullscreen.split("let (vinyl, vinyl_button) = if FREEQUENCY_VINYL_ENABLED {", 1)[1].split("};", 1)[0]
assert construction.count("Vinyl::new()") == 1 and fullscreen.count("Vinyl::new()") == 1
assert 'gtk::Button::with_label("Vinil")' in construction
assert "(None, None)" in construction
assert "if let (Some(vinyl), Some(button)) = (&parts.vinyl, &parts.vinyl_button)" in fullscreen
assert fullscreen.count("vinyl.connect_player(shell)") == 1
assert "let enabled = enabled && self.vinyl.is_some();" in fullscreen
assert "let enabled = parts.vinyl.is_some() && !parts.vinyl_shown();" in fullscreen
action = fullscreen.split("fn toggle_vinyl_player(", 1)[1].split("pub fn open_fullscreen_player", 1)[0]
assert "parts.set_vinyl(enabled);" in action and "self.show_fullscreen_player(false);" in action
assert 'self.cover.widget().set_visible(!self.vinyl_shown());' in fullscreen
assert "shell.player_ui.toggle_vinyl_player();" in nav
assert '"toggle-vinyl-player"' in read('crates/ui/src/shell/shell/actions.rs')
print("PASS: deferred vinyl is not constructed or connected; Now Playing retains Cover and pane memory. Windows retest pending.")


# Lyrics follow uses an absolute timestamp deadline and widget-driven animation.
timing = read("crates/ui/src/player/lyrics/timing.rs")
lyrics_view = read("crates/ui/src/player/lyrics/view.rs")
lyrics_state = read("crates/ui/src/player/lyrics/state.rs")
events = read("crates/ui/src/shell/shell/events.rs")
assert "deadline.saturating_sub(elapsed)" in timing.replace("\n", "").replace(" ", "")
assert "observed_at.elapsed()," in timing
assert "let anchor_lyrics_position = self.lyrics_position_millis(position_millis);" in timing
assert "let current_position = if self.playback_advancing()" in lyrics_state
assert "let observed_at = Instant::now();" in events
assert ".update_lyrics_highlight_at(next_player.transport.position_millis, observed_at);" in events
scroll_animation = lyrics_view.split("fn animate_lyrics_scroll(", 1)[1].split("fn centered_scroll_target(", 1)[0]
assert "scroller.add_tick_callback" in scroll_animation and "timeout_add_local" not in scroll_animation
assert "scroll_generation.get() != generation || !scroller.is_mapped()" in scroll_animation
assert "is_gtk_enable_animations()" in scroll_animation
assert "gap.saturating_sub(LYRICS_SCROLL_MS)" in lyrics_view and ".min(gap)" in lyrics_view
lyric_style = css.split("\n.lyrics-line,\n.lyrics-instrumental {", 1)[1].split("}", 1)[0]
active_lyric_style = css.split("\n.lyrics-row-active .lyrics-line {", 1)[1].split("}", 1)[0]
assert "opacity 120ms" in lyric_style and "transform 160ms" in lyric_style
assert "color 180ms" not in lyric_style and "font-weight" not in active_lyric_style
for test in ("lyric_deadline_", "lyrics_finish_line", "rapid_lyrics_do_not_fall_back_to_long_scrolls"):
    assert f"run_filter ui {test}" in read("scripts/freequency/test-release-windows.sh")
print("PASS: lyric deadline/rate/offset hooks, frame-driven finite scrolling and short stable-metric transitions; compiled regressions and visual/audio checks pending.")

# Timed lyrics provide immediate hover feedback, without affecting the sung row.
hover_style = css.split("\nbutton.lyrics-row,\nbutton.lyrics-row:hover,", 1)[1].split("}", 1)[0]
assert "transition: none;" in hover_style and "background-image: none;" in hover_style
assert "button.lyrics-row:focus-visible" in hover_style
assert "\n.lyrics-row:hover {" not in css
timed_row = lyrics_view.split("let row: gtk::Widget = if let Some(start_millis) = line.start_millis.filter(|_| !radio_unsynchronized) {", 1)[1].split("} else {", 1)[0]
assert 'row.set_cursor_from_name(Some("pointer"));' in timed_row
assert "row.connect_clicked(move |_| seek(start_millis));" in timed_row
print("PASS: timed lyric hover/press/focus state has no inherited transition; click-to-seek preserved. Windows response check pending.")

# Distinguish the visibility switch, the tray appearance selector and ratings.
assert pt[(None, "Show tray icon")][1] == ["Mostrar ícone na bandeja"]
assert pt[(None, "Tray icon")][1] == ["Estilo do ícone da bandeja"]
assert pt[(None, "Show star ratings")][1] == ["Mostrar avaliações por estrelas"]
print("PASS: distinct Portuguese tray and star-rating settings labels.")

# Metadata terminology: generic artwork does not imply an album-wide write.
assert pt[(None, "Album artists")][1] == ["Artistas do álbum"]
assert pt[(None, "Artwork")][1] == ["Imagem de capa"]
assert pt[(None, "Album covers")][1] == ["Capas dos álbuns"]
print("PASS: corrected Portuguese album artist and artwork terminology.")
assert "O FREEQUENCY é um player de música nativo para Windows, desenvolvido para oferecer reprodução de alta qualidade, gerenciamento de bibliotecas musicais, interface adaptativa, letras sincronizadas e ferramentas avançadas de áudio." in read("locales/pt_BR.po")
print("PASS: approved PT-BR installer welcome text; NSIS rendering pending.")

assert pt[(None, "Disc subtitle")][1] == ["Subtítulo do disco"]
assert pt[(None, "Disc number")][1] == ["Número do disco"]
assert pt[(None, "Secondary release types")][1] == ["Tipos secundários de lançamento"]
assert pt[(None, "Artist sort")][1] == ["Ordenação do artista"]
print("PASS: distinct disc-number/subtitle, secondary release types and artist sort metadata labels.")

# Media drag previews must be dismissed on both the widget and native drag paths.
media_drag = read("crates/ui/src/widgets/media_drag.rs")
dismiss = media_drag.split("fn dismiss_drag_icon(", 1)[1].split("\n}", 1)[0]
assert "set_visible(false)" in dismiss and "set_child(None::<&gtk::Widget>)" in dismiss
assert "active_icon: Rc<RefCell<Option<glib::WeakRef<gtk::DragIcon>>>>" in media_drag
for signal in ("connect_drag_end", "connect_drag_cancel", "connect_drop_performed", "connect_dnd_finished", "connect_cancel"):
    assert signal in media_drag, signal
assert "dismiss_last_media_drag_icon();" in media_drag
assert media_drag.count("let source = capture_collection_selection(source, &drag_widget)?;") == 2
assert media_drag.count("Some(media_drag_content_provider(source))") == 2
windows_drag = media_drag.split('if cfg!(target_os = "windows") {', 1)[1].split("\n            return;", 1)[0]
assert "source.connect_drag_begin" in windows_drag and "source.set_icon(" in windows_drag
assert "frozen_native_drag_preview" in windows_drag and "drag_preview_texture" in windows_drag
assert "connect_drag_end" in windows_drag and "connect_drag_cancel" in windows_drag
assert windows_drag.count("release_native_drag_preview(source)") == 2
assert "DragIcon::for_drag" not in windows_drag
# Native path may retrieve the icon during begin, but never during cleanup.
native_track = media_drag.split("fn track_native_drag(", 1)[1].split("\n}", 1)[0]
assert "gtk::DragIcon::for_drag(drag)" in native_track
assert "track_native_drag(source, drag);" in windows_drag
assert "ArtworkTile::new" not in windows_drag
assert "DragIcon::for_drag" not in media_drag.split("fn finish_native_drag(", 1)[1].split("\n}", 1)[0]
assert "const NATIVE_DRAG_SIZE: i32 = 64;" in media_drag
assert "native_drag_cover_is_bounded_for_all_aspect_ratios" in read("scripts/freequency/test-release-windows.sh")
print("PASS: Windows frozen native thumbnail, bounded size and cleanup; manual Windows drop check pending.")
artist_camera = read("crates/ui/src/library/detail_showcase.rs")
assert "artist_photo::media_dock_content(" in artist_camera
assert "append_artist_artwork_actions(" in read("crates/ui/src/menus/media_menus.rs")
assert "Artist photo settings are writable independently of track tags." in artist_camera
eq = read("crates/ui/src/player/quick_equalizer.rs")
assert "enabled: gtk::ToggleButton" in eq and "self.enabled.connect_toggled" in eq
assert "EqEdit::Enabled { value: button.is_active() }" in eq
assert 'self.enabled.set_label(&tr(if view.enabled { "On" } else { "Off" }))' in eq
print("PASS: artist-only camera and compact EQ activation wiring; manual Windows checks pending.")
test_runner = read("scripts/freequency/test-release-windows.sh")
assert "declare -A filters=()" in test_runner
assert 'for group in "${groups[@]}"' in test_runner
assert 'cargo test --locked --release -p "$package" "${target_args[@]}" "${features[@]}" -- --list' in test_runner
assert 'cargo test --locked --release -p "$package" "${target_args[@]}" "${features[@]}" "$filter"' in test_runner
assert "exit 4" in test_runner
assert "run_filter rufin-core freequency_visual_resource_policy_preserves_profile_budgets" in test_runner
print("PASS: grouped package discovery, zero-match gate and isolated test execution; centralized resource policy coverage.")
for message, expected in (("Match", "Atender"), ("all", "todas"), ("any", "qualquer uma"), ("Plays from", "Período das reproduções")):
    assert pt[(None, message)][1] == [expected]
print("PASS: natural Portuguese smart-playlist condition labels.")

web_artist = read("crates/ui/src/library/artist_web.rs")
web_panel = read("crates/ui/src/player/right_panel.rs")
web_menu = read("crates/ui/src/menus/media_menus.rs")
web_backend = read("crates/metadata-lookup/src/images.rs")
assert "artist_photo::media_dock_content" in web_panel
assert "artist_web::open" in read("crates/ui/src/library/artist_photo.rs") and "artist_web::open" in web_menu
assert "google.com/search?tbm=isch" not in web_panel
assert "ArtworkQuery::ArtistWeb" in web_artist and "ArtworkQuery::ArtistWeb" in web_backend
assert "allows_external_metadata_lookup()" in web_artist
assert "freequency_artist_images.insert" in web_artist and 'join("artist-images")' in web_artist
assert "metadata::download_artwork" in web_artist and "generation.get() != sequence" in web_artist
assert "UriLauncher" not in web_artist
assert pt[(None, "Search images on the web")][1] == ["Buscar imagens na web"]
assert pt[(None, "Use artist image")][1] == ["Usar imagem do artista"]
assert "run_filter metadata-lookup freequency_commons_search_filters_and_orders_images" in read("scripts/freequency/test-release-windows.sh")
print("PASS: native artist image search wiring, authorized network policy, selected image persistence and translations; online/Windows checks pending.")

# Windows no-argument shortcuts activate the existing local GUI before startup.
cli_main = read("crates/cli/src/lib.rs")
cli_client = read("crates/cli/src/client.rs")
instance = read("crates/cli/src/windows_instance.rs")
launcher = read("crates/rufin/src/main.rs")
shell_build = read("crates/ui/src/shell/shell/build.rs")
assert '#[cfg(not(windows))]\n    if arguments.is_empty()' in cli_main
assert "None => open(&arguments)" in cli_main
assert 'client::request(connection, "POST", "/api/open", Some(&body))' in cli_main
assert "client::connect_for_open()" in cli_main
assert "allow_server_foreground(&pipe)" in cli_client
assert "GetNamedPipeServerProcessId" in instance and "AllowSetForegroundWindow(pid)" in instance
assert 'format!(r"Local\\{profile}-gtk-instance")' in instance
assert "WAIT_ABANDONED" in instance and "ReleaseMutex(self.mutex)" in instance
assert "crate::open(open_arguments)" in instance
assert launcher.index("cli::claim_gui_instance(") < launcher.index("app::runtime_inputs(")
assert launcher.index("cli::claim_gui_instance(") < launcher.index("app::startup_settings(")
assert 'let _gui_instance = if headless {\n        None' in launcher
assert "shell.startup.window_waits.take();" in shell_build
assert "shell.chrome.application.activate();" in shell_build and "if !files.is_empty()" in shell_build
assert "StoreInUse" in read("crates/library/src/db.rs")
assert "freequency_empty_open_payload_is_window_only" in read("scripts/freequency/test-release-windows.sh")
assert "freequency_windows_gui_mutex_" in read("scripts/freequency/test-release-windows.sh")
print("PASS: Windows shortcut activation, profile-scoped startup mutex, foreground handoff and unchanged Store protection; compiled and interactive checks pending.")

# CP01-B: safe managed shutdown before releasing the per-profile mutex.
desktop_lifecycle = read("crates/ui/src/shell/player/desktop/mod.rs")
native_media = read("crates/desktop-integration/src/media_controls.rs")
playback_owner = read("crates/rufin-core/src/playback.rs")
storage = read("crates/rufin-core/src/runtime/storage.rs")
request_quit = desktop_lifecycle.split("pub(crate) fn request_quit", 1)[1].split("pub(crate) fn notify_now_playing", 1)[0]
assert 'drop(self.local_commands.replace(None));' in request_quit
assert request_quit.index("drop(self.local_commands.replace(None));") < request_quit.index("products.shutdown(resetting)")
assert 'self.desktop.media_controls.begin_shutdown();' in request_quit
assert 'if !media_controls.shutdown_complete()' in request_quit
assert 'let hold = application.hold();' in request_quit
assert 'if !cfg!(target_os = "windows") {\n            self.chrome.window.set_visible(false);' in request_quit
assert 'else if !windows && !resetting' in desktop_lifecycle
assert 'if !cfg!(target_os = "windows") || !shell.quitting.get()' in shell_build
assert 'shell.local_commands.replace(Some(commands));' in shell_build
assert "shutdown.join()" not in native_media
assert "pending.Status()" in native_media and "pending.GetResults()" in native_media
assert "AsyncStatus::Started" in native_media and "ShutdownQueueAsync()" in native_media
assert 'self.stop_preview();' in playback_owner.split("fn shutdown_checked", 1)[1]
assert "SyncSender<Result<(), String>>" in playback_owner
assert "reply.send(result)" in playback_owner.split("PlaybackStoreWork::Flush(reply) =>", 1)[1].split("PlaybackStoreWork::Output", 1)[0]
assert "self.playback.shutdown_checked()" in storage and "if close_storage && playback.is_ok()" in storage
for package in ("ui", "rufin-core", "desktop-integration"):
    assert f"run_filter {package} freequency_clean_shutdown_" in read("scripts/freequency/test-release-windows.sh")
print("PASS: Windows shutdown wait/IPC guards, nonblocking media shutdown, propagated queue-save result, profile claim before settings; native and runtime tests pending.")

# The native artist-video import uses the existing animation cache/render path;
# packaging must retain the GStreamer factories even without role auto-detection.
motion = read("crates/audio-processing/src/artist_motion.rs")
photo = read("crates/ui/src/library/artist_photo.rs")
for token in [
    "MAX_SECONDS: u64 = 15", "MAX_EDGE: i32 = 720", "FPS: u32 = 20",
    "INPUT_LIMIT: u64 = 128 * 1024 * 1024", "OUTPUT_LIMIT: usize = 32 * 1024 * 1024",
    "uridecodebin3 name=decoder", "gst::StreamType::VIDEO",
    'decoder.connect("select-stream"', "webpenc quality=80", "videorate",
    "sink.try_pull_sample", "set_state(gst::State::Null)", 'b"ANIM", &[0; 6]',
]:
    assert token in motion, token
assert ".seek" not in motion and "autoaudiosink" not in motion
assert "videoparsersbad videorate webp" in cmake
assert "    webpenc\n" in cmake
for token in [
    '"*.mp4"', '"*.webm"', 'join("artist-motion")', "prepare_motion(path)",
    "artist_motion_webp(&path)", "valid_motion(imported.path())",
    "request.cancelled = true", "file.keep()", "PreparedMotion::Original(path)",
]:
    assert token in photo, token
assert "run_filter ui artist_motion_video_import_" in read("scripts/freequency/test-release-windows.sh")
assert "run_filter audio-processing artist_motion_mux_" in read("scripts/freequency/test-release-windows.sh")
for name in ["artist-motion.mp4", "artist-motion.webm", "artist-motion-too-long.webm"]:
    assert (ROOT / "crates/ui/tests/fixtures" / name).is_file()
    assert f'include_bytes!("../../tests/fixtures/{name}")' in photo
assert pt[(None, "Select artist animation or video")][1] == ["Escolher imagem animada ou vídeo…"]
print("PASS: bounded silent MP4/WebM import, WebP mux, native plugin packaging, existing artwork path, test fixtures and PT-BR labels; Rust and Windows player tests pending.")

# CP01-C1: Windows access modes restored without hiding the GTK window.
settings_app = read("crates/rufin-core/src/settings/app.rs")
settings_file = read("crates/rufin-core/src/settings/file.rs")
tray_ui = read("crates/ui/src/preferences/preferences/mod.rs")
tray_lifecycle = read("crates/ui/src/shell/player/desktop/mod.rs")
tray_native = read("crates/desktop-integration/src/tray.rs")
application = read("crates/ui/src/shell/application.rs")
for flag in ("freequency_minimize_to_tray", "freequency_tray_only"):
    assert f"#[serde(default)]\n    pub {flag}: bool" in settings_app
    assert f"{flag}: false" in settings_app
assert '("general.minimize_to_tray", "/freequency_minimize_to_tray")' in settings_file
assert '("general.tray_only", "/freequency_tray_only")' in settings_file
assert 'class="AdwComboRow" id="minimize_to_tray_row"' in read("crates/ui/resources/preferences/general.ui")
migration = settings_app.split("fn sanitize_tray_preferences", 1)[1].split("return;", 1)[0]
assert "self.set_window_behavior(mode);" in migration
assert "self.keep_running_after_close = false;" in migration
assert "self.start_minimized = false;" in migration
assert "freequency_start_maximized" not in migration
assert 'settings.set_window_behavior(mode)' in tray_ui
assert 'tr("Taskbar only")' in tray_ui
policy = tray_lifecycle.split("fn reconcile_windows_access", 1)[1].split("fn toggle_tray_window", 1)[0]
assert "windows_tray_requested(mode, minimized)" in policy
assert "if wants_tray && self.ensure_tray()" in policy
assert "else if self.desktop.media_controls.set_taskbar_hidden(false)" in policy
assert "self.shutdown_tray();" in policy
assert "set_visible(false)" not in policy
assert "self.chrome.window.minimize();" in tray_lifecycle
assert "attach_taskbar_window_state(shell);" in tray_lifecycle
native_state = tray_lifecycle.split("fn attach_taskbar_window_state", 1)[1].split("fn close_window", 1)[0]
assert "cancel_native_media_drag_for_window" in native_state
assert "hide_to_tray" not in native_state
close = tray_lifecycle.split("fn close_window", 1)[1].split("let settings", 1)[0]
assert 'cfg!(target_os = "windows")' in close and "close_without_tray(shell);" in close
initial = tray_lifecycle.split("fn present_initial_window", 1)[1].split("let settings", 1)[0]
assert 'cfg!(target_os = "windows")' in initial and "present_window" in initial
assert "freequency_window_behavior_migrates_legacy_file_on_startup_and_keeps_choices" in read("crates/rufin-core/src/settings/mod.rs")
assert 'desktop_integration::TrayIntent::PrimaryDouble' in tray_lifecycle
assert 'clicks.double();' in tray_lifecycle and 'clicks.take_due(Instant::now())' in tray_lifecycle
assert 'TrayIconEvent::DoubleClick { button: MouseButton::Left, .. }' in tray_native
assert "windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime()" in tray_native
assert '"Win32_UI_Input_KeyboardAndMouse"' in read("crates/desktop-integration/Cargo.toml")
assert "WindowsAndMessaging::GetDoubleClickTime" not in tray_native
assert 'self.taskbar.DeleteTab(self.window)' in read("crates/desktop-integration/src/thumbbar.rs")
assert 'self.taskbar.AddTab(self.window)' in read("crates/desktop-integration/src/thumbbar.rs")
for label, translation in {
    "Window behavior": "Comportamento da janela",
    "Taskbar only": "Somente barra",
    "Tray only when minimized": "Bandeja ao minimizar",
    "Tray only": "Somente bandeja",
    "Restore window": "Restaurar janela",
}.items():
    assert pt[(None, label)][1] == [translation]
for test in ("rufin-core freequency_window_behavior_", "ui freequency_tray_window_click_"):
    assert f"run_filter {test}" in read("scripts/freequency/test-release-windows.sh")
assert "toplevel.connect_state_notify" in tray_lifecycle
assert "was_minimized.replace(minimized)" in tray_lifecycle
assert "window.unminimize();" in application
assert "SETTINGS_ID => TrayIntent::OpenSettings" in tray_native
assert 'MenuItem::with_id(SETTINGS_ID, tr("Open settings"), true, None)' in tray_native
assert "desktop_integration::TrayIntent::OpenSettings" in tray_lifecycle
assert "present_preferences_dialog(&shell)" in tray_lifecycle
assert pt[(None, "Minimize to tray")][1] == ["Minimizar para a bandeja"]
assert pt[(None, "Hide the window from the taskbar when minimized")][1] == ["Ocultar a janela da barra de tarefas ao minimizar"]
for test in ("rufin-core freequency_minimize_to_tray_", "ui freequency_minimize_to_tray_",
             "desktop-integration native_tray_menu_maps_every_command"):
    assert f"run_filter {test}" in read("scripts/freequency/test-release-windows.sh")
print("PASS: Windows access policy, legacy settings migration, safe native minimize/restore and taskbar fallback; Windows runtime tests pending.")

# System Tray 2.0: event-driven playback summary and existing quick actions.
tray_playback = read("crates/desktop-integration/src/tray_playback.rs")
tray_events = read("crates/ui/src/shell/shell/events.rs")
for token in [
    'if private {', 'localization::tr("Private mode")',
    'current.map_or_else(|| localization::tr("Nothing playing"), media_summary)',
    'media.live.is_none() && !track.media_uri.trim().is_empty()',
    'if let Some(live) = &media.live', '!live.announced',
    'volume.is_finite()', '.take(512)', 'ch.is_control()',
    'player.controls.muted',
]:
    assert token in tray_playback, token
assert 'view.summary.replace(\'&\', "&&")' in tray_native
assert 'self.favorite.set_enabled(view.favorite.is_some())' in tray_native
assert 'self.quick.apply(view);' in tray_native
for token in [
    'FAVORITE_ID => TrayIntent::ToggleFavorite',
    'VOLUME_UP_ID => TrayIntent::VolumeUp',
    'VOLUME_DOWN_ID => TrayIntent::VolumeDown',
    'MUTE_ID => TrayIntent::ToggleMute',
]:
    assert token in tray_native, token
for token in [
    'if previous.as_ref() != Some(&view)',
    'tray.update_playback(&view)',
    'self.settings.current.borrow().private()',
    'TrayPlayback::favorite_target(',
    'self.set_favorite(library::FavoriteTarget::Track(uri), !favorite)',
    'actions::adjust_volume(&shell, 1.0)',
    'actions::adjust_volume(&shell, -1.0)',
    'actions::toggle_mute_shortcut(&shell)',
]:
    assert token in tray_lifecycle, token
assert 'if !position_only {\n        // This also catches mute' in tray_events
assert 'shell.refresh_tray_playback();' in tray_events
assert pt[(None, "Unknown track")][1] == ["Faixa desconhecida"]
assert "run_filter desktop-integration freequency_tray_playback_" in read("scripts/freequency/test-release-windows.sh")
print("PASS: Windows tray playback summary, private and radio guards, native action wiring, event-driven updates and PT-BR; compiled and interactive checks pending.")

# Rating and hardware choice in the Windows tray, reusing the real source and
# playback settings paths rather than new persistence or device enumeration.
tray_outputs = read("crates/ui/src/player/outputs.rs")
for token in [
    'pub rating: Option<Option<u8>>',
    'Self::favorite_target(player, private).map(|_|',
    '.filter(|rating| (1..=10).contains(rating))',
    'freequency_tray_playback_rating_uses_library_scale',
]:
    assert token in tray_playback, token
for token in [
    'let value = stars * 2;',
    'self.rating.set_enabled(view.rating.is_some())',
    'value @ (2 | 4 | 6 | 8 | 10)',
    'id.strip_prefix(DEVICE_PREFIX)',
    'self.quick.outputs.apply(local, selected, choices)',
    'self.menu.set_enabled(*local)',
    'REFRESH_OUTPUTS_ID => TrayIntent::RefreshAudioOutputs',
]:
    assert token in tray_native, token
assert 'self.set_rating(library::FavoriteTarget::Track(uri), rating)' in tray_lifecycle
assert 'crate::player::outputs::local_output_options(' in tray_lifecycle
assert 'crate::player::outputs::select_tray_audio_output(&shell, id)' in tray_lifecycle
assert 'tray_output_allowed(' in tray_outputs
assert 'is_physical_output(output) && id.is_none_or' in tray_outputs
assert 'discovered.iter().any(|device| device.id == id)' in tray_outputs
assert 'update_playback_settings(|settings| settings.audio_output = id)' in tray_outputs
assert 'shell.refresh_tray_audio_outputs();' in tray_outputs
assert 'previous.playback.audio_output != current.playback.audio_output' in read("crates/ui/src/shell/shell/navigation.rs")
assert pt[(None, "Clear rating")][1] == ["Limpar avaliação"]
assert pt[(None, "Refresh devices")][1] == ["Atualizar dispositivos"]
assert "run_filter ui freequency_tray_output_guard_" in read("scripts/freequency/test-release-windows.sh")
print("PASS: Windows tray ratings, stable audio device IDs, shared output cache and settings, physical-output guard and translations; hardware tests pending.")

# Windows quick panel must stay a companion of the existing Shell, with
# privacy-safe static artwork and event-driven position instead of a timer.
quick_panel = read("crates/ui/src/shell/player/desktop/quick_panel.rs")
assert 'QUICK_PANEL_ID => TrayIntent::OpenQuickPanel' in tray_native
assert 'MenuItem::with_id(QUICK_PANEL_ID, tr("Open quick panel"), true, None)' in tray_native
assert 'TrayIntent::OpenQuickPanel => shell.open_tray_panel()' in tray_lifecycle
for token in [
    'quick_panel: RefCell<Option<Rc<quick_panel::QuickPanel>>>',
    'let existing = self.desktop.quick_panel.borrow().clone()',
    'panel.window.destroy();',
    'self.close_tray_panel();',
    'self.refresh_tray_panel();',
]:
    assert token in tray_lifecycle, token
for token in [
    'pub struct TrayPanelMedia',
    'return empty("Private mode")',
    'artwork_binding: None',
    'pub enum TrayPanelPosition',
    'TrayPanelPosition::Hidden',
    'if media.live.is_some()',
    'freequency_tray_panel_hides_identity_artwork_and_position_in_private_mode',
]:
    assert token in tray_playback, token
for token in [
    'let window = gtk::Window::builder()',
    'connect_close_request',
    'gdk::Key::Escape',
    'shell.source_play_pause()',
    'shell.toggle_tray_favorite()',
    'shell.player_ui.apply_user_volume(scale.value() / 100.0)',
    '!panel.syncing_volume.get()',
    '!fixed && controls.volume_percent.is_some()',
    'self.cover.set_paintable(None::<&gdk::Texture>)',
    'shell.cached_cover(media, super::THUMB_COVER_SIZE)',
    'COVER_INPUT_LIMIT: u64 = 16 * 1024 * 1024',
    'spawn_blocking(move || decode_cached_cover(path))',
    'generation != panel.cover_generation.get()',
    'shell.settings.current.borrow().private()',
    'widget_can_render(&self.window)',
    'self.position.replace(Some(position)) == Some(position)',
]:
    assert token in quick_panel, token
assert '.application(' not in quick_panel and 'timeout_add' not in quick_panel
assert 'shell.refresh_tray_panel_position();' in tray_events
assert 'shell.refresh_tray_panel_cover();' in read("crates/ui/src/shell/shell/build.rs")
assert '.freequency-tray-panel .freequency-tray-cover' in read("crates/ui/resources/style.css")
assert pt[(None, "Open quick panel")][1] == ["Abrir painel rápido"]
assert pt[(None, "Quick panel")][1] == ["Painel rápido"]
for test in ("desktop-integration freequency_tray_panel_", "ui freequency_tray_panel_cache_"):
    assert f"run_filter {test}" in read("scripts/freequency/test-release-windows.sh")
print("PASS: Windows companion quick panel, sole Shell ownership, privacy, bounded cached artwork and position updates; visual and hardware tests pending.")

# Recognition 1.0 stage 1: one on-demand metadata-only Windows controller.
recognition = read("crates/desktop-integration/src/recognition.rs")
# Keep the workspace deny(unsafe_code) policy intact; the two WinRT FFI
# calls alone use local exceptions and a thread-bound, balanced RAII guard.
assert 'unsafe_code = "deny"' in read("Cargo.toml")
assert "struct Apartment(std::marker::PhantomData<std::rc::Rc<()>>)" in recognition
assert "#[allow(unsafe_code)]\n        fn enter()" in recognition
assert "#[allow(unsafe_code)]\n        fn drop(&mut self)" in recognition
assert recognition.count("#[allow(unsafe_code)]") == 2
assert "unsafe { RoInitialize(RO_INIT_MULTITHREADED) }" in recognition
assert "unsafe { RoUninitialize() }" in recognition
recognition_panel = read("crates/ui/src/shell/player/desktop/recognition_panel.rs")
recognition_deps = read("crates/desktop-integration/Cargo.toml")
for token in (
    '"Media_Control"', '"Win32_System_WinRT"', 'windows-future = "0.3.2"',
):
    assert token in recognition_deps, token
for token in (
    'Manager::RequestAsync()', 'manager.GetSessions()', 'session.SourceAppUserModelId()',
    'app_identity::STABLE_APP_ID', 'status == Status::Playing',
    'if !playing(&session).unwrap_or(false)', 'operation.Cancel()',
    'MAX_SESSIONS: u32 = 24', 'MAX_RESULTS: usize = 8',
    'TOTAL_WAIT: Duration = Duration::from_secs(8)',
    'freequency_recognition_cancelled_does_not_query_windows',
):
    assert token in recognition, token
assert recognition.index('if own_session(&source)') < recognition.index('session.TryGetMediaPropertiesAsync()')
for token in ('ActivateAudioInterfaceAsync(', 'IAudioCaptureClient', '.TryPlayAsync(', '.TrySkipNextAsync(', 'reqwest::'):
    assert token not in recognition, token
assert 'IDENTIFY_MUSIC_ID => TrayIntent::IdentifyMusic' in tray_native
assert 'MenuItem::with_id(IDENTIFY_MUSIC_ID, tr("Identify music"), true, None)' in tray_native
assert 'TrayIntent::IdentifyMusic => shell.identify_music()' in tray_lifecycle
assert 'recognition_panel::RecognitionState::open(self)' in tray_lifecycle
assert 'self.desktop.recognition.privacy_changed(self)' in tray_lifecycle
assert 'self.desktop.recognition.close(self)' in tray_lifecycle
assert 'shell.identify_music();' in nav
assert 'button.set_visible(cfg!(target_os = "windows"));' in nav
navigation_ui = ET.fromstring(read("crates/ui/resources/shell/navigation.ui"))
for ident in ('recognition_brand_button', 'recognition_rail_button'):
    button = navigation_ui.find(f".//object[@id='{ident}']")
    assert button is not None and button.get("class") == "GtkButton"
    assert button.find("property[@name='visible']").text == "false"
    assert ident in nav
assert navigation_ui.find(".//object[@id='recognition_rail_button']/property[@name='height-request']").text == "48"
for token in (
    'shell.settings.current.borrow().no_third_parties()',
    'if state.running.borrow().is_some()', 'spawn_blocking(move || {', 'identify_external_sessions(&worker_cancel)',
    'cancel.store(true, Ordering::Relaxed)', 'Arc::ptr_eq(current, &cancel)',
    'Rc::ptr_eq(&old, &current)', 'if blocked(&shell)', 'panel.clear_results()',
    'shell.search_session.set_mode(library::SearchMode::Title)',
    'shell.search_session.submit()', 'chooser.save_future(Some(&parent))',
    'if blocked(&shell) || !current || file.path().is_none()',
    'file.replace_contents_future(', 'gdk::Key::Escape',
):
    assert token in recognition_panel, token
# F3 permits exactly one event-driven one-shot for a visible successful result.
assert recognition_panel.count('timeout_add') == 1
assert 'glib::timeout_add_local_once' in recognition_panel and '.application(' not in recognition_panel
assert pt[(None, "Identify music")][1] == ["Identificar música"]
assert pt[(None, "Save discovery")][1] == ["Salvar descoberta"]
assert "run_filter desktop-integration freequency_recognition_" in read("scripts/freequency/test-release-windows.sh")
print("PASS: on-demand Windows media-session lookup, shared entry points, cancellation, privacy, metadata-only results and explicit save; Windows API and visual checks pending.")

# The expanded mark keeps its original square; the approved compact rail gets its own asset.
brand_image = next(i for i in navigation_ui.findall(".//object[@class='GtkImage']")
                   if i.find("./property[@name='icon-name']") is not None
                   and i.find("./property[@name='icon-name']").text == "local.freequency.player")
assert brand_image.find("./property[@name='pixel-size']").text == "144"
assert navigation_ui.find(".//object[@id='recognition_rail_button']//object[@class='GtkImage']/property[@name='pixel-size']").text == "44"
print("PASS: expanded logo at 144 logical px and independent compact logo at 44 logical px; visual check pending.")

# Topbar & Connectivity: the grouped and pinned presentations share the
# real controller, casting and rooms widgets, and preserve separate local audio.
topbar = read("crates/ui/src/shell/shell/topbar.rs")
topbar_ui = ET.fromstring(read("crates/ui/resources/shell/topbar.ui"))
assert topbar_ui.find(".//object[@id='connect_menu']/property[@name='tooltip-text']").text == "Connect"
for ident in ("back", "forward", "controller", "casting_host", "rooms"):
    assert len(topbar_ui.findall(f".//object[@id='{ident}']")) == 1
for token in (
    'saved.effective(self.narrow.get() || self.mini.get())',
    'self.close_connection_popups();',
    'self.controller.upcast_ref()', 'self.casting_host.upcast_ref()', 'self.rooms.upcast_ref()',
    'host.append(widget)', 'host.reorder_child_after(widget, previous_pinned)',
    'self.connect_rows[index].set_visible(!pinned)',
    'self.connect_menu.set_visible(true)',
    'self.navigation.set_visible(true)', 'self.forward.set_visible(library && !mini)',
    'controller::bind_popover(&shell, &self.controller)',
    'rooms::bind_popover(shell, &self.rooms)',
    'button.popup()', 'button.emit_clicked()',
    'icon.has_css_class("active-output")', 'self.rooms.has_css_class("accent")',
):
    assert token in topbar, token
# No new network discovery when the group itself opens.
assert 'connect_menu.set_create_popup_func' not in topbar
assert 'topbar.casting_host.append(&player_controls.output_button)' in read("crates/ui/src/shell/shell/build.rs")
assert 'present_local_output_popover(button, &app)' in read("crates/ui/src/player/bottom.rs")
assert 'Some(&shell.chrome.window)' in read("crates/ui/src/preferences/preferences/rooms.rs")
layout_settings = read("crates/rufin-core/src/settings/layout.rs")
assert 'pub struct ConnectShortcuts' in layout_settings
assert 'connect_shortcuts: ConnectShortcuts::default()' in layout_settings
assert '("layout.connect_shortcuts", "/layout/connect_shortcuts")' in settings
prefs_ui = ET.fromstring(read("crates/ui/resources/preferences/appearance.ui"))
for ident in ('pin_controller', 'pin_casting', 'pin_rooms', 'topbar_reset'):
    assert prefs_ui.find(f".//object[@id='{ident}']") is not None
prefs = read("crates/ui/src/preferences/preferences/customization.rs")
assert 'layout.connect_shortcuts = ConnectShortcuts::default()' in prefs
assert 'self.settings.current.borrow().layout.connect_shortcuts' in read("crates/ui/src/shell/shell/layout.rs")
assert 'run_filter rufin-core freequency_connect_shortcuts_' in read("scripts/freequency/test-release-windows.sh")
assert pt[(None, "Remote controller")][1] == ["Controlador remoto"]
assert pt[(None, "Shared rooms")][1] == ["Salas compartilhadas"]
assert pt[(None, "Top bar")][1] == ["Barra superior"]
print("PASS: grouped/pinned Connect controls, startup defaults, persistence mapping, mini access, separate physical audio, and PT-BR; actual nested popover/connectivity checks pending.")

# The approved sidebar-owned controls replace the duplicate topbar/playback toggles.
assert topbar_ui.find(".//object[@id='sidebar']") is None
panel_controls = read("crates/ui/src/shell/shell/panel_controls.rs")
for token in (
    "shell_edge_host.set_measure_overlay(tab, false)",
    "shell_edge_host.set_clip_overlay(tab, true)",
    "right_frame.append(right_slot)",
    "right_split.set_end_child(Some(&right_frame))",
    "set_visible(&self.left_tab, !shown)",
    "set_visible(&self.right_tab, !right_shown)",
    "shell.toggle_active_left_sidebar_size()",
    "split.set_show_sidebar(false)",
    "split.set_show_sidebar(true)",
    "shell.set_right_sidebar_visible(true)",
    "shell.set_right_sidebar_mode(RightSidebarMode::Compact)",
    "right_sidebar_fits_when_shown",
    "freequency_panel_edge_reopen_fits_without_changing_profiles",
):
    assert token in panel_controls, token
build = read("crates/ui/src/shell/shell/build.rs")
assert "panel_controls.attach_left(&sidebar_layers, &normal_nav_panel, &compact_nav_slot)" in build
assert "split_view.set_sidebar(Some(&sidebar_layers))" in build
for token in (
    "expanded.set_margin_end(super::layout::LEFT_PANE_SEPARATOR_WIDTH + super::layout::SIDEBAR_RESIZE_WIDTH)",
    "compact.set_margin_end(super::layout::LEFT_PANE_SEPARATOR_WIDTH)",
    "sidebar.add_overlay(&self.left_header)",
    "sidebar.set_measure_overlay(&self.left_header, false)",
    "sidebar.set_clip_overlay(&self.left_header, true)",
    "right_overlay.add_overlay(&right_header)",
    "right_overlay.set_measure_overlay(&right_header, false)",
    "set_edge_icon(&self.left_header, icon)",
    ".valign(gtk::Align::Fill)",
):
    assert token in panel_controls, token
assert "fn left_frame(" not in panel_controls
assert ".freequency-left-panel-header" not in css
assert ".freequency-panel-header {" not in css
assert "shell.chrome.panel_controls.bind(&shell)" in build
layout = read("crates/ui/src/shell/shell/layout.rs")
assert "self.chrome.panel_controls.sync(" in layout
bottom = read("crates/ui/src/player/bottom.rs")
library_actions = bottom.split("pub fn bottom_player_actions(", 1)[1].split("\n}", 1)[0]
assert "BottomPlayerActions::Queue" not in library_actions
assert "if seat {" in bottom and "self.apply_bottom_player_actions(BottomPlayerActions::Queue);" in bottom
assert 'fullscreen_queue_button("Queue")' in bottom
assert "queue_shell.toggle_right_panel();" not in bottom
ET.fromstring(read("resources/icons/hicolor/scalable/actions/rufin-sidebar-collapse-left-symbolic.svg"))
for key in (
    "Collapse left sidebar", "Hide left sidebar", "Show left sidebar",
    "Hide right sidebar", "Show right sidebar",
    "Make the window wider to show the right sidebar",
):
    assert pt[(None, key)][1]
assert "run_filter ui freequency_panel_edge_" in read("scripts/freequency/test-release-windows.sh")
print("PASS: integrated left sidebar control, no separate header background, continuous strips, reserved resize lanes, non-measured edge tabs, responsive reopen, separate fullscreen queue and PT-BR wiring; live GTK checks pending.")

# Album Experience, first increment: static wiring, not rendered UI/playback.
album_detail = read("crates/ui/src/library/album_detail_view.rs")
showcase = read("crates/ui/src/library/detail_showcase.rs")
disc_table = read("crates/ui/src/library/collections.rs")
album_template = ET.fromstring(read("crates/ui/resources/routes/detail_showcase.ui"))
assert album_template.find(".//object[@id='release_category']") is not None
disc_template = ET.fromstring(read("crates/ui/resources/routes/disc_header.ui"))
assert disc_template.find(".//object[@id='play_disc']") is not None
for token in (
    "ShowcaseShape::Album",
    "album_release_label",
    "freequency_album_categories",
    "freequency_album_category_respects_manual_override_and_reset",
):
    assert token in album_detail, token
for token in (
    "album.tile.connect_static_texture_state",
    "replace_band_stops(rufin_core::artwork::showcase_band(&[], 0, 0, 0))",
    "imp.actions.measure(gtk::Orientation::Vertical, text_width)",
    "freequency_album_showcase_keeps_cover_inside_band",
):
    assert token in showcase, token
for token in (
    "album_disc_selection(&rows, header.start())",
    "list.section_heading(start)?",
    "album_disc_member_range(start, list.section(start), list.n_items())?",
    "view.members()?.clone()",
    "ranges: Some(vec![range])",
    "library::QueuePlacement::Replace { anchor_index: 0 }",
    "freequency_album_disc_range_uses_only_the_current_section",
):
    assert token in disc_table, token
for key in ("Studio album", "Live album", "Other release", "Play disc"):
    assert pt[(None, key)][1], key
assert "run_filter ui freequency_album_" in read("scripts/freequency/test-release-windows.sh")
print("PASS: album-specific header and disc playback wiring, exact section range and PT-BR strings; live GTK/playback checks pending.")

# Keep the album detail action and grid in sync without rebuilding a playing queue.
showcase = read("crates/ui/src/library/detail_showcase.rs")
grid_cells = read("crates/ui/src/library/grid_cells.rs")
current_track = read("crates/ui/src/widgets/mounted_route.rs")
assert "current.belongs_to_album(uri)" in grid_cells
assert "current.belongs_to_album(&album.media_uri)" in showcase
assert "view.is_current_album(shell.current.borrow().as_ref())" in showcase
assert "shell.products.playback.play_pause();" in showcase
assert "shell.register_current_route_track_selection" in showcase
assert "freequency_album_playback_matches_paused_and_playing_tracks_independent_of_origin" in current_track
assert "freequency_album_playback_uses_context_only_when_album_metadata_is_missing" in current_track
assert album_template.find(".//object[@id='play_icon']") is not None
assert "freequency_album_playback_actions_reflect_current_and_paused_state" in showcase
assert "opening_pipe_timeout(_activate_window)" in cli_client
assert "freequency_windows_gui_mutex_activation_can_wait_for_busy_pipe" in cli_client
# Guard only the embedded preferences header; nested dialogs and other titlebars keep their behavior.
preferences = read("crates/ui/src/preferences/preferences/mod.rs")
assert "guard_embedded_preferences_header(&page_header)" in preferences
assert "gtk::PropagationPhase::Capture" in preferences
assert "widget.is::<gtk::Button>()" in preferences
assert "widget.is::<gtk::Editable>()" in preferences
print("PASS: same-commit CI gate, shared album transport state, busy-pipe retry and scoped preferences header guard; native validation pending.")

# 0.4.0 checkpoint 2: the existing feature supervisor owns the module state.
module_core = read("crates/rufin-core/src/modules.rs")
feature_supervisor = read("crates/rufin-core/src/features.rs")
module_ui = read("crates/ui/src/preferences/preferences/modules.rs")
for module, path in {
    "CoverMosaics": "source/mosaics.rs",
    "LinkedPlaylists": "playlist_files.rs",
    "WholeLibraryAnalysis": "analysis.rs",
    "PendingMetadataWrites": "source/outbox.rs",
    "AutomaticAssets": "source/download.rs",
    "DownloadRules": "downloads/mod.rs",
}.items():
    assert f"BackgroundModule::{module}" in read(f"crates/rufin-core/src/{path}")
    assert f"Self::{module}" in module_core
assert "let modules = crate::features::run(" in read("crates/rufin-core/src/app.rs")
assert "pub modules: crate::modules::ModuleManager" in read("crates/rufin-core/src/runtime/mod.rs")
assert "if full || links_changed" in feature_supervisor
assert "feature.module().settings_change_lifecycle()" in feature_supervisor
assert "self.statuses.send_if_modified" in feature_supervisor
assert "apply_pass(feature, changes, gate.as_deref()).await" in feature_supervisor
assert "apply_pass(Arc::clone(&feature), None, Some(&gate)).await" in feature_supervisor
for name in ("Initializing", "Disabled", "Waiting", "Listening"):
    assert f"ModuleState::{name}" in module_ui
assert "follow_while_mapped(" in module_ui and "manager.subscribe()" in module_ui
assert "super::modules::add_groups(shell, &page)" in read("crates/ui/src/preferences/preferences/advanced.rs")
assert "super::general::analysis_row(shell)" in module_ui
assert "super::themes::artist_motion_row(shell)" in module_ui
for flag in ("download_artwork_automatically", "download_lyrics_automatically"):
    assert f"settings.application.{flag}" in module_ui
assert "refresh_while_mapped(row" in read("crates/ui/src/preferences/preferences/storage.rs")
assert "run_filter rufin-core freequency_modules_" in test_runner
for label, translation in {
    "Modules": "Módulos",
    "Background services": "Serviços em segundo plano",
    "Monitoring": "Monitorando",
    "Waiting for dependencies": "Aguardando dependências",
}.items():
    assert pt[(None,label)][1] == [translation]
print("PASS: shared module controls, six existing service states, lifecycle filtering, serialized timed work, PT-BR and tests wired (source checks only).")

# Dependency audit and compatible build metadata, no feature or codec removal.
audit = read("scripts/freequency/audit-windows-dependencies.sh")
assert 'for package in rufin cli xtask' in audit
assert 'cargo tree --locked --target "$host"' in audit
assert '--edges normal,build' in audit
assert 'run: bash scripts/freequency/audit-windows-dependencies.sh' in workflow
assert workflow.index("Restore Rust build cache") < workflow.index("Audit resolved Windows dependencies") < workflow.index("Build unsigned installer")
assert 'export RUFIN_PACKAGE="Windows installer"' in test_runner
assert f'export RUFIN_COMMIT="${{commit}}-freequency-v{VERSION}"' in test_runner
assert 'set(RUFIN_PACKAGE "Windows installer")' in cmake
assert 'Report Rust cache selection' in workflow and 'Report Rust cache selection' in regressions
assert 'time cmake --build --preset release-package --target rufin-native-package' in read('scripts/freequency/build-windows.sh')
print("PASS: Windows dependency audit, matching build-info inputs, cache selection logs and timing hooks; no measured gain until CI.")

# Checkpoint 3: avoid idle client work and retain only bounded artwork assets.
texture = read("crates/ui/src/widgets/artwork/texture_cache.rs")
assert "animation: Option<Weak<[u8]>>" in texture
assert "animation: animation.as_ref().map(Arc::downgrade)" in texture
assert "Some(animation) => match animation.upgrade()" in texture
assert "if self.max_textures != 0 && bytes <= self.max_bytes" in texture
assert "LIVE_SWEEP_INTERVAL: usize = 128" in texture
assert "self.insertions_since_sweep >= LIVE_SWEEP_INTERVAL" in texture
assert "self.sweep_live_textures()" in texture
scrobbling_owner = read("crates/rufin-core/src/scrobbling/mod.rs")
scrobbling_retry = read("crates/rufin-core/src/scrobbling/retry.rs")
assert "pub fn status_changes(&self) -> tokio::sync::watch::Receiver<()>" in scrobbling_owner
assert "owner.scrobbler.notify_status()" in scrobbling_owner
assert "status_changes: tokio::sync::watch::Sender<()>" in scrobbling_retry
assert "self.status_changes.send_replace(())" in scrobbling_retry
assert "self.state.replace_held(held.into_iter().collect())" in scrobbling_retry
assert "state.hold((target.service.clone(), target.account_id.clone()))" in scrobbling_retry
meter_bar = read("crates/ui/src/player/bottom.rs")
shortcut = topbar.split("fn bind_connect_integrations(", 1)[1].split("/// Puts the fullscreen player", 1)[0]
assert "follow_while_mapped(" in shortcut and "owner.status_changes()" in shortcut
assert "timeout_add" not in shortcut
meter = meter_bar.split("fn connect_freequency_peak_meter(", 1)[1].split("pub(crate) fn connect_player_controls", 1)[0]
assert "peak_meter_wanted(visible, state)" in meter
assert "subscription.set_measurement(true, false)" in meter
assert "stop_inactive();" in meter and "previous.remove()" in meter
assert "meter.connect_unmap(move |_| stop())" in meter
assert "self.refresh_peak_meter()" in read("crates/ui/src/player/visualizer.rs")
assert "if was_playing != playing" in read("crates/ui/src/player/mod.rs")
assert "renderable && state == Some(TransportStatus::Playing)" in meter_bar
assert "owner.current_meter_snapshot()" in meter
for package, prefix in (("rufin-core", "freequency_scrobbling_status_"),
                        ("ui", "freequency_cache_"), ("ui", "freequency_peak_meter_")):
    assert f"run_filter {package} {prefix}" in test_runner
print("PASS: idle Last.fm status and dB meter observers, weak animation index, oversized cover guard and new regression filters; native tests pending.")

# Checkpoint 5: accept only independent stable releases; both launch gates remain closed.
updater = read("crates/windows-updater/src/candidate.rs")
handshake = read("crates/windows-updater/src/lib.rs")
core_updates = read("crates/rufin-core/src/release_update.rs")
assert 'RELEASES_REPOSITORY: &str = "Emersonx07x/FREEQUENCY"' in identity
assert 'pub fn stable_release_version(' in identity
assert 'parts.len() == 3' in identity and 'part.parse::<u64>().is_ok()' in identity
assert 'pub fn stable_release_tag_url(' in identity
assert 'FREEQUENCY_NATIVE_UPDATES_ENABLED: bool = false' in updater
assert updater.count('if !FREEQUENCY_NATIVE_UPDATES_ENABLED') == 3
assert 'FREEQUENCY_UPDATES_ENABLED: bool = false' in core_updates
assert 'OsStr::new("FREEQUENCY.exe")' in updater
assert 'regular_owned_file(executable)' in updater
assert 'release.tag_name != format!("v{version}")' in updater
assert '|| release.draft' in updater and '|| release.prerelease' in updater
assert 'matches.next().is_some() || asset.browser_download_url != expected_url' in updater
assert 'https://github.com/{RELEASES_REPOSITORY}/releases/download/v{version}/{expected_name}' in updater
assert 'and_then(parse_sha256)' in updater
assert '.https_only(true)' in updater
assert '.create_new(true)' in updater
assert 'verify_cached_installer(&update.installer, &update.installer_digest)' in updater
assert '.and_then(|()| launch_installer(&update.installer, relaunch, &result))' in updater
assert 'cache.notes.retain(' in core_updates
assert 'app_identity::stable_release_tag_url(version)?' in core_updates
assert 'release.get("draft").and_then(serde_json::Value::as_bool) == Some(false)' in core_updates
assert 'release.get("prerelease").and_then(serde_json::Value::as_bool) == Some(false)' in core_updates
assert 'pub fn wait_for_updated_restart()' in handshake
for package, prefix in (
    ("windows-updater", "freequency_update_release_"),
    ("windows-updater", "freequency_update_cache_"),
    ("windows-updater", "installed_layout_requires_the_canonical_root_and_uninstaller"),
    ("rufin-core", "freequency_release_history_"),
):
    assert f"run_filter {package} {prefix}" in test_runner
print("PASS: independent stable origin, exact installer, digest recheck, closed core/native gates and regression filters (source checks only).")

# Checkpoint 6: export work belongs to an explicitly enabled, configured session.
presence = read("crates/rufin-core/src/presence/mod.rs")
export = read("crates/rufin-core/src/presence/files.rs")
export_follow = presence.split("fn follow_files(", 1)[1].split("fn follow_discord(", 1)[0]
assert "stored.ui.now_playing_files.active()" in export_follow
assert "drop(running.take())" in export_follow
assert "if let Some(config) = desired" in export_follow
assert export_follow.index("if let Some(config) = desired") < export_follow.index("RunningFiles::start(")
assert "let mut updates = playback.updates.subscribe()" in export_follow.split("impl RunningFiles", 1)[1]
assert "self.writer.revoke();" in export_follow and "self.observer.abort();" in export_follow
assert "self.enabled && !self.folder.trim().is_empty()" in export
assert "self.session.revoke()" in export and "self.worker.abort()" in export
assert "lookup.abort()" in export and "self.session.next_cover()" in export
assert "cover_generation: Some(generation)" in export
assert "let guard = Arc::clone(writes).lock_owned().await" in export
assert "let _guard = guard" in export
assert export.count("if !session.accepts(job.cover_generation)") == 2
assert "if !settings.active() || !self.session.accepts(None)" in export
assert "super::integrations::bind_discord_presence_switch(shell, &discord)" in module_ui
assert "super::now_playing_files::bind_export_switch(shell, &export)" in module_ui
assert "bind_discord_presence_switch(shell, &presence_row)" in read("crates/ui/src/preferences/preferences/integrations.rs")
assert "bind_export_switch(shell, &now_playing_files_row)" in read("crates/ui/src/preferences/preferences/now_playing_files.rs")
assert "run_filter rufin-core freequency_export_" in test_runner
print("PASS: demand-driven OBS export, revocable sessions, serialized writes, stale-cover checks and shared module controls; native tests pending.")

# Checkpoint 7: no candidate dependencies or idle scheduling in the default build.
import tomllib
updater_manifest = tomllib.loads(read("crates/windows-updater/Cargo.toml"))
core_manifest = tomllib.loads(read("crates/rufin-core/Cargo.toml"))
app_manifest = tomllib.loads(read("crates/rufin/Cargo.toml"))
candidate_feature = "windows-update-candidate"
assert updater_manifest["features"]["default"] == []
for dep, spec in updater_manifest["dependencies"].items():
    assert spec["optional"] and f"dep:{dep}" in updater_manifest["features"][candidate_feature]
for dep, spec in updater_manifest["target"]['cfg(target_os = "windows")']["dependencies"].items():
    assert spec["optional"] and f"dep:{dep}" in updater_manifest["features"][candidate_feature]
assert '#[cfg(feature = "windows-update-candidate")]\nmod candidate;' in handshake
assert 'use std::' in handshake and 'use reqwest' not in handshake
assert "pub fn wait_for_updated_restart()" in handshake
assert "windows_updater::wait_for_updated_restart()" in read("crates/rufin/src/main.rs")
assert core_manifest["target"]['cfg(target_os = "windows")']["dependencies"]["windows-updater"]["optional"]
assert "dep:windows-updater" in core_manifest["features"][candidate_feature]
assert "windows-updater/windows-update-candidate" in core_manifest["features"][candidate_feature]
assert "rufin-core/windows-update-candidate" in app_manifest["features"][candidate_feature]
assert 'all(target_os = "windows", feature = "windows-update-candidate")' in read("crates/rufin-core/src/release_update/install.rs")
periodic = core_updates.split("pub fn check_periodically(", 1)[1].split("pub async fn check_now", 1)[0]
assert periodic.index("if !FREEQUENCY_UPDATES_ENABLED") < periodic.index("self.scheduler.add(")
assert "return Arc::new(PeriodicReleaseChecks { running: None });" in periodic
assert 'features=(--no-default-features --features windows-update-candidate)' in test_runner
assert "run_filter windows-updater relaunch_protocol_accepts_only_owned_status_messages lib-default" in test_runner
assert 'features=(--no-default-features)' in test_runner
assert "Unexpected candidate tests in the default handshake build." in test_runner
assert "relaunch_protocol_accepts_only_owned_status_messages" in handshake
assert "run_filter rufin-core freequency_update_backend_" in test_runner
assert "run_filter rufin-core freequency_release_scheduler_" in test_runner
assert '--package rufin --features windows-update-candidate --edges normal,build' in audit
assert '--package windows-updater --no-default-features --edges normal,build' in audit
assert 'default_updater' in audit and 'candidate_updater' in audit
restore = workflow.split("restore-keys: |", 1)[1].split("- name:", 1)[0].strip().splitlines()
assert restore[0].strip().endswith("${{ github.run_id }}-${{ github.run_attempt }}-regressions")
print("PASS: optional candidate backend, dependency-free legacy handshake path, inactive blocked scheduler and same-run regression cache preference; resolved Cargo graph and native tests pending.")

# The refined paint stays on the enabled, non-live desktop seek scale only.
rail = css.split("/* Playback Bar 2.0:", 1)[1].split(".app-content-stack {", 1)[0]
scope = ".freequency-floating-player.freequency-progress-refined scale.player-progress:not(.player-live):not(:disabled)"
for selector in re.findall(r"([^{}]+)\{[^{}]*\}", rail.split("*/", 1)[1]):
    assert all(part.strip().startswith(scope) for part in selector.split(","))
assert "background-size: 100% 4px;" in rail
assert "background-size: 100% 6px;" in rail
assert "opacity: 1;" in rail and ":focus-visible slider" in rail
assert "var(--accent-color)" in rail and "var(--window-fg-color)" in rail
assert not re.search(r"\b(?:min-width|min-height|margin|padding|transition)\s*:", rail)
bottom = read("crates/ui/src/player/bottom.rs")
style_gate = bottom.split("pub(super) fn sync_refined_progress_style", 1)[1].split("/// Arranges", 1)[0]
assert 'has_css_class("freequency-floating-player")' in style_gate
assert "!adw::StyleManager::default().is_high_contrast()" in style_gate
assert 'package == "Windows installer"' in style_gate
assert "self.sync_refined_progress_style();" in bottom
assert "shell.sync_refined_progress_style();" in read("crates/ui/src/player/fullscreen.rs")
assert (ROOT / "freequency/design/playback-bar-2.0-recolhida-expandida-referencia.png").is_file()
print("PASS: 0.6.0 refined adaptive seek rail scoped to the desktop Windows installer; stable scale geometry and high-contrast fallback. Native rendering pending.")

# Desktop dock geometry uses the current central pane interval, while
# fullscreen/mini and other packages retain the whole window.
dock = bottom.split("pub fn apply_bottom_player_layout", 1)[1].split("fn controls_extras", 1)[0]
assert "FREEQUENCY_DOCK_MAX_WIDTH: i32 = 1200" in bottom
assert "FREEQUENCY_DOCK_HEIGHT: i32 = 120" in bottom
assert "let dock = floating && installer;" in dock
assert 'package == "Windows installer"' in dock
assert "freequency_centered_dock_geometry(available_width, base_margin, compact_panels)" in dock
assert "let overlay = adaptive && dock;" in dock
assert "player.root.set_margin_start(if overlay { start + left_margin } else { 0 });" in dock
assert "player.root.set_margin_end(if overlay { end + right_margin } else { 0 });" in dock
assert "player.edge.set_margin_start(if overlay { 0 } else { start + left_margin });" in dock
assert "player.edge.set_margin_end(if overlay { 0 } else { end + right_margin });" in dock
assert "shell.sync_library_dock_layer(overlay);" in dock
dock_shell = read("crates/ui/src/shell/shell/layout.rs").split("pub(crate) fn sync_library_dock_layer", 1)[1].split("/// Narrow windows", 1)[0]
assert "layer.add_overlay(root);" in dock_shell and "layer.set_measure_overlay(root, false);" in dock_shell
assert "self.chrome.app_root.remove(root);" in dock_shell and "self.chrome.app_root.append(root);" in dock_shell
assert "layer.remove_overlay(root);" in dock_shell and "root.height().max(0) + 8" in dock_shell
dock_build = read("crates/ui/src/shell/shell/build.rs")
assert "library_dock_layer.set_child(Some(&app_root));" in dock_build
assert "app_root_overlay.set_child(Some(&library_dock_layer));" in dock_build
assert "shell.update_library_dock_clearance();" in dock_build
route_layout = read("crates/ui/src/library/route_layout.rs")
assert "boundary.tail.set_height_request(clearance);" in route_layout
assert "boundary.tail.set_visible(clearance > 0);" in route_layout
assert "original.max(viewport)" in route_layout
assert "gtk::glib::idle_add_local_once" in route_layout
assert "fn freequency_dock_route_tail_preserves_the_full_viewport_and_restores_height()" in route_layout
assert "surface.set_dock_clearance(self.route_viewport.dock_clearance.get());" in read("crates/ui/src/shell/shell/route.rs")
print("PASS: library floating dock overlay topology, dynamic scroll tail and reserved legacy row. Native scrolling and hit testing pending.")
assert dock.index("player.dock_width.set(width);") < dock.index("self.sync_bottom_player_rating();")
assert "bottom_player_side_width(controls.dock_width.get()) >= 330" in bottom
assert "bottom_player_side_width(player.dock_width.get()) - bottom_player_action_min_width(actions)" in bottom
assert "self.place_bottom_player_progress(compact, dock);" in dock
assert "player.progress_stack.set_hexpand(dock || !desktop);" in dock
assert "let progress_width = if desktop && !dock" in dock
hosts = bottom.split("fn place_bottom_player_progress(", 1)[1].split("fn show_bottom_player_seekbar", 1)[0]
assert "if player.progress_row.parent().as_ref() == Some(host)" in hosts
assert "player.dock_core.append(&player.progress_row)" in hosts
assert "player.edge.add_overlay(&player.progress_row)" in hosts
assert "player.transport.append(&player.progress_row)" in hosts
assert "player.edge.remove_overlay(&player.progress_row)" in hosts
bottom_ui = ET.fromstring(read("crates/ui/resources/player/bottom.ui"))
assert bottom_ui.find("./object[@id='root']/property[@name='orientation']").text == "horizontal"
assert len(bottom_ui.findall(".//object[@id='progress_row']")) == 1
assert len(bottom_ui.findall(".//object[@id='progress']")) == 1
assert "controls_row.append(&left_slot);" in bottom
assert "controls_row.append(&transport_slot);" in bottom
assert "controls_row.append(&right_slot);" in bottom
assert "dock_core.append(&controls_row);" in bottom and "root.append(&dock_core);" in bottom
assert ".freequency-desktop-dock > .freequency-dock-core > .player-progress-row {" in css
assert "run_filter ui freequency_dock_" in test_runner
assert "fn freequency_dock_centers_without_breaking_the_desktop_width_budget()" in bottom
assert "fn freequency_dock_special_layouts_keep_zero_margin()" in bottom
print("PASS: centered desktop dock, independent single seek row, real dock width for timer/format, legacy hosts and dedicated regression filter. Native GTK layout pending.")

# Expansion respects the core width and reuses the existing audio state.
assert "FREEQUENCY_DOCK_MONITOR_WIDTH: i32 = 240" in bottom
assert "FREEQUENCY_DOCK_EQ_WIDTH: i32 = FREEQUENCY_DOCK_MONITOR_WIDTH" in bottom
assert "let (left_margin, right_margin, width) = if dock {" in dock
assert "requested, remembered" in dock
assert "player.dock_visible.set(panels);" in dock
assert dock.index("if panels.equalizer && player.dock_eq_refresh.borrow().is_none()") < dock.index("super::quick_equalizer::dock_editor(")
assert "dock_monitor.set_hexpand(false);" in bottom and "dock_equalizer.set_hexpand(false);" in bottom
assert "root.append(&dock_monitor);" in bottom and "root.append(&dock_equalizer);" in bottom
# The monitor heading must not shadow the track label returned to playback code.
bottom_builder = bottom.split("pub fn build_bottom_player(", 1)[1].split("fn build_now_playing_controls(", 1)[0]
assert bottom_builder.count("title: track_title,") == 2
assert 'let monitor_title = gtk::Label::new(Some("dB"));' in bottom_builder
assert "header.append(&monitor_title);" in bottom_builder
assert "set_active(&player.dock_monitor_button, panels.monitor);" in dock
assert "set_active(&player.dock_eq_button, panels.equalizer);" in dock
assert "let (requested, remembered) = DockPanels::from_memory(memory);" in dock
assert "fn freequency_dock_panels_preserve_center_and_core_budget()" in bottom
assert meter.count("let meter = gtk::Box::new(") == 1
assert meter.count("timeout_add_local(Duration::from_millis(150)") == 1
assert "controls.dock_monitor_body.append(&meter);" in meter
assert "meter.set_visible(expanded || inline);" in meter
assert "meter.set_visible(false);" in meter
assert "if inline { 36 } else { 0 }" in meter
assert "if let Some(sync) = player.dock_meter_sync.borrow().as_ref()" in dock
assert "QuickEditor::build(shell, expand, None, &more, Some(&more))" in eq
assert "gear.set_create_popup_func(" in eq
assert "let compact = scroller.is_none();" in eq
assert "scale.set_size_request(-1, if compact { 48 } else { 105 });" in eq
assert "editor.suspend();" in eq and "super::widget_can_render(&root)" in eq
suspend = eq.split("fn suspend(&self)", 1)[1].split("fn subscribe", 1)[0]
assert "self.commit_pending();" in suspend and "listener.abort();" in suspend
assert "self.refresh_dock_equalizer();" in read("crates/ui/src/player/visualizer.rs")
assert "self.status.set_visible(true);" in eq
assert "EqEdit::Layout" not in eq
assert "let (compact_panels, expanded) = freequency_dock_presentations(" in dock
assert "requested.without(compact).union(requested.intersection(remembered_expanded))" in bottom
assert "header.append(&dock_monitor_expand);" in bottom_builder
assert bottom_builder.index("header.append(&dock_monitor_expand);") < bottom_builder.index("header.append(&monitor_title);")
assert "header.append(&close);" in eq
assert "player.toggle_dock_expansion(equalizer);" in bottom
assert "fn freequency_dock_instrument_modes_are_independent_and_remembered()" in bottom
instrument = bottom.split("fn sync_dock_instrument(", 1)[1].split("/// The controls layout", 1)[0]
for hook in ("slot.remove_overlay(host);", "popover.set_child(Some(float_host));",
             "popover.set_child(None::<&gtk::Widget>);", "slot.add_overlay(host);",
             ".autohide(false)", "slot.set_visible(compact);", "popup.take()"):
    assert hook in instrument, hook
assert "self.update_dock_mode(equalizer, DockInstrumentMode::toggled_expansion);" in bottom
assert "self.fader_row.set_visible(classic);" in eq
assert "preset_row.set_visible(!compact);" in eq and "root.append(&host);" in eq
assert "self.control_feedback.set_dock_clearance(clearance);" in read("crates/ui/src/shell/shell/layout.rs")
assert "overlay.height() - self.bottom.get()" in read("crates/ui/src/widgets/feedback.rs")
assert "fn fit_dock_popovers" in bottom
assert 'popover.has_css_class("freequency-dock-dialog-suspended")' in instrument
assert 'popover.add_css_class("freequency-dock-dialog-suspended")' in read("crates/ui/src/widgets/popup.rs")
for msg in ("Audio monitoring", "Show/hide audio monitoring", "Show/hide equalizer",
            "Expand audio monitoring", "Return audio monitoring to compact mode",
            "Expand equalizer", "Return equalizer to compact mode"):
    assert pt[(None, msg)][1] and all(pt[(None, msg)][1])
print("PASS: independent bounded dock panels, one real peak meter, lazy shared EQ editing logic, mapped/renderable subscription lifecycle and PT-BR labels. Native interaction pending.")

# One real spectrum stream, rendered as an inexpensive additional desktop surface.
viz = read("crates/ui/src/player/visualizer.rs")
assert "pub dock_area: Visualizer" in viz
assert "dock_area.imp().dock_strip.set(true);" in viz
assert "dock_area.set_height_request(12);" in viz
assert "dock_area.set_can_target(false);" in viz
assert "dock_area.set_accessible_role(gtk::AccessibleRole::Presentation);" in viz
assert "surface.append(dock_spectrum);" in bottom and "surface.append(&layers);" in bottom
assert "build_bottom_player(&visualizer.bar_area, &visualizer.dock_area)" in read("crates/ui/src/shell/shell/build.rs")
assert "self.sync_dock_spectrum_visibility();" in dock
assert "decorative_motion_reduced()" in viz.split("fn sync_dock_spectrum_visibility", 1)[1].split("pub fn sync_visualizer_state", 1)[0]
assert "is_high_contrast()" in viz.split("fn sync_dock_spectrum_visibility", 1)[1].split("pub fn sync_visualizer_state", 1)[0]
assert "fullscreen_visible || sidebar_visible || dock_visible" in viz
assert viz.count("observe_visualizer()") == 1
assert viz.count("host.add_tick_callback(") == 1
assert "visualizer_fps(preferences.visualizer.fps_limit)" in viz
assert "(changed || stale) && super::widget_can_render(&dock_area)" in viz
assert "self.views.visualizer.dock_area.queue_draw();" in viz
assert "visualizer_bar_levels(levels, columns, false)" in viz
assert ".clamp(1, 160)" in viz
assert "fn freequency_dock_spectrum_bounds_nodes_and_handles_silence()" in viz
print("PASS: thin real spectrum across the desktop dock, bounded drawing, shared observer/clock, inactive lifecycle, reduced-motion and high-contrast fallback. Native rendering and performance pending.")

# The existing time preview gets a synchronized line, never a second seek path.
scale = read("crates/ui/src/widgets/scale.rs")
lyrics_state = read("crates/ui/src/player/lyrics/state.rs")
hover = bottom.split("fn connect_seek_hover(", 1)[1].split("pub fn build_player_action_controls(", 1)[0]
assert "install_pointer_value_bubble_at(" in hover
assert "scale_value_at(&scale" in hover and "waveform_fraction_for_x(" in hover
assert "player.visible_lyrics()" in hover and "player.lyrics_position_millis(millis)" in hover
assert 'has_css_class("freequency-desktop-dock")' in hover
assert "!controls.live_stream.get()" in hover and "!frame.is_visible()" in hover
assert "sung_lyrics_line_index(lines, position)" in bottom
assert "dock_seek_preview_anchor(x," in hover
assert not re.search(r"\b(?:load|search|seek_seconds|preview_player_seek|timeout_add_local)\s*\(", hover)
assert "lyric.set_text(line);" in hover and "set_markup" not in hover
assert "connect_unmap" in hover and "dismiss_seek_hover()" in hover
assert "if track_changed || player.transport.current.is_none() || !player.transport.can_seek" in bottom
assert "self.dismiss_seek_hover();" in lyrics_state
assert "anchor_x.round() as i32" in scale
assert "value_at(widget, x, y).map(|(value, track_center_y)| (value, track_center_y, x))" in scale
assert "fn freequency_dock_seek_lyrics_respect_timing_and_blank_gaps()" in bottom
assert "fn freequency_dock_seek_preview_anchor_is_bounded()" in bottom
lyric_label = bottom_ui.find(".//object[@id='seek_preview_lyrics']")
assert lyric_label is not None
assert lyric_label.find("./property[@name='visible']").text == "false"
assert lyric_label.find("./property[@name='lines']").text == "2"
assert lyric_label.find("./property[@name='ellipsize']").text == "end"
assert len(bottom_ui.findall(".//object[@id='seek_preview']")) == 1
print("PASS: one time/lyric hover bubble, current-media timing and offset, bounded anchor, no hover lookup/seek/timer, dismissal on discontinuities and preserved video fallback. Native GTK interaction pending.")

# Local bilingual reading: explicit language companion and no automatic overwrite.
lyrics_code = read("crates/lyrics/src/lyrics.rs")
lyrics_core = read("crates/rufin-core/src/lyrics/mod.rs")
source_code = read("crates/sources/src/source.rs")
local_translation = lyrics_code.split("pub fn local_file_lyrics_with_translation(", 1)[1].split("pub fn lyrics_from_edited_text", 1)[0]
assert "local_file_lyrics(input, embedded)?" in local_translation
assert "local_translation_candidates(input, &language)" in local_translation
assert 'format!("{base}.translation.{language}.{extension}")' in local_translation
assert "read_text_file_bounded(path, LOCAL_LYRICS_MAX_BYTES)" in local_translation
assert "read_dir" not in local_translation
assert "(!input.cue_track)" in local_translation
assert "language.and_then(local_translation_language)" in local_translation
translation_document = lyrics_code.split("pub fn local_translation_document(", 1)[1].split("pub fn local_file_lyrics_with_translation(", 1)[0]
assert "translation.role = LyricsRole::Translation" in translation_document
assert "line.start_millis.is_none()" in translation_document
assert "count == original_lines.clone().count()" in translation_document
assert "translated.start_millis = source.start_millis" in translation_document
assert "translated.end_millis = source.end_millis" in translation_document
assert "local_file_lyrics_with_translation(&input, translation_language.as_deref()" in source_code
assert "request.plan.translations().wanted().then(|| request.plan.preferred_translation_language())" in lyrics_core
protected = lyrics_core.split("fn protected_local_lyrics", 1)[1].split("fn prefer_fallback", 1)[0]
assert "bundle.origin == LyricsOrigin::Local" in protected
assert "bundle.has_preferred_translation(&selection)" in protected
assert "combined.documents_mut().push(translation.clone());" in protected
assert "let mut combined = local.clone();" in protected
resolve = lyrics_core.split("async fn resolve_candidate(", 1)[1].split("async fn cache_and_accept", 1)[0]
merge = resolve.split("if let Some(local) = protected_local_lyrics", 1)[1].split("if document.is_instrumental()", 1)[0]
assert "self.accept_bundle(request.id, Arc::new(combined), true, false)" in merge
assert "cache_and_accept" not in merge and "queue_lyrics_write" not in merge
cached = lyrics_core.split("async fn resolve_cached_candidate(", 1)[1].split("async fn resolve_source_candidate(", 1)[0]
assert "protected_local_lyrics(fallback.document.as_ref()" in cached
assert "self.resolve_candidate(request, fallback, document).await" in cached
assert "run_filter lyrics freequency_local_lyrics_" in test_runner
assert "run_filter rufin-core freequency_local_lyrics_" in test_runner
for name in ("translation_inherits_only_matching_plain_lines", "named_translation_preserves_original_and_cue_isolation"):
    assert "fn freequency_local_lyrics_" + name in lyrics_code
for name in ("preferred_translation_wins_even_in_karaoke", "missing_translation_is_supplemented_without_replacing_original"):
    assert "fn freequency_local_lyrics_" + name in lyrics_core
print("PASS: local bilingual document reading, bounded explicit sidecars, independent timing, local-first even in karaoke, cache/provider supplementation without rewriting original. Rust/native tests pending.")

# The versioned local pair is a loss-checked, bounded TTML profile and a separate file.
paired = read("crates/lyrics/src/local_bilingual.rs")
native_metadata = read("crates/sources/src/source/metadata.rs")
assert 'const PROFILE_NS: &str = "urn:freequency:lyrics:1"' in paired
assert "LOCAL_BILINGUAL_MAX_BYTES: usize = 2 * 1024 * 1024" in paired
assert 'input.audio_path.with_extension("freequency.ttml")' in paired
assert "valid_documents(documents)" in paired
assert "line.cue_lines.is_empty()" in paired and "document.agents.is_empty()" in paired
assert "round_trip.documents() == documents" in paired
assert 'write_lines(&mut output, "fq:line", &translation.lines)' in paired
assert 'write_lines(&mut output, "p", &documents[0].lines)' in paired
assert "attributes_allowed" in paired and "container_content" in paired
assert 'root.attribute((PROFILE_NS, "version")) != Some("1")' in paired
local_reader = lyrics_code.split("pub fn local_file_lyrics(", 1)[1].split("pub fn local_translation_language", 1)[0]
assert local_reader.index("parse_local_bilingual_ttml") < local_reader.index("local_sidecar_candidates(input)")
assert "if crate::local_bilingual::is_bilingual_profile(content)" in lyrics_code
assert "pub async fn bilingual_sidecar_snapshot(" in native_metadata
assert "pub async fn save_bilingual_sidecar(" in native_metadata
writer = native_metadata.split("fn write_bilingual_sidecar_native(", 1)[1].split("#[cfg(test)]", 1)[0]
assert writer.count("read_bilingual_sidecar_native(audio)?.as_deref() != expected") == 2
assert "tempfile::Builder::new()" in writer and "temp.as_file().sync_all()" in writer
assert "tags::replace(&mut replacement, &path)" in writer
assert "temp.persist_noclobber(&path)" in writer
assert "tags::sync_parent(parent)" in writer
reader = native_metadata.split("fn read_bilingual_sidecar_native(", 1)[1].split("fn write_bilingual_sidecar_native", 1)[0]
assert "std::fs::symlink_metadata" in reader and "!metadata.file_type().is_file()" in reader
assert "LOCAL_BILINGUAL_MAX_BYTES as u64 + 1" in reader
assert "parse_local_bilingual_ttml" in reader
assert "if read_bilingual_sidecar_native(&audio)?.is_some()" in native_metadata
assert "let [document] = bundle.documents() else" in read("crates/rufin-core/src/metadata/lyrics.rs")
assert "run_filter sources freequency_local_lyrics_" in test_runner
for name in ("bilingual_ttml_round_trips_independent_times_and_text", "bilingual_profile_refuses_loss_and_invalid_versions", "bilingual_sidecar_wins_only_when_valid"):
    assert "fn freequency_local_lyrics_" + name in paired
assert "fn freequency_local_lyrics_bilingual_sidecar_write_is_conflict_checked_and_leaves_audio_untouched" in native_metadata
print("PASS: versioned loss-checked bilingual TTML, independent timestamps, valid-pair priority, bounded/conflict-checked atomic sidecar writes and mono downgrade prevention. Native tests and editor/tag integration pending.")

# Desktop bilingual editing is independent, local-first, and loss checked at save.
editor_lyrics = read("crates/rufin-core/src/metadata/lyrics.rs")
desktop_lyrics = read("crates/ui/src/editors/metadata/lyrics.rs")
assert "pub async fn bilingual_lyrics_settings" in editor_lyrics
assert "pub fn set_bilingual_lyrics" in editor_lyrics
assert "bilingual_editor_documents" in native_metadata
assert "file.take(limit as u64 + 1)" in editor_lyrics
assert "resolve_original_lyrics" in desktop_lyrics
assert 'tabs.add_titled(&original_page, Some("original")' in desktop_lyrics
assert 'tabs.add_titled(&translation_page, Some("translation")' in desktop_lyrics
assert "set_bilingual_lyrics(original, translation," in desktop_lyrics
assert "if can_search && !local" in desktop_lyrics
assert "pane.embed.set_sensitive(!paired || can_embed_pair)" in desktop_lyrics
assert "draft.bundle(&edit.text)?" in editor_lyrics
assert "files.save_bilingual_sidecar(&bundle, draft.expected.clone())" in editor_lyrics
assert "owner.lyrics_edited" in editor_lyrics
assert "validate_bilingual()?" in read("crates/rufin-core/src/metadata/batch.rs")
assert "validate_bilingual()?" in read("crates/rufin-core/src/metadata/editor.rs")
assert "run_filter rufin-core freequency_local_lyrics_" in test_runner
assert "run_filter rufin-core freequency_local_lyrics_editor_" not in test_runner
assert "freequency_local_lyrics_editor_preserves_independent_documents" in editor_lyrics
assert "freequency_local_lyrics_editor_refuses_blank_invalid_and_lossy_drafts" in editor_lyrics
print("PASS: independent desktop lyric fields and bounded import, local-first loading, original-only online selection, staged bilingual validation and sidecar publication. Rust/GTK tests pending.")

# FLAC/MP3 private field, surgical metadata-copy writer, and safe UI integration.
embedded = read("crates/sources/src/file/metadata/bilingual.rs")
assert 'const KEY: &str = "FREEQUENCY_BILINGUAL_LYRICS"' in embedded
assert 'FileType::Flac => flac_header' in embedded and 'FileType::Mpeg => mp3_header' in embedded
assert "frame[8] != 0 || frame[9] != 0" in embedded
assert "magic[5] != 0" in embedded
assert "if seen_comment" in embedded and "snapshot.is_some()" in embedded
assert "if before.as_deref() != expected" in embedded
assert "io::copy(&mut original, temp.as_file_mut())" in embedded
assert "super::replace(&mut replacement, path)" in embedded
assert "snapshot(temp.path())?.as_deref() != Some(text)" in embedded
assert "super::read_embedded_lyrics(temp.path())?" in embedded
assert "parsed != expected_bundle" in embedded
assert "TagUpdate::BilingualLyrics" in read("crates/sources/src/file/metadata.rs")
assert "bilingual_raw_values(&after) != Some(&before)" in read("crates/sources/src/file/metadata.rs")
assert "if replaces_lyrics && bilingual_raw_values(&file).is_some()" in read("crates/sources/src/file/metadata.rs")
assert "pub async fn save_bilingual_embedded(" in native_metadata
assert "prepared.commit(&|| self.source" in native_metadata
assert "check_bilingual_embedded_native(&audio)" in native_metadata
assert "files.save_bilingual_embedded(" in editor_lyrics
assert "embedded_snapshot.flatten()" in editor_lyrics
assert "can_embed_pair && pane.mode() == LyricsStorage::Embedded" in desktop_lyrics
assert "sidecar.or(embedded)" in local_reader
for suffix in ("flac_preserves_audio_picture_and_other_tags", "mp3_preserves_audio_picture_and_other_tags",
               "id3v24_exact_pair_and_duplicate_conflict", "reserved_invalid_comment_is_not_overwritten"):
    assert "fn freequency_local_lyrics_embedded_" + suffix in embedded
assert "fn freequency_local_lyrics_embedded_pair_precedes_mono_sidecar_but_not_reserved_pair" in paired
print("PASS: dedicated FLAC/MP3 bilingual tag, bounded surgical working-copy write, legacy protection, exact collision checks, paired precedence, and eligible desktop embed selection. Rust/native tests pending.")

# Pre-build hardening: manual lyric edits invalidate pending async results and initial
# field state is read-only; language alone never stages an original-only rewrite.
manual_lyrics = desktop_lyrics.split("for field in [&editor.lyrics.editor, &editor.lyrics.translation]", 1)[1].split("for (button, translated)", 1)[0]
assert "editor.lyrics.cancel()" in manual_lyrics
assert "if has_pair || !buffer_text(&editor.lyrics.translation).trim().is_empty()" in manual_lyrics
assert "editor.set_editable(false)" in desktop_lyrics and "translation.set_editable(false)" in desktop_lyrics
assert "self.artist.set_sensitive(false)" in desktop_lyrics and "self.title.set_sensitive(false)" in desktop_lyrics
assert "std::fs::symlink_metadata(&path)" in editor_lyrics
assert "metadata.len() > limit as u64" in editor_lyrics
assert "validate_bilingual_storage(draft)?" in editor_lyrics
assert test_runner.count("run_filter rufin-core freequency_local_lyrics_\n") == 1
print("PASS: final editor loading/manual-input guards, bounded regular-file import, loss-check preflight and deduplicated regression selector. Native tests pending.")

metadata_ui = read("crates/ui/src/editors/metadata.rs")
assert "if self.settings.borrow().is_none() {" in desktop_lyrics
assert "editor.lyrics.active.set(false)" in desktop_lyrics
assert "self.model.replace(model);\n        self.lyrics.reset();" in metadata_ui
assert metadata_ui.count("lyrics::activate(&editor)") >= 2
print("PASS: lyrics editor retry after cancelled save and reset before rebind refresh. Native interaction pending.")


# Music Experience checkpoint 1: shared grid, existing density and hover preferences.
assert 'self.surface.remove_css_class("display-no-hover")' in grid_cells
assert 'self.surface.add_css_class("display-no-hover")' in grid_cells
assert "gridview.album-grid.display-no-hover > child:hover:not(:selected)" in css
assert "gridview.album-grid > child:selected:not(.collection-grid-empty)" in css
assert "freequency_library_grid_respects_all_existing_density_preferences" in grid_cells
assert "run_filter ui freequency_library_grid_" in test_runner
assert "run_filter ui collection_grid_columns_follow_the_shared_card_width_band" in test_runner
assert "\n  push:" not in regressions
print("PASS: adaptive collection grid tint, existing hover preference, preserved focus and density regression coverage (source checks only).")

# Music Experience checkpoint 2: reuse attached fields, scope grouped hover to real cards.
field_update = grid_cells.split("pub fn replace_fields(", 1)[1].split("fn take_grid_field", 1)[0]
assert "let mut previous = self.fields.take()" in field_update
assert "take_grid_field(&mut previous, field" in field_update
assert "self.card.remove(&removed.widget)" in field_update
assert "self.card.reorder_child_after(&field.widget, Some(&after))" in field_update
assert "set_text_placeholder" in field_update
assert "freequency_library_grid_reorders_retained_fields_without_recreating_them" in grid_cells
artist_grid = read("crates/ui/src/library/artist_releases.rs")
assert 'widget.add_css_class("artist-grid-card")' in artist_grid
assert 'slot.widget.add_css_class("row-pending")' in artist_grid
assert 'slot.widget.remove_css_class("row-pending")' in artist_grid
assert ".album-grid:not(.display-no-hover) .artist-grid-card:hover:not(.row-pending):not(:disabled)" in css
print("PASS: keyed field reuse, pending-field placeholder path, grouped artist hover and existing regression gate (source checks only).")


# Scorpion Compact 2.0 — dedicated full-color art, existing action and real state.
import struct
rail = navigation_ui.find(".//object[@id='recognition_rail_button']")
assert rail.find("property[@name='width-request']").text == "48"
assert rail.find(".//object[@class='GtkImage']/property[@name='icon-name']").text == "freequency-compact-scorpion"
dot = rail.find(".//object[@id='recognition_rail_indicator']")
assert dot.find("property[@name='visible']").text == "false"
assert dot.find("property[@name='can-target']").text == "false"
for size in (64, 512):
    image = (ROOT / f"resources/icons/hicolor/{size}x{size}/apps/freequency-compact-scorpion.png").read_bytes()
    assert image[:8] == b"\x89PNG\r\n\x1a\n"
    width, height, depth, color_type = struct.unpack(">IIBB", image[16:26])
    assert (width, height, depth, color_type) == (size, size, 8, 6)
assert "pub(super) const COMPACT_RAIL_WIDTH: i32 = 72;" in read("crates/ui/src/shell/shell/layout.rs")
assert "recognition_rail_indicator: gtk::Box" in nav
assert "recognition_rail_indicator: gtk::Box" in read("crates/ui/src/shell/shell/build.rs")
assert "recognition_rail_indicator.set_visible(active)" in nav
assert 'rail.add_css_class("scorpion-neon")' in nav and 'rail.remove_css_class("scorpion-neon")' in nav
assert "settings.appearance.freequency_neon" in nav
assert "shell.settings.refresh_while_mapped(rail" in nav
assert recognition_panel.count("shell.set_recognition_indicator(true)") == 1
assert recognition_panel.count("shell.set_recognition_indicator(false)") == 3
assert recognition_panel.index("*state.running.borrow_mut() = Some(Arc::clone(&cancel))") < recognition_panel.index("shell.set_recognition_indicator(true)")
assert recognition_panel.index("*running = None") < recognition_panel.index("shell.set_recognition_indicator(false)")
assert "state.cancel(&shell)" in recognition_panel and "self.close(shell)" in recognition_panel
assert ".freequency-recognition-rail.scorpion-neon.recognition-active image" in css
assert " -gtk-icon-shadow: 0 0 3px var(--accent-color);" in css
print("PASS: dedicated compact scorpion PNGs, unchanged rail width, existing neon setting, state-bound recognition indicator and cancellation (source checks only).")

# Approved integrated header: one action reparented by real visible order,
# not a second collapse system; the edge tab and profile logic are unchanged.
right_panel = read("crates/ui/src/player/right_panel.rs")
lyrics_view = read("crates/ui/src/player/lyrics/view.rs")
queue_panel = read("crates/ui/src/player/queue_panel.rs")
assert 'right_frame.append(&header(&right_header' not in panel_controls
assert "panel_controls.right_header()" not in build
for token in (
    "Some(SidebarPanel::Lyrics) => &self.lyrics_header",
    "Some(SidebarPanel::Queue) => &self.queue.tabs_header",
    "Some(SidebarPanel::Visualizer) => &self.visualizer_controls",
    "None => &self.root",
    "previous.remove(&self.sidebar_settings)",
    "host.append(&self.sidebar_settings)",
    "collapse_header_panel(order)",
    "root.append(&sidebar_settings)",
    "lyrics_overflow.append(&controls[0].1.root)",
    "pane.mount_sidebar_tools(",
    "panel.lyrics_header_fallback.set_visible(!show_identity)",
    "freequency_panel_edge_integrated_host_follows_visible_module_order",
):
    assert token in right_panel, token
assert right_panel.count("self.place_sidebar_settings(&order)") == 3
for token in (
    "self.root.remove_overlay(&self.top_controls)",
    "self.top_controls.remove(&self.top_spacer)",
    "self.settings_controls.prepend(more)",
    "let narrow = width < 352",
    "overflow.prepend(&edit)",
    "tools.insert_child_after(&edit, Some(&search))",
    "if tight.get() != narrow",
):
    assert token in lyrics_view, token
assert "let tabs_header = if sidebar" in queue_panel
assert "panel.prepend(&header)" in queue_panel
assert 'parent.orientation() == gtk::Orientation::Horizontal' in queue_panel
assert "run_filter ui freequency_panel_edge_" in test_runner
assert ".freequency-right-panel-header" not in css
print("PASS: single independent edge control and module-integrated settings, responsive existing lyrics controls, empty/combined fallback, original fullscreen path and existing edge gate (source checks only).")

# Library queue floating access: use the same sidebar QueuePanel and preserve the
# stored pin preference/default until a native test confirms the new access.
for token in (
    'let library_queue_button = fullscreen_queue_button("Queue")',
    "left_tools.append(&library_queue_button)",
    "left_tools.append(&dock_monitor_button)",
    "now_playing_wall.prepend(&left_tools)",
    "player.library_queue_button.set_visible(!self.fullscreen_player_visible()",
    "player.toggle_queue_shortcut()",
    "queue_shell.player_ui.toggle_queue_shortcut()",
):
    assert token in bottom, token
for token in (
    "pinned && !floating && opened",
    "settings.queue_visible = sidebar_queue_visible(",
    "panel.modules[SidebarPanel::Queue.index()].set_child(gtk::Widget::NONE)",
    "host.append(&panel.queue.root)",
    "floating.host.remove(&panel.queue.root)",
    "panel.modules[SidebarPanel::Queue.index()].set_child(Some(&panel.queue.root))",
    "player.set_sidebar_queue_visible(!pinned)",
    "shell.set_right_sidebar_visible(true)",
    "popover.connect_closed(restore.clone())",
    "popover.connect_unmap(restore)",
    "player.restore_library_queue(&popover)",
    "if !popover.is_mapped()",
    "panel.floating_queue.borrow().is_some() || !panel.root.is_mapped()",
    "freequency_panel_edge_floating_queue_does_not_change_pinning",
):
    assert token in right_panel, token
assert right_panel.count("QueuePanel::new(true)") == 1
assert "queue_visible: true" in read("crates/rufin-core/src/settings/right_panel.rs")
assert pt[(None, "Show in right sidebar")][1]
for token in ("enum QueuePresentation", "queue_open: Cell<Option<bool>>",
              "queue_presentation(open, pinned, sidebar)", "queue_pin.connect_clicked",
              "self.close_library_queue_for_sync()", "self.schedule_library_queue_sync();",
              "let open = floating || sidebar;", "player.right_panel.queue_open.set(Some(false));"):
    assert token in right_panel, token
assert "self.player_ui.schedule_library_queue_sync();" in read("crates/ui/src/shell/shell/layout.rs")
assert "fn capture_library_queue_scroll(" in read("crates/ui/src/player/queue.rs")
assert pt[(None, "Show above playback bar")][1]
print("PASS: library queue visibility and preferred destination independent, single borrowed queue, explicit reversible pin, sidebar fallback, scroll recovery, close/unmap and existing fullscreen/default preference (source checks only).")

# Pending options belong to the existing generation/cancellation lifecycle;
# the displayed View remains authoritative for selection and playback.
view_model = read("crates/ui/src/widgets/view_model.rs")
page_routes = read("crates/ui/src/library/routes.rs")
toolbar_filters = read("crates/ui/src/library/filters.rs")
for token in (
    "struct PendingPageRead",
    "requested_page_options(",
    "pending.as_ref().map(|pending| &pending.options)",
    "page_read_kind(read, pending.as_ref().map(|pending| pending.kind))",
    "pending.cancel.cancel()",
    "pending.task.abort()",
    "imp.reread.replace(Some(PendingPageRead",
    "options.filters == view.options().filters",
    "freequency_library_grid_pending_filters_survive_two_removals_and_search",
    "freequency_library_grid_pending_full_read_is_not_narrowed_to_releases",
):
    assert token in view_model, token
assert view_model.index("if list.imp().reread_generation.get() != generation") < view_model.index("list.imp().reread.borrow_mut().take()")
assert ".requested_options()" in page_routes
assert "filters.requested()" in toolbar_filters
assert "let (support, set) = self.shown().unwrap_or_default();" in toolbar_filters
assert "run_filter ui freequency_library_grid_" in test_runner
print("PASS: pending page options, cancellation generation, cumulative filter edits, displayed view isolation and existing regression gate (source checks only).")

# Simple album/artist presentations share selection by row model; the
# detail representation must not inherit positions from album cards.
collections = read("crates/ui/src/library/collections.rs")
table_header = read("crates/ui/src/widgets/table_header.rs")
assert "PositionSelectionModel::new(models.borrow().rows().list_model())" in collections
assert "PositionSelectionModel::new(sparse.list_model())" in collections
assert "selection.unselect_all();" in collections
assert collections.count("selection.clone().upcast(),") >= 4
for token in (
    "struct BoundHeaderCell",
    "take_header_cell(&mut previous",
    "&entry.column == column && entry.field == *field",
    "entry.cell.set_position(position)",
    'bind_property("fixed-width", &cell, "width-request")',
    'bind_property("visible", &cell, "visible")',
    "binding.unbind()",
    "self.root.remove(&entry.cell)",
    "self.root.insert_child_after(&entry.cell, after)",
    "self.root.reorder_child_after(&entry.cell, after)",
    "freequency_library_grid_header_reuses_only_matching_column_identity",
):
    assert token in table_header, token
print("PASS: shared album/artist position selection, isolated detail and retained column header bindings (source checks only).")

# Artist-specific header backdrop choice, without a second artwork binding.
artist_settings = read("crates/rufin-core/src/settings/app.rs")
artist_header = read("crates/ui/src/library/detail_showcase.rs")
theme_picker = read("crates/ui/src/preferences/preferences/themes.rs")
assert "freequency_artist_header: FreequencyArtistHeader = FreequencyArtistHeader::AdaptiveMetallic" in artist_settings
assert '("appearance.artist_header", "/freequency_artist_header")' in read("crates/rufin-core/src/settings/file.rs")
for token in (
    "self.bind_artist_header(shell)",
    "artist.tile.connect_static_texture_state",
    "artist_band_look(style, reduced",
    "FreequencyArtistHeader::Cinematic if !reduced => (artwork, true)",
    "return ([[16; 3]; 3], false)",
    "settings.application.decorative_motion_reduced()",
    "connect_high_contrast_notify",
    "disconnect(handler)",
    "freequency_artist_header_styles_keep_static_and_accessible_fallbacks",
):
    assert token in artist_header, token
assert "group.add(&artist_header_row(shell))" in theme_picker
assert "freequency_artist_header_defaults_and_preserves_explicit_choice" in artist_settings
assert "run_filter ui freequency_artist_header_" in test_runner
assert "run_filter rufin-core freequency_artist_header_" in test_runner
for message in ("Classic", "Cinematic", "Adaptive metallic", "Artist page header",
                "Changes the backdrop without changing the artist portrait."):
    assert pt[(None, message)][1]
print("PASS: artist header styles, choice persistence, static backdrop reuse, performance/contrast fallbacks and localized controls (source checks only).")

artist_navigation = read("crates/ui/src/library/artist.rs")
for token in (
    "fn artist_navigation_route(",
    "fn artist_navigation_tab(",
    "gtk::AccessibleRole::TabList",
    "gtk::accessible::State::Selected(Some(selected))",
    "artist_navigation_page(self, &current_route, releases.widget())",
    "header.scrolling_page(&root, tracks.scroll_parts())",
    "freequency_artist_navigation_preserves_identity_and_subroutes",
):
    assert token in artist_navigation, token
assert artist_navigation.count("let current_route = read.view.route().clone();") == 3
assert "run_filter ui freequency_artist_navigation_" in test_runner
assert pt[(None, "Songs")][1] == ["Músicas"]
print("PASS: artist navigation reuses committed routes and scroll surfaces (source checks only).")


# Shared sidebar control styling, original symbolic icons and over-art contrast.
for action in ("collapse", "expand"):
    for side in ("left", "right"):
        name = f"freequency-panel-{action}-{side}-symbolic"
        svg = ET.fromstring(read(f"resources/icons/hicolor/scalable/actions/{name}.svg"))
        assert svg.attrib["viewBox"] == "0 0 16 16"
        assert name in panel_controls
assert 'right_header.add_css_class("freequency-strip-right")' in panel_controls
assert "super::navigation::rail_item_button(label, icon)" in panel_controls
assert "pub(super) fn rail_item_button(" in nav
assert "button.freequency-strip-left" in css
assert "button.freequency-strip-right" in css
assert "button.freequency-panel-edge-strip:focus-visible" in css
assert "sidebar_width - LEFT_PANE_SEPARATOR_WIDTH - SIDEBAR_RESIZE_WIDTH" in layout
assert "position.max(0) + RIGHT_PANE_SEPARATOR_WIDTH" in layout
assert "freequency_panel_edge_icons_are_compiled_resources" in read("crates/ui/src/ui_resource.rs")
# Worst-case white artwork under the 85%-opaque dark background.
assert (luminance("#ffffff") + 0.05) / (luminance("#343434") + 0.05) > 7
print("PASS: sidebar control icons, static dimensions, sidebar theme contrast, focus and existing resource test gate (source checks only).")

# The mark, not the rectangular button, receives the pointer hover feedback.
brand_art = navigation_ui.find(".//object[@id='brand_art']")
assert brand_art.find("property[@name='icon-name']").text == "local.freequency.player"
assert brand_art.find("property[@name='pixel-size']").text == "144"
hover_block = css.split("button.freequency-recognition-brand:hover,", 1)[1].split("}", 1)[0]
assert "background: transparent;" in hover_block
assert "box-shadow: none;" in hover_block
assert "button.freequency-recognition-brand:active" in hover_block
assert "button.freequency-recognition-rail:active" in hover_block
assert "image.freequency-brand.recognition-hover," in css
assert "filter: brightness(1.07);" in css
assert "button.freequency-recognition-brand:focus-visible" in css
assert 'art.add_css_class("recognition-hover")' in nav
assert 'art.remove_css_class("recognition-hover")' in nav
assert "connect_state_flags_changed" in nav
brand_glow = read("crates/ui/src/shell/shell/brand_glow.rs")
assert "(strength * 1.12).min(1.0)" in brand_glow
assert "freequency_brand_hover_strength_is_bounded_and_reversible" in brand_glow
assert "run_filter ui freequency_brand_hover_" in test_runner
print("PASS: transparent scorpion hit targets, art-only hover, bounded existing silhouette illumination, keyboard focus and neon setting (source checks only).")

# All registered shortcut labels must be visible to gettext extraction,
# including optional actions that have no default accelerator.
shortcut_definitions = read("crates/rufin-core/src/settings/shortcuts.rs")
shortcut_action_block = shortcut_definitions.split("shortcut_actions! {", 1)[1].split("\n}", 1)[0]
shortcut_rows = [line for line in shortcut_action_block.splitlines() if "global:" in line]
shortcut_titles = re.findall(r'^\s*\w+ = "[^"]+", msgid\("([^"]+)"\), \w+, \w+, global:', shortcut_action_block, re.M)
assert len(shortcut_rows) == len(shortcut_titles) and len(shortcut_titles) > 0
for title in shortcut_titles:
    assert (None, title) in template, f"missing shortcut template entry: {title}"
    assert pt[(None, title)][1][0], f"missing PT-BR shortcut: {title}"
    if title not in ("Auto DJ", "Offline"):
        assert pt[(None, title)][1] != [title], f"English shortcut: {title}"
assert "section.add(item(&tr(action.title()), &accelerator))" in read("crates/ui/src/shell/shell/actions.rs")
assert ".title(tr(action.title()))" in read("crates/ui/src/preferences/preferences/keyboard.rs")
assert "freequency_shortcut_titles_are_localized_in_pt_br" in shortcut_definitions
assert "run_filter rufin-core freequency_shortcut_titles_" in test_runner
print(f"PASS: all {len(shortcut_titles)} shortcut titles marked for extraction and translated in PT-BR, including optional actions (source checks only).")

# Keyboard Shortcuts 2.0: reuse actual surface actions and stored keys.
shortcut_actions = read("crates/ui/src/shell/shell/actions.rs")
for variant, action_id in (
    ("ToggleRightSidebar", "toggle-right-sidebar"),
    ("ToggleDockEqualizer", "toggle-dock-equalizer"),
    ("ToggleDockMonitor", "toggle-dock-monitor"),
):
    row = next(line for line in shortcut_rows if line.strip().startswith(variant + " ="))
    assert f'"{action_id}"' in row
    assert 'Desktop, global: false, other: "", mac: "";' in row
    assert f'add_window_action(shell, "{action_id}"' in shortcut_actions
assert 'move || shell.player_ui.toggle_queue_shortcut()' in shortcut_actions
assert 'move || shell.toggle_right_panel()' in shortcut_actions
assert "self.toggle_library_queue(&self.views.player_controls.library_queue_button)" in right_panel
assert "self.toggle_fullscreen_queue();" in right_panel
assert "fn toggle_dock_panel_shortcut" in bottom
assert "button.is_mapped() && button.is_sensitive()" in bottom
assert "refresh_dock_shortcut_tooltips(input)" in read("crates/ui/src/shell/shell/shortcuts.rs")
assert artist_navigation.count(".with_tab_cycle(artist_tab_cycle(self, &current_route))") == 3
assert "artist_next_tab_route(&tracks)" in artist_navigation
assert "freequency_shortcut_dock_actions_are_optional_and_preserve_queue_binding" in shortcut_definitions
assert "run_filter rufin-core freequency_shortcut_dock_" in test_runner
print("PASS: contextual queue shortcut, optional independent dock/sidebar commands, live keyboard labels and artist tab cycling (source checks only).")

# Checkpoint 15: only the normal Windows library uses the real shell interval.
# Width and sidebar preview changes trigger the same existing layout path.
dock_shell = read("crates/ui/src/shell/shell/layout.rs")
assert "let library_insets = self.apply_resolved_layout_for_allocation(resolved, width);" in dock_shell
assert "library_player_insets(window_width, left_width, main_width)" in dock_shell
assert "controls.library_insets.replace(library_insets) != library_insets" in dock_shell
assert "if width_changed || insets_changed {" in dock_shell
assert "let adaptive = installer && !fullscreen && mini == super::MiniPlayer::Off;" in dock
assert "let (start, end) = if adaptive { player.library_insets.get() } else { (0, 0) };" in dock
assert "let available_width = (window_width - start - end).max(1);" in dock
assert "available_width, dock, requested, remembered," in dock
assert "requested, remembered" in dock
assert "let density = adaptive.then(|| DockDensity::for_core(width));" in dock
assert "if player.dock_density.replace(density) != density" in dock
assert "density.shows_album(live)" in bottom
assert "fn freequency_dock_density_and_panels_restore_when_room_returns()" in bottom
assert "fn freequency_dock_viewport_tracks_resolved_and_moving_sidebars()" in dock_shell
print("PASS: library dock follows animated and dragged central pane, restores requested instruments, and uses progressive identity density; special layouts preserved (source checks only).")


# Checkpoint 18: keep symmetric dock controls accessible and anchor to real dock geometry.
for token in (
    "fn freequency_dock_presentations(",
    "player.dock_monitor_button.set_visible(dock);",
    "player.dock_eq_button.set_visible(dock);",
    "player.dock_right_tools.prepend(&player.local_output_button);",
    "player.bar.compute_bounds(&parent)",
    "player.root.compute_bounds(&parent)",
    "popover.set_pointing_to(Some(&rect));",
    "fn freequency_dock_floating_fallback_preserves_buttons_and_preference()",
    "fn freequency_dock_popup_centers_follow_allocated_edges()",
):
    assert token in bottom, token
assert "shell.player_ui.sync_dock_instrument_anchors();" in read("crates/ui/src/shell/shell/build.rs")
assert "run_filter ui freequency_dock_" in test_runner
print("PASS: dock-based instrument anchoring, symmetric controls and floating fallback wired; compiled regressions and GTK geometry pending.")

# Checkpoint 19: one two-column policy, original auxiliary hosts and nonmodal lifecycle.
quad_layout = read("crates/ui/src/player/dock_layout.rs")
for token in (
    "pub(super) fn column(",
    "room < minimum + GAP + AUX_MINIMUM",
    "room - instrument - GAP",
    "fn freequency_dock_quad_columns_fit_and_keep_a_gap()",
    "fn freequency_dock_quad_full_and_short_desktops()",
):
    assert token in quad_layout, token
for token in (
    "dock_aux_popovers: [RefCell<Option<glib::WeakRef<gtk::Popover>>>; 2]",
    "self.align_dock_popup_at(&aux, Some(right), offset)",
    "Self::set_dock_popup_height(&scroller, height)",
    "self.close_dock_aux_popovers();",
    "popover.set_autohide(false)",
    "popover.connect_unmap(forget)",
    "player.dock_reflow_queued.replace(true)",
    'widget.has_css_class("freequency-panel-resize-handle")',
    'widget.has_css_class("freequency-panel-toggle")',
    "gesture.set_state(gtk::EventSequenceState::Denied)",
    "fn align_dock_timer(",
):
    assert token in bottom, token
assert "self.register_dock_aux(&popover, false)" in right_panel
assert "self.sync_dock_instrument_anchors();" in right_panel
assert ".autohide(!quad)" in right_panel
quad_outputs = read("crates/ui/src/player/outputs.rs")
for token in (
    "player.register_dock_aux(&popover, true)",
    "existing.popdown()",
    "dock_aux_host(&content)",
    "shell.player_ui.sync_dock_instrument_anchors()",
    "popover.set_autohide(!quad)",
):
    assert token in quad_outputs, token
assert "player.align_dock_timer(popup);" in bottom
assert "run_filter ui freequency_dock_" in test_runner
print("PASS: shared two-column budget, borrowed queue and output hosts, scoped nonmodal dismissal, sidebar layout exemptions and settings coexistence hooks; native GTK/Rust pending.")

# Checkpoint 20: the group remains accessible with all remote shortcuts pinned.
assert "lastfm_button" not in meter_bar
for token in ("present_lastfm_preferences", "present_discord_preferences",
              "owner.status_changes()", "persistence.changes()"):
    assert token in shortcut, token
timer = read("crates/ui/src/player/sleep_timer.rs")
assert "run_filter ui freequency_sleep_timer_" in test_runner
for token in ("draft: Cell<TimerDraft>", "Self::custom_changed",
              "self.draft.get().value(tracks)", "if self.updating.get()",
              "freequency_sleep_timer_session_drafts_keep_independent_units"):
    assert token in timer, token
print("PASS: connectivity access and independent sleep timer session drafts; Windows verification pending.")

# Checkpoint 21: keep physical output in the playback dock, never proxy it through Connect.
assert "local_device_row" not in topbar
assert "local_output_button" not in topbar
assert "present_local_output_popover" not in topbar
assert "local_output_button.connect_clicked" in meter_bar
assert "present_local_output_popover(button, &app)" in meter_bar
print("PASS: physical audio output remains a dedicated playback control; remote casting and integrations remain in Connect.")

# CP02-C5 supersedes the CP22 Extras editor borrowing.
extras = read("crates/ui/src/player/playback_settings.rs")
for token in ("install_speed_context(", "configure_right_sidebar_settings(",
              'menu.append_fixed_widget("speed-controls", &group)', "playback_rate_row(",
              "preserve_pitch_row(", "settings_group.add(&playback_rate)"):
    assert token in extras, token
for token in ("player.settings_button.set_visible(!(dock && desktop))",
              "fn align_dock_timer", "self.visible_dock_timer()",
              "player.align_dock_timer(popup);"):
    assert token in meter_bar, token
for token in ("self.popover.popdown()", "popover.set_child(Some(&scroller))",
              "scroller.set_max_content_height(height)", "self.label.set_visible(wide)",
              'self.button.add_css_class("sleep-timer-active")'):
    assert token in timer, token
for obsolete in ("lend_editor", "restore_from_extras", "active_indicator_only"):
    assert obsolete not in timer and obsolete not in extras
assert "install_dock_extras" not in extras
assert meter_bar.count("SleepTimerControl::new(") == 1
assert "SleepTimerControl::new(" not in extras
assert ET.fromstring(read("crates/ui/resources/player/playback_settings.ui")).find(
    ".//object[@id='settings_content']") is not None
print("PASS: CP02-C5 independent moon, one bounded timer editor, speed context and preserved quick settings access; native GTK verification pending.")

# BUG-050-002: avoid cold preview work during ordinary cell binding and
# repeated input reads, without deduplicating committed data refreshes.
art = read("crates/artwork/src/lib.rs")
pipeline = read("crates/artwork/src/pipeline.rs")
ui_art = read("crates/ui/src/widgets/artwork/mod.rs")
prepared = pipeline.split("pub(crate) fn preview_if_prepared(", 1)[1].split("pub(crate) fn cache(", 1)[0]
assert "lookup_prepared_preview(" in prepared and "policy.allows_cached" in prepared
assert "RgbaImage::from_preview" not in prepared and "encode(" not in prepared
assert "if candidate.blur_hash().is_some()" in prepared
assert "freequency_cache_cold_preview_does_not_decode_during_widget_binding" in art
assert "run_filter artwork freequency_cache_" in test_runner
assert "run_filter artwork cached_native_artwork_reuses_pixels_without_resolving_a_provider" in test_runner
assert "let deferred_preview = !immediate && !animate;" in ui_art
assert ".preview_if_prepared(&request.binding, &request.external)" in ui_art
assert "gtk::gio::spawn_blocking(move || {" in ui_art and "service.preview_with_policy(binding, &external)" in ui_art
assert "if !tile.generation_is_current(generation)" in ui_art
assert "changed_input_options(self.0.rows.requested_options()?, edit)" in page_routes
assert "(wanted != requested).then_some(wanted)" in page_routes
assert "self.0.rows.refresh(options, self.applied());" in page_routes
assert "freequency_library_grid_identical_input_does_not_restart_pending_read" in page_routes
assert "connect_list_search(&reread_search, &reads);" in read("crates/ui/src/library/playlist_detail.rs")
assert "previous.pause();" in toolbar_filters and ".decorative_motion_reduced()" in toolbar_filters
print("PASS: BUG-050-002 prepared-only ordinary covers, asynchronous fallback, input deduplication and visible filter transition; native tests and timing pending.")


# BUG-050-003: final artwork publication, post-write cache invalidation, and
# same-binding live tiles. The actual file/queue regressions run under Cargo.
metadata = read("crates/sources/src/source/metadata.rs")
walk = read("crates/sources/src/file/walk.rs")
core_edit = read("crates/rufin-core/src/metadata.rs")
batch_edit = read("crates/rufin-core/src/metadata/batch.rs")
tile = read("crates/ui/src/widgets/artwork/tile.rs")
assert "Ok(()) if artwork_saved && !mapped" in metadata
assert "publish_saved_artwork(source, observation, &cancelled).await" in metadata
assert ".pass(files, observation, Default::default(), false, cancelled)" in metadata
assert "if read.is_err() {" in walk and "self.defer(directories);" in walk
assert core_edit.index("let written = target.save(") < core_edit.index("let refresh = Self::invalidate_artwork(owner, previous)")
assert "old_artwork = Mutex::new(HashSet::<Vec<u8>>::new())" in batch_edit
assert batch_edit.index("files\n            .save_tracks(") < batch_edit.index("for binding in old_artwork.into_inner()")
assert "last_source_generation" in ui_art and "tile::refresh_registered_tiles(self)" in ui_art
assert "refresh: Weak<RefreshBoundTile>" in tile and "bound.owner.ptr_eq" in tile
assert "owner.service.key(&bound.request) != bound.key" in tile
assert "shell.artwork.refresh_source_artwork();" in read("crates/ui/src/shell/shell/events.rs")
assert "freequency_album_artwork_save_publishes_without_a_rescan" in read("crates/sources/tests/local_changes.rs")
assert "freequency_album_artwork_refresh_keeps_queue_occurrences_and_selection" in read("crates/rufin-core/src/playback/queue.rs")
assert "run_filter rufin-core freequency_album_artwork_refresh_" in test_runner
assert "run_filter sources freequency_album_artwork_save_publishes_without_a_rescan" in test_runner
assert "target_args=(--lib)" in test_runner
assert '--test local_changes' not in test_runner
assert 'mod local_change_integration_tests' in read("crates/sources/src/lib.rs")
print("PASS: BUG-050-003 scoped artwork publication, post-write invalidation and live-tile refresh; native file/queue and Windows tests pending.")


# BUG-050-004 (approved scope reduction): no media drag from album/artist
# cards or list cells, including mixed/virtualized paths and pinned items.
grid = read("crates/ui/src/library/grid_cells.rs")
assert "install_compact_media_drag_source" not in grid.split("impl AlbumGridCell", 1)[1]
columns = read("crates/ui/src/library/columns.rs")
assert "MediaDragSource::capture_target(PlayTarget::of_album" not in columns
artist_context = columns.split("fn install_artist_list_item_context_menu(", 1)[1].split("\nfn install_collection_cell_drag", 1)[0]
assert "install_collection_cell_drag" not in artist_context
assert "present_row_menu" in artist_context
assert "let drag_album = album.clone()" not in read("crates/ui/src/library/home.rs")
search_drag = read("crates/ui/src/library/search.rs").split("fn drag_source(", 1)[1].split("fn play_target(", 1)[0]
assert "Self::Album(_) | Self::Artist(_) => None" in search_drag
assert "if !media_source_can_drag(&source)" in media_drag
assert "media_source_can_drag(&selection).then_some(selection)" in media_drag
assert ".filter(crate::widgets::media_drag::media_target_can_drag)" in read("crates/ui/src/shell/shell/navigation.rs")
assert "native_drag_should_cancel(preview.drop_performed" in media_drag
assert "drag.connect_drop_performed(native_drop_performed)" in media_drag
assert "drag.connect_dnd_finished(finish_native_drag)" in media_drag
assert "source.drag_cancel();" in media_drag
desktop = read("crates/ui/src/shell/player/desktop/mod.rs")
assert desktop.count("cancel_native_media_drag_for_window(") >= 4
assert "window.connect_unmap" in desktop
assert "install_track_drag_source(" in read("crates/ui/src/library/track_selection.rs")
assert "MediaDragSource::Queue" in read("crates/ui/src/player/queue.rs")
assert "run_filter ui freequency_media_drag_" in test_runner
print("PASS: BUG-050-004 approved album/artist drag removal, track/queue preservation, scoped native preview cancellation; Windows verification pending.")

# Window restoration candidates (BUG-050-009/010/011). No simulated Windows approval.
restore = read("crates/ui/src/shell/player/desktop/window_restore.rs")
activation = read("crates/desktop-integration/src/window_activation.rs")
window_actions = read("crates/ui/src/shell/shell/actions.rs")
window_state = read("crates/ui/src/shell/shell/window_state.rs")
assert "window_restore::install(shell);" in tray_lifecycle
assert "window_restore::request_foreground(&self.chrome.window);" in tray_lifecycle
assert 'SetForegroundWindow(window).as_bool()' in activation
assert "IsWindowVisible(window).as_bool()" in activation and "IsIconic(window).as_bool()" in activation
for forbidden in ("HWND_TOPMOST", "AttachThreadInput", "SendInput"):
    assert forbidden not in activation
assert "restore_frame.borrow().is_some()" in restore
assert "restore_frame.borrow_mut().take()" in restore
assert "tick.remove();" in restore
assert "redraw_mapped_tree(window.upcast_ref());" in restore
assert "surface.queue_render();" in restore
assert "if !root.is_mapped()" in restore
assert "shell.update_layout();" in restore
assert "connect_map" in restore and "connect_unmap" in restore and "connect_state_notify" in restore
assert 'Some("fullscreened")' in restore
assert "glib::ControlFlow::Break" in restore
assert "pending_restore.borrow_mut().finish(generation)" in window_actions
assert "if !window.is_mapped()" in window_actions
assert "FullscreenReturn::Maximized => window.maximize()" in window_actions
assert "window.set_default_size(width, height);" in window_actions
assert "if self.generation != generation" in window_state
for name in ("freequency_window_restore_", "freequency_window_fullscreen_"):
    assert "run_filter ui " + name in read("scripts/freequency/test-release-windows.sh")
print("PASS: bounded window restoration, explicit tray foreground request, guarded fullscreen return; Windows tests pending.")

# CP27: grouped native sidebar with stable keyboard positions and non-destructive migration.
assert "pub route_separators_before: Vec<SidebarRouteItem>" in sidebar_settings
assert "pub route_separators_visible: bool" in sidebar_settings
assert "NowPlaying, Favorites, Artists, Albums, Tracks, Genres, Radio, Playlists," in sidebar_settings
assert "History, Folders, Home, Search, AlbumArtists, Moods, SmartPlaylists," in sidebar_settings
assert nav.count("settings.sidebar.visible_route_groups()") == 2
assert "route_rail.iter().copied()" in nav
assert "freequency-sidebar-divider" in nav and "freequency-sidebar-divider" in css
assert "freequency_sidebar_default_digit_order_ignores_dividers_and_hidden_routes" in nav
for test in ("default_groups_and_reset_order", "legacy_separator_migration_and_roundtrip",
             "hidden_anchors_and_reordering_never_create_empty_groups"):
    assert "freequency_sidebar_" + test in sidebar_settings
customization = read("crates/ui/src/preferences/preferences/customization.rs")
assert "sidebar.set_route_separator_before(item, !has_separator)" in customization
assert "settings.sidebar.route_separators_visible = visible" in customization
assert "sidebar.route_separators_before, sidebar.route_separators_visible" in read("crates/rufin-core/src/settings/sections.rs")
assert 'win.navigate-home' in read("crates/ui/resources/shell/topbar.ui")
assert 'win.navigate-smart-playlists' in read("crates/ui/resources/routes/playlist_commands.ui")
for label in ("Show sidebar separators", "Add separator before this item", "Remove separator before this item"):
    assert pt[(None, label)][1]
print("PASS: CP27 default order (Radio before Playlists), persisted separator anchors, native/compact groups, legacy settings, topbar Home and smart-playlist access; Windows/Rust checks pending.")

# CP28-A: inline playlist tree candidate, existing catalog/actions, no extra dock.
tree = read("crates/ui/src/shell/shell/playlist_tree.rs")
projection = read("crates/library/src/playlist_folders.rs").split("pub async fn sidebar_playlist_entries",1)[1].split("pub enum PlaylistFolderMember",1)[0]
assert "self.snapshot()" in projection and "snapshot.listed_playlist(record)" in projection
assert "record.source == NO_SOURCE || source == Some(record.source)" in projection
assert "memberships(&record.folders)" in projection
assert all(word not in projection for word in ("smart_totals(", "playlist_totals(", "sqlx::query"))
assert "gtk::ListView::new" in tree and "self.store.splice" in tree
assert "tree.reading.replace(true)" in tree and "tree.revision.get() == revision" in tree
assert "ResolvedLeftSidebarMode::Full" in tree
assert "install_media_drag_source(&root" in tree and "drop_playlists" in tree
assert "present_sidebar_playlist_tree_menu" in tree
assert "menu.folder = None" in read("crates/ui/src/menus/media_menus.rs") and "Some(parent));" in read("crates/ui/src/menus/media_menus.rs")
assert "Err(Some(parent))" in read("crates/ui/src/menus/playlist_folders.rs")
assert "normal_nav_tail" in nav and "set_suffix(Some(&expand))" in nav
assert "playlist_tree_expanded" in sidebar_settings and "expanded_playlist_folders" in sidebar_settings
assert "run_filter library freequency_sidebar_" in test_runner
for label in ("Expand playlists", "Collapse playlists", "Expand folder", "Collapse folder"):
    assert pt[(None, label)][1]
print("PASS: CP28-A inline playlist tree, lazy resident metadata, scoped membership action, persistent expansion, native navigation; Rust/GTK/Windows checks pending.")

# CP28-B: ordering is a scoped preference, never a membership or playback mutation.
assert "pub playlist_tree_orders: Vec<SidebarPlaylistOrder>" in sidebar_settings
assert "pub source_id: Option<SourceId>" in sidebar_settings and "pub parent_id: Option<String>" in sidebar_settings
assert "pub fn set_playlist_tree_order" in sidebar_settings and "pub fn reset_playlist_tree_order" in sidebar_settings
assert "group.source_id.as_ref() == source" in tree
assert "group.parent_id.as_deref()" in tree and "order_id(&row.entry)" in tree
assert "fn move_sibling" in tree and "fn append_order_actions" in tree
assert "source_id(&shell) != source" in tree and "!tree.search.text().trim().is_empty()" in tree
assert "settings.sidebar.set_playlist_tree_order(source.clone(), parent, ids)" in tree
assert "settings.sidebar.reset_playlist_tree_order(source.as_ref(), parent.as_deref())" in tree
assert "selected_occurrence" in tree and "row.entry.item == item && row.parent == parent" in tree
assert "append_order_actions(&surface)" in read("crates/ui/src/menus/media_menus.rs")
assert "prior_sidebar.playlist_tree_orders = current.sidebar.playlist_tree_orders.clone()" in nav
assert "sidebar.playlist_tree_orders, sidebar.pins_visible" in read("crates/rufin-core/src/settings/sections.rs")
assert pt[(None, "Restore alphabetical order")][1]
for test in ("freequency_sidebar_tree_order_migration_roundtrip_and_scoped_reset",
             "freequency_sidebar_tree_order_sanitize_and_source_merge"):
    assert test in sidebar_settings
for test in ("freequency_sidebar_tree_order_is_per_source_per_occurrence_and_filter_safe",
             "freequency_sidebar_tree_move_boundaries_and_identity"):
    assert test in tree
print("PASS: CP28-B stable source/group-scoped custom navigation order, safe contextual moves, reset and occurrence selection; Rust/GTK/Windows checks pending.")

# CP29: native minimum-policy viewport negotiates the available height. The
# brand and controls are outside it; only navigation scrolls in the fallback.
from xml.etree import ElementTree as ET
nav_ui = ET.fromstring(read("crates/ui/resources/shell/navigation.ui"))
def sidebar_ui_object(id):
    return nav_ui.find(f".//object[@id='{id}']")
full = sidebar_ui_object("normal_nav")
outer = sidebar_ui_object("normal_nav_scroller")
brand = sidebar_ui_object("normal_nav_brand")
assert brand in list(full.findall("child/object")) and outer in list(full.findall("child/object"))
assert outer.find(".//object[@id='brand_art']") is None
assert outer.find(".//object[@id='playlist_tree_host']") is not None
assert outer.find(".//object[@id='normal_nav_tail']") is not None
assert outer.find(".//object[@id='normal_nav_pins']") is not None
assert outer.find(".//object[@class='GtkViewport']/property[@name='vscroll-policy']").text == "minimum"
assert outer.find("property[@name='propagate-natural-height']").text == "false"
assert "brand_width_owner.set_minimum_size(Some(1), None)" in build
assert "PlaylistTree::new(playlist_tree_host)" in build
assert ".max_content_height(-1)" in tree and ".max_content_height(224)" not in tree
assert ".propagate_natural_height(true)" in tree and ".overlay_scrolling(true)" in tree
assert "rows.min(2) as i32 * BROWSE_ROW_MIN_HEIGHT" in tree
assert "self.scroller.set_min_content_height(minimum)" in tree
assert "self.scroll_owner.set_visible(row_count != 0)" in tree
assert "tree.remember_current()" in tree and "tree.recall_current()" in tree
assert "tree.scroll_owner.set_after_allocate" in tree and "self.pending_scroll.set(None)" in tree
assert "clamp_route_position(" in tree and "ResolvedLeftSidebarMode::Full" in tree
assert "add_tick_callback" not in tree and "timeout_add" not in tree
for test in ("freequency_sidebar_overflow_minimum_is_bounded_not_a_maximum",
             "freequency_sidebar_overflow_restored_offset_clamps_to_native_range"):
    assert test in tree
print("PASS: CP29 adaptive inline minimum/natural layout, fixed brand, independent native scrolling and bounded restoration; GTK/Windows allocation tests pending.")

# CP30-A: legacy widths are inherited, then persisted per profile and side.
panel_persistence = read("crates/ui/src/preferences/preferences/persistence.rs")
local_state = settings_file.split("const STATE: &[&str] = &[", 1)[1].split("];", 1)[0]
for side in ("left", "right"):
    assert f"pub narrow_{side}_sidebar_width: Option<i32>" in layout_settings
    assert f"narrow_{side}_sidebar_width: None" in layout_settings
    assert f'"/layout/narrow_{side}_sidebar_width"' in local_state
    assert f"pub fn set_{side}_sidebar_width" in layout_settings
    assert f"settings.set_{side}_sidebar_width(active_profile.is_narrow()" in layout
    assert f"settings.layout.set_{side}_sidebar_width(" in panel_persistence
assert "settings.sidebar_widths(profile.is_narrow())" in layout
assert layout.count("drag_profile.get() != Some(drag_shell.active_layout_profile())") == 2
assert "drag_profile.take() != Some(drag_shell.active_layout_profile())" in layout
assert "drag_profile.take() == Some(drag_end_shell.active_layout_profile())" in layout
for test, source in (
    ("freequency_panel_memory_legacy_widths_and_independent_profile_changes", layout_settings),
    ("freequency_panel_memory_sanitizes_each_side_without_changing_modes", layout_settings),
    ("freequency_panel_memory_profile_widths_round_trip_as_local_state", settings_file),
    ("freequency_panel_memory_layout_resolves_saved_widths_without_cross_profile_writes", layout),
):
    assert test in source
assert "run_filter rufin-core freequency_panel_memory_" in test_runner
assert "run_filter ui freequency_panel_memory_" in test_runner
print("PASS: CP30-A independent profile widths, legacy inheritance, local state and gesture guards; Rust/Windows checks pending.")

# CP30-B: session-scoped viewport memory and native occurrence restoration.
assert "struct ViewportKey" in tree and "source: Option<SourceKey>" in tree
assert "profile: ActiveLayoutProfile" in tree and "VIEWPORT_MEMORY_CAPACITY: usize = 64" in tree
assert "while self.0.len() > VIEWPORT_MEMORY_CAPACITY" in tree
assert "self.0.retain(|(candidate, _)| *candidate != key)" in tree
assert "struct Occurrence" in tree and "Self::of(row) == self" in tree
assert "NativeListScroll::new(list.clone()" in tree and "gtk::ListScrollFlags::NONE" in read("crates/ui/src/widgets/mounted_route.rs")
assert "self.native_scroll.scroll_to(anchor.position)" in tree and "self.native_scroll.restore_offset(anchor)" in tree
assert "pending.requested = true" in tree and "pending.requested = false" in tree
assert "was_browsing && !browsing" in tree and "!was_browsing && browsing" in tree
assert "tree.scope.set(Some(scope))" in tree and "tree.profile.set(Some(profile))" in tree
assert "playlist_tree.profile_changed(resolved.profile)" in layout and "PlaylistTree::sync_for_profile(self, resolved.profile)" in layout
assert 'connect_notify_local(Some("scale-factor")' in tree
native_restore = read("crates/ui/src/shell/player/desktop/window_restore.rs")
assert "shell.prepare_sidebar_navigation_restore();" in native_restore
assert "shell.resume_sidebar_navigation_restore();" in native_restore
assert "tree.root.connect_map" in tree and "window.connect_unmap" in tree
for test in ("freequency_panel_memory_playlist_contexts_are_independent_and_bounded",
             "freequency_panel_memory_playlist_occurrence_survives_order_but_not_removal"):
    assert test in tree
print("PASS: CP30-B bounded source/profile viewport memory, occurrence anchoring, search isolation and native restore hooks; GTK/Windows checks pending.")

# CP31-A: avoid reprojecting the same catalog/preferences, including scope-only
# events, and avoid grouping or sorting children which are not displayed.
assert "struct ProjectionStamp" in tree and "entries_generation: Cell<u64>" in tree
assert "stamp.matches(generation, source.as_ref(), &query, &settings.sidebar)" in tree
assert "if unchanged {\n                None" in tree
assert "same_catalog_entries(&tree.entries.borrow(), &entries)" in tree
assert "if !query.is_empty() || expanded_keys.contains(key)" in tree
assert "if expanded {\n                let mut children" in tree and "order(&mut children" in tree
assert "visible.contains(&key)" in tree and "ancestor_matches || matches(entry)" in tree
assert "next.is_none() && self.pending_scroll.get().is_none()" in tree
assert "row_count == 0" in tree and "self.scroll_owner.set_visible(row_count != 0)" in tree
tree_events = read("crates/ui/src/shell/shell/events.rs")
assert "A music-folder-only change within the same library" in tree_events
assert "PlaylistTree::sync(shell);" in tree_events and "PlaylistTree::catalog_changed(shell);" in tree_events
for test in ("freequency_sidebar_projection_stamp_rebuilds_only_for_relevant_inputs",
             "freequency_sidebar_projection_catalog_equality_preserves_significant_edits",
             "freequency_sidebar_projection_closed_folders_search_and_custom_order"):
    assert test in tree
assert "run_filter ui freequency_sidebar_" in test_runner
print("PASS: CP31-A projection reuse, visible-only membership grouping/sorting, semantic catalog equality and scope guards; Rust/Windows checks pending.")

# CP31-B: presentation-only reuse, preserve the sampling/smoothing path and
# existing dock placement; native rendering and timing still need execution.
assert "struct SpectrumProjection" in viz
assert "*old_generation == generation" in viz and "*old_stale == stale" in viz
assert "*len == targets.len()" in viz and "old_appearance == appearance" in viz
assert "self.levels = visualizer_spectrum_levels(targets, appearance)" in viz
assert "targets.fill(0.0);" in viz and "let target = spectrum.resolve(" in viz
assert "visualizer_smoothing_weights(elapsed_frames, appearance.rise, appearance.fall)" in viz
assert "freequency_dock_spectrum_projection_reuses_analysis_and_invalidates" in viz
assert bottom.count("apply_bottom_seek_position(controls, live, displayed_seconds, duration_seconds);") == 2
assert "if controls.progress.value() != value" in bottom
assert "if controls.progress_stack.visible_child().as_ref() != Some(target)" in bottom
assert "!super::widget_can_render(&self.views.player_controls.root)" in bottom
assert "!super::widget_can_render(&player.root)" in dock
assert "if show_instrument && aux.is_some() {\n                    let width = instrument.measure" in dock
assert bottom.count("player.sync_dock_instrument_anchors();") >= 2
assert "freequency_dock_seek_presentation_preserves_time_width_and_positions" in bottom
assert "run_filter ui freequency_dock_" in test_runner
print("PASS: CP31-B spectrum projection reuse, idempotent seek presentation and visible dock reflows; Rust/GTK/Windows checks pending.")

# CP32-A: preserve the existing time base and cap; bound consecutive expired
# frame suppression without new observers, timers or audio processing.
motion_animation = read("crates/ui/src/widgets/artwork/animation.rs")
assert "MOTION_MAX_PRESENT_GAP: Duration = Duration::from_millis(67)" in motion_animation
assert "if now >= start + duration" in motion_animation
assert "now.saturating_duration_since(due) >= MOTION_MAX_PRESENT_GAP" in motion_animation
assert "start = now;" in motion_animation and "self.next_presentation = None;" in motion_animation
assert "picture.paintable().as_ref() == Some(texture.upcast_ref::<gdk::Paintable>())" in motion_animation
assert "motion_cap_preserves_source_timeline" in motion_animation
assert "motion_clock_recovers_from_continuously_expired_frames" in motion_animation
assert "run_filter ui motion_clock_recovers_from_continuously_expired_frames" in test_runner
print("PASS: CP32-A bounded recovery from continuously expired Artist Motion frames and no duplicate texture presentation; native hover test pending.")

# CP32-B superseded by CP02-C6: scoped destinations retain exact resets and guards.
quick = read("crates/ui/src/player/playback_settings.rs")
general = read("crates/ui/src/preferences/preferences/general.rs")
assert "install_quick_settings_context" not in quick and "install_quick_settings_tabs" not in quick
assert "window.settings.refresh_while_mapped(interface_group" in quick
assert "configure_right_sidebar_settings(&shell.right_panel.sidebar_settings, shell)" in right_panel
assert "bind_interface_rows(window, &settings_group" in quick
assert "bind_interface_rows(&window, &group" in quick
assert "bind_bit_perfect_row(shell, &content, &bit_perfect, &switch)" in quad_outputs
assert "present_bit_perfect_settings(&shell)" in quad_outputs
assert "player.volume_popover_box.upcast_ref()" in bottom
assert "bottom_player_settings_in_volume(layout)" in bottom
assert "freequency_dock_settings_fallback_is_limited_to_rows_without_actions" in bottom
for row in ("queue", "lyrics", "visualizer", "video", "artist_motion"):
    assert f"interface_group.add(&{row});" in quick
assert "preferences::preferences::artist_motion_row(window)" in quick
assert "cancel_rate_draft();" in general and "player.update_playback_settings(reset_quick_playback);" in general
reset = quick.split("fn reset_quick_playback(", 1)[1].split("fn reset_quick_interface(", 1)[0]
for field in ("transition_mode", "crossfade_seconds", "skip_silence_between_tracks", "playback_rate", "preserve_pitch"):
    assert f"settings.{field} = defaults.{field};" in reset
for unrelated in ("audio_output", "bit_perfect", "volume", "equalizer", "video_in_sidebar"):
    assert f"settings.{unrelated} =" not in reset
assert "following_interface.set(true);" in quick and "following_interface.set(false);" in quick
assert "freequency_quick_settings_reset_is_scoped_to_visible_playback_fields" in quick
assert "freequency_quick_settings_rate_draft_respects_newer_commits" in quick
assert "apply_rate_draft(settings, base, rate);" in quick
assert "run_filter ui freequency_quick_settings_" in test_runner
assert pt[(None, "Interface")][1] == ["Interface"]
assert pt[(None, "Quick settings")][1] == ["Configurações rápidas"]
print("PASS: CP02-C6 scoped playback, right sidebar and output settings; shared confirmed resets and guarded committed-state refresh; native checks pending.")

# CP32-C: persist preferences, never an armed timer; one existing timer service.
timer_core = read("crates/rufin-core/src/playback/sleep_timer.rs")
timer_state = read("crates/rufin-core/src/playback/state.rs")
timer_settings = read("crates/rufin-core/src/settings/app.rs")
timer_editor = read("crates/ui/resources/player/sleep_timer.ui")
for token in ("FreequencySleepTimerPreferences", "MAX_CUSTOM_PRESETS", "values.dedup()",
              "freequency_sleep_timer_preferences_round_trip_and_bound_presets"):
    assert token in timer_settings, token
assert '"/freequency_sleep_timer"' in read("crates/rufin-core/src/settings/file.rs")
for token in ("toggle_custom_preset", "bind_preferences", "warning_due(timer, now)",
              "SleepTimerRequest::StartWithoutFade", "self.warned.set(true)"):
    assert token in timer, token
assert 'id="fade"' in timer_editor and 'id="preset_edit"' in timer_editor
assert "self.finish_track || !self.fade || !fade_allowed" in timer_core
assert "self.playback_output.is_local() && !self.settings.bit_perfect()" in timer_state
assert "fade_out.is_some_and(|duration| duration.is_zero())" in read("crates/playback-gstreamer/src/engine.rs")
assert "freequency_sleep_timer_fade_respects_output_and_opt_out" in timer_core
assert "run_filter rufin-core freequency_sleep_timer_" in test_runner
print("PASS: CP32-C bounded remembered timer presets, shared editor, warning and fade opt-out with bit-perfect/remote deadline guards; native checks pending.")

# CP32-D: area media is local state, independent of the old principal maps.
artist_media = read("crates/ui/src/library/artist_photo.rs")
for token in ("ArtistMediaArea::Library", "ArtistMediaArea::ArtistPage", "ArtistMediaArea::Lyrics",
              "ArtistMediaOverride::Automatic", "ArtistMediaOverride::Still", "ArtistMediaOverride::Motion",
              "preferred.extend(original_candidates)", "media_dock_content(", "open_media_manager(",
              "for entry in &gallery", "freequency_artist_media_area_selection_preserves_independent_fallbacks"):
    assert token in artist_media, token
assert '"/freequency_artist_media_areas"' in read("crates/rufin-core/src/settings/file.rs")
assert "freequency_artist_media_legacy_and_explicit_areas_round_trip" in artist_settings
assert "artist_photo::lyrics_binding" in right_panel and "area_animates(shell" in artist_media
assert "artist_photo::media_dock_content" in artist_camera and "artist_photo::media_dock_content" in right_panel
assert "artist_photo::present_media_dock" in web_menu
assert "set_artist_animated" in read("crates/ui/src/library/artist.rs")
assert "run_filter ui freequency_artist_media_" in test_runner
assert "run_filter rufin-core freequency_artist_media_" in test_runner
print("PASS: CP32-D shared artist dock, independent non-destructive media references, legacy fallback and static thumbnail policy; native checks pending.")

# CP32-E: gallery references retain old associations and share static artwork.
for token in ("remember_artist_gallery", "set_artist_gallery_favorite", "artist_gallery(&identity)",
              "gallery_group(", "tile.set_animated(false)", "bind_artwork_tile(&tile", "Media file unavailable"):
    assert token in artist_media, token
assert '"/freequency_artist_gallery"' in read("crates/rufin-core/src/settings/file.rs")
assert "freequency_artist_media_gallery_retains_replaced_assets_and_favorites" in artist_settings
assert "remember_artist_gallery" in read("crates/ui/src/library/artist_web.rs")
print("PASS: CP32-E persistent artist gallery references, lazy legacy merge, favorites and single static cached preview; native checks pending.")

# CP32-E2: shared presentation-only artist framing, explicit bounded settings.
artist_frame = read("crates/ui/src/widgets/artwork/artist_frame.rs")
for token in ("framed_rect(", "snapshot.push_clip", "snapshot.push_blur", "snapshot.append_texture",
              "source.set_opacity", "set_measure_overlay(&frame, false)", "freequency_artist_media_framing_geometry_fill_contain_zoom_edges"):
    assert token in artist_frame, token
assert '"/freequency_artist_framing"' in read("crates/rufin-core/src/settings/file.rs")
assert "freequency_artist_media_framing_is_independent_and_bounded" in artist_settings
for file in ("grid_cells", "columns", "artist"):
    assert "set_artist_framing" in read(f"crates/ui/src/library/{file}.rs")
assert "artist_lyrics_frame.set_framing" in right_panel
assert "framing.blur = 0" in artist_media and "framing.blur = 0" in right_panel
assert "open_framing(" in artist_media and "ArtistMediaArea::ALL" in artist_media
assert "artist_framed()" in read("crates/ui/src/widgets/artwork/tile.rs")
print("PASS: CP32-E2 artist-only presentation frame, bounded independent edits, reduced-motion blur guard and shared texture path; native checks pending.")

# CP32-E3A: scoped references and opt-in track-boundary gallery rotation.
for token in ("artist_lyrics_context", "set_artist_context_media", "set_artist_gallery_cycle",
              "freequency_artist_media_context_order_and_scope_isolation"):
    assert token in artist_settings, token
for token in ("LyricsMediaContext", "contextual_candidates", "lyrics_binding", "append_context_action",
              "GalleryCycleCursor", "next_gallery_media", "self.track == track",
              "freequency_artist_media_context_candidates_skip_missing_and_disabled_motion",
              "freequency_artist_media_gallery_rotation_wraps_and_starts_safely"):
    assert token in artist_media, token
assert '"/freequency_artist_lyrics_context"' in read("crates/rufin-core/src/settings/file.rs")
assert '"/freequency_artist_gallery_cycle"' in read("crates/rufin-core/src/settings/file.rs")
assert "artist_context.borrow() == context" in right_panel
assert "artist_generation.get() != generation" in right_panel
assert "artist_gallery_cursor.borrow_mut().select" in right_panel
print("PASS: CP32-E3A scoped lyrics media and opt-in track-boundary gallery rotation, fixed override and generation guards; native checks pending.")

# CP32-E3B: artist-only local drop; ordinary library/playlist file import stays separate.
drop_import = read("crates/ui/src/shell/shell/drop_import.rs")
assert "connect_accept(|_, _| !crate::library::artist_photo::artist_drop_dialog_mapped())" in drop_import
assert "if crate::library::artist_photo::artist_drop_dialog_mapped()" in drop_import
for token in ("gallery_drop_kind", "prepare_gallery_drop", "install_gallery_drop",
              "files.len() == 1", "ARTIST_DROP_DIALOG", "dialog.is_mapped()",
              "add_artist_gallery_media(&identity, media.clone())", "model.append(&label)",
              "freequency_artist_media_drop_accepts_only_supported_local_media_types"):
    assert token in artist_media, token
assert "freequency_artist_media_drop_adds_reference_without_replacing_associations" in artist_settings
print("PASS: CP32-E3B dedicated local artist gallery drop, global import isolation and staged selection preservation; native checks pending.")

# CP32-F1: reuse the metadata controller with one anchored surface or tray fallback.
for token in ("enum RecognitionHost", "RecognitionHost::Anchored(popover)", "RecognitionHost::Tray(window)",
              "popover.set_parent(&shell.chrome.topbar.window_content)", "popover.set_pointing_to",
              "dock_geometry(", "self.anchor.replace(Some(point))", "fn dialog_parent",
              "fn close_anchored", "freequency_recognition_dock_anchor_tracks_sidebar_and_stays_bounded"):
    assert token in recognition_panel, token
assert "shell.recognition_anchor_bounds()" in recognition_panel
assert "view.compact_nav_slot.can_target()" in nav
assert "shell.allocate_recognition_dock();" in read("crates/ui/src/shell/shell/layout.rs")
assert "shell.desktop.recognition.close_anchored(shell);" in tray_lifecycle
assert "run_filter ui freequency_recognition_dock_" in test_runner
assert "popover.freequency-recognition-dock > contents" in css
print("PASS: CP32-F1 shared Windows metadata recognition dock, responsive scorpion anchor and tray fallback; native checks pending.")

# CP32-F2: conservative local-only catalog match, explicit revalidated actions.
recognition_search = read("crates/library/src/search.rs")
for token in ("recognition_local_matches", "RecognitionMatch::Ambiguous", "record.indexed()",
              "Some(crate::SourceKind::Local.name())", "recognition_text_equal",
              "recognition_local_track_is_current", "freequency_recognition_local_catalog_excludes_remote_and_rechecks_identity"):
    assert token in recognition_search, token
for token in ("resolve_local_matches", "catalog.tracks(&keys, &read)", "catalog.recognition_local_matches",
              "catalog.recognition_local_track_is_current(key, &query)", "path.is_file()",
              "QueuePlacement::End", "play_selection(PlayRequest::track(key, placement))",
              "panel.result_generation.get() != generation", "drag_preview_texture"):
    assert token in recognition_panel, token
assert "run_filter library freequency_recognition_local_" in test_runner
assert pt[(None, "Add to queue")][1] == ["Adicionar à fila"]
print("PASS: CP32-F2 exact local-only recognition matching, duplicate rejection, explicit revalidated playback/queue, cached artwork; native checks pending.")

# CP32-F3: local metadata-only history, cancellation and a single success timer.
recognition_settings = read("crates/rufin-core/src/settings/app.rs")
for token in ("pub struct FreequencyDiscovery", "FREEQUENCY_DISCOVERY_LIMIT: usize = 50",
              "FREEQUENCY_RECOGNITION_CLOSE_OPTIONS", "self.history.truncate(FREEQUENCY_DISCOVERY_LIMIT)",
              "freequency_recognition_history_is_bounded_deduplicated_and_newest_first",
              "freequency_recognition_history_migrates_defaults_and_sanitizes"):
    assert token in recognition_settings, token
history_fields = recognition_settings.split("pub struct FreequencyDiscovery {", 1)[1].split("}", 1)[0]
for token in ("pub title: String", "pub artist: String", "pub album: String"):
    assert token in history_fields, token
for token in ("uri", "key", "path", "audio", "source"):
    assert token not in history_fields, token
settings_file = read("crates/rufin-core/src/settings/file.rs")
assert '"/freequency_recognition"' in settings_file
assert "freequency_recognition_history_stays_in_local_state" in settings_file
assert "run_filter rufin-core freequency_recognition_history_" in test_runner
for token in ("fn open_history", "fn show_history", "fn remove_close_timer", "timer.remove()",
              "panel.close_timer.borrow_mut().take()", "panel.result_generation.get() == generation",
              "panel.pinned.set(pin.is_active())", "panel.hovered.set(true)", "panel.hovered.set(false)",
              "settings.no_third_parties() && settings.freequency_recognition.remember(discoveries)",
              "LocalRecognitionResult::unavailable(), true", "panel.stop_auto_close()",
              "freequency_recognition_dock_auto_close_requires_live_unpinned_success",
              "Confirm clearing discovery history"):
    assert token in recognition_panel, token
assert "shell.recognition_history()" in nav
assert "recognition_panel::RecognitionState::open_history(self)" in tray_lifecycle
assert pt[(None, "Discovery history")][1] == ["Histórico de descobertas"]
assert pt[(None, "Keep open")][1] == ["Manter aberto"]
print("PASS: CP32-F3 bounded local recognition history, shared secondary access, temporary pin and cancellable success-only auto-close; native checks pending.")

# CP32-G1: live transport status without fabricated position, using existing controls.
radio_bottom = read("crates/ui/src/player/bottom.rs")
for token in ("radio_status_message", "radio_stream_details", "media.live.is_some()",
              'progress_stack.add_named(&radio_status, Some("radio-status"))',
              "let can_seek = !live", "controls.elapsed.set_visible(false)",
              "controls.duration.set_visible(false)", "app.source_play_pause()",
              "freequency_radio_mode_uses_observed_state_and_real_stream_details"):
    assert token in radio_bottom, token
assert "run_filter ui freequency_radio_mode_" in test_runner
assert "label.freequency-radio-status" in css
for string in ("Connecting to radio", "Buffering radio", "Radio stopped"):
    assert pt[(None, string)][1][0]
assert "svg" in read("resources/icons/hicolor/scalable/actions/rufin-media-playback-stop-symbolic.svg")
print("PASS: CP32-G1 observed live source status, no fake seek, native stop and existing docks; Windows checks pending.")


# CP32-G2A: station favorites and conditional local skip share existing radio transport.
radio_core = read("crates/rufin-core/src/stations.rs")
radio_ui = read("crates/ui/src/library/radio.rs")
radio_owner = read("crates/rufin-core/src/playback.rs")
radio_state = read("crates/rufin-core/src/playback/state.rs")
for token in ("fn favorite_neighbor", "seen.insert(identity.clone())",
              "pub async fn saved_favorite_identity", "step_station_if_current(expected",
              "freequency_radio_favorite_navigation_uses_distinct_saved_stations_in_order"):
    assert token in radio_core, token
assert "player.can_step_station(&expected)" in radio_owner
assert "self.current_run() == expected.run" in radio_state
assert "pub(super) fn can_step_station" in radio_state
for token in ("source_play_pause", "source_step", "radio_step_pending.replace(true)",
              "stations::step_favorite", "stations::saved_favorite_identity",
              "shell.current_radio_id().as_ref() != Some(&expected)"):
    assert token in radio_ui, token
assert "self.toggle_current_station_favorite(id)" in read("crates/ui/src/favorites.rs")
assert "app.source_step(next)" in radio_bottom and "radio_step_allowed" in radio_bottom
assert "shell.source_step(false)" in read("crates/ui/src/shell/shell/actions.rs")
assert "run_filter rufin-core freequency_radio_favorite_navigation_" in test_runner
assert pt[(None, "Previous favorite station")][1] == ["Estação favorita anterior"]
assert pt[(None, "Next favorite station")][1] == ["Próxima estação favorita"]
print("PASS: CP32-G2A saved station favorites, distinct ordered local navigation, actor guard and shared transport shortcuts; queue preservation and Windows checks pending.")

# CP32-G2B1: preserve music in the existing bounded queue history when tuning radio.
queue_store = read("crates/library/src/queue.rs")
queue_sequence = read("crates/rufin-core/src/playback/queue.rs")
queue_tests = read("crates/rufin-core/src/playback/queue_tests.rs")
for token in ("pub station_tune: bool", "if update.station_tune",
              "retire_queue_on(connection, into_station)", "t.media_uri NOT GLOB 'rufin:station/*'",
              "protected != Some(queue)", "queue_key IS NOT ?3",
              "QUEUE_HISTORY_LIMIT - reserved"):
    assert token in queue_store, token
assert "library::station_stream(&row.track.media_uri).is_some()" in queue_sequence
assert "station_tune," in queue_sequence
for name in ("unplayed_music_survives_history_limit_and_restart",
             "transition_survives_coalesced_append", "direct_save_and_ordinary_replacement"):
    assert f"fn freequency_radio_queue_{name}" in queue_tests, name
assert "run_filter rufin-core freequency_radio_queue_" in test_runner
print("PASS: CP32-G2B1 radio transition preserves musical queue in bounded history; native restoration and Windows checks pending.")

# CP32-G2B2: local radio history return, guarded adoption and transactional consumption.
continuation = read("crates/rufin-core/src/playback/continuation.rs")
history = read("crates/rufin-core/src/queue_history.rs")
assert "restore_station_history(expected, revision, key, queue, playing)" in history
assert "projection.view.queue.revision" in history
assert "prepare_adoption_stream(row, request, None).await?" in continuation
assert "active.restore_station_history(expected, revision, key, queue, stream, sound, playing)" in continuation
assert "self.sequence.revision() != revision" in radio_state
assert "self.sequence.consume_restored_history(key)" in radio_state
assert "pub restored_history: Option<i64>" in queue_store
assert "restored < queue" in queue_store
assert "freequency_radio_queue_history_consumed_only_with_replacement_saved" in queue_tests
assert "freequency_radio_queue_restore_rejects_stale_and_keeps_backend_and_position" in read("crates/rufin-core/src/playback/state_tests.rs")
assert pt[(None, "Playback changed before the queue could be restored")][1][0]
print("PASS: CP32-G2B2 guarded station-history return, same backend, saved repeat and transactional history consumption; native checks pending.")

# Radio page and manual metadata identification reuse the station catalog and existing dock.
radio_template = read("crates/ui/resources/routes/radio.ui")
for identifier in ("saved_tab", "favorite_filter", "discover_tab", "history_tab", "genre_filter", "on_air_recognition"):
    assert f'id="{identifier}"' in radio_template
for token in ("fn station_matches", "fn apply_filter", "fn reread_history", "stations::station_history",
              "stations::replay_station_history", "freequency_radio_page_search_and_exact_genre_use_station_metadata"):
    assert token in radio_ui, token
assert "catalog.track_media_uris(&keys)" in radio_core
assert "pub async fn replay_station_history" in radio_core
assert "freequency_radio_page_" in test_runner
assert "fn radio_announcement" in recognition_panel
assert "live.announced" in recognition_panel
assert "radio_announcement(&shell) != announced" in recognition_panel
assert "identify_radio_music" in radio_ui
for name in ("My stations", "Discover stations", "All genres", "Song announced by the station (metadata)"):
    assert pt[(None, name)][1][0]
print("PASS: Radio tabs, real genre metadata/search, existing station history and explicit announced-song matching; capture, country/language and native checks pending.")

# CP32-H3B: new presentation only; preserve one draft and existing guards.
import xml.etree.ElementTree as ET

editor_ui = ET.fromstring(read("crates/ui/resources/preferences/dialogs/metadata.ui"))
stack = editor_ui.find(".//object[@id='editor_pages']")
assert stack is not None
pages = [
    (page.findtext("property[@name='name']"), page.findtext("property[@name='title']"))
    for page in stack.findall("./child/object[@class='GtkStackPage']")
]
assert pages == [
    ("tags", "General"), ("details", "Details"), ("catalog", "Cataloging"),
    ("artwork", "Covers"), ("lyrics", "Lyrics"), ("file", "File"),
]
ids = [obj.attrib["id"] for obj in editor_ui.iter("object") if "id" in obj.attrib]
assert len(ids) == len(set(ids))
for label, translation in (("General", "Geral"), ("Details", "Detalhes"),
                           ("Cataloging", "Catalogação"), ("Covers", "Capas"),
                           ("Lyrics", "Letras"), ("File", "Arquivo")):
    assert pt[(None, label)][1] == [translation]
editor = read("crates/ui/src/editors/metadata.rs")
for host in ("fields", "detail_fields", "catalog_fields"):
    assert f"=> &{host}," in editor
assert editor.count("host.append(&row.group)") == 1
assert "append_draft_fields(&model, &mut entries, &mut locked)" in editor
assert "editor.artwork_page.set_visible(single)" in editor
assert "editor.lyrics_page.set_visible(single && track)" in editor
assert "editor.file_page.set_visible(single && track)" in editor
assert "editor.page_switcher_host.set_visible(details || catalog || single)" in editor
assert "editor_changed.model().set_field(field.clone(), text)" in editor
assert "model.prepare_save().await?" in editor and "model.save().await?" in editor
file_pane = read("crates/ui/src/editors/metadata/file.rs")
assert 'Some("file")' in file_pane and "model.file_details().await" in file_pane
assert "Arc::ptr_eq(&editor.model(), &model)" in file_pane
assert "task.abort()" in file_pane and "self.file.reset()" in editor
assert "set_field(" not in file_pane and ".save(" not in file_pane
core_editor = read("crates/rufin-core/src/metadata/editor.rs")
assert "scope.indices.len() != 1" in core_editor and "scope.batch.uri(scope.indices[0])" in core_editor
assert "super::details::editor_file_details" in core_editor
details = read("crates/rufin-core/src/metadata/details.rs")
assert "track_audio_section(&track)" in details and "file_size(catalog, track.track_key).await?" in details
assert "run_filter ui freequency_metadata_pages_" in read("scripts/freequency/test-release-windows.sh")
print("PASS: CP32-H3B six metadata tabs, shared draft/batch operations, selected-track read-only file facts and stale-result guards; native checks pending.")

# CP32-H3C: same dialog close policy for individual and full batch; do not
# lose invalid lyrics, pending artwork or changes staged outside the selection.
close_policy = read("crates/ui/src/editors/metadata/close.rs")
batch_editor = read("crates/ui/src/editors/metadata/batch.rs")
discard = editor_ui.find(".//object[@id='discard_changes']")
assert discard is not None
assert discard.findtext("property[@name='default-response']") == "keep"
assert discard.findtext("property[@name='close-response']") == "keep"
assert discard.find("responses/response[@id='discard']").attrib["appearance"] == "destructive"
assert editor_ui.find(".//object[@id='save_state']") is not None
assert "dialog.set_can_close(false)" in close_policy
assert "connect_close_attempt" in close_policy and 'response == "discard"' in close_policy
assert "state() != Decision::Wait" in close_policy and "confirming.get()" in close_policy
assert "close::install(&dialog" in editor and "close::install(&batch_dialog" in batch_editor
assert "editor.save_state.set_visible(dirty)" in editor
assert "!self.lyrics.valid() || self.artwork.pending()" in editor
assert "self.finished_commit.get()" in editor
assert "Arc::ptr_eq(&editor.model(), &model)" in editor
assert "self.batch.has_changes()" in batch_editor
assert "self.switching.get() || self.opening_lookup.get()" in batch_editor
assert "self.restore_active_scope()" in batch_editor
assert "previous.stage_changes().await?" in batch_editor
assert "view.restore_selection(&selected)" in batch_editor
assert "run_filter ui freequency_metadata_close_" in read("scripts/freequency/test-release-windows.sh")
for label in ("The metadata changes have not been saved.", "Unsaved changes",
              "Correct the lyrics or finish selecting artwork before continuing."):
    assert pt[(None, label)][1][0]
print("PASS: CP32-H3C close/discard policy, live draft status, entire batch protection, guarded scope changes and undo; GTK/Windows checks pending.")

# CP32-H3D: original target header, shared still artwork, catalog-only format.
target = editor_ui.find(".//object[@id='editor_content']/child/object[@id='target_header']")
assert target is not None
identity = read("crates/ui/src/editors/metadata/identity.rs")
artwork_editor = read("crates/ui/src/editors/metadata/artwork.rs")
assert "identity::refresh(&editor)" in editor and "identity::refresh(self)" in editor
assert "let fields = &model.draft.fields" in identity and "!field.mixed" in identity
assert "if count > 1" in identity and "if count != 1 || kind != SourceEntityKind::Track" in identity
assert "self.cover.set_texture_if_current(generation, texture)" in identity
assert "editor.identity.cover.bind_missing()" in identity
assert "editor.identity.show_artwork(texture.clone())" in artwork_editor
assert "load_current_artwork" not in identity and "texture_from_image" not in identity
assert "Arc::ptr_eq(&editor.model(), &model)" in identity
assert "task.abort()" in identity and "editor.artwork.selection_sequence.get() == sequence" in artwork_editor
assert "model.selected_track_format().await" in identity
format_reader = details.split("pub(super) async fn editor_track_format(", 1)[1].split("pub(super) async fn editor_file_details(", 1)[0]
assert "catalog.track(uri, &cancel).await?" in format_reader
assert "file_size(" not in format_reader and "append_track_file_origin(" not in format_reader
assert core_editor.count("let uri = self.selected_track_uri()?;") == 2
assert "run_filter ui freequency_metadata_identity_" in read("scripts/freequency/test-release-windows.sh")
print("PASS: CP32-H3D fixed original target identity, single-track format, shared artwork, scope and stale-result guards; native checks pending.")

# CP32-H3E: same original buffer for textual timing; advisory line diagnostics.
timing = read("crates/ui/src/editors/metadata/lyrics_timing.rs")
lyrics_widget = read("crates/ui/src/widgets/lyrics_editor.rs")
assert "super::lyrics_timing::mount(&tabs, &editor)" in desktop_lyrics
assert 'tabs.add_titled(&page, Some("timing"), &tr("Timing"))' in timing
assert "gtk::TextView::with_buffer(&buffer)" in timing
assert "let buffer = editor.view.buffer()" in timing
assert "editor.mount_timing_controls(&page)" in timing
assert "self.content.remove(&self.offset_controls)" in lyrics_widget
assert "host.append(&self.offset_controls)" in lyrics_widget
assert "view.buffer().undo()" in timing and "view.buffer().redo()" in timing
assert "view.set_editable(original.is_editable())" in timing
assert "buffer.begin_irreversible_action()" in lyrics_widget
assert "buffer.end_irreversible_action()" in lyrics_widget
assert 'tabs.visible_child_name().as_deref() != Some("timing")' in timing
assert "rufin_core::lyrics::parse_lyrics_time(time)" in timing
assert "time.len() <= 16" in timing
assert "warnings.duplicates += 1" in timing and "warnings.out_of_order += 1" in timing
assert "warnings.invalid += 1" in timing
assert "set_text(" not in timing.split("fn timing_warnings(", 1)[1].split("pub(super) struct TimingControls", 1)[0]
assert "editor.lyrics.translation_page.set_visible(supported)" in desktop_lyrics
assert "run_filter ui freequency_lyrics_timing_" in test_runner
assert pt[(None, "Duplicate timestamps: {duplicates} · Out of order: {order} · Invalid: {invalid}")][1][0]
print("PASS: CP32-H3E shared original timing draft and controls, advisory LRC validation, guarded undo/redo and source capabilities; native checks pending.")

# CP32-H3F: four lyric tabs, read-only original reference, local paired preview.
preview_ui = read("crates/ui/src/editors/metadata/lyrics_preview.rs")
preview_core = read("crates/rufin-core/src/metadata/lyrics_preview.rs")
assert "super::lyrics_preview::mount_comparison(&translation_page, &editor, &translation)" in desktop_lyrics
assert "super::lyrics_preview::mount_preview(&tabs, &editor, &translation)" in desktop_lyrics
assert 'tabs.add_titled(&page, Some("preview"), &tr("Preview"))' in preview_ui
assert 'gtk::TextView::with_buffer(buffer)' in preview_ui
assert "view.set_editable(false)" in preview_ui
assert "text_view(&original.view.buffer()" in preview_ui
assert "translation_column.append(&translation.content)" in preview_ui
assert "max-width: 440sp" in preview_ui
assert "self.preview_mode.set_selected(0)" in desktop_lyrics
assert "tab_scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Never)" in desktop_lyrics
assert 'tabs.visible_child_name().as_deref() != Some("preview")' in preview_ui
assert 'tr("Original"), tr("Translation"), tr("Bilingual")' in preview_ui
assert "lyrics_draft_preview(&text(&original), &text(&translation))" in preview_ui
assert "lyrics_from_edited_text(text)" in preview_core and "companion_lines(doc, translation_doc.as_ref())" in preview_core
assert "MAX_ESTIMATED_EXPANSION" in preview_core and "MAX_PREVIEW_LINES" in preview_core
assert "unpaired_translation" in preview_core and "content.translation_error" in preview_ui
assert "set_bilingual_lyrics(" not in preview_ui and "set_lyrics(" not in preview_ui
assert "freequency_local_lyrics_preview_" in preview_core
assert "freequency_local_lyrics_timestamp_overflow_is_rejected" in read("crates/lyrics/src/lyrics.rs")
for key in ("Preview", "Bilingual", "Translation unavailable; showing original.",
            "Unpaired lines are available in Translation mode.", "Lyrics are too large to preview here."):
    assert pt[(None, key)][1][0]
print("PASS: CP32-H3F local four-tab lyrics comparison and read-only bounded preview, shared parser and pairing, fallback and numeric overflow regression; native checks pending.")

# CP32-H3G: mark the cursor's line only from matching, seekable transport.
playback_owner = read("crates/rufin-core/src/playback.rs")
assert "pub fn selected_track_uri(&self)" in core_editor
assert "editor.playback.metadata_lyrics_position(model.selected_track_uri().ok()?)" in timing
assert "metadata_lyrics_target_matches(" in playback_owner
assert "target == media_uri && target == row_uri" in playback_owner
assert "active_run && !live && can_seek && duration > 0" in playback_owner
assert "TransportStatus::Playing | playback::TransportStatus::Paused" in playback_owner
mark_reader = playback_owner.split("pub fn metadata_lyrics_position(", 1)[1].split("fn metadata_lyrics_local_route(", 1)[0]
assert "self.updates.current()?" in mark_reader and "transport.position_millis.min(transport.duration_millis)" in mark_reader
assert "seek_millis(" not in mark_reader
assert "playback.updates.subscribe()" in timing and "self.page.connect_map(" in timing
assert "self.page.connect_unmap(" in timing and "task.abort()" in timing
assert "mark_position(&editor).filter(|_| view.is_editable() && view.is_sensitive())" in timing
assert "buffer.cursor_position()" in timing and "buffer.begin_user_action()" in timing
assert "buffer.end_user_action()" in timing and "buffer.place_cursor(&start)" in timing
assert 'tag.eq_ignore_ascii_case("[offset:")' in timing
assert "text.contains('<')" in timing and "words.trim_start().starts_with('[')" in timing
assert "self.lyrics.refresh_timing(self)" in editor
assert "self.playback.clone()" in batch_editor
assert "freequency_local_lyrics_timing_rejects_other_or_unseekable_transport" in playback_owner
assert "freequency_lyrics_timing_marks_only_plain_or_single_time_lines" in timing
assert pt[(None, "Play or pause the track being edited to mark its lyrics.")][1][0]
print("PASS: CP32-H3G exact selected-track transport guard, scoped playback events, cursor line marking, raw offset/rich timing protection and shared undo; native checks pending.")

# CP32-H3H: format recognition and exact-copy, no-clobber lyric export.
export_ui = read("crates/ui/src/editors/metadata/lyrics_export.rs")
export_core = read("crates/rufin-core/src/metadata/lyrics_export.rs")
lyrics_parser = read("crates/lyrics/src/lyrics.rs")
assert "pub fn lyrics_text_format(text: &str)" in lyrics_parser
assert "crate::ttml::is_ttml(text)" in lyrics_parser
assert "parse_lrc_timestamp(line).is_some() || lrc_markup_line(line)" in lyrics_parser
assert "super::lyrics_export::mount_format_header(&editor_host, &editor, &translation)" in desktop_lyrics
assert "editor.lyrics.original_export.connect(editor, &editor.lyrics.editor, false)" in desktop_lyrics
assert "editor.lyrics.translation_export.connect(editor, &editor.lyrics.translation, true)" in desktop_lyrics
assert "self.original_export.reset()" in desktop_lyrics and "self.translation_export.reset()" in desktop_lyrics
assert "model.selected_track_uri().is_err()" in export_ui
assert "Arc::ptr_eq(&editor.model(), &model)" in export_ui
assert "text(&view.buffer()) != draft" in export_ui and "view.is_editable()" in export_ui
assert "chooser.save_future(parent.as_ref()).await" in export_ui
assert "runtime.spawn_blocking" in export_ui and "export_lyrics_draft(&path, &draft)" in export_ui
assert "LOCAL_BILINGUAL_MAX_BYTES" in export_core and "eq_ignore_ascii_case(extension)" in export_core
assert "temp.write_all(text.as_bytes())" in export_core
assert "temp.persist_noclobber(path)" in export_core and "sync_all()" in export_core
assert "set_lyrics(" not in export_ui and "set_bilingual_lyrics(" not in export_ui
assert "freequency_local_lyrics_export_is_exact_and_never_overwrites" in export_core
assert "freequency_local_lyrics_export_format_preserves_syntax" in lyrics_parser
for key in ("Export the unsaved draft to a new file; existing files are not overwritten.",
            "The lyrics draft changed. Export it again.", "Use the .{format} filename extension.", "Lyrics exported"):
    assert pt[(None, key)][1][0]
print("PASS: CP32-H3H lyric draft syntax header, guarded local exact-copy export and no-clobber file publication; native checks pending.")

# CP32-H3I: panel entry uses one shared draft; playback controls are run guarded.
lyrics_panel = read("crates/ui/src/player/lyrics/panel.rs")
lyrics_view = read("crates/ui/src/player/lyrics/view.rs")
lyrics_search = read("crates/ui/src/player/lyrics/search.rs")
lyrics_pane_ui = read("crates/ui/resources/player/lyrics/pane.ui")
player_state = read("crates/rufin-core/src/playback/state.rs")
assert 'class="GtkMenuButton" id="edit_button"' in lyrics_pane_ui
assert "connect_metadata_edit_clicked" in lyrics_search and "present_lyrics_edit_dialog()" in lyrics_search
assert "shared_lyrics_target(current, &projection" in lyrics_panel
assert "current.id != selected" in lyrics_panel and "projected_media != &media_id" in lyrics_panel
for guard in ("current.live.is_some()", "current.row.track.access.cue_path.is_some()",
              "library::file_media_path(&current.id.media_uri).is_none()",
              "LyricsOrigin::Local | rufin_core::lyrics::LyricsOrigin::Native"):
    assert guard in lyrics_panel
assert "edit_target: Rc<RefCell<Option<playback::CurrentMediaId>>>" in lyrics_view
assert "self.edit_button.popdown()" in lyrics_view and "edit.popdown()" in lyrics_view
assert "present_metadata_dialog_on(shell, MetadataItemId::Track(media_uri), InitialPage::Lyrics, None)" in editor
assert "show_initial_page(&view.editor, self.initial_page.replace(InitialPage::General))" in batch_editor
control = playback_owner.split("pub fn metadata_lyrics_play_pause(", 1)[1].split("pub(crate) fn current_media(", 1)[0]
assert "active.post(move |player, sample|" in control and "player.view()" in control
assert "player.allows_metadata_lyrics_control()" in control and "owner.metadata_lyrics_local_route()" in control
assert "metadata_lyrics_run_matches(&id, &current.id, playing, transport.desired_playing)" in control
assert "metadata_lyrics_target_matches(" in control and "Command::Pause" in control and "Command::Play" in control
assert "Command::PlayPause" not in control and "self.send(" not in control
assert "self.external.is_none() && self.following.is_none()" in player_state
assert "freequency_local_lyrics_control_rejects_stale_run_and_intent" in playback_owner
assert "playing(&editor) != Some(expected_playing)" in timing
assert "editor.playback.metadata_lyrics_play_pause(target, expected_playing)" in timing
for key in ("Lyrics Editor 2.0", "Synchronization editor"):
    assert pt[(None, key)][1][0]
print("PASS: CP32-H3I shared local lyrics panel entry, retained timing editor, exact run and intent guard, local-only playback commands and PT-BR; native checks pending.")

# CP32-I1: physical folders reuse one sparse view and the adaptive collection grid.
folder_page = read("crates/ui/src/library/folders.rs")
folder_grid = read("crates/ui/src/library/folders/grid.rs")
folder_settings = read("crates/rufin-core/src/settings/layout.rs")
folder_runner = read("scripts/freequency/test-release-windows.sh")
assert "LibraryCollectionProjection::new(settings.clone(), build)" in folder_page
assert "Rows::over_view(" in folder_page and folder_page.count("Rows::over_view(") == 1
assert "selection.clone(), &settings.grid_fields" in folder_page
assert "collection.apply_settings(&settings)" in folder_page
assert "with_layout_cycle(layout_cycle)" in folder_page and "with_item_navigation(collection.item_navigation())" in folder_page
assert "activate_folder_row(&shell, &rows, position, row)" in folder_grid
assert "collection_grid(" in folder_grid and "Some(selection.upcast())" in folder_grid
assert "rows.ready(bound.0 as usize)" in folder_grid and "ready_row(&guard_rows, bound)" in folder_grid
shared_grid = read("crates/ui/src/library/grid_cells.rs")
assert "current.as_ref().filter(|row| ready(row))" in shared_grid
assert "middle_current.borrow().as_ref().filter(|row| middle_ready(row))" in shared_grid
assert "play_rows.play(shell, bound.0 as usize, placement, false)" in folder_grid
assert "present_view_row_menu" in folder_grid and "present_track_context_menu" in folder_grid
assert "open_rows.view()?.row_route(&bound.1)" in folder_grid
assert "cover.connect_static_texture_state" in folder_grid and "clear_artwork_tile(&self.cover)" in folder_grid
assert "folder.folder_key.is_none()" in folder_grid and "folder.summary.duration_millis > 0" in folder_grid
assert "std::fs" not in folder_grid and "read_dir(" not in folder_grid
assert "LIBRARY_LIST_LAYOUT_VERSION: u8 = 21" in folder_settings
assert "self.layout_version < 21 && key == LibraryListKey::Folders && self.grid_fields.is_empty()" in folder_settings
assert "self.layout_version < 20 && key == LibraryListKey::Playlists" in folder_settings
assert "freequency_folder_grid_migrates_only_old_empty_grid_fields" in folder_settings
assert "freequency_folder_grid_live_rows_do_not_invent_counts_or_duration" in folder_grid
assert "freequency_folder_grid_distinguishes_empty_and_unmatched_search" in folder_page
assert "run_filter ui freequency_folder_grid_" in folder_runner and "run_filter rufin-core freequency_folder_grid_" in folder_runner
print("PASS: CP32-I1 paged physical-folder grid/list, shared selection/search/actions, bounded artwork, known totals and guarded one-time preferences migration; native checks pending.")

# CP32-I2: evidence-only current-folder status, using the existing source notices.
import sqlite3
folder_status_core = read("crates/rufin-core/src/source/folders.rs")
folder_inventory = read("crates/library/src/local.rs")
folder_events = read("crates/ui/src/shell/shell/events.rs")
folder_mount = read("crates/ui/src/widgets/mounted_route.rs")
assert "file_folder_indexed(selected.source_key, path, cancellation)" in folder_status_core
assert "folder_status" in folder_page and "SelectedLibrary::same(" in folder_page
assert "unavailable && rows.is_empty()" in folder_page and '.with_source_status(status_update)' in folder_page
assert folder_events.count("shell.refresh_mounted_source_status();") == 2
assert "source_status: Option<MountedRouteResume>" in folder_mount
assert "configured.selected_source_id.as_ref() != Some(&selected.source_id)" in folder_status_core
assert "freequency_folder_status_is_scoped_and_preserves_index_evidence" in folder_status_core
assert "run_filter rufin-core freequency_folder_status_" in folder_runner
sql = folder_inventory.split('"SELECT EXISTS(SELECT 1 FROM files WHERE source_key=?1 AND path=?2 AND kind=\'directory\')', 1)[1].split('"', 1)[0]
sql = "SELECT EXISTS(SELECT 1 FROM files WHERE source_key=?1 AND path=?2 AND kind='directory')" + sql
with sqlite3.connect(":memory:") as db:
    db.execute("CREATE TABLE files (source_key INTEGER, path TEXT, kind TEXT, UNIQUE(source_key,path))")
    db.executemany("INSERT INTO files VALUES(?,?,?)", [
        (1, "/Music/Empty", "directory"), (1, "/Music/Artist/song.flac", "file"),
        (1, "/Music2/Other/song.flac", "file"), (2, "/Music/Foreign/song.flac", "file"),
        (1, "/Music/Track.flac", "file"), (1, "smb://host/Share/Album/song.flac", "file"),
    ])
    for path, expected in [("/Music/Empty", True), ("/Music/Artist", True),
                           ("/Music2", True), ("/Music", True), ("/Music/Foreign", False),
                           ("/Music/Art", False), ("/Mus", False), ("/Music/Track.flac", False),
                           ("smb://host/Share/Album", True), ("smb://host/Share/Al", False)]:
        assert bool(db.execute(sql, (1, path, path.rstrip("/") + "/")).fetchone()[0]) == expected, path
print("PASS: CP32-I2 exact catalog folder evidence, scoped status and non-destructive unavailable presentation; 10 SQLite cases passed, native checks pending.")

# CP32-I3: bounded local folder navigation and active path on the shared view.
folder_memory = read("crates/rufin-core/src/settings/app.rs")
folder_local_state = read("crates/rufin-core/src/settings/file.rs")
folder_routes = read("crates/ui/src/shell/shell/route.rs")
folder_sidebar = read("crates/ui/src/shell/shell/navigation.rs")
folder_startup = read("crates/ui/src/shell/shell/startup.rs")
assert "pub folder_navigation: FolderNavigationMemory" in folder_memory
assert "saved.scope.as_deref() == scope" in folder_memory and "&saved.source == source" in folder_memory
assert "self.paths.truncate(Self::MAX_SCOPES)" in folder_memory and '"/folder_navigation"' in folder_local_state
assert "settings.application.private_mode" in folder_page and "read.view.folder_index().is_some()" in folder_page
assert "SelectedLibrary::same(Some(selected), self.selected_library().as_deref(), true)" in folder_page
assert "shell.navigate(shell.remembered_folder_route());" in folder_sidebar
assert "self.remembered_folder_route()" in folder_startup and "RouteStack::new(remembered)" in folder_startup
assert "folder_scope_reset" in folder_events and "a.music_folder_object_id != b.music_folder_object_id" in folder_events
assert "reset_folder_scope(route)" in folder_events and "self.back.retain(|route| !matches!(route, Route::Folders" in folder_routes
assert 'msgid("Back to folder roots")' in folder_routes
folder_tree = read("crates/ui/src/library/folders/tree.rs")
assert "tree::FolderTree::new" in folder_page and "folder_presentation_settings" in folder_page
assert "list.layout = LibraryLayout::Row;" in folder_page and "toolbar.set_layout_control_visible(!active)" in folder_page
assert "self.active_path.get(path.len())" in folder_tree and "child_path.push(child.clone())" in folder_tree
assert "Rows::over_view(" in folder_page and folder_page.count("Rows::over_view(") == 1
assert "freequency_folder_navigation_tree_does_not_overwrite_grid_layout" in folder_page
assert "freequency_folder_navigation_is_scoped_and_root_is_explicit" in folder_memory
assert "freequency_folder_navigation_stays_in_local_state" in folder_local_state
assert "run_filter rufin-core freequency_folder_navigation_" in folder_runner and "run_filter ui freequency_folder_navigation_" in folder_runner
print("PASS: CP32-I3 active folder path, bounded local source/root path memory, explicit root recovery and guarded restore; native checks pending.")

# CP32-I4: exact-scope physical folder actions reuse Saved, playback, playlist and metadata.
folder_saved = read("crates/rufin-core/src/saved.rs")
folder_media = read("crates/ui/src/menus/media_menus.rs")
folder_payload = read("crates/ui/src/widgets/media_drag.rs")
folder_connect = read("crates/rufin-core/src/connect/records.rs")
folder_web = read("crates/web/src/pins.rs")
folder_settings_sidebar = read("crates/rufin-core/src/settings/sidebar.rs")
assert "physical_folder(selected: &crate::runtime::SelectedLibrary, route: &Route)" in folder_saved
assert "folder_scope: selected.music_folder_object_id.clone()" in folder_saved
assert "path.iter().map(|entry| &entry.id).eq(other.iter().map(|entry| &entry.id))" in folder_saved
assert "list.matching_folder_pin(&self.pins).is_some()" in folder_settings_sidebar
assert "list.folder_scope_matches(self.products.source.selected_library().as_ref())" in folder_sidebar
assert "view.list.folder_scope.clone()" in folder_web
assert "is_physical_folder_pin(pin)" in folder_connect and "shared.insert(index.min(shared.len()), local.clone())" in folder_connect
assert "row_surface_with_scope" in folder_media and "Some(&selected))" in folder_media
assert "let selected = folder_scope?.clone()" in folder_media
assert "source.play_target(&target, Some(&selected), placement, shuffled" in folder_media
assert "source.target_selection(target, Some(selected), scope" in folder_payload
assert "MediaDragSource::ScopedFolder" in folder_media and "present_track_metadata_dialog(&shell, selection)" in folder_media
assert "local_folder_uri" in folder_media and "open_folder_uri(&window, &uri)" in folder_media
assert "path.components().any(|part| part == std::path::Component::ParentDir)" in folder_status_core
assert "source.refresh_source(source_id, false).await" in folder_media
assert "row_folder_index(folder)" in folder_page and "FolderIndex::Unknown" in folder_status_core
assert "previous_row_notices" in folder_page and "self.status.set_visible(status.is_some())" in folder_grid
assert "freequency_folder_shortcut_identity_is_exact_and_names_can_change" in folder_saved
assert "freequency_folder_shortcut_paths_are_not_shared_and_local_pins_survive_sync" in folder_connect
assert "run_filter rufin-core freequency_folder_shortcut_" in folder_runner
print("PASS: CP32-I4 scoped folder actions and Saved shortcuts, local-only Connect projection, native path guard and evidence-only row status; native checks pending.")

# CP32-I5: explicit non-recursive playback and non-replacing native import.
folder_view = read("crates/rufin-core/src/view.rs")
folder_source = read("crates/rufin-core/src/source/mod.rs")
assert "pub async fn play_folder_direct(" in folder_view
direct_play = folder_view.split("pub async fn play_folder_direct(", 1)[1].split("pub async fn play_route(", 1)[0]
assert "projection.direct_collection(selected.source_key)" in direct_play
assert "member_read(route, None, selected.here_only" in direct_play
assert "|direct-folder" in direct_play and "QueuePlacement::Replace { anchor_index: 0 }" in direct_play
assert "FolderWalk" not in direct_play
assert "matches!(self, Self::Live { .. }).then(|| self.collection(source))" in folder_status_core
assert "walk.selection(projection, tracks).await?" in folder_view
assert 'msgid("Play only this folder")' in folder_media and 'msgid("Shuffle only this folder")' in folder_media
assert "source.play_folder_direct(&route, &selected, shuffled" in folder_media
assert "select_folder_future(Some(&shell.chrome.window))" in folder_page
assert "source.add_external_local_folder(&selected, path).await" in folder_page
external_import = folder_source.split("pub async fn add_external_local_folder(", 1)[1].split("async fn add_local_roots(", 1)[0]
assert "SelectedLibrary::same" in external_import and "configuration.is_local()" in external_import
assert "tokio::task::spawn_blocking(move || append_external_root(roots, path))" in external_import
assert "self.configuration(&source_id).as_ref() != Some(&configuration)" in external_import
assert "self.edit_configured_source(SourceSettingsChange::Local" in external_import
assert "excluded_folders: None" in external_import and "place_root(" not in external_import
assert "root.starts_with(&path) || existing.starts_with(&canonical)" in folder_source
assert "roots.push(path);" in folder_source
assert "freequency_folder_playback_direct_members_exclude_children_and_cached_aggregates" in folder_status_core
assert "freequency_folder_import_preserves_existing_roots_and_rejects_overlap" in folder_source
assert "run_filter rufin-core freequency_folder_playback_" in folder_runner
assert "run_filter rufin-core freequency_folder_import_" in folder_runner
print("PASS: CP32-I5 explicit direct-member play, cached fallback refusal, recursive default preserved and non-replacing external local root import; native checks pending.")

# CP32-I6: bounded independent folder branches, reuse the folder projection, not a track model.
tree_read = folder_view.split("pub async fn folder_tree_children(", 1)[1].split("pub async fn play_folder_direct(", 1)[0]
assert "pub const FOLDER_TREE_PAGE_LIMIT: usize = 32" in folder_view
assert "limit.clamp(1, FOLDER_TREE_PAGE_LIMIT)" in tree_read
assert "projection.live_folders(&tracks.filter, tracks.descending)" in tree_read
assert "Read::Folders(FolderRead" in tree_read
assert "catalog.rows(&order, offset.min(end)..end, false, cancel)" in tree_read
assert "Read::Members" not in tree_read and "FolderWalk" not in tree_read
assert tree_read.count("!current() || cancel.is_cancelled()") == 2
assert "MAX_NODES: usize = 192" in folder_tree and "MAX_PENDING: usize = 4" in folder_tree
assert "MAX_EXPANSION_DEPTH: usize = 32" in folder_tree
assert "key.starts_with(path)" in folder_tree and "pending.cancel.cancel()" in folder_tree
assert "pending.id == id && !pending.cancel.is_cancelled()" in folder_tree
assert "path.contains(&child.id)" in folder_tree and "page.next.filter(|next| *next > previous)" in folder_tree
assert "branch.children.len() + branch.pending.as_ref().map_or" in folder_tree
assert "source.folder_tree_children(&path, &selected, offset, limit, &cancel)" in folder_tree
assert "tree.active.get() && tree.current(&shell)" in folder_tree
assert "tree.invalidate(); refresh();" in folder_page and "tree.source_status(); status_update();" in folder_page
assert "folder_tree.set_active(active)" in folder_page
assert "self.controls.borrow_mut().clear()" in folder_tree and "button.grab_focus()" in folder_tree
assert "freequency_folder_tree_siblings_expand_and_cancel_independently" in folder_tree
assert "freequency_folder_tree_pages_bound_concurrency_and_reject_cycles" in folder_tree
assert "freequency_folder_tree_budget_releases_on_collapse_and_retry" in folder_tree
assert "run_filter ui freequency_folder_tree_" in folder_runner
print("PASS: CP32-I6 bounded independent sibling expansion, folder-only paging, scoped cancellation and active path preservation; native checks pending.")

# CP32-J1: ensure folder routes are typed and never rebound across scope.
folder_browser = read("crates/web/src/browser.rs")
folder_page = read("crates/web/src/page.rs")
folder_js = read("web/folder-scope.js")
folder_pins_js = read("web/pins.js")
folder_library_js = read("web/library.js")
assert "let route = entry.root_route?;" in folder_browser
assert 'expect("navigation route")' not in folder_browser
assert 'Route::Folders { .. } => "Folders"' in folder_page
assert "path: path[..path.len() - 1].to_vec()" in folder_page
assert "samePhysicalFolderPage(item.page, opened)" in folder_pins_js
assert "folder ? [pinAction(item.pin)]" in folder_pins_js
assert "reopenInScope(opened, state.source, state.selectedLibrary)" in folder_library_js
assert 'return { route: navigationRoute("Folders"), ...scope };' in folder_js
folder_core = read("crates/rufin-core/src/source/folders.rs")
assert folder_core.index("!file_folder_within_scope(id, root)") < folder_core.index("if !selected.here_only")
assert "freequency_folder_shortcut_rejects_paths_outside_selected_root" in folder_core
assert "run_filter web freequency_folder_web_navigation_" in folder_runner
assert "freequency_folder_web_navigation_preserves_typed_root_and_scope" in folder_page
print("PASS: CP32-J1 typed web folder routes and scoped folder navigation/pins; native checks pending.")

# CP32-J2: local verified builds match CI gates and cannot accept stale installers.
local_builder = read("scripts/freequency/build-windows.sh")
assert "check_candidate()" in local_builder and "git status --porcelain --untracked-files=normal" in local_builder
assert 'set "VERIFY=--verify"' in read("Compilar-Windows.cmd")
assert "--compile-only" in read("Compilar-Windows.cmd")
gate_start = local_builder.index("python3 scripts/freequency/validate-source.py")
gate_end = local_builder.index("time cmake --preset")
for gate in ("validate-stage-030.py", "validate-release-060.py", "msgfmt --check --check-format",
             "bash scripts/freequency/test-release-windows.sh", "bash scripts/freequency/audit-windows-dependencies.sh"):
    assert gate_start < local_builder.index(gate, gate_start) < gate_end
assert 'mktemp -d "$ROOT/dist/.build-XXXXXX"' in local_builder
assert '"-DRUFIN_ARTIFACT_DIR:PATH=$RUFIN_ARTIFACT_ROOT"' in local_builder
assert local_builder.index('[[ -s "$stage/$name" ]]') < local_builder.index('mv -f -- "$stage/$name"')
assert local_builder.index('sha256sum -c "$name.sha256"') < local_builder.index('mv -f -- "$stage/$name"')
assert "/dist/" in read(".gitignore")
assert "test_existing_installer_does_not_count_as_new_output" in read("scripts/freequency/test-build-windows-flow.py")
print("PASS: CP32-J2 local same-commit gate and isolated fresh installer output; native build pending.")

# 0.6.1 CP02-A: presentation memory follows explicit gestures, not resize/map.
dock_memory = read("crates/rufin-core/src/settings/layout.rs")
assert "pub dock_instruments: DockInstrumentMemory" in dock_memory
assert "Self::Compact | Self::Expanded => Self::Closed" in dock_memory
assert "Self::Closed => Self::Compact" in dock_memory
assert "freequency_panel_memory_instruments_round_trip_as_local_state" in read("crates/rufin-core/src/settings/file.rs")
assert '"/layout/dock_instruments"' in read("crates/rufin-core/src/settings/file.rs")
assert "shell.settings.current.borrow().layout.dock_instruments" in dock
assert "shell.settings.update_app_settings(\"dock instrument mode\"" in bottom
assert "FREEQUENCY_DOCK_EXPANDED_HEIGHT" not in bottom
assert ".freequency-desktop-dock button.freequency-dock-toggle {" in css
assert ".freequency-local-output-button.active-toggle" in css
assert "local-output-selected" not in read("crates/ui/src/player/outputs.rs")
print("PASS: CP02-A independent local instrument memory, explicit compact reopening, constant requested dock height and open-output highlighting; Windows interaction pending.")

# CP01-C2: unified window access and first standalone contextual controls.
import xml.etree.ElementTree as ET
topbar_xml = ET.fromstring(read("crates/ui/resources/shell/topbar.ui"))
window_buttons = ["minimize_window", "fullscreen_toggle", "close_window"]
groups = [
    [child.find("object").get("id") for child in box.findall("child") if child.find("object") is not None]
    for box in topbar_xml.iter("object") if box.get("class") == "GtkBox"
]
assert window_buttons in groups
topbar_code = read("crates/ui/src/shell/shell/topbar.rs")
assert "header.set_show_title_buttons(false);" in topbar_code
assert "fullscreen_toggle.set_sensitive(true);" in topbar_code
assert 'window.lookup_action("window-primary-mode")' in topbar_code
assert 'window.set_resizable(false)' in topbar_code and 'window.set_resizable(resizable)' in topbar_code
assert 'win.toggle-fullscreen' not in ET.tostring(topbar_xml.find(".//object[@id='fullscreen_toggle']"), encoding="unicode")
assert "window.close();" in topbar_code and "window.minimize();" in topbar_code
assert "Mode::ALL" in topbar_code and "menu.append_fixed_choice" in topbar_code
assert '("fullscreen", "borderless")' not in window_state
assert 'pub(super) const ALL: [Self; 3]' in window_state
assert "freequency_window_fullscreen_three_nonredundant_display_modes" in window_state
assert 'Some(glib::VariantTy::STRING)' in window_actions
assert 'Mode::current(window.is_fullscreen(), window.is_maximized())' in window_actions
assert 'window.unfullscreen();' in window_actions
assert 'restore_maximized.borrow_mut().request_exit_to(maximized)' in window_actions
assert 'escape.set_propagation_phase(gtk::PropagationPhase::Bubble);' in window_actions
assert 'gtk::gdk::Key::Escape' in window_actions
assert 'topbar.bind_window_controls(&window);' in read("crates/ui/src/shell/shell/build.rs")
assert 'install_control_context_menu(&self.fullscreen_toggle' in topbar_code
controls_context = read("crates/ui/src/widgets/interactions.rs")
assert "install_context_menu_openers(target, Rc::clone(&open));" in controls_context
assert "control_context_menu_key(key, state)" in controls_context
assert "run_filter ui freequency_control_context_menu_" in read("scripts/freequency/test-release-windows.sh")
instrument_context = bottom.split("// Shared secondary interaction:", 1)[1].split("for (equalizer, button) in [", 2)[1]
assert "player.update_dock_mode(equalizer, |_| mode);" in instrument_context
assert "DockInstrumentMode::Expanded" in instrument_context and "DockInstrumentMode::Closed" in instrument_context
assert "set_eq" not in instrument_context and "apply_user_volume" not in instrument_context
for msg, translated in {
    "Normal window": "Janela normal",
    "Maximized window": "Maximizada",
    "Fullscreen (borderless)": "Tela cheia (sem bordas)",
    "Minimize window": "Minimizar janela",
    "Maximize window": "Maximizar janela",
    "Expanded": "Expandido",
}.items():
    assert pt[(None, msg)][1] == [translated]
print("PASS: Windows three-control topbar, native three-mode selection, shared contextual keyboard access and independent instrument view selection; native/visual validation pending.")

# CP02-B1: compact EQ shortcuts project the real per-output preset identities.
# The core continues to own processing, saved curves and drafts.
for token in ("const DOCK_PRESET_ORDER", "fn shortcut_indices(", "fn shortcut_selection(",
              "if view.modified { None } else { view.preset_id.as_deref() }",
              "editor.refresh_shortcuts(&editor.view.borrow());",
              "shortcut_indices(entries.len(), selected_index, shortcuts.width.get())",
              '"preset-selected", chosen && view.enabled',
              '"preset-bypassed", chosen && !view.enabled',
              "owner.select_equalizer_preset(output, preset).await",
              "self.fader_row.set_visible(classic);",
              "self.restore_preset.set_visible(self.dock || can_restore);"):
    assert token in eq, token
assert "shortcut_indices(7, Some(6), 102)" in eq
assert "run_filter ui freequency_dock_" in test_runner
for name in ("treble", "vocal", "rock", "pop", "more"):
    ET.fromstring(read(f"resources/icons/hicolor/scalable/actions/freequency-eq-{name}-symbolic.svg"))
for msg in ("EQ", "More presets", "Restore original preset"):
    assert pt[(None, msg)][1] and all(pt[(None, msg)][1])
print("PASS: CP02-B1 compact preset shortcut projection, adaptive overflow, bypass styling, original preset restoration and real profile identity; native validation pending.")

# CP02-B2 replaces the mutually-exclusive presentation with complementary
# projections. Verify geometry, one analysis owner and the native migration
# hooks without pretending that a source check is live GTK validation.
for token in (
    "requested.without(compact).union(requested.intersection(remembered_expanded))",
    "let float_compact = expanded && !compact;",
    "player.dock_detail_requested.set(panels.intersection(remembered));",
    "player.dock_details[1].append(&detail);",
    "body.append(host);", "slot.add_overlay(host);",
    "host.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Never);",
    'instrument.add_css_class("freequency-dock-space-suspended");',
    "let required = super::dock_layout::FRAME + detail_min + compact_min",
    "fn place_dock_spectrum(", "target.append(spectrum);", "target.prepend(spectrum);",
    "struct DockPeakHold", "fn freequency_dock_peak_hold_uses_real_channels_and_resets_on_route_change()",
    "owner.current_meter_snapshot()", "readout.borrow_mut().sample(output, current, maximum, route_changed)",
    "clear_hold.borrow_mut().reset();",
):
    assert token in bottom, token
assert "content.append(&detail_title);" in eq and "root.append(&host);" in eq
assert "let (root, _, refresh, detail) = QuickEditor::build(shell, expand, None, &more, Some(&more));" in eq
assert "fn freequency_dock_dual_level_budget_keeps_compact_in_short_windows()" in quad_layout
for msg in ("Current peak", "Held peak", "Reset peaks", "CLIP",
            "Peak reached 0 dBFS; not a true-peak measurement"):
    assert pt[(None, msg)][1] and all(pt[(None, msg)][1])
print("PASS: CP02-B2 complementary instruments, shared spectrum relocation, symmetric allocation, retained real channel peaks and non-scrolling detail budget; Windows layout and playback tests pending.")

# CP02-B3A: a decorative, non-interactive frame, not duplicate transport controls.
for token in (
    'transport_cluster.set_can_target(false);',
    'transport_cluster.set_focusable(false);',
    'let grouped = dock && desktop;',
    'player.play_button.set_size_request(play_width, play);',
    'player.play_ring.set_size_request(play_width, play);',
    'fn freequency_dock_transport_frame_keeps_neighbors_and_progress_clear()',
    'set_margin_bottom(if floating && !overlay',
):
    assert token in bottom, token
assert bottom.index('transport_buttons.put(&transport_cluster') < bottom.index('&dj_button,\n        BOTTOM_PLAYER_TRANSPORT_WIDTH')
ring = (ROOT / "crates/ui/src/player/refill_ring.rs").read_text(encoding="utf-8")
assert "if width > height" in ring and "cr.set_dash" in ring
print("PASS: CP02-B3A shared desktop transport frame, rectangular accent and refill outline, unchanged row budget and library bottom attachment (source checks only).")

# CP02-B3B: local shortcut preferences and one real-signal meter projection.
for token in ("fn ordered_shortcuts(", "fn shortcut_preferences_page(", "fn populate_shortcut_preferences(",
              'settings.layout.dock_eq_shortcuts = order;', "self.refresh_shortcuts(&self.view.borrow());",
              "fn freequency_dock_preset_shortcut_order_preserves_explicit_choices()",
              "selected.is_none_or(|id| items.iter().any(|item| item.id == id))"):
    assert token in eq, token
assert '"/layout/dock_eq_shortcuts"' in read("crates/rufin-core/src/settings/file.rs")
assert "pub dock_eq_shortcuts: Option<Vec<String>>" in read("crates/rufin-core/src/settings/layout.rs")
for token in ("const DOCK_METER_SEGMENTS: usize = 30;", "fn dock_meter_segment_fraction(",
              "draw_dock_peak_meter(area, context, width, draw_peaks.get());",
              "if segment_peaks.replace(current) != current",
              "legacy.set_visible(!expanded);", "reset_peaks.set([None; 2]);",
              "fn freequency_dock_meter_segments_follow_real_dbfs_scale()"):
    assert token in bottom, token
for msg in ("Customize preset shortcuts", "Preset shortcuts"):
    assert pt[(None, msg)][1] and all(pt[(None, msg)][1])
print("PASS: CP02-B3B local ordered preset shortcuts, adaptive selected projection, shared real dBFS segmented meter and legacy fallback (source checks only).")

# CP02-B3C: history is owned by the existing playback engine and cannot change bypass.
history_core = read("crates/rufin-core/src/playback/equalizer.rs")
full_eq = read("crates/ui/src/player/equalizer.rs")
for token in ("struct EqHistorySnapshot", "const EQ_HISTORY_LIMIT: usize = 32;",
              "history: BTreeMap<String, EqHistory>", "fn history_key(",
              "state.history_mut(&output).record(before, &after, history_band);",
              "next.restore(state.preferences.output_mut(&output));",
              "fn freequency_equalizer_history_groups_band_edits_and_preserves_bypass()",
              "fn freequency_equalizer_history_follows_existing_profile_domains()",
              "state.history.clear();"):
    assert token in history_core, token
restore = history_core.split("fn restore(self, entry: &mut OutputEq)", 1)[1].split("}",1)[0]
assert "entry.selection =" in restore and "entry.draft =" in restore and "entry.enabled =" not in restore
assert "run_filter rufin-core freequency_equalizer_history_" in read("scripts/freequency/test-release-windows.sh")
for token in ("fn request_save_preset(", "owner.save_equalizer_preset(output, Some(name))",
              "owner.step_equalizer_history(output, redo)", "editor.present_presets();",
              "self.owner.equalizer_history_status(view.output.clone())",
              "current.profile != view.profile"):
    assert token in eq, token
assert "editor.presets_dialog();" in full_eq and "pub(super) fn present_presets(" in full_eq
for msg in ("Equalizer output changed", "Equalizer changed; reopen Save preset"):
    assert pt[(None, msg)][1] and all(pt[(None, msg)][1])
print("PASS: CP02-B3C shared session history and save/manage actions, bounded profile domains, stale dialog guard, independent bypass and Windows regression filter (source checks only).")

# CP02-B3D1: one compact header hint and selection-only overflow.
for token in ("struct PresetHint", "Duration::from_millis(250)", "Duration::from_millis(65)",
              "label.set_can_target(false)", "header_overlay.set_measure_overlay(&hint.label, false)",
              "shortcuts.hint.clear()", "let maximum = pinned_count.max(1);",
              "shortcuts.more.set_visible(has_overflow);",
              ".filter(|(id, _)| !visible.contains(id))"):
    assert token in eq, token
overflow = eq.split("fn open_presets(", 1)[1].split("fn shortcut_order(", 1)[0]
assert "Customize preset shortcuts" not in overflow
assert 'gtk::Button::with_label(&tr("Customize preset shortcuts"))' in eq
assert ".freequency-eq-preset-hint" in read("crates/ui/resources/style.css")
print("PASS: CP02-B3D1 non-measuring compact header hint, selection-only overflow and expanded management entry (source checks only).")

# CP02-B3D2: one centered gear with stacked settings, one existing advanced
# editor, and private local shortcut reorder (no playback actions).
for token in ('let home = if dock.is_some() { "settings" } else { "quick" };',
              'stack.add_named(&settings, Some("settings"));',
              'stack.add_named(&page, Some("shortcuts"));',
              'stack.set_visible_child_name("settings");',
              'detail.compute_bounds(&button)',
              'popover.set_pointing_to(Some(&gtk::gdk::Rectangle::new(',
              'let quick = dock.is_none().then(|| scroller(360));',
              'struct PresetShortcutDrag',
              'payload.try_borrow::<PresetShortcutDrag>()',
              'payload.list.upgrade().as_ref() != Some(&list)',
              'fn freequency_dock_preset_shortcut_drag_reorders_only_pinned_ids()',
              'reorder_preset_shortcut(&editor.shortcut_order(), &payload.id, &target_id, after)',
              'editor.save_shortcut_order(Some(order));'):
    assert token in eq, token
assert 'action_button("rufin-view-list-symbolic", "Manage presets")' not in eq
assert 'run_filter ui freequency_dock_' in test_runner
print("PASS: CP02-B3D2 single gear stack, central anchor, lazy advanced surface and scoped shortcut reorder (source checks only).")

# CP02-B4: bounded measurement window on the existing observer.
for token in ("struct PeakWindow", "fn ingest(", "fn change_route(", "fn drain(",
              "pub fn begin_peak_window(", "pub fn drain_peak_window(", "pub fn clear_pending_peaks(",
              "if observer.peak_window.is_some() { continue; }",
              "fn freequency_equalizer_peak_window_retains_intermediate_peaks_and_expires_current()"):
    assert token in history_core, token
for token in ("subscription.begin_peak_window();", "subscription.drain_peak_window()",
              "subscription.clear_pending_peaks();", "if route_changed { self.reset(); }", "flush_window();"):
    assert token in bottom, token
assert "run_filter rufin-core freequency_equalizer_peak_window_" in test_runner
print("PASS: CP02-B4 existing meter observer accumulates interval peaks, expires stale samples, resets route and clears only the presentation window (source checks only).")


# CP02-C2: all desktop queue clear paths share the modal; pressing Escape or
# Cancel must never dispatch an edit. The UI checks the authoritative target.
queue_clear = read("crates/ui/src/player/queue.rs")
queue_clear_flow = queue_clear[queue_clear.index("struct QueueClearSnapshot"):queue_clear.index("    pub fn schedule_queue_panel_render")]
for token in (
    "owner.updates.current()?", "owner.playback_output()", "shell.products.room.status()",
    "queue_clear_pending", 'dialog.set_default_response(Some("cancel"))',
    'dialog.set_close_response("cancel")', '"keep" if self.room.is_none()',
    'if current.as_ref() != Some(&snapshot)', 'if response == "cancel" { return; }',
    'shell.products.playback.clear(include_current)', 'hide_popover_while_open(&dialog, anchor)',
):
    assert token in queue_clear_flow, token
assert queue_clear_flow.count("shell.products.playback.clear(") == 1
assert "shell.player_ui.clear_queue()" in read("crates/ui/src/shell/shell/actions.rs")
assert "shell.clear_queue();" in queue_clear
assert 'freequency-queue-popover' in read("crates/ui/src/player/right_panel.rs")
assert 'freequency-queue-popover' in read("crates/ui/src/widgets/popup.rs")
assert "run_filter ui freequency_queue_clear_" in test_runner
assert "run_filter rufin-core clearing_queue_" in test_runner
for label in ("Clear queue?", "Clear room queue?", "Clear and stop", "Queue changed; reopen Clear queue",
              "Allow clearing the current song", "Offer Clear and stop as a separate confirmation option"):
    assert pt[(None, label)][1], label
print("PASS: CP02-C2 shared clear confirmation, explicit stop opt-in, stale target guard and queue suspension; native validation pending.")


# CP02-C3 — physical audio picker retains its own presentation and live list.
for token in (
    "struct LocalOutputPicker", "local_output_picker", "local_output_mark(",
    "output_projection_matches(controls, id)", "LocalOutputMark::Pending",
    "LocalOutputMark::Unavailable", "local_output_allowed(",
    "rendered.borrow()", "if rebuild", "row.connect_activated",
    "timeout_future(AUDIO_OUTPUT_REFRESH_INTERVAL)", "task.abort()",
    "fit_local_output_popover", "fit_legacy_local_output",
    "popover.connect_map", "popover.connect_unmap",
):
    assert token in tray_outputs, token
assert 'super::outputs::fit_local_output_popover(&aux, height)' in bottom
assert 'super::outputs::fit_legacy_local_output(&player)' in bottom
assert 'run_filter ui freequency_local_output_' in test_runner
playback_state_source = read("crates/ui/src/player/state.rs")
assert "pub(super) local_output_picker:" in playback_state_source
assert "pub(crate) fn restoring_session() -> Self" in playback_state_source
assert "restoring: Cell::new(true),\n            ..Self::default()" in playback_state_source
assert "let playback_state = PlaybackState::restoring_session();" in build
assert not re.search(r"\bPlaybackState\s*\{", build)
assert "freequency_local_output_startup_keeps_restoring_and_empty_picker" in playback_state_source
assert pt[(None, "Applying audio output…")][1]
print("PASS: CP02-C3 live physical output picker, projection-confirmed highlight, stale device guard, bounded mapped discovery and adaptive list height (source checks only).")

# CP02-C4 — centered volume, moving seek preview and common dock anchors.
volume_preview = bottom.split("fn dock_volume_preview_anchor(", 1)[1].split("pub fn build_player_action_controls(", 1)[0]
volume_builder = bottom.split("pub fn build_player_action_controls(", 1)[1].split("    PlayerActionControls {", 1)[0]
for token in ("x + width.max(1) / 2", "y - 9", 'format!("{:.0}%"',
              "scale.range_rect()", "set_dock_popup_point(preview, x, y)"):
    assert token in volume_preview, token
assert "point_value_bubble_at_slider" not in volume_builder
for token in ("Some(dock_volume_percent(value))", "point_volume_preview(&volume, &preview)",
              "volume.connect_unmap", 'Some("orientation")', "volume.connect_sensitive_notify"):
    assert token in volume_builder, token
volume_label = bottom_ui.find(".//object[@id='volume_preview_level']")
assert volume_label.find("./property[@name='width-chars']").text == "4"
assert "freequency-player-value-preview" in css
assert 'preview.measure(gtk::Orientation::Horizontal, -1)' in hover
assert 'dock != preview.has_css_class("freequency-player-value-preview")' in hover
assert "if !preview.is_visible() { preview.popup(); }" in scale
assert "self.align_dock_popup_at(popover, Some(right), 0);" in bottom
assert 'popover.notify("pointing-to");' in bottom
assert 'popover.connect_notify_local(Some("pointing-to")' in timer
assert "scroller.max_content_height() != height" in timer
assert "fn freequency_dock_volume_preview_is_centered_and_percent_is_bounded()" in bottom
print("PASS: CP02-C4 centered percentage, fixed width and dismissal; moving lyric/seek bubble, shared dock anchor and live timer viewport fitting (source checks only).")


# CP03-A / final CP02 scroll audit: explicit controls preserve independent profiles.
left_request = layout.split("pub(crate) fn request_left_sidebar_mode(", 1)[1].split("pub(crate) fn resolve_layout(", 1)[0]
assert "profile.set_left_sidebar_mode(mode)" in left_request
assert "right_sidebar =" not in left_request and "set_right_sidebar_mode" not in left_request
assert "left_sidebar_toggle_target(current)" in read("crates/ui/src/preferences/preferences/persistence.rs")
for token in ("left-sidebar-mode", "right-sidebar-mode", "install_control_context_menu",
              "menu.append_fixed_choice", "shell.set_active_left_sidebar_mode(mode)",
              "freequency-panel-expand-left-symbolic", "show_right_sidebar(&shell)"):
    assert token in panel_controls, token
assert "freequency_panel_edge_left_toggle_alternates_visible_modes" in layout
assert "freequency_panel_edge_left_selection_preserves_right_and_other_profile" in layout
assert "run_filter ui freequency_panel_edge_" in test_runner
video_fullscreen = read("crates/ui/src/player/video_fullscreen.rs")
assert "actions::adjust_volume" not in video_fullscreen
assert "volume.connect_change_value" in video_fullscreen
assert "seek.add_controller(wheel)" in video_fullscreen
print("PASS: CP03-A independent sidebar selection, shared context controls and fullscreen volume scroll restriction (source checks only).")

# CP03-B: actual compact presentation and sidebar-edge anchored context menus.
layout_settings = read("crates/rufin-core/src/settings/layout.rs")
assert "pub enum RightSidebarMode" in layout_settings
assert "Compact," in layout_settings.split("pub enum RightSidebarMode", 1)[1].split("}", 1)[0]
for token in ("right_rail.set_size_request(super::layout::COMPACT_RAIL_WIDTH, -1)",
              "right_frame.append(&right_rail)", "right_mode == RightSidebarMode::Compact",
              "win.show-lyrics-panel", "win.show-visualizer-panel", "win.toggle-queue",
              "anchor_sidebar_menu(menu.popover()", "gtk::PositionType::Right",
              "gtk::PositionType::Left", "boundary.compute_bounds(&button)",
              "freequency_panel_edge_menu_anchors_follow_inward_edges"):
    assert token in panel_controls, token
assert "available >= COMPACT_RAIL_WIDTH" in layout
assert "right_visible = right_mode == RightSidebarMode::Visible" in layout
assert "freequency_panel_edge_right_compact_reserves_real_rail_width_without_losing_preferences" in layout
assert "profile.set_right_sidebar_mode(mode)" in right_panel
for msg in ("Sidebar expanded", "Sidebar collapsed", "Sidebar hidden"):
    assert pt[(None, msg)][1]
print("PASS: CP03-B real width-reserving right rail, shared existing actions, independent saved modes and mirrored adaptive menu anchors (source checks only).")

# CP03-C: route/window/geometry events dismiss only transient value previews.
dismiss = bottom.split("pub(crate) fn dismiss_player_value_previews(", 1)[1].split("pub(crate) fn dismiss_seek_hover(", 1)[0]
assert "self.dismiss_seek_hover();" in dismiss
assert "volume_preview" in dismiss and "preview.popdown()" in dismiss
assert "set_seek_preview_seconds" not in dismiss and "set_value(" not in dismiss
assert "!slot.contains(x, y)" in volume_builder
assert "!super::widget_can_render(&volume)" in volume_builder
assert "!super::widget_can_render(widget)" in hover
assert "width_changed || insets_changed || height_changed" in layout
assert "self.player_ui.dismiss_player_value_previews();" in layout
assert "self.player_ui.dismiss_player_value_previews();" in read("crates/ui/src/shell/shell/route.rs")
assert "self.player_ui.dismiss_player_value_previews();" in desktop
assert "connect_is_active_notify(&window" in bottom
assert "freequency_dock_viewport_excludes_all_nine_sidebar_mode_combinations" in layout
print("PASS: CP03-C transient seek/lyrics/volume preview dismissal and central-pane geometry coverage (source checks only).")

# CP03-D: the application palette is driven by the settled playback poster, not
# the fullscreen backdrop, a visible library route, or a transient animation.
fullscreen = read("crates/ui/src/player/fullscreen.rs")
tile = read("crates/ui/src/widgets/artwork/tile.rs")
background = read("crates/ui/src/player/fullscreen_background.rs")
palette = fullscreen.split("pub(crate) fn apply_bar_accent(&self)", 1)[1].split("fn fullscreen_bars(", 1)[0]
assert "parts.playback_palette.borrow().color" in palette
assert "parts.background.color()" not in palette
assert "cover.connect_settled_texture" in fullscreen
assert "palette_pending.replace(true)" in fullscreen
assert "freequency_playback_palette_reuses_still_and_resets_for_missing_artwork" in fullscreen
assert "pub(super) fn artwork_color" in background
settled = tile.split("fn set_cover_texture(", 1)[1].split("fn fade_from(", 1)[0]
assert settled.index("self.generation.get() != generation") < settled.index("self.publish_settled_texture(Some(texture.clone()))")
assert settled.index("self.request_complete.set(complete)") < settled.index("self.publish_settled_texture(Some(texture.clone()))")
assert "self.publish_settled_texture(self.image.paintable().and_downcast" in tile
for method in ("clear_image", "set_missing_if_current", "set_fallback_if_current"):
    assert "publish_settled_texture(None)" in tile.split("pub fn " + method + "(", 1)[1].split("\n    pub fn ", 1)[0]
assert "if !same_artwork {\n            // Never keep" in tile
reorder = read("crates/ui/src/widgets/reorder.rs")
assert 'set_reorder_cursor(handle);' in reorder
assert 'if windows { "default" } else { "grab" }' in reorder
assert 'crate::widgets::reorder::set_reorder_cursor(&handle);' in read("crates/ui/src/library/playlist_entries.rs")
assert "run_filter ui freequency_playback_palette_" in test_runner
assert "run_filter ui freequency_reorder_cursor_" in test_runner
assert "run_filter ui adaptive_accent_tests" in test_runner
route = read("crates/ui/src/shell/shell/route.rs")
for method in ("navigate", "go_back", "go_forward"):
    assert "close_search_popup()" in route.split("pub(crate) fn " + method + "(self: &Rc<Self>", 1)[1].split("\n    pub(crate) fn ", 1)[0]
assert "run_filter ui route_stack_tests" in test_runner
print("PASS: CP03-D playback-owned settled palette, missing/preview handling, Windows reorder cursor fallback, and shared search dismissal on navigation (source checks only).")


# CP03-E1 — recovery and width memory, before continuous edge geometry.
assert "last_visible_left: LeftSidebarMode" in layout_settings
assert "last_visible_right: RightSidebarMode" in layout_settings
assert "freequency_panel_memory_sidebar_last_visible_shapes_survive_hide_and_reload" in layout_settings
assert "freequency_panel_memory_sidebar_width_reset_is_local" in layout_settings
assert "left_sidebar_recovery_fits" in panel_controls
assert "shell.restore_right_sidebar_mode();" in panel_controls
assert "append_resize_lock(&menu, &shell, true)" in panel_controls
assert "append_resize_lock(&menu, &shell, false)" in panel_controls
assert "Restore default sidebar width" not in panel_controls
assert "install_sidebar_background_menu" in panel_controls
assert "left_sidebar_resize_locked" in layout_settings and "right_sidebar_resize_locked" in layout_settings
assert "freequency_sidebar_resize_locks_are_independent_and_migrate_unlocked" in layout_settings
assert "freequency_sidebar_resize_locks_round_trip_as_choices" in read("crates/rufin-core/src/settings/file.rs")
for new_label in ("Lock sidebar resizing", "Unlock sidebar resizing"):
    assert pt[(None, new_label)][1]
assert pt[(None, "Restore default sidebar width")][1]
print("PASS: CP03-E1 per-profile requested visible-shape memory, local width reset and responsive recovery fallback (source checks only).")

# CP03-E2: the same reserved gutters host the hidden and visible recovery strips;
# artist presentation updates the material only, independently from interaction.
assert "shell_edge_host.add_overlay(tab)" in panel_controls
assert 'id="shell_edge_host"' in read("crates/ui/resources/shell/root.ui")
assert "upper.set_margin_start(SHELL_GUTTER_WIDTH)" in build
assert "upper.set_margin_end(SHELL_GUTTER_WIDTH)" in build
assert "let tab = edge_strip(align, icon)" in panel_controls
assert "right_media_theme_percent" in panel_controls
assert "mode == RightSidebarMode::Visible" in panel_controls
assert "shell.set_right_sidebar_artist_material(" in right_panel
assert "panel.artist_background_frame.opacity()" in right_panel
assert "panel.artist_tile.is_animated()" in right_panel
assert "freequency_panel_edge_artist_material_only_follows_expanded_motion" in panel_controls
assert "freequency_panel_edge_resize_targets_are_adjacent_not_overlapping" in layout
assert 'widget.has_css_class("freequency-panel-edge-strip")' in bottom
print("PASS: CP03-E2 continuous mirrored edge strips in reserved gutters, independent resize lanes, centered anchored menus and Artist Motion material isolated from hidden/compact states (source checks only).")

# CP03-E3: expand-only resizing, fixed edge tooltips, integrated visual preferences.
assert "left_resize_allowed(self.left_sidebar_mode())" in layout
assert "!left_resize_allowed(drag_shell.left_sidebar_mode())" in layout
assert "let compact_content_width = COMPACT_RAIL_WIDTH;" in build
assert "button.set_has_tooltip(false)" in panel_controls
assert "Duration::from_millis(450)" in panel_controls
assert "point_edge_tooltip(&popup, &button, side)" in panel_controls
assert "dismiss_edge_tooltip(&due, &popup)" in panel_controls
assert "popup.connect_unmap" in panel_controls
assert "self.popup.unparent()" in panel_controls
assert "sidebar_edge_hover: true" in layout_settings and "sidebar_edge_tooltips: true" in layout_settings
assert "freequency_sidebar_edge_preferences_migrate_and_persist_independently" in layout_settings
edge_persistence = read("crates/rufin-core/src/settings/file.rs")
edge_choices, edge_state = edge_persistence.split("const STATE: ", 1)
for edge_preference in ("sidebar_edge_hover", "sidebar_edge_tooltips", "left_sidebar_resize_locked", "right_sidebar_resize_locked"):
    edge_mapping = f'("layout.{edge_preference}", "/layout/{edge_preference}")'
    assert edge_choices.count(edge_mapping) == 1
    assert f'"/layout/{edge_preference}"' not in edge_state.split("];", 1)[0]
assert "freequency_sidebar_edge_preferences_round_trip_as_choices" in edge_persistence
assert "run_filter rufin-core freequency_sidebar_" in test_runner
customization_edge = read("crates/ui/src/preferences/preferences/customization.rs")
assert "sidebar_width_row(shell, &window_layout_group, false, true)" in customization_edge
assert "sidebar_width_row(shell, &narrow_layout_group, true, false)" in customization_edge
assert "layout.set_left_sidebar_width(narrow, default)" in customization_edge
assert "layout.set_right_sidebar_width(narrow, default)" in customization_edge
assert "layout.sidebar_edge_tooltips" in panel_controls
assert "freequency-edge-tooltip > contents" in css
assert ".freequency-resize-right.artist-motion-edge" in panel_controls
for key in ("Left sidebar width", "Right sidebar width", "Highlight sidebar control on hover", "Sidebar control tooltips"):
    assert pt[(None, key)][1]
print("PASS: CP03-E3 expanded-only resize, full compact label budget, independent profile width rows/reset, saved edge tooltip/hover preferences and delayed fixed anchor (source checks only).")

# CP04-A — existing shared texture cache and bounded metadata windows.
artwork_key = read("crates/artwork/src/lib.rs")
artwork_ui = read("crates/ui/src/widgets/artwork/mod.rs")
texture_cache = read("crates/ui/src/widgets/artwork/texture_cache.rs")
rows = read("crates/ui/src/widgets/view_model.rs")
assert "self.same_image(requested) && self.render_size >= requested.render_size" in artwork_key
assert "self.textures.borrow_mut().cached_thumbnail(&key)" in artwork_ui
assert "!animate && !request.cache_only" in artwork_ui
assert "self.image_keys.entry(key.image()).or_default().insert(key.clone())" in texture_cache
assert "key.compatible_render_size(requested)" in texture_cache
assert "self.image_keys.remove(&family)" in texture_cache
assert "freequency_cache_thumbnail_reuses_smallest_adequate_texture_without_aliases" in texture_cache
assert "inactive.len().saturating_sub(READY_CAP)" in rows
assert "if cold.is_empty() {\n                cold.extend(state.metadata_prefetch());" in rows
assert "if !matches!(self.source, Source::View { .. })" in rows
assert "freequency_library_window_cache_keeps_live_rows_and_three_recent_inactive" in rows
assert "freequency_library_window_prefetch_is_one_adjacent_bounded_window" in rows
assert "run_filter ui freequency_library_window_" in test_runner
print("PASS: CP04-A shared compatible thumbnail textures, bounded metadata LRU and one demand-prioritized adjacent metadata window (source checks only).")

# CP04-B1 — visible mapped thumbnails before buffered mapped cells.
artwork_pipeline = read("crates/artwork/src/pipeline.rs")
assert "self.load_display(request, JobPriority::Background)" in artwork_pipeline
assert "next_queued_key(&mut state, foreground_reserved)" in artwork_pipeline
assert "service.load_buffered(request)" in artwork_ui
assert "if !animate && outside_viewport(&tile.area)" in artwork_ui
assert "freequency_cover_priority_visible_work_precedes_buffered_and_promotes_shared_job" in artwork_pipeline
assert "freequency_cover_priority_only_demotes_fully_clipped_allocated_cells" in artwork_ui
assert "run_filter artwork freequency_cover_priority_" in test_runner
assert "run_filter ui freequency_cover_priority_" in test_runner
print("PASS: CP04-B1 visible thumbnail queue priority, shared jobs and conservative buffered geometry (source checks only).")

# CP04-B2 — scroll-driven promotion and bounded mapped-neighbor prefetch.
artwork_viewport = read("crates/ui/src/widgets/artwork/viewport.rs")
assert "self.submit_shared(Arc::clone(again), state)" in artwork_pipeline
assert "Arc::ptr_eq(other, flag)" in artwork_pipeline
assert "reschedule_or_remove(state, key, true);" in artwork_pipeline
assert "let promote = pending.promotion();" in artwork_ui
assert "watch.wait_until_visible(&tile_weak, generation)" in artwork_ui
assert "drop(permit);" in artwork_ui
assert "const MAX_BUFFERED: usize = 4;" in artwork_viewport
assert "if economical || !near_viewport(widget)" in artwork_viewport
assert "async_channel::bounded(1)" in artwork_viewport
assert "connect_value_changed" in artwork_viewport and "connect_changed" in artwork_viewport
assert "glib::ControlFlow::Break" in artwork_viewport and "adjustment.disconnect(handler)" in artwork_viewport
assert "freequency_cover_priority_promotes_live_subscription_without_new_job" in artwork_pipeline
assert "freequency_cover_priority_prefetch_is_bounded_and_releases_slots" in artwork_viewport
assert "freequency_cover_priority_prefetch_accepts_only_adjacent_geometry" in artwork_viewport
print("PASS: CP04-B2 scroll-driven promotion, shared event watches and bounded mapped-neighbor prefetch (source checks only).")

# CP04-C — inbound local cover drop only; existing draft/decoder/save pipeline.
assert 'gtk::gdk::FileList::static_type(), gtk::gdk::DragAction::COPY' in editor
assert '[file] if file.path().is_some() => Some(file.clone())' in editor
assert 'target.set_propagation_phase(gtk::PropagationPhase::Bubble)' in drop_import
assert 'connect_file_drop(editor);' in artwork_editor
assert 'super::install_artwork_file_drop(&editor.artwork.drop_zone' in artwork_editor
assert artwork_editor.count('prepare_file(&model, file, unavailable).await') == 2
assert 'const LIMIT: usize = rufin_core::metadata::MAX_ARTWORK_BYTES' in artwork_editor
assert 'info.file_type() != gio::FileType::Regular' in artwork_editor
assert 'LIMIT + 1 - bytes.len()' in artwork_editor and 'append_bounded(&mut bytes, chunk.as_ref(), LIMIT)' in artwork_editor
assert 'image_response(model.prepare_artwork(bytes).await, unavailable).await' in artwork_editor
assert 'editor.model().select_artwork(image)' in artwork_editor
assert 'editor.artwork.begin_selection()' in artwork_editor and 'finish_selection(&weak, sequence, result)' in artwork_editor
assert 'state.selected_count != 1' in artwork_editor
assert 'self.install_album_artwork_drop(&overlay)' in showcase
assert 'present_dropped_album_artwork(shell.shell(), item, file' in showcase
assert 'anchor.is_mapped()' in showcase and 'shown == row' in showcase
assert editor.count('!(drop.still_current)()') == 2
assert 'self.initial_file.borrow_mut().take()' in batch_editor
assert 'view.editor.model().draft.kind == sources::SourceEntityKind::Album' in batch_editor
assert 'run_filter ui freequency_artwork_drop_' in test_runner
assert pt[(None, "Choose a local image file.")][1][0]
print("PASS: CP04-C scoped inbound cover drops, bounded shared picker/draft path, album navigation and scope guards; native GTK/Windows validation pending.")

# CP04 consolidated playlist corrections.
forms = read("crates/ui/src/widgets/forms.rs")
assert "let pick: Rc<dyn Fn(&gtk::ListBoxRow)>" in forms and "pick(&row);" in forms
assert "choice.set_focusable(false);" in forms and "Key::KP_Enter" in forms
assert "self.count_request.set(self.count_request.get() + 1)" in read("crates/ui/src/editors/smart_playlist.rs")
view = read("crates/rufin-core/src/view.rs")
assert "matches!(read.collection, Collection::Smart { .. })" in view.split("pub fn states_reorder", 1)[1].split("pub async fn reread", 1)[0]
catalog_views = read("crates/library/src/catalog/views.rs")
assert "opened.state_stamp == state_stamp" in catalog_views
assert "snapshot.stamps()[1]" in catalog_views
assert "freequency_smart_rating_membership_updates_with_open_order" in read("crates/library/tests/products.rs")
assert "run_filter library freequency_smart_rating_membership_ integration" in test_runner
assert 'name = "integration"' in read("crates/library/Cargo.toml")
assert 'target_args=(--test "$target")' in test_runner
assert regressions.index("python scripts/freequency/validate-regression-catalog.py") < regressions.index("Set up MSYS2 UCRT64")
nav = read("crates/ui/src/shell/shell/navigation.rs")
assert "sidebar-drop-unavailable" in nav and "drag.connect_dnd_finished(move |_| finished())" in nav
assert "widget.set_sensitive(taking.get" not in nav
assert "source.is_same_playlist(playlist_key)" in read("crates/ui/src/menus/media_menus.rs")
assert "clear_widget_drop_feedback" in read("crates/ui/src/shell/shell/playlist_tree.rs")
print("PASS: CP04 playlists: rating membership cache invalidation, suggestion keyboard and stale count, drag destination guards/cleanup (native validation pending).")

# CP04 REG-060-26: one durable hierarchy, no folder drag source and safe occurrence moves.
folders = read("crates/library/src/playlist_folders.rs")
assert "pub async fn move_playlist_folder" in folders and "WITH RECURSIVE ancestors(id)" in folders
assert "pub async fn move_playlist_members" in folders and "Original playlist membership no longer exists" in folders
assert "parent_object" in folders and "clear_folder_cycles(" in folders
assert "to_80(" in read("crates/library/src/migration/steps.rs")
assert "parent_object" in read("crates/library/src/catalog/image.rs") and "parent_object" in read("crates/rufin-core/src/connect/records.rs")
assert "depth + 1" in tree and "playlist_occurrence(" in tree and "row.route().filter(|_| folder.is_none())" in tree
assert "pub async fn create_playlist_subfolder" in folders and "New subfolder" in read("crates/ui/src/menus/playlist_folders.rs")
entries = read("crates/ui/src/library/playlist_entries.rs")
assert "wrapper.append(&stack);\n        wrapper.append(&toolbar_widget);" in entries
assert "context == \"smart-playlist-detail\"" in read("crates/ui/src/library/routes.rs")
print("PASS: REG-060-26 migration, hierarchy projection, explicit folder moves, occurrence-safe membership, bottom toolbar (native validation pending).")


# CP05-A: imports and mutually exclusive right-panel artist presentations.
assert "tokio::task::spawn_blocking(move || prepare_gallery_drop(path, kind))" in photo
assert "classify_motion(&bytes)?" in photo
assert "rufin_core::artwork::decode_rgba(&bytes, 128)" in photo
assert "gtk::gdk::Texture::from_file" not in photo
assert "confirm.choose_future(Some(&window)).await" in photo
assert "toolbar.add_bottom_bar(&footer)" in photo
assert "freequency_artist_media_import_real_lossless_webp_and_rejects_corrupt_data" in photo
assert "freequency_artist_media_lyrics_modes_never_duplicate_the_portrait" in right_panel
assert "mode == ArtistLyricsMode::Behind" in right_panel
print("PASS: CP05-A shared bounded media classifier, confirmation, fixed framing footer and separate/integrated artwork policy (native validation pending).")

# CP05-B: draft-only framing, selected transport gating and shared settings.
animation = read("crates/ui/src/widgets/artwork/animation.rs")
tile = read("crates/ui/src/widgets/artwork/tile.rs")
artwork_ui = read("crates/ui/src/widgets/artwork/mod.rs")
bottom = read("crates/ui/src/player/bottom.rs")
themes = read("crates/ui/src/preferences/preferences/themes.rs")
quick = read("crates/ui/src/player/playback_settings.rs")
for token in ("framing_preview_value", "preview.set_animated(false)", "spin.connect_value_notify",
              ".transient_for(&shell.chrome.window)", "footer.append(&cancel)",
              "freequency_artist_media_framing_preview_is_area_local_and_non_destructive"):
    assert token in artist_media, token
for token in ("target_can_animate", "wait_for_animation_target", "wake.recv().await",
              "freequency_artist_media_pause_is_scoped_to_artist_targets",
              "target.active(self.artist_playing.get())"):
    assert token in animation, token
assert "set_artist_playing(state == TransportStatus::Playing)" in bottom
assert "set_artist_playing(&self, playing: bool)" in artwork_ui
assert "self.set_artist_motion(true)" in tile
assert "self.tile.set_artist_motion(true)" in read("crates/ui/src/library/detail_showcase.rs")
assert "artist_lyrics_row(shell)" in themes
assert "artist_lyrics_row(window)" in quick
assert "let separate = lyrics_visible && has_image && !video && mode == ArtistLyricsMode::Above;" in right_panel
print("PASS: CP05-B draft-only framing and native window, artist-scoped event-driven pause, shared sidebar settings and unlinked artwork fallback (native validation pending).")

# CP06-A: stable lyric draft layout and companion tint, no extra clock.
lyrics_layout = read("crates/ui/resources/preferences/dialogs/metadata_lyrics.ui")
lyrics_editor_ui = read("crates/ui/resources/lyrics_editor.ui")
lyrics_editor_widget = read("crates/ui/src/widgets/lyrics_editor.rs")
lyrics_export_ui = read("crates/ui/src/editors/metadata/lyrics_export.rs")
lyrics_style = read("crates/ui/resources/style.css")
lyrics_appearance = read("crates/ui/src/preferences/appearance.rs")
assert 'max-width: 700sp' in lyrics_layout and 'id="lyrics_search_expander"' in lyrics_layout
assert 'property="expanded">false' in lyrics_layout
assert 'action_scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Never)' in timing
assert 'label.set_single_line_mode(true)' in desktop_lyrics and 'label.set_tooltip_text' in desktop_lyrics
for source in (timing, preview_ui, lyrics_export_ui):
    assert 'super::lyrics::stable_notice' in source
assert 'label.set_visible(untimed > 0)' not in lyrics_editor_widget
assert 'name="single-line-mode">true' in lyrics_editor_ui
assert '.lyrics-row-active .lyrics-line.lyrics-translation' in lyrics_style
assert 'var(--freequency-translation-tint)' in lyrics_style
assert 'u16::from(lyrics) * 65 / 100' in lyrics_appearance
print("PASS: CP06-A responsive search/timing, stable draft notices and derived translation tint (native validation pending).")

# CP06-B: persisted color choices, legacy fallback and shared desktop settings.
lyrics_prefs = read("crates/lyrics/src/lib.rs")
lyrics_settings_ui = read("crates/ui/resources/player/lyrics/settings.ui")
lyrics_settings = read("crates/ui/src/player/lyrics/settings.rs")
lyrics_sections = read("crates/rufin-core/src/settings/sections.rs")
for token in ("LyricsColorMode", "effective_color_mode", "effective_original_color",
              "effective_translation_color", "freequency_bilingual_color_modes_preserve_legacy_and_saved_custom_colors"):
    assert token in lyrics_prefs, token
for key in ("lyrics_color_mode", "lyrics_translation_color"):
    assert f'"/{key}"' in settings
    assert f"lyrics.preferences.{key}" in lyrics_sections
assert 'id="lyrics_color_mode"' in lyrics_settings_ui and 'id="translation_color_button"' in lyrics_settings_ui
for mode in ("Adaptive", "Uniform", "Custom"):
    assert f"msgid(\"{mode}\")" in lyrics_settings
assert "settings.lyrics_color_mode = Some(mode)" in lyrics_settings
assert "mode == LyricsColorMode::Custom" in lyrics_settings
assert "effective_original_color()" in lyrics_appearance and "effective_translation_color()" in lyrics_appearance
assert "freequency_bilingual_color_css_respects_mode_and_custom_fallback" in lyrics_appearance
assert "freequency_bilingual_colors_round_trip_as_choices" in settings
assert ".lyrics-controls .lyrics-offset-button.flat:hover" in lyrics_style
print("PASS: CP06-B persisted desktop lyric color modes, legacy fallback, reset and localized controls (native validation pending).")

# CP07-A: unify own transport with external metadata, bounded resident lookup,
# and drop stale own rows without discarding independent external results.
for token in ("pub fn supplied_track", "pub fn merge_own_session",
              "batch.tracks.insert(0, own)", "batch.tracks.truncate(8)",
              "Err(RecognitionError::Cancelled) => return Err(RecognitionError::Cancelled)",
              "freequency_recognition_unifies_own_and_external_without_hiding_partial_failure"):
    assert token in recognition, token
for token in ("fn own_metadata", "transport.effective_state() != playback::TransportStatus::Playing",
              "shell.products.playback.updates.current()", "if !live.announced { return None; }",
              "supplied_track(&source, &metadata.title, &metadata.artist, \"\")",
              "merge_own_session(own.as_ref()", "own_session_snapshot(&shell) != own",
              "batch.tracks.remove(0)", "matches.remove(0)",
              "freequency_recognition_dock_own_metadata_requires_playing_and_announced_radio"):
    assert token in recognition_panel, token
assert "source: String::new()," in recognition_panel
assert "Music metadata results (partial)" in recognition_panel
print("PASS: CP07-A unified own/external and radio metadata, bounded match and stale result protection (native validation pending).")

# CP07-B: distinguish persisted discovery history from file export.
assert "pub fn recognition_text_equal" in recognition_search
for token in ("same_metadata", "matches_search", "contains_discovery", "remove_discovery",
              "freequency_recognition_history_normalizes_without_merging_distinct_editions"):
    assert token in recognition_settings, token
for token in ("history_search.connect_search_changed", "settings.freequency_recognition.remove_discovery(&entry)",
              "contains_discovery(&discovery)", "settings.freequency_recognition.remember(vec![discovery.clone()])",
              "Export discovery (TXT)", "right_room >= 300", "adw::WrapBox::new()"):
    assert token in recognition_panel, token
assert "supplied_track(friendly, title, artist, album)" in recognition
assert "set_tooltip_text(on_air.title.as_deref())" in radio_ui
print("PASS: CP07-B discovery persistence, individual deletion, history search, TXT export and adaptive recognition dock (native validation pending).")

# CP07-C: a live stream without song position never presents timed lyrics.
for token in ("fn untimed_radio_projection", "prepared.timing = Default::default()",
              "untimed_radio_projection(&mut plain, &mut prepared)",
              "freequency_untimed_radio_projection_keeps_companions_without_a_clock",
              "current.context.media.live.as_ref().is_some_and(|live| !live.timed)"):
    assert token in lyrics_core, token
assert "timed: live.timed" in read("crates/rufin-core/src/stations.rs")
for token in ("info.title.is_some() && current_media == media_id",
              "available && !radio_unsynchronized", "Unsynchronized radio lyrics",
              "if *inline_artwork", "radio-lyrics-plain", "line.start_millis.filter(|_| !radio_unsynchronized)"):
    assert token in lyrics_view, token
for token in ("render_lyrics_pane(&lyrics.right_pane, false)",
              "render_lyrics_pane(&lyrics.fullscreen_pane, false)",
              "render_lyrics_pane(&pane, true)"):
    assert token in lyrics_panel, token
assert ".lyrics-radio .radio-lyrics-plain .lyrics-line" in lyrics_style
assert ".is_some_and(|live| !live.timed)" in read("crates/ui/src/player/lyrics/state.rs")
print("PASS: CP07-C radio artwork ownership, theme contrast and non-timed projection across acquisition paths (native validation pending).")

# CP08-A: grouped connectivity menus, policy switches and actual delivery gating.
for token in ("integration_popup(&self.integration_menus[0])", "integration_popup(&self.integration_menus[1])",
              "preferences.lastfm.now_playing_enabled", "shell.products.scrobbling.save(preferences)",
              "shell.products.source.set_offline_shown(on)", "shell.set_private_mode(on)",
              "Presence enabled (connection not verified)", "connect_policy.replace(policy)",
              "list.append(&private_row)", "list.append(&offline_row)"):
    assert token in topbar, token
assert topbar.index('list.append(&private_row)') < topbar.index('list.append(&offline_row)')
assert "freequency-connect-popover" in read("crates/ui/src/widgets/interactions.rs")
assert "popover.set_position(gtk::PositionType::Right)" in read("crates/ui/src/widgets/interactions.rs")
assert "(!stored.ui.no_third_parties()).then(|| self.current(&stored))" in scrobbling_retry
assert "freequency_scrobbling_status_policy_never_owes_offline_or_private_listens" in scrobbling_retry
assert "owner.scrobbler.suspend_now_playing()" in scrobbling_owner
assert "external_source_reporting_enabled(self.settings.load().ui.no_third_parties())" in read("crates/rufin-core/src/playback.rs")
print("PASS: CP08-A real connectivity submenus, adaptive anchors, independent policy switches and delivery suppression (native validation pending).")

# CP08-B: effective controller policy, confirmed state and shared panel finish.
controller_service = read("crates/web/src/controller.rs")
controller_ui = read("crates/ui/src/preferences/preferences/controller.rs")
controller_browser = read("crates/web/src/browser.rs")
for token in ("effective_controller_settings(&stored.ui.web_controller, stored.ui.no_third_parties())",
              "effective.address = if effective.address.is_ipv4()", "restricted_controller_preserves_saved_lan_and_disabled_default",
              "super::Authorization::load", "super::serve_with"):
    assert token in controller_service, token
assert "enabled: false" in read("crates/rufin-core/src/settings/web_controller.rs")
for token in ("controller_ready(&shell, &state)", "current.token == token", "guard.set(true)",
              "shell.settings.refresh_while_mapped(surface", "Local only while private or offline"):
    assert token in controller_ui, token
assert '"name": "FREEQUENCY"' in controller_browser
assert "512x512/apps/local.freequency.player.png" in controller_browser
assert "scalable/apps/local.freequency.player.svg" in controller_browser
panel_style = read("crates/ui/resources/style.css")
for selector in ("freequency-connect-popover", "freequency-connect-child", "freequency-local-output-popover",
                 "playback-settings-popover", "sleep-timer-popover", "freequency-preset-overflow"):
    assert f".{selector} > contents" in panel_style
assert 'add_css_class("freequency-preset-overflow")' in read("crates/ui/src/player/quick_equalizer.rs")
assert "<title>FREEQUENCY</title>" in read("web/templates/index.html")
assert "Rufin Connect" in read("web/templates/index.html")
print("PASS: CP08-B controller policy, confirmed links, existing authentication and shared adaptive menu finish (native validation pending).")

# CP08-C / REG-060-36: host's local transport remains untouched when room control ends.
room_exit = read("crates/rufin-core/src/playback/room.rs")
room_actor = read("crates/rufin-core/src/playback/state.rs")
room_host = read("crates/rufin-core/src/playback.rs")
room_docs = read("crates/web/src/help.json")
leave = room_exit.split("pub(crate) async fn leave_room(&self)", 1)[1].split("/// Makes this player's queue", 1)[0]
assert "let hosting = room.hosting()" in leave
assert "active.request(move |player, sample|" in leave
assert "owner.detach_room(&expected)" in leave
assert 'uri.starts_with("rufin-room:")' in leave
assert "unwrap_or_default()" not in leave and "Command::Pause" not in leave
assert "self.room_songs.lock().take()" in leave and "self.room_mine.lock().clear()" in leave
detach = room_actor.split("pub(super) fn finish_room(", 1)[1].split("/// Follows committed Changes", 1)[0]
assert "if !hosting || current_lacks" in detach
assert "self.queue_transport = Some(TransportStatus::Paused)" in detach
assert "self.following = None" in detach and "self.sequence.persist_membership(None)" in detach
assert "self.sequence.persist_state()" in detach and "self.dirty = true" in detach
assert "self.set_repeat(repeat)" in detach and "self.set_auto_dj(auto_dj, refill_threshold)" in detach
assert "self.auto_dj_in_flight = None" in detach
assert "expected_room = room.clone()" in room_host
for test in ("freequency_room_exit_preserves_host_transport_and_restores_local_controls",
             "freequency_room_exit_prunes_only_lacking_occurrences_and_keeps_guests_paused",
             "freequency_room_exit_does_not_start_stopped_host_or_resume_missing_track"):
    assert test in read("crates/rufin-core/src/playback/state_tests.rs")
assert "host keeps playable local playback" in room_docs
print("PASS: CP08-C host continuity, guest pause, safe room queue cleanup and local controls (native validation pending).")

# CP09-A: ensure corrective tests are selected on the same-SHA native gate, and
# prevent accidental reversion to the historical 0.6.0 installer identity.
required_native_tests = (
    ("lyrics", "freequency_bilingual_color_modes_preserve_legacy_and_saved_custom_colors", "crates/lyrics/src/lib.rs"),
    ("rufin-core", "freequency_bilingual_colors_round_trip_as_choices", "crates/rufin-core/src/settings/file.rs"),
    ("ui", "freequency_bilingual_color_css_respects_mode_and_custom_fallback", "crates/ui/src/preferences/appearance.rs"),
    ("rufin-core", "freequency_untimed_radio_projection_keeps_companions_without_a_clock", "crates/rufin-core/src/lyrics/mod.rs"),
    ("web", "restricted_controller_preserves_saved_lan_and_disabled_default", "crates/web/src/controller.rs"),
    ("rufin-core", "freequency_room_exit_preserves_host_transport_and_restores_local_controls", "crates/rufin-core/src/playback/state_tests.rs"),
    ("rufin-core", "freequency_room_exit_prunes_only_lacking_occurrences_and_keeps_guests_paused", "crates/rufin-core/src/playback/state_tests.rs"),
    ("rufin-core", "freequency_room_exit_does_not_start_stopped_host_or_resume_missing_track", "crates/rufin-core/src/playback/state_tests.rs"),
)
native_filters = re.findall(r"^run_filter ([\w-]+) ([\w-]+)$", test_runner, re.M)
for package, name, path in required_native_tests:
    assert re.search(r"\bfn\s+" + re.escape(name) + r"\s*\(", read(path)), (package, name)
    assert any(owner == package and selector in name for owner, selector in native_filters), (package, name)
for check in ("python scripts/freequency/test-playlist-hierarchy.py", "node scripts/freequency/test-folder-scope.mjs"):
    assert check in regressions and regressions.index(check) < regressions.index("Set up MSYS2 UCRT64")
assert f"FREEQUENCY-{VERSION}-arm64-setup.exe" in read("scripts/freequency/build-windows.sh")
assert f"FREEQUENCY-{VERSION}-setup.exe" in read("scripts/freequency/test-build-windows-flow.py")
assert f"FREEQUENCY {VERSION}-dev" in read("LEIA-ME.txt")
assert f"FREEQUENCY-{VERSION}-dev-Windows-x64" in read("README-FREEQUENCY-PTBR.md")
assert "(0.6.1 dev)" in workflow and "(0.6.1 dev)" in regressions
print("PASS: CP09-A 0.6.1 artifact identity, corrective native filter coverage and portable preflight gate (native validation pending).")

# CP09-B: retest groups must retain every original issue exactly once; the
# discarded REG-060-20 must neither be reintroduced nor counted as a pass.
preparation = read("freequency/PREPARACAO-0.6.1.md")
protocol = preparation.split("## CP09-B — Integração e protocolo de homologação CP10", 1)[1]
group_text = protocol.split("**Sequência agrupada de reteste**", 1)[1].split("**Baseline comparável:**", 1)[0]
group_ids = []
for row in group_text.splitlines():
    columns = row.split("|")
    if len(columns) >= 5 and re.fullmatch(r"\s*\d{2}(?:, \d{2})*\s*", columns[2]):
        group_ids.extend(int(value) for value in columns[2].split(","))
assert sorted(group_ids) == [i for i in range(1, 37) if i != 20], group_ids
assert "backup pré-migração" in protocol and "esquema 79 para 80" in protocol
print("PASS: CP09-B retest groups retain all 35 original issues, with schema rollback and real evidence policy; Windows acceptance pending.")


# CP10-C02: exclusive artist presentation, desktop separation and one settings entry.
assert "freequency_artist_media_exclusive_lyrics_mode_migrates_legacy_pairs" in read("crates/rufin-core/src/settings/app.rs")
assert "settings.combined = false" in right_panel
assert 'id="visualizer_settings"' not in read("crates/ui/resources/player/right_panel.ui")
assert "self.settings_button.set_visible(false)" in read("crates/ui/src/player/lyrics/view.rs")
assert "gtk::PositionType::Left" in quick and "boundary.compute_bounds(&button)" in quick
assert "Lyrics and visualizer settings" in quick
assert "freequency-artist-behind .lyrics-row" in lyrics_style
assert "color: var(--lyrics-highlight-color, var(--accent-color));" in lyrics_style
assert "park_artist_decoder" in animation and "if !owner.park_artist_decoder()" in animation
assert "Animations and videos" in photo and 'filter.add_mime_type("video/webm")' in photo
print("PASS: CP10-C02 exclusive legacy mode, separate visualizer, shared settings anchor, contrast, supported media picker and parked decoder; native validation pending.")

# CP10-C03: a stable centered core, restart memory independent of DSP, and
# no implicit auxiliary dismissal or preference mutation inside dock reflow.
assert "available - core - panels.width() - start" in bottom
assert "player.dock_core.compute_bounds(&parent)" in bottom
assert "self.align_dock_popup_at(popover, None, 0)" in bottom
assert "BOTTOM_PLAYER_VOLUME_SLOT_LAYOUT_WIDTH: i32 = BOTTOM_PLAYER_VOLUME_SLOT_WIDTH" in bottom
reflow = bottom.split("fn reflow_dock_popovers", 1)[1].split("pub(crate) fn sync_dock_instrument_anchors", 1)[0]
assert "self.close_dock_aux(" not in reflow
assert "freequency-dock-space-suspended" in reflow
register = bottom.split("pub(super) fn register_dock_aux", 1)[1].split("fn forget_dock_aux", 1)[0]
assert "self.toggle_dock_panel(" not in register
assert "restore_for_startup()" in dock_build
assert "fn freequency_dock_restart_preserves_closed_and_compact_modes()" in dock_memory
assert "run_filter rufin-core freequency_dock_restart_" in test_runner
print("PASS: CP10-C03 centered geometry, temporary projection fallback, auxiliary preservation and restart memory; native rendering pending.")

# CP10-C04: search category migration respects saved preferences, numeric
# limits are explicit, artwork viewport rechecks geometry without per-tile timers.
smart_editor = read("crates/ui/src/editors/smart_playlist.rs")
smart_settings = read("crates/rufin-core/src/settings/mod.rs")
smart_xml = ET.fromstring(read("crates/ui/resources/preferences/dialogs/smart_playlist.ui"))
assert smart_xml.find(".//object[@id='limit_unlimited']") is not None
assert "smart_playlist_search_known" in smart_settings
assert "sections.insert(index + 1, SmartPlaylists)" in smart_settings
assert "fn freequency_smart_playlist_search_migrates_once_and_respects_choices()" in smart_settings
assert "fn freequency_smart_playlist_limit_is_explicit_and_positive()" in smart_editor
assert "self.last_valid_limit.get()" in smart_editor
assert "run_filter rufin-core freequency_smart_playlist_search_" in test_runner
assert "run_filter ui freequency_smart_playlist_limit_" in test_runner
viewport = read("crates/ui/src/widgets/artwork/viewport.rs")
assert "geometry_watch: RefCell<Option<glib::SourceId>>" in viewport
assert "monitor.wake_waiters();" in viewport
assert "self.geometry_watch.get_mut().take()" in viewport
art_editor = read("crates/ui/src/editors/metadata/artwork.rs")
assert "editor.artwork.export.connect_clicked" in art_editor
assert "image.bytes.clone(), None, false" in art_editor
assert "Folder artwork is shared by tracks in this folder." in read("crates/ui/src/editors/metadata.rs")
assert 'root.path().join("cover.png")' in read("crates/sources/tests/local_changes.rs")
print("PASS: CP10-C04 smart playlist search migration and explicit limits, geometry-only cover wake, original-byte export and shared folder confirmation; native tests pending.")

# CP10-C05: only real editor/settings windows change presentation on Windows.
popup = read("crates/ui/src/widgets/popup.rs")
native_editor = popup.split("pub fn present_independent_dialog", 1)[1].split("pub fn hide_popover_while_open", 1)[0]
for token in ('cfg!(target_os = "windows")', 'dialog.present(None::<&gtk::Widget>)',
              'window.set_transient_for(Some(&owner))', 'window.set_destroy_with_parent(true)',
              'window.set_modal(true)', 'window.set_resizable(true)',
              'window.insert_action_group("win", Some(application_window))',
              'hide_popover_while_open(dialog, parent)'):
    assert token in native_editor, token
selected_present = read("crates/ui/src/shell/shell/selected_ui.rs")
assert "self.register_selected_dialog(dialog);" in selected_present
assert "session.dialogs.register(&dialog)" in selected_present
assert "present_light_dismiss_dialog(dialog, &self.chrome.window)" in selected_present
assert "present_independent_dialog(dialog, &self.chrome.window)" in selected_present
assert "shell.present_selected_editor(&dialog)" in read("crates/ui/src/editors/metadata.rs")
assert "present_independent_dialog(&dialog, &shell.chrome.window)" in read("crates/ui/src/preferences/preferences/mod.rs")
assert "freequency_metadata_track_artist_edit_preserves_album_and_other_track" in read("crates/sources/tests/local_changes.rs")
assert "run_filter sources freequency_metadata_track_artist_edit_preserves_album_and_other_track" in test_runner
print("PASS: CP10-C05 separate Windows dialogs, original window actions and selected-source lifetime, artist edit isolation regression registered; native validation pending.")
