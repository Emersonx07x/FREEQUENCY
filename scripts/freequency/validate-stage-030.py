#!/usr/bin/env python3
"""Static regression checks for checkpoint 0.3.0, stages 1, 2B, 2C, 2D, 2E and 3A; not a native build."""
from pathlib import Path
import ast
import re
import xml.etree.ElementTree as ET

root = Path(__file__).resolve().parents[2]

def read(path):
    return (root / path).read_text(encoding="utf-8")

expected = {
    "Ascending": "Crescente",
    "Descending": "Decrescente",
    "Date favorited": "Data de favoritação",
    "Time line": "Sincronizar linha",
    "Drag a marker on the waveform to move its line, or pick a line to time it word by word":
        "Arraste um marcador na forma de onda para ajustar a sincronização da linha ou selecione uma linha para sincronizá-la palavra por palavra.",
    "Most Played": "Mais reproduzidas",
    "Most Skipped": "Mais puladas",
    "Never Played": "Nunca reproduzidas",
    "Create mix": "Criar mix",
    "Mix inspired by album": "Mix inspirado no álbum",
    "Mix inspired by selection": "Mix inspirado na seleção",
    "Mix of similar artists": "Mix de artistas semelhantes",
    "Artist mix": "Mix do artista",
    "Genre mix": "Mix do gênero",
    "Mix by decade": "Mix da década",
    "Continuous playback (Auto DJ)": "Reprodução contínua (Auto DJ)",
    "Album radio": "Mix inspirado no álbum",
    "Track radio": "Mix inspirado na faixa",
    "Artist radio": "Mix inspirado no artista",
    "Genre radio": "Mix inspirado no gênero",
    "Playlist radio": "Mix inspirado na playlist",
    "Play radio": "Criar mix",
    "Local audio output is unavailable while casting": "Saída de áudio local indisponível durante a transmissão",
    "Reset bands": "Redefinir bandas",
    "Reset bands?": "Redefinir as bandas?",
    "Set all band gains to 0 dB. Other equalizer settings are kept.":
        "Ajusta o ganho de todas as bandas para 0 dB. As demais configurações do equalizador são mantidas.",
    "Use the advanced equalizer while casting": "Use o equalizador avançado durante a transmissão.",
    "This band layout is available in the advanced equalizer": "Esta configuração de bandas está disponível no equalizador avançado.",
    "Preset modified": "Predefinição modificada",
    "Advanced": "Avançado",
}

def po_field(block, name):
    match = re.search(rf'^{name} (".*")(\n(?:"[^\n]*"\n?)*)?', block, re.M)
    if not match:
        return None
    return "".join(ast.literal_eval(line) for line in
        [match[1]] + re.findall(r'^(".*")$', match[2] or "", re.M))

seen = set()
for block in read("locales/pt_BR.po").split("\n\n"):
    key = po_field(block, "msgid")
    if key not in expected:
        continue
    assert key not in seen, f"Duplicate translation: {key}"
    assert not re.search(r"^#,.*\bfuzzy\b", block, re.M), key
    assert po_field(block, "msgstr") == expected[key], key
    seen.add(key)
assert seen == set(expected), set(expected) - seen

cards = read("crates/ui/src/library/named_collections.rs")
assert cards.count("self.body.bind(&item.field(LibraryField::Title)") == 2
assert "smart_playlist_display_name(" in read("crates/ui/src/library/playlist_detail.rs")
assert "restore_maximized" in read("crates/ui/src/shell/shell/actions.rs")
bar = read("crates/ui/src/player/bottom.rs")
assert "floating_player_margin(" in bar
assert "freequency-floating-player" in bar
assert "&& !controls.live_stream.get()" in bar
assert "identity_actions.prepend(rating)" in bar
css = read("crates/ui/resources/style.css")
assert "border-radius: 18px" in css
assert "--lyrics-highlight-color, var(--accent-color)" in css
print("PASS: stage 1 translations, localized playlist titles, fullscreen restore, floating bar and accent hooks.")

# Check the actual header template, not the independent Radio page.
ui = ET.fromstring(read("crates/ui/resources/routes/detail_showcase.ui"))
button = ui.find(".//object[@id='radio']")
assert button is not None
assert button.find("./property[@name='tooltip-text']").text == "Create mix"
assert button.find(".//object[@id='radio_text']/property[@name='label']").text == "Create mix"
assert button.find(".//object[@class='GtkImage']/property[@name='icon-name']").text == "rufin-mix-symbolic"
showcase = read("crates/ui/src/library/detail_showcase.rs")
for expected_hook in (
    "subject.open_mix_menu(&shell, button)",
    "RadioPlayRequest::now(seed",
    "Route::AlbumArtistTracks(",
    "Route::ArtistTracks(",
    "Route::GenreDetail(",
    "album.year.and_then(mix_decade)",
    "min_year: Some(first)",
    "max_year: Some(last)",
    "set_auto_dj(!enabled)",
    "PlayTarget::Route(route.clone()), QueuePlacement::Now, true",
):
    assert expected_hook in showcase, expected_hook
