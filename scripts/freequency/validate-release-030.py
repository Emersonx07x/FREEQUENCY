#!/usr/bin/env python3
"""Cross-check version, PT-BR catalog completeness and preserved local identity.
This is a source check, not msgfmt, cargo test, or a Windows build.
"""
from collections import Counter
import codecs
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[2]
VERSION = "0.3.0"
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
assert "validate-release-030.py" in workflow and "run_regression_tests" in workflow
assert "test-release-windows.sh" in workflow

identity = read("crates/app-identity/src/lib.rs")
paths = read("crates/rufin-core/src/paths.rs")
schema = read("crates/library/src/schema.rs")
assert 'STABLE_APP_ID: &str = "local.freequency.player"' in identity
assert 'STABLE_PROJECT_NAME: &str = "FREEQUENCY"' in identity
assert '"rufin-library.sqlite"' in paths and '"rufin.toml"' in paths
assert "STORE_VERSION: i64 = 79" in schema and "PRAGMA user_version = 79;" in schema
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
