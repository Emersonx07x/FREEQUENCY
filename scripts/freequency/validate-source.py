#!/usr/bin/env python3
from pathlib import Path
import json, re, subprocess, tomllib, xml.etree.ElementTree as ET
from collections import Counter
root=Path(__file__).resolve().parents[2]
def read(p): return (root/p).read_text(encoding='utf-8')
theme=json.loads(read('resources/themes/freequency-premium.json'))
assert theme['mode']=='dark'
assert len(theme['accents']) == 6
assert 'builtin:freequency-premium' in read('crates/rufin-core/src/settings/app.rs')
assert '"freequency-premium"' in read('crates/rufin-core/src/themes.rs')
for theme_id in ('premium','metallic','piano','midnight','carbon','oled'):
    theme_name='freequency-'+theme_id
    assert f'"{theme_name}"' in read('crates/rufin-core/src/themes.rs')
    assert json.loads(read(f'resources/themes/{theme_name}.json'))['mode']=='dark'
assert 'FREEQUENCY Black Modern' in read('resources/themes/freequency-premium.json')
assert 'toggle_vinyl_player' in read('crates/ui/src/player/fullscreen.rs')
assert 'TransportStatus::Playing' in read('crates/ui/src/player/vinyl.rs')
assert 'views.visualizer.levels' in read('crates/ui/src/player/vinyl.rs')
assert 'shell.player_ui.toggle_vinyl_player();' in read('crates/ui/src/shell/shell/navigation.rs')
# Checkpoint 20 moved the integration to the approved Connect menu.
assert 'present_lastfm_preferences' in read('crates/ui/src/shell/shell/topbar.rs')
assert 'present_lastfm_preferences' not in read('crates/ui/src/player/bottom.rs')
assert 'freequency_artist_images' in read('crates/ui/src/library/artist_photo.rs')
assert 'artist_photo::media_dock_content' in read('crates/ui/src/player/right_panel.rs')
assert 'artist_lyrics_layer' in read('crates/ui/src/player/fullscreen.rs')
assert 'dominant_color' in read('crates/ui/src/player/fullscreen_background.rs')
assert 'freequency_neon_animated' in read('crates/ui/src/shell/shell/brand_glow.rs')
assert 'brand_glow::install' in read('crates/ui/src/shell/shell/navigation.rs')
assert 'freequency_discord_id' in read('crates/ui/src/preferences/preferences/integrations.rs')
assert 'pub const DEFAULT_CLIENT_ID: &str = "1584666998837608570";' in read('crates/rufin-core/src/presence/mod.rs')
assert 'self.client_id == UPSTREAM_CLIENT_ID' in read('crates/rufin-core/src/presence/mod.rs')
ET.parse(root/'crates/ui/resources/shell/navigation.ui')
ET.parse(root/'crates/ui/resources/preferences/integrations.ui')
assert 'FREEQUENCY-0.6.1-setup.exe' in read('.github/workflows/freequency-windows.yml')
assert '7_680' in read('crates/rufin-core/src/settings/layout.rs')
assert 'FREEQUENCY_UPDATES_ENABLED: bool = false' in read('crates/rufin-core/src/release_update.rs')
assert 'subscribe_equalizer' in read('crates/ui/src/player/bottom.rs')
assert 'current_meter_snapshot' in read('crates/ui/src/player/bottom.rs')
assert 'current_meter_peaks' in read('crates/rufin-core/src/playback/equalizer.rs')
assert 'InMemoryRandomAccessStream' in read('crates/desktop-integration/src/media_controls.rs')
assert 'identity_actions' in read('crates/ui/src/player/bottom.rs')
assert 'fullscreen_toggle.set_action_name(Some("win.toggle-fullscreen"))' in read('crates/ui/src/shell/shell/topbar.rs')
ET.parse(root/'crates/ui/resources/shell/topbar.ui')
assert 'Temporizador de suspensão' in read('locales/pt_BR.po')
assert 'Enter your Last.fm API key and shared secret first.' in read('locales/pt_BR.po')
assert 'new code' not in read('crates/ui/resources/shell/topbar.ui')
assert 'catalog.artist(' in read('crates/ui/src/player/right_panel.rs')
assert 'local.freequency.player' in read('CMakeLists.txt')
assert 'FREEQUENCY.exe' in read('cmake/RufinWindowsInstall.cmake.in')
assert 'FREEQUENCY.exe' in read('packaging/windows/rufin.nsi')
assert 'Software\\Classes\\rufin' not in read('packaging/windows/rufin.nsi')
assert 'GNU GENERAL PUBLIC LICENSE' in read('LICENSE')
for suffix in ('','.Devel','.Nightly'):
    stem='local.freequency.player'+suffix
    assert (root/f'resources/icons/hicolor/512x512/apps/{stem}.png').is_file()
    ET.parse(root/f'resources/icons/hicolor/scalable/apps/{stem}.svg')
    ET.parse(root/f'resources/icons/hicolor/symbolic/apps/{stem}-symbolic.svg')