assert "play_saved_mix(&queue, settings" in showcase
# Format labels must be reset on bind/unbind: recycled cells cannot retain old formats.
columns = read("crates/ui/src/library/columns.rs")
assert columns.count('bind_format_badge(&label, "")') == 2
assert "bind_format_badge(&label, &text)" in columns
assert "for class in FORMAT_BADGE_PALETTES" in columns
assert "label.set_tooltip_text(None)" in columns
for palette in ("lossless", "pcm", "compressed", "container", "neutral"):
    assert f'"format-badge-{palette}"' in columns
    if palette != "neutral":
        assert f".freequency-format-badge.format-badge-{palette}" in css
assert '("MPEG", "format-badge-neutral")' in columns
assert '("OGG", "format-badge-neutral")' in columns
print("PASS: stage 2B header mix actions, PT-BR labels, decade and format badge integration hooks.")

# Stage 2C: separate local-output menu, preserve casting, responsive placement and meter.
outputs = read("crates/ui/src/player/outputs.rs")
assert "volume_group.append(&local_output_button);" in bar
assert bar.index("volume_group.append(&local_output_button);") < bar.index("volume_group.append(&mute_button);")
assert "present_output_popover(button, &output_shell)" in bar
assert "present_local_output_popover(button, &app)" in bar
assert "player.local_output_button.set_visible(!popover)" in bar
assert "BOTTOM_PLAYER_ACTION_BUTTON_SIZE * 6" in bar
assert "FREEQUENCY_FLOATING_PLAYER_MARGIN: i32 = 14" in bar
assert '[("L", &left), ("R", &right)]' in bar
assert "owner.current_meter_snapshot()" in bar
assert 'popover.set_position(gtk::PositionType::Top)' in outputs
assert "playback_output_options(discovered)" in outputs
assert 'tr("Unavailable output"), false' in outputs
assert "settings.audio_output = id.clone()" in outputs
assert "is_physical_output(&shell.products.playback.playback_output())" in outputs
assert "request_audio_output_refresh(shell)" in outputs
assert ".freequency-local-output-button.active-toggle" in css
assert "local-output-selected" not in outputs
assert "freequency-peak-channel" in css
print("PASS: stage 2C local hardware selector, width budget, preserved casting and L/R peak meter hooks.")

# Stage 2D: one engine and per-output profile; no duplicate audio state or layout conversion.
quick = read("crates/ui/src/player/quick_equalizer.rs")
for hook in (
    'let editor = EqualizerSurface::new(&shell);',
    'owner.clone().subscribe_equalizer(String::new())',
    'owner.preview_equalizer(output.clone(), edit)',
    'owner.commit_equalizer(output).await',
    'owner.select_equalizer_preset(output, preset).await',
    'current.output == self.view.borrow().output',
    'current.cast || current.unavailable.is_some()',
    'layout == BandLayout::Classic10 && count == BAND_COUNT',
    'scale.add_mark(0.0, gtk::PositionType::Left',
    'gtk::Scale::with_range(gtk::Orientation::Vertical, -24.0, 12.0, 0.1)',
    'EqEdit::Flatten',
    'EqEdit::Enabled',
    'view.profile.bands',
    'self.commit_pending()',
    'listener.abort()',
):
    assert hook in quick, hook
assert 'EqEdit::Layout' not in quick
assert "root.append(&header);" in quick and "root.append(scroller);" in quick
assert "scroller.set_child(Some(&content));" in quick
assert "content.append(&fader_row);" in quick
assert "header.append(&enabled);" in quick
assert 'mod quick_equalizer;' in read("crates/ui/src/player/mod.rs")
assert 'player.quick_equalizer_button.set_visible(!popover && !player.dock_eq_button.is_visible())' in bar
assert 'crate::player::quick_equalizer::configure(' in bar
assert bar.index("volume_group.append(&quick_equalizer_button);") < bar.index("volume_group.append(&local_output_button);")
assert 'scale.quick-eq-scale > trough > highlight' in css
assert 'freequency-quick-eq-popover' in css

# Existing sidebar settings meet the roadmap's ordering requirement without duplicate UI.
sidebar = read("crates/ui/src/preferences/preferences/customization.rs")
reorder = read("crates/ui/src/preferences/preferences/reorder_row.rs")
assert 'sidebar.move_route(item, delta)' in sidebar
assert 'sidebar.reorder_route(source, item, after)' in sidebar
assert 'sidebar.set_route_visible(item, visible)' in sidebar
assert '.update_app_settings("sidebar setting"' in sidebar
assert 'install_row_reorder(' in reorder
assert 'Reordenação da barra lateral já atendida' in read("freequency/ROADMAP-0.3.0.md")
print("PASS: stage 2D quick equalizer hooks and preservation of existing sidebar reordering.")

