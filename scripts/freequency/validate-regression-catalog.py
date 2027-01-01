#!/usr/bin/env python3
"""Cheap source/target preflight, not a substitute for Cargo's native --list.

Follow ordinary Rust module declarations and explicit #[path] files, including
the library integration harness. Cargo still checks the actual cfg/features
and executable test catalog on Windows before running any filter in a target.
"""
from collections import defaultdict
from pathlib import Path
import re
import tomllib

ROOT = Path(__file__).resolve().parents[2]
RUNNER = ROOT / "scripts/freequency/test-release-windows.sh"
DECLARATION = re.compile(r"run_filter ([\w-]+) ([\w-]+)(?: ([\w-]+))?")
TEST = re.compile(
    r"(?m)^[ \t]*#\[(?:\w+::)*test(?:\([^\n]*\))?\]\s*"
    r"(?:#\[[^\n]*\]\s*)*(?:async\s+)?fn\s+(\w+)\s*\("
)
EXTERNAL_MOD = re.compile(
    r'(?m)^[ \t]*(?P<attrs>(?:#\[[^\n]*\][ \t]*\n[ \t]*)*)'
    r'(?:pub(?:\([^\n]*\))?\s+)?mod\s+(?P<name>\w+)\s*;'
)
INLINE_MOD = re.compile(
    r"(?m)^(?P<indent>[ \t]*)(?:pub(?:\([^\n]*\))?\s+)?mod\s+(?P<name>\w+)\s*\{"
)


def registrations(runner):
    result = []
    for line in runner.splitlines():
        if not line.startswith("run_filter "):
            continue
        match = DECLARATION.fullmatch(line)
        if not match:
            raise ValueError(f"Malformed filter registration: {line}")
        package, selector, target = match.groups()
        result.append((package, selector, target or "lib"))
    if not result or len(set(result)) != len(result):
        raise ValueError("Missing or duplicate regression registrations")
    return result


def source_catalog(entry, crate_dir, exclude=()):
    names = set()
    seen = set()

    def visit(path, modules, module_dir):
        path = path.resolve()
        if path in seen or not path.is_file():
            return
        seen.add(path)
        code = path.read_text(encoding="utf-8")
        names.update("::".join((*modules, name)) for name in TEST.findall(code))
        # A few selectors name inline test modules rather than functions.
        for match in INLINE_MOD.finditer(code):
            end = re.search(r"(?m)^" + re.escape(match["indent"]) + r"\}", code[match.end():])
            if end:
                names.update("::".join((*modules, match["name"], name))
                             for name in TEST.findall(code[match.end():match.end() + end.start()]))
        # The sources crate deliberately includes its local-file tests in
        # the unit-test harness instead of declaring them as a Cargo target.
        for relative in re.findall(
            r'include!\s*\(\s*concat!\s*\(\s*env!\("CARGO_MANIFEST_DIR"\)\s*,\s*"(/[^"]+\.rs)"\s*,?\s*\)\s*\)',
            code,
        ):
            included = crate_dir / relative.lstrip("/")
            visit(included, modules, included.parent)
        for match in EXTERNAL_MOD.finditer(code):
            name = match["name"]
            if name in exclude:
                continue
            override = re.search(r'#\[path\s*=\s*"([^"]+)"\]', match["attrs"])
            if override:
                child = path.parent / override[1]
            else:
                child = module_dir / f"{name}.rs"
                if not child.is_file():
                    child = module_dir / name / "mod.rs"
            visit(child, (*modules, name), module_dir / name)

    visit(entry, (), entry.parent)
    return names


def validate(root, runner):
    entries = registrations(runner)
    manifests = {}
    for path in (root / "crates").glob("*/Cargo.toml"):
        manifest = tomllib.loads(path.read_text(encoding="utf-8"))
        manifests[manifest["package"]["name"]] = (path.parent, manifest)
    by_target = defaultdict(list)
    for package, selector, target in entries:
        by_target[package, target].append(selector)
    errors = []
    for (package, target), selectors in by_target.items():
        if package not in manifests:
            errors.append(f"Unknown package: {package}")
            continue
        directory, manifest = manifests[package]
        exclude = ()
        if target in ("lib", "lib-default"):
            if target == "lib-default":
                if package != "windows-updater" or "windows-update-candidate" in manifest.get("features", {}).get("default", []):
                    errors.append(f"Invalid independent default feature mode: {package}")
                    continue
                exclude = ("candidate",)
            entry = directory / manifest.get("lib", {}).get("path", "src/lib.rs")
        else:
            declared = [item for item in manifest.get("test", []) if item.get("name") == target]
            if len(declared) != 1:
                errors.append(f"Undeclared integration target: {package}/{target}")
                continue
            entry = directory / declared[0].get("path", f"tests/{target}.rs")
        if not entry.is_file():
            errors.append(f"Missing test root: {entry}")
            continue
        catalog = source_catalog(entry, directory, exclude)
        for selector in selectors:
            if not any(selector in name for name in catalog):
                errors.append(f"No source test found: {package}/{target} / {selector}")
    if errors:
        raise ValueError("\n".join(errors))
    return len(entries), len(by_target)


if __name__ == "__main__":
    try:
        count, targets = validate(ROOT, RUNNER.read_text(encoding="utf-8"))
    except ValueError as error:
        raise SystemExit(str(error))
    print(f"PASS: {count} selectors across {targets} package/target/feature groups; "
          "native Cargo test listings remain mandatory.")