ET.parse(root/'crates/ui/resources/application/about.ui')
json.loads(read('CMakePresets.json'))
json.loads(read('packaging/windows/strings.json'))
workflow=read('.github/workflows/freequency-windows.yml')
assert 'workflow_dispatch:' in workflow and 'windows-latest' in workflow
assert {p.name for p in (root/'.github/workflows').glob('*.yml')} == {'freequency-windows.yml', 'freequency-regressions.yml'}
print('PASS: license, theme registrations, resolution, media meter, catalog artist, version identity, icon assets, installer isolation, manual workflow and structured files.')

# CP09-B: portable integration preflight; not a substitute for Gtk/Cargo/Windows.
# Check Builder objects, not dialog response IDs (which are local to each dialog).
ui_root = root / "crates/ui/resources"
ui_resources = {p.relative_to(ui_root).as_posix(): ET.parse(p).getroot()
                for p in sorted(ui_root.rglob("*.ui"))}
for resource, document in ui_resources.items():
    object_ids = Counter(obj.get("id") for obj in document.iter("object") if obj.get("id"))
    assert not any(count > 1 for count in object_ids.values()), (resource, object_ids)
    # Mirror the compiled resource rule in ui/build.rs.
    assert not (document.find("template") is not None and document.find("object") is not None), resource
ui_refs = 0
for path in sorted((root / "crates/ui/src").rglob("*.rs")):
    source = path.read_text(encoding="utf-8")
    for reference in re.findall(r'(?:let resource\s*=\s*|resource\s*=\s*|ui_resource::builder\(\s*)"([^"\n]+\.ui)"', source):
        name = reference.removeprefix("/app/rufin/rufin/ui/")
        assert name in ui_resources, (path.relative_to(root), name)
        ui_refs += 1
literal_includes = 0
for path in sorted((root / "crates").rglob("*.rs")):
    source = path.read_text(encoding="utf-8")
    for reference in re.findall(r'include_(?:bytes|str)!\(\s*"([^"\n]+)"\s*\)', source):
        assert (path.parent / reference).is_file(), (path.relative_to(root), reference)
        literal_includes += 1

workspace = tomllib.loads(read("Cargo.toml"))["workspace"]
locked_local = {(item["name"], item["version"]) for item in tomllib.loads(read("Cargo.lock"))["package"]
                if "source" not in item}
manifest_paths = sorted((root / "crates").glob("*/Cargo.toml")) + [root / "xtask/Cargo.toml"]
local_packages = set()
for manifest_path in manifest_paths:
    manifest = tomllib.loads(manifest_path.read_text(encoding="utf-8"))["package"]
    version = manifest["version"]
    if isinstance(version, dict):
        assert version.get("workspace") is True, manifest_path
        version = workspace["package"]["version"]
    assert (manifest["name"], version) in locked_local, manifest_path
    local_packages.add(manifest["name"])
for name, dependency in workspace["dependencies"].items():
    if isinstance(dependency, dict) and "path" in dependency:
        target = root / dependency["path"] / "Cargo.toml"
        package = tomllib.loads(target.read_text(encoding="utf-8"))["package"]["name"]
        assert package == dependency.get("package", name), (name, target)
        assert package in local_packages, (name, target)
runner = read("scripts/freequency/test-release-windows.sh")
for package in re.findall(r"^run_filter ([\w-]+) [\w-]+$", runner, re.M):
    assert package in local_packages, package
assert "windows-update-candidate" not in tomllib.loads(read("crates/windows-updater/Cargo.toml"))["features"]["default"]
print(f"PASS: CP09-B portable integration: {len(ui_resources)} UI resources, {ui_refs} literal UI references, "
      f"{literal_includes} literal includes, {len(local_packages)} local locked packages and regression package names; "
      "native resource loading and resolved target dependency graph pending.")