# Discography preferences are independent of catalog metadata and use one group
# function for sorting, filtering, and counts; verify all presentation entry points.
discography = read("crates/library/src/collections.rs")
views = read("crates/library/src/catalog/views.rs")
settings = read("crates/rufin-core/src/settings/app.rs")
core_view = read("crates/rufin-core/src/view.rs")
artist_releases = read("crates/ui/src/library/artist_releases.rs")
artist = read("crates/ui/src/library/artist.rs")
dialog = read("crates/ui/src/library/discography.rs")
menus = read("crates/ui/src/menus/media_menus.rs")
assert 'pub const ARTIST_RELEASE_GROUPS: usize = DiscographyCategory::COUNT + 1' in discography
assert 'pub const COUNT: usize = 9;' in discography  # stored classes unchanged
assert 'self.release_group(artist, record, manual_categories)' in views
assert 'context.release_group(artist, album, manual_categories)' in views
assert 'manual.get(&uri).copied().unwrap_or(automatic).index()' in views
assert 'return crate::APPEARS_ON_GROUP' in views
assert 'release_group.is_none_or(|wanted| wanted == group)' in views
assert 'source_entity_parts(uri)' in settings
assert 'Arc::make_mut(&mut self.freequency_album_categories)' in settings
assert 'Arc::clone(&settings.freequency_album_categories)' in core_view
assert 'release_group.is_some()' in core_view
assert 'deserialize_artist_release_filters' in core_view
assert 'category_selector().connect_selected_notify' in artist
assert artist.count('release_group: filters.upgrade().and_then') == 2
assert 'index + 3' in artist_releases
assert 'Classify release' in menus and 'discography::choose' in menus
assert 'set_discography_category(&uri, category)' in dialog
assert 'shell.refresh_mounted_catalog()' in dialog
for key in ("Studio albums", "Live albums", "Compilations", "B-Sides", "Release category",
            "All releases", "Classify release", "Could not save release category"):
    assert re.search(r'(?m)^msgid "' + re.escape(key) + r'"\nmsgstr "[^"\n]+"', read("locales/pt_BR.po")), key
print("PASS: stage 2E discography ordering/filter hooks, preference persistence and PT-BR labels.")

# Radio station artwork has a separate, explicit opt-in, not a general external
# metadata opt-in. Cached cover access, song images and online permissions differ.
import json
radio = read("crates/ui/src/library/radio.rs")
radio_settings = read("crates/ui/resources/routes/radio_settings.ui")
ET.fromstring(radio_settings)
binding = read("crates/library/src/artwork.rs")
policy = read("crates/artwork/src/lib.rs")
pipeline = read("crates/artwork/src/pipeline.rs")
prefs = read("crates/rufin-core/src/settings/app.rs")
stations = read("crates/rufin-core/src/stations.rs")
assert 'station_logo: bool' in binding and 'station_logo: false' in binding
assert 'station_artwork_with_fallback' in stations
assert 'if let Some((key, revision)) = chosen' in binding
assert 'station_logo: true' in binding and 'is_station_logo' in policy
assert 'independent_logos: false' in prefs
assert 'self.application.radio.independent_logos && !self.no_third_parties()' in prefs
for hook in ['allows_cached(candidate)', 'allows_network(candidate)']:
    assert hook in pipeline
assert 'preview_with_policy' in read("crates/ui/src/widgets/artwork/mod.rs")
assert 'independent_logos' in radio_settings and 'retry_images' in radio_settings
assert 'artwork.retry_external()' in radio
assert 'station_monogram(&cover, &station.name)' in radio
assert 'artwork_generation' in radio and 'self.on_air.picture.replace(None)' in radio
assert 'stations::picture_editing' in radio and 'editor.change()' in radio
assert 'station-monogram-cover' in read("crates/ui/resources/style.css")
po = read("locales/pt_BR.po")
pot = read("locales/rufin.pot")
keys = {"Load radio logos independently", "Unavailable images",
        "Retry failed image downloads without deleting saved images.",
        "Edit station and image",
        "Choose a local station image, or remove it to use the automatic logo."}
for path in (root / "radio-stations").glob("*.json"):
    data = json.loads(path.read_text(encoding="utf-8"))
    assert data["logo"].startswith("https://")
    keys.update([data["description"], *data["genres"]])
    assert 'msgid(' + json.dumps(data["description"], ensure_ascii=False) + ')' in stations
for key in keys:
    assert len(re.findall(r'(?m)^msgid "' + re.escape(key) + r'"$', po)) == 1, key
    assert re.search(r'(?m)^msgid "' + re.escape(key) + r'"\nmsgstr "[^"\n]+"', po), key
    assert re.search(r'(?m)^msgid "' + re.escape(key) + r'"$', pot), key
print("PASS: stage 3A radio logo policy, fallback, existing manual editor, retry and localized catalogue hooks.")

# Radio 3B: independent favorites and a data-driven fallback for missing lyrics.
for filename, field in [
    ("radio.ui", "favorite_filter"), ("radio.ui", "favorite_empty"),
    ("radio_station_card.ui", "favorite"),
]:
    xml = ET.fromstring(read("crates/ui/resources/routes/" + filename))
    assert xml.find(f".//object[@id='{field}']") is not None, field
assert 'pub freequency_radio_favorites:' in prefs
assert 'freequency_radio_favorites: Default::default()' in prefs
assert 'pub fn favorite_identity' in stations and 'blake3::hash' in stations
assert 'pub fn now_playing' in stations and 'live.announced' in stations
assert 'show_station_favorite' in radio and 'favorite_filter.is_active()' in radio
assert 'settings.freequency_radio_favorites' in radio
assert 'station.key.is_some()' in radio
assert 'if !policy.allow_cached && !policy.allow_network' in read("crates/rufin-core/src/playback.rs")
assert 'radio_changed' in read("crates/ui/src/shell/shell/events.rs")
lyrics = read("crates/ui/src/player/lyrics/view.rs")
assert 'LyricsPaneContent::Radio { info: radio, inline_artwork: inline_radio_artwork }' in lyrics
assert lyrics.index('let content = if let Some(CurrentLyricsContent::Document') < lyrics.index('} else if let Some(radio) = radio')
assert 'stations::now_playing' in read("crates/ui/src/player/lyrics/panel.rs")
for key in ("Favorite station", "Remove station from favorites", "Favorite stations only",
            "Could not save station favorite", "No favorite stations found", "Live radio",
            "No song details announced by this station"):
    assert len(re.findall(r'(?m)^msgid "' + re.escape(key) + r'"$', po)) == 1, key
    assert re.search(r'(?m)^msgid "' + re.escape(key) + r'"\nmsgstr "[^"\n]+"', po), key
    assert re.search(r'(?m)^msgid "' + re.escape(key) + r'"$', pot), key
roadmap = read("freequency/ROADMAP-0.3.0.md")
assert "Etapa 4 — Performance & Optimization" in roadmap
assert "Etapa 5 — Integração e validação" in roadmap
print("PASS: stage 3B radio information, favorites persistence/filter hooks, translations and performance roadmap.")

# Discord 2.0: existing application ID, title status, secondary logo and
# public cover lookups. Validate the UI/backend wiring and intentional migration.
presence = read("crates/rufin-core/src/presence/mod.rs")
discord = read("crates/rufin-core/src/presence/discord/mod.rs")
cover_worker = read("crates/rufin-core/src/presence/discord/cover.rs")
metadata_cover = read("crates/metadata-lookup/src/cover.rs")
integrations = read("crates/ui/src/preferences/preferences/integrations.rs")
preferences_xml = ET.fromstring(read("crates/ui/resources/preferences/integrations.ui"))
settings_file = read("crates/rufin-core/src/settings/file.rs")
assert 'DEFAULT_CLIENT_ID: &str = "1584666998837608570"' in presence
assert 'APP_ICON_ASSET: &str = "rufin"' in presence
assert 'display_type: DisplayType::Track' in presence and 'DisplayType::Track => 2' in presence
assert 'if !self.status_v2' in presence and 'self.status_v2 = true' in presence
assert 'covered && activity.settings.show_logo' in presence
assert 'before.artwork_policy() != after.artwork_policy()' in presence
assert 'settings.show_covers && policy.allow_network' in discord
assert 'stored.ui.allows_external_metadata_lookup()' in discord
assert 'public_station_logo(&stream)' in discord
assert 'COVER_CACHE_LIMIT: usize = 32' in discord
assert 'revision && pending_key == key' in discord
assert 'if !request.still_allowed()' in cover_worker
assert 'public_album_cover_url(album, &request.key.lookups)' in cover_worker
assert 'if !tagged && let Some((artist, title)) = album.text()' in metadata_cover
assert 'cover_art_url(root, id, Some(500))' in metadata_cover
assert 'RELEASE_URL, album.release_id()' in metadata_cover
for ui_id, field in [("discord_covers_row", "show_covers"), ("discord_logo_row", "show_logo")]:
    assert preferences_xml.find(f".//object[@id='{ui_id}']") is not None
    assert f"settings.rich_presence.{field}" in integrations
    assert f'("discord.{field}", "/discord_{field}")' in settings_file
    assert f'"/discord_{field}"' in read("crates/web/src/preferences.rs")
    assert f'"/discord_{field}"' in read("web/templates/preferences.html")
assert '"/discord_status_v2"' in settings_file
for key in ("Show album covers on Discord", "Uses public images when external metadata lookup is allowed",
            "Show FREEQUENCY logo with cover", "Use the application logo as the small image",
            "Text shown under your username, when supported by Discord", "Paused"):
    assert len(re.findall(r'(?m)^msgid "' + re.escape(key) + r'"$', po)) == 1, key
    assert re.search(r'(?m)^msgid "' + re.escape(key) + r'"\nmsgstr "[^"\n]+"', po), key
    assert re.search(r'(?m)^msgid "' + re.escape(key) + r'"$', pot), key
print("PASS: stage 3C Discord title status, logo/cover options, privacy, public cover fallback, cache, and translations.")

# Stage 3D: separate motion preference, static grids, shared visible targets,
# bounded local file validation and independent still-image fallback.
photo = read("crates/ui/src/library/artist_photo.rs")
artist = read("crates/ui/src/library/artist.rs")
panel = read("crates/ui/src/player/right_panel.rs")
tile = read("crates/ui/src/widgets/artwork/tile.rs")
animation = read("crates/ui/src/widgets/artwork/animation.rs")
artwork = read("crates/ui/src/widgets/artwork/mod.rs")
settings = read("crates/rufin-core/src/settings/app.rs")
assert "freequency_artist_motion_images:" in settings
assert "freequency_artist_motion: bool = true" in settings
assert "settings.appearance.freequency_artist_motion && !settings.application.decorative_motion_reduced()" in photo
assert photo.index("appearance.freequency_artist_motion_images.get(identity)") < photo.index("appearance.freequency_artist_images.get(identity)")
assert "preferred.extend(original_candidates)" in photo
assert "file.take(IMAGE_LIMIT + 1)" in photo
assert "tokio::task::spawn_blocking(move || prepare_gallery_drop(path, kind))" in photo
assert "return prepare_motion(path).map(PreparedGalleryDrop::Motion)" in photo
assert "rufin_core::artwork::decode_rgba(&bytes, 128)" in photo
assert "if valid_motion(&path)" in photo
assert "Animation::new(bytes.into(), 128)" in photo
assert artist.count("super::artist_photo::motion_binding(") == 2
assert "super::artist_photo::binding(&shell, &row)" in read("crates/ui/src/library/grid_cells.rs")
assert "set_animation_mirrors(&[" in panel
assert "panel.artist_generation.get() != generation" in panel
assert "shell.artwork.bind_artwork_tile(&panel.artist_tile, artwork, 720)" in panel
assert "bind_playback_artwork_tile(&panel.artist_tile" not in panel
assert "picture.connect_map" in tile and "picture.connect_unmap" in tile
assert "self.playback || self.mirrors || self.request.cache_only" in tile
assert "tile.has_animation_mirrors() || request.cache_only" in artwork
assert "crate::player::widget_can_render(&picture)" in animation
assert "task.abort()" in animation and "async_channel::bounded" in animation
assert "MOTION_PRESENT_INTERVAL" in animation and "motion_clock.advance(Instant::now(), duration)" in animation
assert "deadline.saturating_duration_since(Instant::now())" in animation
assert "duration.max(Duration::from_millis(34))" not in animation
assert "motion_cap_preserves_source_timeline" in animation
assert "if presenting_frame.get()" in tile
assert "freequency_artist_motion" in read("crates/ui/src/preferences/preferences/themes.rs")
assert "serde_json.workspace = true" in read("crates/ui/Cargo.toml").split("[dev-dependencies]")[0]
for key, value in {
    "Select artist animation or video": "Escolher imagem animada ou vídeo…",
    "Remove animated artist image": "Remover imagem animada do artista",
    "Choose an animated GIF or WebP up to 32 MB.": "Escolha um GIF ou WebP animado de até 32 MB.",
    "Artist Motion": "Artist Motion",
    "Animate selected artist portraits; keep the still image when disabled.": "Animar as imagens escolhidas dos artistas; manter a foto estática ao desativar.",
}.items():
    entries = [block for block in read("locales/pt_BR.po").split("\n\n") if po_field(block, "msgid") == key]
    assert len(entries) == 1 and po_field(entries[0], "msgstr") == value, key
    assert not re.search(r"^#,.*\bfuzzy\b", entries[0], re.M)
print("PASS: stage 3D Artist Motion selection, local validation, still fallback, visibility lifecycle, settings and translations.")

# Compact rail: configurable Now Playing action shares the route button's presentation.
nav = read("crates/ui/src/shell/shell/navigation.rs")
assert 'SidebarRouteItem::NowPlaying => SidebarRouteDescriptor' in read("crates/rufin-core/src/route.rs")
assert 'activate_sidebar_item(&shell, item)' in nav
assert 'let button = rail_item_button(descriptor.title, descriptor.icon_name);' in nav
assert 'let text = gtk::Label::new(Some(&compact_sidebar_label_text(title)));' in nav
assert 'const COMPACT_NAV_ICON_SIZE: i32 = 24;' in nav
assert 'icon.set_pixel_size(COMPACT_NAV_ICON_SIZE);' in nav
assert 'icon.set_size_request(COMPACT_NAV_ICON_SIZE, COMPACT_NAV_ICON_SIZE);' in nav
assert 'icon.add_css_class("nav-icon");' in nav
assert 'adw::SidebarItem::new(&tr(descriptor.title))' in nav
assert 'msgid "Now Playing"\nmsgstr "Em execução"' in read("locales/pt_BR.po")
assert 'msgid "Now Playing"\nmsgstr ""' in read("locales/rufin.pot")
print("PASS: compact vinyl icon, localized label, shared layout and action.")

# Stage 3E: adaptive identity, theme contrast, real alpha contour and intensity.
glow = read("crates/ui/src/shell/shell/brand_glow.rs")
appearance = read("crates/ui/src/preferences/appearance.rs")
fullscreen = read("crates/ui/src/player/fullscreen.rs")
themes = read("crates/ui/src/preferences/preferences/themes.rs")
assert "pub enum FreequencyIntensity" in settings
assert "freequency_intensity: FreequencyIntensity = FreequencyIntensity::Balanced" in settings
assert "pub const ALL: [Self; 3] = [Self::Discreet, Self::Balanced, Self::Immersive]" in settings
assert "intensity.artwork_share()" in fullscreen
assert "contrast(accent, *surface) >= 4.5" in fullscreen
assert "freequency_contrast_surfaces" in appearance
assert "style.is_high_contrast()" in fullscreen
assert "!high_contrast" in fullscreen
assert "freequency_accent().unwrap_or_else" in fullscreen
assert "self.dynamic_intensity.get() == profile" in appearance
assert "&self.views.visualizer.sidebar_area" in fullscreen
assert "tile.connect_texture(Rc::new" in fullscreen
assert "idle_add_local_once" in fullscreen
assert "FreequencyIntensity::ALL" in themes
assert "gtk::StringList::new" in themes
assert "set_app_setting(\"FREEQUENCY accent intensity\"" in themes
assert "brand_glow::install" in nav
assert "fn masks(occupied:" in glow and "if occupied[index] { continue; }" in glow
assert "local.freequency.player.png" in glow
assert "TextureDownloader::new(&texture)" in glow and "alpha| *alpha >= 96" in glow
brand_ui = ET.fromstring(read("crates/ui/resources/shell/navigation.ui"))
brand_size = int(re.search(r"const LOGO_SIZE: usize = (\d+);", glow)[1])
mask_size = int(re.search(r"const SIZE: usize = (\d+);", glow)[1])
halo_radius = int(re.search(r"const RADIUS: usize = (\d+);", glow)[1])
assert mask_size >= brand_size + 2 * halo_radius
brand_overlay = next(o for o in brand_ui.findall(".//object[@class='GtkOverlay']")
                     if o.find(".//object[@id='brand_neon']") is not None)
brand_image = next(i for i in brand_overlay.findall(".//object[@class='GtkImage']")
                   if i.find("./property[@name='icon-name']").text == "local.freequency.player")
assert int(brand_image.find("./property[@name='pixel-size']").text) == brand_size
assert all(int(brand_overlay.find(f"./property[@name='{dim}-request']").text) >= mask_size
           for dim in ("width", "height"))
assert "mask_surface(&self.edge" in glow and "cr.arc(" not in glow
assert "area.connect_unmap" in glow and "id.remove()" in glow
assert "window_can_render" in glow and "33_333" in glow
assert "freequency-playing-cover" in css and "freequency-playing-cover" in read("crates/ui/src/widgets/cover_controls.rs")
for color in ("#7fbba5", "#dfb573", "#e76577"):
    assert any("freequency-peak-meter progressbar" in line and color in line for line in css.splitlines())
assert "var(--lyrics-highlight-color, var(--accent-color))" in css
for label, value in {
    "Discreet":"Discreto", "Balanced":"Equilibrado", "Immersive":"Imersivo",
    "Accent intensity":"Intensidade das cores de destaque",
    "Controls artwork colour, highlights and logo illumination.":"Controla a cor da capa, os destaques e a iluminação do logotipo.",
    "Animated logo illumination":"Iluminação animada do logotipo",
}.items():
    entries = [block for block in read("locales/pt_BR.po").split("\n\n") if po_field(block, "msgid") == label]
    assert len(entries) == 1 and po_field(entries[0], "msgstr") == value, label
print("PASS: stage 3E adaptive identity, real logo contour, intensity, contrast/fallback hooks, color semantics and translations.")

# Stage 3F: make the editor independent of the display cover choice, and
# propagate changes to the queue window and existing playback cover requests.
own = read("crates/library/src/artwork.rs")
assert "pub async fn track_own_artwork_binding(" in own
assert "Art::Track(track.raw())" in own
local_metadata = read("crates/sources/src/source/metadata.rs")
assert ".track_own_artwork_binding(row.track_key, &cancel)" in local_metadata
assert "kind == SourceEntityKind::Track && draft.artwork.can_embed" in local_metadata
assert "draft.artwork.storage = crate::ArtworkStorage::Embedded;" in local_metadata
assert ".track_own_artwork_binding(track.track_key" in read("crates/rufin-core/src/metadata.rs")
queue = read("crates/rufin-core/src/playback/queue.rs")
assert "fn shows_source(" in queue
assert "source_refresh_is_limited_to_shown_queue_rows" in queue
state = read("crates/rufin-core/src/playback/state.rs")
assert "library::Scope::Collections { source }" in state
assert "self.sequence.shows_source" in state
events = read("crates/ui/src/shell/shell/events.rs")
assert "changed.sources.contains(&source)" in events
assert events.count(".cover.refresh_bound_artwork_size()") == 2
assert "let own = catalog" in read("crates/library/tests/scan.rs")
print("PASS: stage 3F own-cover editor, inherited cover refresh, queue window and playback cache hooks.")

# 3G: report the backend format only for the selected physical output; preserve Last.fm
# outbox items if a success response is incomplete.
assert "matches!(output, PlaybackOutput::Local)" in outputs
assert "output_projection_matches(&player.controls, id)" in outputs
assert "stream.held_format.as_ref()?" in outputs
assert "presentation::output_check(Some(current))" in outputs
assert 'tr("Output format not reported")' in outputs
assert "follow_while_mapped(&content" in outputs
assert "old_output_projection_does_not_label_a_new_device" in outputs
presentation = read("crates/rufin-core/src/settings/presentation.rs")
assert "held_output_format_uses_negotiated_valid_bits_and_rate" in presentation
assert 'format!("{format} · {}", output_alterations_text(changes))' in presentation
lastfm = read("crates/rufin-core/src/scrobbling/services/audioscrobbler.rs")
assert "service.api_url() == LASTFM_API_URL" in lastfm
assert "confirmed_lastfm_scrobbles(&value, scrobbles.len()).ok_or_else" in lastfm
assert 'DeliveryError::retry("Last.fm returned incomplete scrobble confirmation")' in lastfm
assert "items.len() != expected" in lastfm
assert "lastfm_requires_a_result_for_every_submitted_listen" in lastfm
for label, value in {
    "Output format not reported":"Formato de saída não informado",
    "Negotiated output":"Saída negociada",
}.items():
    entries = [block for block in read("locales/pt_BR.po").split("\n\n") if po_field(block, "msgid") == label]
    assert len(entries) == 1 and po_field(entries[0], "msgstr") == value, label
print("PASS: stage 3G physical output negotiation, selected device guard, PT-BR labels and Last.fm confirmation hooks.")

# 4A: performance profiles affect visual work only, with persistent preferences.
profile = read("crates/rufin-core/src/settings/app.rs")
assert "pub enum FreequencyPerformanceProfile" in profile
resource_policy = read("crates/rufin-core/src/resource_policy.rs")
assert "max_visualizer_fps: 20" in resource_policy
assert "Balanced => 30" in resource_policy and "_ => 180" in resource_policy
assert "self.resources().visualizer_fps(configured)" in profile
assert "self.reduce_motion || self.freequency_performance_profile.reduces_decorative_motion()" in profile
assert re.search(r'#\[serde\(default\)\]\s+freequency_performance_profile: FreequencyPerformanceProfile', profile)
assert '("general.performance_profile", "/freequency_performance_profile")' in read("crates/rufin-core/src/settings/file.rs")
general = ET.fromstring(read("crates/ui/resources/preferences/general.ui"))
row = general.find(".//object[@id='performance_profile_row']")
assert row is not None
assert [item.text for item in row.findall(".//item")] == ["Economical", "Balanced", "Complete"]
profile_ui = read("crates/ui/src/preferences/preferences/mod.rs")
assert "performance_profile_controls(shell, &performance_profile_row)" in profile_ui
assert "settings.application.freequency_performance_profile," in profile_ui
visualizer = read("crates/ui/src/player/visualizer.rs")
assert ".visualizer_fps(preferences.visualizer.fps_limit)" in visualizer
assert "*observer = active.then(|| shell.products.playback.observe_visualizer())" in visualizer
assert "if visible != observer.is_some()" not in visualizer
assert "if self.enabled.get()" in animation and "self.current.replace(self.poster.clone())" in animation
assert "self.animations.borrow_mut().set_enabled(enabled)" in artwork
assert "gtk_settings.connect_gtk_enable_animations_notify" in artwork
assert "decorative_motion_reduced()" in read("crates/ui/src/preferences/appearance.rs")
assert "decorative_motion_reduced()" in read("crates/ui/src/shell/shell/navigation.rs")
for label, value in {'Performance': 'Desempenho', 'Performance profile': 'Perfil de desempenho', 'Limit visual work without changing your audio settings.': 'Limita o processamento visual sem alterar as configurações de áudio.', 'Economical': 'Econômico', 'Complete': 'Completo', 'Up to 20 FPS; decorative animations paused.': 'Até 20 FPS; animações decorativas pausadas.', 'Up to 30 FPS; animations follow your preferences.': 'Até 30 FPS; animações conforme suas preferências.', 'Uses your configured FPS and animation settings.': 'Usa suas configurações de FPS e animações.', 'Balanced': 'Equilibrado'}.items():
    entries = [block for block in read("locales/pt_BR.po").split("\n\n") if po_field(block, "msgid") == label]
    assert len(entries) == 1 and po_field(entries[0], "msgstr") == value, label
    assert sum(po_field(block, "msgid") == label for block in read("locales/rufin.pot").split("\n\n")) == 1, label
print("PASS: stage 4A performance profiles, persisted preference, visualizer observer and frame cap, static artwork policy and PT-BR labels.")

# 4B: previews start only on demand; waveform resampling and retained texture budget.
video = read("crates/rufin-core/src/video_previews.rs")
selection = video.split("pub(crate) fn current_changed", 1)[1].split("fn start(", 1)[0]
assert "pending: input" in selection and "self.runtime.spawn" not in selection
assert "selected.pending.take()?" in video and "self.start(uri, request, input)" in video
assert "selected.uri == uri && selected.request == request" in video and "if stale()" in video
bottom = read("crates/ui/src/player/bottom.rs")
assert "cached_bars.borrow_mut().take()" in bottom
assert "waveform_bar_count(width)" in bottom and "Arc::ptr_eq(previous, next)" in bottom
assert bottom.count("rufin_core::runtime::waveform_bars(") == 1
assert "self.position.replace(position) == position" in bottom
assert "self.views.visualizer.tick_host.set(None)" in visualizer
assert "host.add_tick_callback" in visualizer and "fn visualizer_tick_host" in visualizer
assert "super::widget_can_render(&stage.area)" in visualizer
assert "refresh_animation_visibility" in artwork and "refresh_animation_visibility" in bottom
cache = read("crates/ui/src/widgets/artwork/texture_cache.rs")
resource_policy = read("crates/rufin-core/src/resource_policy.rs")
assert "bytes: 16 * 1024 * 1024" in resource_policy
assert "bytes: 32 * 1024 * 1024" in resource_policy
assert "fn set_budget" in cache and "self.evict_to_limits();" in cache
assert "self.textures.borrow_mut().set_budget(texture_budget)" in artwork
print("PASS: stage 4B demand-triggered video previews, cached waveform bars, visible surface frame clock and economic texture budget.")

# 4C: coalesced background work, optional artist backdrop, startup window preference.
settings = read("crates/rufin-core/src/settings/app.rs")
startup = read("crates/ui/src/shell/shell/build.rs")
desktop = read("crates/ui/src/shell/player/desktop/mod.rs")
assert '#[serde(default = "default_start_maximized")]' in settings
assert 'pub freequency_start_maximized: bool' in settings
assert 'freequency_start_maximized: default_start_maximized()' in settings
assert 'fn default_start_maximized() -> bool {\n    cfg!(target_os = "windows")' in settings
assert '("general.start_maximized", "/freequency_start_maximized")' in read("crates/rufin-core/src/settings/file.rs")
assert 'if settings.freequency_start_maximized {\n        window.maximize();' in startup
assert startup.index("window.maximize();") < startup.index("let opening = Rc::new")
assert 'if !force_visible && settings.tray_enabled && settings.start_minimized && tray_available' in desktop
general = ET.fromstring(read("crates/ui/resources/preferences/general.ui"))
row = general.find(".//object[@id='start_maximized_row']")
assert row is not None and row.find("./property[@name='title']").text == "Start maximized"
assert '|settings| &mut settings.freequency_start_maximized' in profile_ui
assert 'msgid "Start maximized"\nmsgstr "Iniciar maximizado"' in read("locales/pt_BR.po")
analysis = read("crates/rufin-core/src/analysis.rs")
assert "near: Mutex<NearWork>" in analysis
assert "if near.running" in analysis and "near.running = false" in analysis
assert "near.pending = true" in analysis and "near.pending = false" in analysis
assert "seen.contains(&track)" in analysis and "near.lock().tracks.contains(&track)" in analysis
assert "settings.load().ui.application.analysis_form != AnalysisForm::WholeLibrary" in analysis
plugin = read("crates/rufin-core/src/plugins/mod.rs")
assert "payload: impl FnOnce() -> serde_json::Value" in plugin
assert plugin.index("if listeners.is_empty()") < plugin.index("let what = payload();")
assert "!owner.settings.load().plugins.allowed || owner.plugins.read().is_empty()" in plugin
assert "if !weak_popover.upgrade().is_some_and(|popover| popover.is_visible())" in bottom
assert "discovery.abort();" in bottom
assert "artist_ambience: RefCell<Option<gtk::cairo::ImageSurface>>" in showcase
assert "artist.tile.connect_static_texture_state" in showcase
assert "artist_ambience_surface(&pixels, width, height, stride)" in showcase
assert "width * 40 / longest" in showcase
assert "height * 40 / longest" in showcase
assert "if !presenting_frame.get()" in read("crates/ui/src/widgets/artwork/tile.rs")
assert "ARTIST_RELEASE_SECTION_GAP: i32 = 24" in artist_releases
assert "media.row.track.metadata.source_format.as_deref()" in bottom
assert "controls.format_badge.set_visible(" in bottom
print("PASS: stage 4C coalesced analysis, lazy plugin payloads, discovery visibility, artist ambience, playback format and maximized startup.")
