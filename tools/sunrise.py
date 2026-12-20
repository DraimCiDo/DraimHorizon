#!/usr/bin/env python3
"""Build the Sunrise variant of the mod from the shared sources and platforms/sunrise.

The mod is written once, against Horizon's source (mixins/draimhorizon). Sunrise is a fork whose
crates, module layout and some native hook points differ, so this tool derives the Sunrise mixin
bundle instead of keeping a second copy of the 88k lines:

  resolve   list where each Horizon hook target lives in a Sunrise checkout
  generate  write target/sunrise/mods/<id>/ (manifest + translated sources) for horizon-mixins
  smod      write the flat Sunrise native project (the shipping path, packed by tools/package_flat.py)
  smod-check  validation of the packed .smod with the SDK tool (compiles it) and function index
  public-check  compile and test the public API crate independently of game-side mixins
  stage     generate, then apply it to the pinned Sunrise source with the pinned mixin tool

Source of truth for differences: platforms/sunrise/platform.toml and platforms/sunrise/overlay/.
"""
import argparse
import importlib.util
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import tomllib
import urllib.request
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
BUNDLE = ROOT / "mixins" / "draimhorizon"
# The product the bundle is generated for: Sunrise (a fork) or the official Horizon Nightly, whose source
# has the same layout (areas, generated module lists, typed hook events). DRAIM_TARGET picks it.
TARGET = os.environ.get("DRAIM_TARGET", "sunrise")
if TARGET not in ("sunrise", "horizon"):
    raise SystemExit(f"DRAIM_TARGET must be sunrise or horizon, not {TARGET}")
S = TARGET
PROFILE = os.environ.get("DRAIM_PROFILE", "full")
if PROFILE not in ("full", "preview") or (PROFILE == "preview" and S != "sunrise"):
    raise SystemExit("DRAIM_PROFILE must be full, or preview for Sunrise")
CLIENT = f"{S}-client"
CLIENT_SRC = f"crates/{CLIENT}/src"
GAME_ROOTS = (f"crates/{CLIENT}/src/game.rs", f"crates/{CLIENT}/src/game/")
MANIFEST = f"{S}-mod.toml"
PLATFORM = ROOT / "platforms" / S
# DRAIM_OUT (or the older SUNRISE_OUT) lets parallel work trees stage into their own folders.
_out = os.environ.get("DRAIM_OUT") or os.environ.get("SUNRISE_OUT")
OUT = Path(_out).resolve() if _out else ROOT / "target" / (S + ("-preview" if PROFILE == "preview" else ""))


def target_compat():
    """The pin block of the selected product, in the shape compatibility.json gives Sunrise."""
    data = json.loads((ROOT / "compatibility.json").read_text(encoding="utf-8"))
    if S == "sunrise":
        return data["sunrise"]
    return dict(repository=data["horizon_repository"], revision=data["horizon_revision"], channel=data["horizon_channel"],
                mixins_repository=data["horizon_mixins_repository"], mixins_revision=data["horizon_mixins_revision"],
                mixins_patch=data.get("mixins_patch", "tools/mixins/narrow-reference-rule.patch"))

# Horizon crate -> Sunrise crate. Longest names first so a prefix never wins.
CRATES = [] if S == "horizon" else [
    ("horizon_client_render", "sunrise_client_render"),
    ("horizon_client_core", "sunrise_client_core"),
    ("horizon_client_input", "sunrise_client_input"),
    ("horizon_client_lib", "sunrise_client"),
    ("horizon_client", "sunrise_client"),
    ("horizon_protocol", "sunrise_protocol"),
    ("horizon_world", "sunrise_world"),
    ("horizon_core", "sunrise_core"),
    ("horizon-client-render", "sunrise-client-render"),
    ("horizon-client-core", "sunrise-client-core"),
    ("horizon-client-input", "sunrise-client-input"),
    ("horizon-client-lib", "sunrise-client-lib"),
    ("horizon-client", "sunrise-client"),
    ("horizon-protocol", "sunrise-protocol"),
    ("horizon-world", "sunrise-world"),
    ("horizon-core", "sunrise-core"),
]
CRATE_DIRS = {
    f"{S}_client": f"{S}-client",
    f"{S}_client_render": f"{S}-client-render",
    f"{S}_client_lib": f"{S}-client-lib",
    f"{S}_client_core": f"{S}-client-core",
    f"{S}_client_input": f"{S}-client-input",
    "mod_render" if S == "horizon" else "sunrise_mod_render": f"{S}-mod-render",
}


def load_platform():
    """platform.toml plus every platform.d/*.toml: tables merge by key, arrays append."""
    platform = tomllib.loads((PLATFORM / "platform.toml").read_text(encoding="utf-8"))
    for path in sorted((PLATFORM / "platform.d").glob("*.toml")):
        merge_platform(platform, tomllib.loads(path.read_text(encoding="utf-8")), path.name)
    return platform


def merge_platform(base, extra, name):
    for key, value in extra.items():
        if isinstance(value, list):
            base.setdefault(key, []).extend(value)
        elif isinstance(value, dict):
            table = base.setdefault(key, {})
            for row, content in value.items():
                if isinstance(content, dict) and isinstance(table.get(row), dict):
                    table[row].update(content)
                elif row in table and table[row] != content:
                    raise SystemExit(f"platform.d/{name}: {key}.{row} conflicts with another file")
                else:
                    table[row] = content
        else:
            base[key] = value


def rename_crates(text):
    for old, new in CRATES:
        text = re.sub(rf"(?<![A-Za-z0-9_-]){re.escape(old)}(?![A-Za-z0-9_-])", new, text)
    return text


TEXT_RULES = []


def load_text_rules(platform):
    """Regex rewrites (pattern -> replacement) for names Sunrise spells differently."""
    TEXT_RULES[:] = [(re.compile(rule["pattern"]), rule["replace"], rule.get("files")) for rule in platform.get("rewrite", [])]


def rename_text(text, name=None):
    text = rename_crates(text)
    for pattern, replacement, files in TEXT_RULES:
        if files is None or name in files:
            text = pattern.sub(replacement, text)
    return text


def rename_deep(value):
    if isinstance(value, str):
        return rename_text(value)
    if isinstance(value, list):
        return [rename_deep(v) for v in value]
    if isinstance(value, dict):
        return {k: rename_deep(v) for k, v in value.items()}
    return value


def module_destination(file, platform):
    """Apply explicit source ownership to shared, overlay and synthetic modules alike."""
    mapping = platform.get("module_file", {})
    # Overlay rows are already Sunrise-spelled; shared rows retain Horizon paths.
    renamed_mapping = {rename_crates(old): new for old, new in mapping.items()}
    return mapping.get(file, renamed_mapping.get(file, rename_crates(file)))


def module_path(crate_dir, file):
    """The Rust module path of a source file; folders holding .game-area are not modules."""
    src = crate_dir / "src"
    parts = list(file.relative_to(src).with_suffix("").parts)
    out, current = [], src
    for index, part in enumerate(parts):
        current = current / part
        if index < len(parts) - 1 and (current / ".game-area").exists():
            continue
        out.append(part)
    if out and out[-1] == "mod":
        out.pop()
    return out


def sunrise_index(sunrise):
    """Every client-side source file by crate, with its text."""
    index = {}
    for crate, directory in CRATE_DIRS.items():
        base = sunrise / "crates" / directory
        for path in sorted((base / "src").rglob("*.rs")):
            index.setdefault(crate, []).append((path, base))
    return index


def split_target(target):
    """crate, module segments, owner (type or trait impl), function."""
    segments = re.split(r"::(?![^<]*>)", target)
    crate, rest = segments[0], segments[1:]
    function = rest[-1]
    owner_index = next((i for i, s in enumerate(rest[:-1]) if s[:1].isupper() or s.startswith("<")), len(rest) - 1)
    return crate, rest[:owner_index], "::".join(rest[owner_index:-1]), function


def resolve(sunrise, target):
    crate, modules, owner, function = split_target(rename_crates(target))
    index = sunrise_index(sunrise)
    pattern = re.compile(rf"\bfn\s+{re.escape(function)}\b")
    found = []
    for name in ([crate] if crate in index else list(index)):
        for path, base in index[name]:
            if pattern.search(path.read_text(encoding="utf-8", errors="ignore")):
                found.append((name, module_path(base, path), owner, path.relative_to(sunrise).as_posix()))
    return crate, modules, owner, function, found


def command_resolve(args):
    manifest = tomllib.loads((BUNDLE / "horizon-mixin.toml").read_text(encoding="utf-8"))
    rows = {}
    for injection in manifest["injection"]:
        crate, modules, owner, function, found = resolve(args.sunrise, injection["target"])
        direct = [f for f in found if f[0] == crate and f[1] == modules]
        rows[injection["id"]] = dict(
            target=rename_crates(injection["target"]),
            status="same" if direct else ("moved" if found else "missing"),
            candidates=[
                "::".join([f[0], *f[1], *([f[2]] if f[2] else []), function]) + f"  # {f[3]}"
                for f in found
            ][:6],
        )
    json.dump(rows, sys.stdout, indent=2, ensure_ascii=False)
    print()


def toml_value(value):
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, int):
        return str(value)
    if isinstance(value, str):
        return json.dumps(value, ensure_ascii=False)
    if isinstance(value, list):
        return "[" + ", ".join(toml_value(v) for v in value) + "]"
    if isinstance(value, dict):
        return "{ " + ", ".join(f"{k} = {toml_value(v)}" for k, v in value.items()) + " }"
    raise ValueError(f"unsupported TOML value: {value!r}")


def emit_manifest(manifest):
    """Write the subset of TOML the mixin manifest uses; the platform tool owns this format."""
    lines = []
    for name in ("mod", "compatibility"):
        lines += [f"[{name}]", *(f"{k} = {toml_value(v)}" for k, v in manifest[name].items()), ""]
    for section in ("crate", "module", "injection"):
        for entry in manifest.get(section, []):
            lines.append(f"[[{section}]]")
            for key, value in entry.items():
                if key == "bindings":
                    lines.append("bindings = [")
                    lines += [f"  {toml_value(b)}," for b in value]
                    lines.append("]")
                else:
                    lines.append(f"{key} = {toml_value(value)}")
            lines.append("")
    return "\n".join(lines)


def choose_candidate(found):
    """The one non-test definition, or None when the platform file must decide."""
    real = [f for f in found if not re.search(r"(_tests?|/tests?)(\.rs|/)", f[3] + "/")]
    return real[0] if len(real) == 1 else None


def platform_only_injections(rules, shared_ids):
    """Rules whose id the shared manifest lacks: Sunrise-only hooks, emitted as complete mixin rows."""
    rows = []
    for key, rule in rules.items():
        if key in shared_ids or rule.get("drop"):
            continue
        missing = [name for name in ("target", "helper") if name not in rule]
        if missing:
            raise SystemExit(f"platform injection {key}: not in the shared manifest, so it needs {' and '.join(missing)}")
        entry = dict(id=key, kind=rule.get("kind", "HEAD"))
        for name, value in rule.items():
            if name not in ("drop", "reason", "kind", "params", "helper_from"):
                entry[name] = value
        rows.append(entry)
    return rows


# GLFW button index (glfw_button) -> key.mouse.* as keybinds::mouse_name spells it; Other(n) is n + 1.
MOUSE_KEY_PRELUDE = """
    let key = if !game.native_playing() {
        "key.mouse.none"
    } else {
        match button {
            0 => "key.mouse.left",
            1 => "key.mouse.right",
            2 => "key.mouse.middle",
            3 => "key.mouse.4",
            4 => "key.mouse.5",
            5 => "key.mouse.6",
            6 => "key.mouse.7",
            7 => "key.mouse.8",
            _ => "key.mouse.none",
        }
    };
    let action = if pressed {
        mod_api::KeyAction::Press
    } else {
        mod_api::KeyAction::Release
    };"""
KEY_HELPER_SIGNATURE = re.compile(
    r"fn (\w+)\(\s*game: &mut crate::game::Game<'_>,\s*key: &str,\s*action: mod_api::KeyAction,\s*\) \{")


def derive_mouse_helpers(out, rules):
    """Write each `helper_from` rule's helper: the shared key helper fed from a GLFW button index."""
    for key, rule in rules.items():
        if "helper_from" not in rule or rule.get("drop"):
            continue
        source = (out / rule["helper_from"]).read_text(encoding="utf-8")
        text, count = KEY_HELPER_SIGNATURE.subn(
            lambda m: f"fn {m[1]}_mouse(game: &mut crate::game::Game<'_>, button: i32, pressed: bool) {{{MOUSE_KEY_PRELUDE}",
            source)
        if count != 1:
            raise SystemExit(f"platform injection {key}: {rule['helper_from']} has no (game, key, action) helper to derive from")
        target = out / rule["helper"]
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text, encoding="utf-8")


def command_generate(args):
    platform = load_platform()
    compat = target_compat()
    manifest = tomllib.loads((BUNDLE / "horizon-mixin.toml").read_text(encoding="utf-8"))
    load_text_rules(platform)
    frozen_path = PLATFORM / "targets.toml"
    frozen = tomllib.loads(frozen_path.read_text(encoding="utf-8")).get("target", {}) if frozen_path.exists() else {}
    rules = platform.get("injection", {})
    out = OUT / "mods" / manifest["mod"]["id"]
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)
    injections, report = [], []
    for injection in manifest["injection"]:
        rule = rules.get(injection["id"], {})
        if rule.get("drop"):
            report.append((injection["id"], "dropped", rule.get("reason", "")))
            continue
        entry = {k: rename_deep(v) for k, v in injection.items()}
        if "target" in rule:
            entry["target"] = rule["target"]
        elif args.sunrise is None or (S == "sunrise" and getattr(args, "stage", False)):
            # Sunrise uses #[path] to place modules under logical names unrelated to their folders.
            # The frozen targets use the logical names already validated against the SDK index.
            if injection["id"] not in frozen:
                raise SystemExit(f"injection {injection['id']}: not in platforms/{S}/targets.toml; run `freeze`")
            entry["target"] = frozen[injection["id"]]
        elif args.sunrise:
            crate, modules, owner, function, found = resolve(args.sunrise, injection["target"])
            if not [f for f in found if f[0] == crate and f[1] == modules]:
                best = choose_candidate(found)
                if best is None:
                    raise SystemExit(f"injection {injection['id']}: no unique Sunrise target; add it to platform.toml")
                entry["target"] = "::".join([best[0], *best[1], *([best[2]] if best[2] else []), function])
        for key in ("kind", "helper", "bindings", "cancellable", "selector", "require", "ordinal", "priority"):
            if key in rule:
                entry[key] = rule[key]
        for old, new in rule.get("params", {}).items():
            for binding in entry.get("bindings", []):
                binding["value"] = re.sub(rf"\b{re.escape(old)}\b", new, binding["value"])
        injections.append(entry)
    injections += platform_only_injections(rules, {i["id"] for i in manifest["injection"]})
    modules = []
    # Pure modules the mod crate shares with game-side code: copied to crate/ instead of the game.
    to_crate = []
    overrides = platform.get("module_override", {})
    for module in manifest["module"]:
        change = overrides.get(module["id"], {})
        if change.get("drop"):
            report.append((module["id"], "module dropped", change.get("reason", "")))
            continue
        if change.get("to_crate"):
            report.append((module["id"], "module moved to the mod crate", change.get("reason", "")))
            to_crate.append(module["source"])
            continue
        entry = {k: rename_deep(v) for k, v in module.items()}
        entry["file"] = module_destination(module["file"], platform)
        for key in ("file", "name", "source", "visibility"):
            if key in change:
                entry[key] = change[key]
        entry["file"] = module_destination(entry["file"], platform)
        modules.append(entry)
    for module in platform.get("module", []):
        module = dict(module)
        stage_file = module.pop("stage_file", None)
        # `launcher_only` modules stand in for items the launcher's copied game code cannot reach (the
        # source stage compiles the real tree, where the module already exists).
        if module.pop("launcher_only", False) and getattr(args, "stage", False):
            report.append((module["id"], "launcher-only module skipped", "source stage"))
            continue
        if stage_file is not None and getattr(args, "stage", False):
            module["file"] = stage_file
        module["file"] = module_destination(module["file"], platform)
        modules.append(module)
    if S == "sunrise":
        preview = tomllib.loads((PLATFORM / "preview.toml").read_text(encoding="utf-8"))
        injections, modules = preview_rows(injections, modules, preview)
    manifest_out = dict(
        mod=manifest["mod"],
        compatibility=dict(horizon_revision=compat["revision"]),
        crate=[] if S == "sunrise" else [{k: rename_crates(v) for k, v in c.items()} for c in manifest.get("crate", [])],
        module=modules,
        injection=injections,
    )
    (out / "horizon-mixin.toml").write_text(emit_manifest(manifest_out), encoding="utf-8")
    for path in sorted(BUNDLE.rglob("*")):
        if path.is_file() and path.name != "horizon-mixin.toml":
            target = out / path.relative_to(BUNDLE)
            target.parent.mkdir(parents=True, exist_ok=True)
            if path.suffix == ".rs":
                target.write_text(rename_text(path.read_text(encoding="utf-8"), path.relative_to(BUNDLE).as_posix()), encoding="utf-8")
            else:
                shutil.copyfile(path, target)
    overlay = PLATFORM / "overlay"
    if overlay.is_dir():
        for path in sorted(overlay.rglob("*")):
            if path.is_file():
                target = out / path.relative_to(overlay)
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(path, target)
    for source in to_crate:
        (out / "crate").mkdir(exist_ok=True)
        shutil.move(out / source, out / "crate" / source)
    # Pure files of a bundled crate that moved modules use: the mod crate owns them, and a rewrite
    # makes the bundled crate re-export them, so both sides share one type.
    for source in platform.get("crate_move", []):
        (out / "crate").mkdir(exist_ok=True)
        shutil.move(out / source, out / "crate" / Path(source).name)
    if platform.get("smod", {}).get("public_relay"):
        (out / "crate" / "relay_transport.rs").write_text(
            inline_relay(out / "relay_client" / "src", "crate::relay_transport", public=True),
            encoding="utf-8",
        )
    derive_mouse_helpers(out, rules)
    if S == "sunrise" and any(m["id"] == "session-reset" for m in modules):
        bind_native_session(out, injections, platform.get("independent_sources", []))
    traits = traitify_game_impls(out, modules, args.sunrise)
    import_traits(out, modules, injections, traits, platform.get("independent_sources", []))
    print(json.dumps(dict(out=str(out), injections=len(injections), modules=len(modules), dropped=report,
                          game_traits=traits), indent=2))


# Rust module paths of the non-`game.rs` files modules are mirrored into (`network/` and `runtime/`
# are areas, not modules), so a bundle can be generated without a Sunrise checkout.
PLATFORM_MODULE_PATHS = {
    f"{CLIENT_SRC}/game/network/remote/mod.rs": "game::remote",
    f"{CLIENT_SRC}/game/runtime/agent/mod.rs": "game::agent",
}
if S == "sunrise":
    PLATFORM_MODULE_PATHS.update({
        "crates/sunrise-client-gameplay/src/game/network/remote/mod_client.rs": "game::client_side::remote_client",
        "crates/sunrise-client-gameplay/src/game/runtime/agent/mod.rs": "game::client_side::agent",
    })
GAME_IMPL = re.compile(r"^impl (?P<path>(?:super::)?Game)<'_> \{\n", re.M)
METHOD = re.compile(r"^(?P<doc>(?:    ///[^\n]*\n)*)    (?:pub(?:\([^)]*\))? )?(?P<sig>fn [^{]*?)\s*\{", re.M | re.S)


def block_end(text, start):
    """Index just past the `}` closing the block whose `{` ends the line at `start`."""
    depth = 0
    for index in range(text.index("{", start), len(text)):
        if text[index] == "{":
            depth += 1
        elif text[index] == "}":
            depth -= 1
            if depth == 0:
                return index + 1
    raise SystemExit("unbalanced braces in an `impl Game` block")


def traitify(text, trait):
    """Turn each top-level `impl Game<'_> { ... }` into an extension trait and its impl: a Sunrise
    native mod compiles modules in another crate, where inherent impls on `Game` are refused (E0116)."""
    found = False
    while match := GAME_IMPL.search(text):
        found = True
        end = block_end(text, match.start())
        body = text[match.end():end - 1]
        sigs = [m["doc"] + "    " + re.sub(r"\s+", " ", m["sig"]).replace("( ", "(").replace(", )", ")") + ";"
                for m in METHOD.finditer(body)]
        body = re.sub(r"^    pub(?:\([^)]*\))? fn ", "    fn ", body, flags=re.M)
        replacement = (f"pub(crate) trait {trait} {{\n" + "\n".join(sigs) + "\n}\n\n"
                       f"impl {trait} for {match['path']}<'_> {{\n{body}}}")
        text = text[:match.start()] + replacement + text[end:]
        trait += "More"
    return text if found else None


def traitify_game_impls(out, modules, sunrise):
    """Convert modules that add methods to `Game`; return the trait paths callers must import."""
    traits = []
    for module in modules:
        path = out / module["source"]
        text = path.read_text(encoding="utf-8")
        if not GAME_IMPL.search(text):
            continue
        trait = "".join(part.title() for part in module["name"].split("_")) + "Game"
        if re.search(rf"\btrait {trait}\b", text):
            continue
        path.write_text(traitify(text, trait), encoding="utf-8")
        file = module["file"]
        known = PLATFORM_MODULE_PATHS.get(file)
        if file == f"{CLIENT_SRC}/game.rs" or (S == "sunrise" and file == "crates/sunrise-client-gameplay/src/game.rs"):
            owner = ["game"]
        elif known:
            owner = known.split("::")
        elif sunrise is not None:
            owner = module_path(Path(sunrise) / "crates" / CLIENT, Path(sunrise) / file)
        else:
            raise SystemExit(f"{module['id']}: pass --sunrise to place its Game trait")
        traits.append("::".join(["crate", *owner, module["name"], trait]))
    for module in modules:
        text = (out / module["source"]).read_text(encoding="utf-8")
        if module["name"] == "claim_borders_platform":
            traits += [f"crate::game::claim_borders_platform::{name}" for name in re.findall(r"pub\(crate\) trait (\w+)", text)]
    return sorted(set(traits))


def bind_native_session(out, injections, independent_sources):
    """Install cleanup before a full game helper first touches its controllers."""
    bound = set()
    for row in injections:
        helper = row["helper"]
        if helper in independent_sources or helper in bound:
            continue
        if not row["target"].startswith(("sunrise_client::game::", "sunrise_client_gameplay::game::")):
            continue
        path = out / helper
        text = path.read_text(encoding="utf-8")
        body = re.search(r"^fn [^{]*\{\n", text, re.M | re.S)
        if body is None:
            raise SystemExit(f"{row['id']}: missing native controller body")
        enter = ("    mod_draimhorizon::native_session::enter(\n"
                 "        crate::game::draimhorizon_session::claim_borders_reset,\n"
                 "        crate::game::draimhorizon_shutdown::claim_borders_map_exit,\n"
                 "    );\n")
        path.write_text(text[:body.end()] + enter + text[body.end():], encoding="utf-8")
        bound.add(helper)


def import_traits(out, modules, injections, traits, independent_sources=()):
    """Bring the extension traits into every module (file top) and helper (function body)."""
    if not traits:
        return
    uses = "".join(f"use {path} as _;\n" for path in traits)
    for module in modules:
        if module["source"] in independent_sources:
            continue
        path = out / module["source"]
        path.write_text(uses + path.read_text(encoding="utf-8"), encoding="utf-8")
    for injection in injections:
        if injection["helper"] in independent_sources:
            continue
        # Helpers below the game crate cannot name `crate::game`.
        game_crates = (f"{S}_client::", "sunrise_client_gameplay::") if S == "sunrise" else (f"{S}_client::",)
        if not injection["target"].startswith(game_crates):
            continue
        path = out / injection["helper"]
        text = path.read_text(encoding="utf-8")
        if all(f"use {p} as _;" in text for p in traits):
            continue
        body = re.search(r"^fn [^{]*\{\n", text, re.M | re.S)
        if body is None:
            raise SystemExit(f"{injection['id']}: helper has no function body")
        indented = "".join(f"    use {p} as _;\n" for p in traits)
        path.write_text(text[:body.end()] + indented + text[body.end():], encoding="utf-8")


SMOD_ID = "draimhorizon"
SMOD_DESCRIPTION = "Friends, map, chat, trades, waypoints. J: menu, M: map, B: trades, X: waypoint. /horizonmenu"
SMOD_GAME = "26.3"  # compatibility.json has no game field; override with sunrise.game when added
SMOD_CRATE = "mod-draimhorizon"
RELAY = "claim_borders_relay_client"
RELAY_PATH = f"crate::game::{RELAY}"
ROOTS_OLD = "rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned())"
ROOTS_NEW = (
    "rustls::RootCertStore {\n"
    "                roots: mod_draimhorizon::tls_roots_der()\n"
    "                    .into_iter()\n"
    "                    .map(|(subject, spki, constraints)| rustls::pki_types::TrustAnchor {\n"
    "                        subject: rustls::pki_types::Der::from_slice(subject),\n"
    "                        subject_public_key_info: rustls::pki_types::Der::from_slice(spki),\n"
    "                        name_constraints: constraints.map(rustls::pki_types::Der::from_slice),\n"
    "                    })\n"
    "                    .collect(),\n"
    "            }"
)
SMOD_CARGO = f"""[package]
name = "{SMOD_CRATE}"
version = "{{version}}"
edition = "2024"
license = "MIT"

[dependencies]
{S}-mod-api = {{ path = ".{S}/sdk/api/crates/{S}-mod-api" }}
"""
# Horizon's existing adapter links these key-exchange crates through the mod crate
# (exact versions, as relay_client pins them). Each platform adds the dependencies it actually owns.
# The lock must keep the game's dependency graph of every pinned package, so curve25519-dalek takes the
# feature set the game resolves (platforms/horizon/smod/Cargo.lock: the game's lock pruned to this crate).
HORIZON_CRYPTO = (
    ("curve25519-dalek", '{ version = "=4.1.3", default-features = false, features = ["rand_core"] }'),
    ("chacha20poly1305", '"=0.10.1"'),
    ("hkdf", '"=0.12.4"'),
    ("sha2", '"=0.10.9"'),
)


def mod_dependencies():
    dependencies = {
        "webpki-roots": '"=1.0.10"',
        "rustls-pki-types": '{ version = "=1.15.1", features = ["web"] }',
        "zeroize": '"=1.9.1"',
    }
    if S == "horizon":
        dependencies.update(HORIZON_CRYPTO)
    dependencies.update(load_platform().get("smod", {}).get("dependencies", {}))
    return "".join(f"{name} = {spec}\n" for name, spec in dependencies.items())


CRYPTO_PATH = re.compile(r"(?<![\w:])(curve25519_dalek|chacha20poly1305|hkdf|sha2)::")
INLINE_DECL = re.compile(r"^(?P<pub>pub\s+)?mod\s+(?P<name>\w+);[ \t]*$", re.M)


def inline_relay(src, relay_path=RELAY_PATH, public=False):
    """Inline the existing background client into a game module or its public mod counterpart."""
    def load(name):
        text = (src / name).read_text(encoding="utf-8")
        text = re.sub(r"^//!", "//", text, flags=re.M)
        text = re.sub(r"\bcrate::", relay_path + "::", text)
        text = text.replace(ROOTS_OLD, ROOTS_NEW)
        if public:
            text = text.replace("mod_draimhorizon::", "crate::")
        if S == "horizon" and not public:
            text = CRYPTO_PATH.sub(lambda m: f"mod_draimhorizon::{m[1]}::", text)
        return text

    nested = {
        "crypto": "crypto.rs", "language": "language.rs", "translation": "translation.rs",
        "translation_languages": "translation_languages.rs", "translation_text": "translation_text.rs",
        "relay_types": "relay_types.rs",
        "websocket": "websocket.rs",
    }

    def expand(text, files):
        text = re.sub(r"^#\[path\s*=\s*\"[^\"]+\"\]\n", "", text, flags=re.M)
        def swap(match):
            file = files.get(match["name"])
            if file is None:
                return match[0]
            return f"{match['pub'] or ''}mod {match['name']} {{\n{load(file)}\n}}"
        return INLINE_DECL.sub(swap, text)

    return expand(load("lib.rs"), nested)


def smod_counts(modules, sources):
    """Known porting problems still left in the output."""
    inherent = re.compile(r"^\s*impl(?:<[^>]*>)?\s+Game(?:<[^>]*>)?\s*\{", re.M)
    declared = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*;", re.M)
    return dict(
        modules_outside_game_crate=sum(1 for m in modules if not m["file"].startswith(GAME_ROOTS)),
        sources_with_impl_game=sorted(n for n, t in sources.items() if inherent.search(t)),
        sources_with_mod_decl=sorted(n for n, t in sources.items() if declared.search(t)),
    )


def smod_manifest(bundle, compat, injections, modules):
    mod = bundle["mod"]
    if PROFILE == "preview":
        preview = tomllib.loads((PLATFORM / "preview.toml").read_text(encoding="utf-8"))
        mod = {**mod, "name": "DraimHorizon Test Preview", "description": preview["description"]}
    lines = [
        f"id = {toml_value(mod['id'])}",
        f"name = {toml_value(mod.get('name', 'DraimHorizon'))}",
        f"version = {toml_value(mod['version'])}",
        f"description = {toml_value(mod.get('description') or SMOD_DESCRIPTION)}",
        'authors = ["DraimCiDo"]',
        # Horizon's horizon-mod.toml refuses every key it does not define (license among them): its licence
        # is the bundled LICENSE file. Sunrise's manifest accepts the key.
        *(['license = "MIT"'] if S == "sunrise" else []),
        'api = "0.2"',
        'side = "client"',
        'capabilities = ["registries"]',
        "",
    ]
    lines += [
        "[native]",
        f"game = {toml_value(compat.get('game', SMOD_GAME))}",
        f"{S} = {toml_value(compat['revision'])}",
        f"mixins = {toml_value(compat['mixins_revision'])}",
        "",
    ]
    for section, rows in (("mixin", injections), ("module", modules)):
        for row in rows:
            lines.append(f"[[native.{section}]]")
            for key, value in row.items():
                if key == "bindings":
                    lines += ["bindings = [", *(f"  {toml_value(b)}," for b in value), "]"]
                else:
                    lines.append(f"{key} = {toml_value(value)}")
            lines.append("")
    return "\n".join(lines)


def command_smod(args):
    command_generate(args)
    compat = target_compat()
    generated = OUT / "mods" / "draimhorizon"
    bundle = tomllib.loads((generated / "horizon-mixin.toml").read_text(encoding="utf-8"))
    out = OUT / "smod" / "draimhorizon"
    if out.exists():
        shutil.rmtree(out)
    (out / "src" / "mixins").mkdir(parents=True)
    (out / "src" / "modules").mkdir(parents=True)
    sources = {}

    def fix(text):
        return re.sub(rf"(?<![\w:]){RELAY}\b", RELAY_PATH, text)

    injections = []
    skip = load_platform().get("smod", {}).get("skip", {})
    for injection in bundle["injection"]:
        if injection["id"] in skip:
            print(f"smod: skipping {injection['id']}: {skip[injection['id']]}", file=sys.stderr)
            continue
        row = dict(injection)
        # Keep the folder: `chat.rs` and `baritone/hooks/chat.rs` are different helpers.
        name = Path(row["helper"]).as_posix()
        text = fix((generated / row["helper"]).read_text(encoding="utf-8"))
        (out / "src" / "mixins" / name).parent.mkdir(parents=True, exist_ok=True)
        (out / "src" / "mixins" / name).write_text(text, encoding="utf-8")
        sources[f"src/mixins/{name}"] = text
        row["helper"] = f"src/mixins/{name}"
        injections.append(row)
    modules = []
    for module in bundle["module"]:
        row = dict(module)
        text = fix((generated / row["source"]).read_text(encoding="utf-8"))
        target = out / "src" / "modules" / row["source"]
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text, encoding="utf-8")
        sources[f"src/modules/{row['source']}"] = text
        row["source"] = f"src/modules/{row['source']}"
        modules.append(row)
    if S != "sunrise":
        relay = inline_relay(generated / "relay_client" / "src")
        (out / "src" / "modules" / f"{RELAY}.rs").write_text(relay, encoding="utf-8")
        sources[f"src/modules/{RELAY}.rs"] = relay
        modules.append(dict(
            id=RELAY, file=module_destination(f"{CLIENT_SRC}/game.rs", load_platform()), name=RELAY,
            source=f"src/modules/{RELAY}.rs", visibility="pub(crate)",
        ))
    (out / MANIFEST).write_text(smod_manifest(bundle, compat, injections, modules), encoding="utf-8")
    cargo = SMOD_CARGO.replace("{version}", bundle["mod"]["version"])
    # Registry crates the platform's moved modules use, pinned as the game's lock pins them.
    cargo += mod_dependencies()
    (out / "Cargo.toml").write_text(cargo, encoding="utf-8")
    lock = (PLATFORM / "smod" / "Cargo.lock").read_text(encoding="utf-8")
    lock = re.sub(r'name = "mod-draim-probe"\nversion = "[^"]*"', f'name = "{SMOD_CRATE}"\nversion = "{bundle["mod"]["version"]}"', lock)
    (out / "Cargo.lock").write_text(lock, encoding="utf-8")
    crate_files = sorted((generated / "crate").glob("*.rs"))
    lib = mod_entry_source()
    lib += "".join(f"pub mod {path.stem};\n" for path in crate_files)
    (out / "src" / "lib.rs").write_text(lib, encoding="utf-8")
    # State and hooks that only need public items (and that lower-crate helpers call) live in the mod crate.
    for path in crate_files:
        shutil.copyfile(path, out / "src" / path.name)
    print(json.dumps(dict(smod=str(out), mixins=len(injections), modules=len(modules), **smod_counts(modules, sources)), indent=2))


SDK_REPOSITORY = "https://github.com/sunrise-org/sunrise" if S == "sunrise" else "https://github.com/horizon-rust/horizon"
SDK_TARGET = "x86_64-unknown-linux-gnu"


def sdk_directory(compat):
    return ROOT / ".local" / f"sdk-{compat['revision'][:7]}"


def download(url, destination):
    with urllib.request.urlopen(url, timeout=120) as response:
        destination.write_bytes(response.read())


def sha256_file(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def fetch_sdk(compat, directory, include_api=False):
    """The offline-check parts of the SDK release `sdk-<revision>`: sdk.json, the build data and the
    tool for this machine, each verified against the release's SHA256SUMS before it is unpacked."""
    base = f"{SDK_REPOSITORY}/releases/download/sdk-{compat['revision']}"
    directory.mkdir(parents=True, exist_ok=True)
    download(f"{base}/SHA256SUMS", directory / "SHA256SUMS")
    sums = {}
    for line in (directory / "SHA256SUMS").read_text(encoding="utf-8").splitlines():
        if line.strip():
            digest, name = line.split(None, 1)
            sums[name.strip().lstrip("*")] = digest
    # Horizon's SDK release carries no prebuilt cargo-horizon-mod: its manifest rules are checked here instead.
    assets = [("sdk.json", None), ("build-data.tar.xz", "build-data")]
    if include_api:
        assets.append(("api-source.tar.xz", "api"))
    if S == "sunrise":
        assets.append((f"tool-{SDK_TARGET}.tar.xz", "tool"))
    for name, unpack in assets:
        if name not in sums:
            raise SystemExit(f"SHA256SUMS of sdk-{compat['revision']} does not list {name}")
        path = directory / name
        if not path.exists() or sha256_file(path) != sums[name]:
            download(f"{base}/{name}", path)
        if sha256_file(path) != sums[name]:
            raise SystemExit(f"{name}: SHA-256 differs from the release's SHA256SUMS")
        if unpack:
            target = directory / unpack
            target.mkdir(exist_ok=True)
            with tarfile.open(path) as archive:
                archive.extractall(target, filter="data")
    if S == "sunrise":
        tool = directory / "tool" / f"cargo-{S}-mod"
        tool.chmod(tool.stat().st_mode | 0o111)


def function_key(target):
    """The SDK's function index spells `Game<'_>` as `Game`: drop lifetime arguments."""
    return re.sub(r"<'[^>]*>", "", target)


def sdk_game_files(crates):
    libraries = {f"{S}_client"}
    if S == "sunrise":
        libraries.update(("sunrise_gameplay_common", "sunrise_gameplay", "sunrise_client_gameplay"))
    return {file["path"] for library in libraries
            for files in crates.get(library, {}).get("modules", {}).values() for file in files}


def sdk_targets_by_name(functions, refused):
    by_name = {}
    for key in functions.keys() | refused.keys():
        by_name.setdefault(key.rsplit("::", 1)[-1], []).append(key)
    return by_name


def sdk_target_hints(target, functions, refused, by_name=None):
    # A same-named method is evidence for diagnostics only, never an automatic retarget:
    # the receiver, arguments and behavior may have changed along with its owning crate.
    function = target.rsplit("::", 1)[-1]
    if by_name is None:
        by_name = sdk_targets_by_name(functions, refused)
    candidates = sorted(by_name.get(function, []))
    hints = []
    for key in candidates[:4]:
        rejection = refused.get(key)
        status = (f"not replaceable: {rejection.get('why') or rejection.get('code')}"
                  if rejection is not None else "replaceable; verify signature and behavior")
        hints.append(f"{key} ({status})")
    return "; same-name SDK candidates: " + "; ".join(hints) if hints else ""


def check_smod_manifest(manifest, functions, refused, names, internal_catalog=None, crates=None):
    """Problems of one package manifest against the SDK's function index and the package's files."""
    problems = []
    if manifest.get("internals"):
        problems.append("internals declarations need a preflight for them (the brand adapter's is gone); "
                        "see platforms/sunrise/smp-compat/README.md")
    native = manifest.get("native", {})
    by_name = None
    for row in native.get("mixin", []):
        key = function_key(row["target"])
        if key in refused:
            rejection = refused[key]
            problems.append(f"mixin {row['id']}: {key} is not replaceable ({rejection.get('code')}): "
                            f"{rejection.get('why', 'no reason supplied by the SDK')}")
        elif key not in functions:
            if by_name is None:
                by_name = sdk_targets_by_name(functions, refused)
            problems.append(f"mixin {row['id']}: {key} is not a replaceable function of this build"
                            + sdk_target_hints(key, functions, refused, by_name))
        if row["helper"] not in names:
            problems.append(f"mixin {row['id']}: helper {row['helper']} is not in the package")
    indexed_files = sdk_game_files(crates) if crates is not None else None
    for row in native.get("module", []):
        if indexed_files is not None and row["file"] not in indexed_files:
            problems.append(f"module {row['id']}: {row['file']} is not a file in the indexed gameplay sources "
                            "(E_MIXIN_MODULE_DESTINATION)")
        elif indexed_files is None and not row["file"].startswith(GAME_ROOTS):
            problems.append(f"module {row['id']}: {row['file']} is outside the {S}_client game crate")
        if row["source"] not in names:
            problems.append(f"module {row['id']}: source {row['source']} is not in the package")
    return problems


def command_smod_check(args):
    """Proxy for the launcher's validation of the packed .smod."""
    compat = target_compat()
    version = tomllib.loads((BUNDLE / "horizon-mixin.toml").read_text(encoding="utf-8"))["mod"]["version"]
    smod = args.smod or ROOT / "target" / f"draimhorizons-{version}.{'smod' if S == 'sunrise' else 'hmod'}"
    if not smod.is_file():
        raise SystemExit(f"{smod} not found: run `python tools/package_flat.py {S}` first")
    sdk = args.sdk or sdk_directory(compat)
    if args.fetch:
        fetch_sdk(compat, sdk)
    tool, data = sdk / "tool" / f"cargo-{S}-mod", sdk / "build-data" / "functions.json"
    if not data.is_file() or (S == "sunrise" and not tool.is_file()):
        raise SystemExit(f"no SDK at {sdk}: pass --fetch to download sdk-{compat['revision']}")
    build = json.loads(data.read_text(encoding="utf-8"))
    if build["build"]["commit"] != compat["revision"]:
        raise SystemExit(f"{data} is for {build['build']['commit']}, not the pinned {compat['revision']}")
    # The package's own manifest and pins first, so a package for another build is refused before the
    # project check compiles anything.
    with zipfile.ZipFile(smod) as archive:
        manifest = tomllib.loads(archive.read(MANIFEST).decode("utf-8"))
        names = set(archive.namelist())
    internal_path = data.parent / "internals.json"
    internal_catalog = json.loads(internal_path.read_text(encoding="utf-8")) if internal_path.is_file() else None
    problems = check_smod_manifest(manifest, build["functions"], build["refused"], names, internal_catalog,
                                   build["crates"])
    if internal_catalog is not None and internal_catalog.get("build", {}).get("commit") != compat["revision"]:
        problems.append("the internals catalog belongs to another SDK build")
    native = manifest.get("native", {})
    if native.get(S) != compat["revision"] or native.get("mixins") != compat["mixins_revision"]:
        problems.append("the package pins differ from compatibility.json")
    if problems:
        raise SystemExit("\n".join(problems))
    if tool.is_file():
        # `check <file>` is for signed release files; a local, unsigned package is unpacked and
        # checked as a project folder, which also compiles its native code (the tool downloads
        # what that compile needs).
        with tempfile.TemporaryDirectory() as project:
            with zipfile.ZipFile(smod) as archive:
                archive.extractall(project)
            result = subprocess.run([str(tool.resolve()), f"{S}-mod", "check"], cwd=project, capture_output=True, text=True)
        print(result.stdout.strip())
        if result.returncode != 0:
            raise SystemExit(f"cargo-{S}-mod check refused {smod.name}:\n{result.stderr.strip()}")
    native = manifest["native"]
    print(f"{smod.name}: {len(native['mixin'])} mixins replaceable, {len(native['module'])} modules in the game crate")


def command_public_check(args):
    compat = target_compat()
    sdk = args.sdk or sdk_directory(compat)
    if args.fetch:
        fetch_sdk(compat, sdk, include_api=True)
    metadata = sdk / "sdk.json"
    if not metadata.is_file() or not (sdk / "api" / "Cargo.toml").is_file():
        raise SystemExit(f"no SDK API sources at {sdk}: pass --fetch")
    if json.loads(metadata.read_text(encoding="utf-8"))["build"]["commit"] != compat["revision"]:
        raise SystemExit("public API sources belong to another SDK build")
    command_smod(argparse.Namespace(sunrise=None))
    # Keep the shipping manifest and its complete native checks intact. This separate project
    # checks only code registered through public Hooks; it is not acceptance of the package.
    with tempfile.TemporaryDirectory(prefix="public-api-", dir=OUT) as temporary:
        project = Path(temporary) / "mod"
        shutil.copytree(OUT / "smod" / SMOD_ID, project)
        cargo = project / "Cargo.toml"
        cargo.write_text(cargo.read_text(encoding="utf-8") + "\n[workspace]\n", encoding="utf-8")
        shutil.copytree(sdk / "api", project / f".{S}" / "sdk" / "api")
        # The shipping lock covers the SDK's prebuilt API. Source API dependencies have a
        # different graph: preserve the SDK source lock's versions and add this mod locally.
        shutil.copyfile(sdk / "api" / "Cargo.lock", project / "Cargo.lock")
        run(["cargo", "test", "--manifest-path", str(cargo),
             "--target-dir", str(OUT / "check-public")])
    print("Public API crate tests passed; complete native package validation is still required.")



def registry_probe_rows(manifest, rules):
    """Only explicitly selected, implemented adapters enter the diagnostic probe."""
    selected = []
    for kind, setting in (("mixin", "registry_probe_mixins"), ("module", "registry_probe_modules")):
        wanted = set(rules.get(setting, []))
        rows = [row for row in manifest.get("native", {}).get(kind, []) if row["id"] in wanted]
        missing = wanted - {row["id"] for row in rows}
        if missing:
            raise SystemExit(f"registry probe {kind} ids missing: {sorted(missing)}")
        selected.append(rows)
    return selected


def preview_rows(injections, modules, preview):
    """An explicit installable test feature set; the full manifest remains the default."""
    result = []
    for kind, rows in (("mixins", injections), ("modules", modules)):
        wanted = set(preview[kind])
        selected = [row for row in rows if row["id"] in wanted]
        if not wanted or wanted != {row["id"] for row in selected}:
            raise SystemExit(f"preview {kind} selection is empty or contains missing ids")
        result.append(selected)
    return result


def mod_entry_source():
    return ((PLATFORM / "smod" / "lib.rs").read_text(encoding="utf-8")
            + f"\npub const TEST_PREVIEW: bool = {'true' if PROFILE == 'preview' else 'false'};\n")


def command_registry_check(args):
    """Build the public crate and explicitly implemented native adapters through the SDK."""
    if S != "sunrise":
        raise SystemExit("registry-check currently targets Sunrise only")
    compat = target_compat()
    sdk = args.sdk or sdk_directory(compat)
    if args.fetch:
        fetch_sdk(compat, sdk)
    metadata = json.loads((sdk / "sdk.json").read_text(encoding="utf-8"))
    if metadata["build"]["commit"] != compat["revision"]:
        raise SystemExit("registry probe SDK belongs to another build")
    tool = sdk / "tool" / "cargo-sunrise-mod"
    if not tool.is_file():
        raise SystemExit("no SDK tool: pass --fetch")
    command_smod(argparse.Namespace(sunrise=None))
    generated = OUT / "smod" / SMOD_ID
    bundle = tomllib.loads((OUT / "mods" / SMOD_ID / "horizon-mixin.toml").read_text(encoding="utf-8"))
    shipping = tomllib.loads((generated / MANIFEST).read_text(encoding="utf-8"))
    mixins, modules = registry_probe_rows(shipping, load_platform().get("smod", {}))
    # This diagnostic probe includes only explicit implemented adapters, never failed legacy hooks.
    # The complete shipping manifest and its mandatory acceptance gates stay intact.
    probe = {**bundle, "mod": {**bundle["mod"], "id": "draimhorizon_registry_probe"}}
    # Native projects cannot declare [workspace], so keep the probe outside the repository workspace.
    with tempfile.TemporaryDirectory(prefix="draimhorizon-registry-probe-") as temporary:
        project = Path(temporary)
        (project / "src").mkdir()
        for path in (generated / "src").glob("*.rs"):
            shutil.copyfile(path, project / "src" / path.name)
        for row in [*mixins, *modules]:
            source = row["helper"] if "helper" in row else row["source"]
            relative = Path(source)
            if relative.is_absolute() or ".." in relative.parts or relative.parts[0] != "src":
                raise SystemExit(f"registry probe source must be inside src: {source}")
            destination = project / relative
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(generated / relative, destination)
        shutil.copyfile(generated / "Cargo.toml", project / "Cargo.toml")
        shutil.copyfile(ROOT / "LICENSE", project / "LICENSE")
        (project / MANIFEST).write_text(smod_manifest(probe, compat, mixins, modules), encoding="utf-8")
        # A fresh isolated lock lets the official tool resolve its registry/SDK graph. Never overwrite the shipping lock.
        run([str(tool.resolve()), "sunrise-mod", "build", "--update-lock"], cwd=project, timeout=25 * 60)
        shutil.copyfile(project / "Cargo.lock", OUT / "registry-probe-Cargo.lock")
    print(f"Isolated registry build passed ({len(mixins)} implemented native mixins, {len(modules)} modules); "
          "complete native package validation is still required.")


def run(command, **kwargs):
    return subprocess.run(command, check=True, **kwargs)


def git(checkout, *args):
    return subprocess.check_output(["git", "-C", str(checkout), *args], text=True).strip()


INCLUDE = re.compile(r'include!\(concat!\(env!\("OUT_DIR"\),\s*"/(?P<name>[a-z_]+\.rs)"\)\);')
# Generated while the game builds; the mixin tool reads source and cannot evaluate build scripts.
INLINED = {
    "game_modules.rs", "game_host_modules.rs", "game_host_generated.rs",
    "lan_action_modules.rs", "native_hook_modules.rs",
    "mod_api_fire_generated.rs", "mod_api_goal_view_generated.rs",
}


def export_sunrise(sunrise, revision, destination):
    """Export the pinned commit like Horizon's stage: tracked files only, links materialised."""
    if git(sunrise, "rev-parse", revision + "^{commit}") != revision:
        raise SystemExit("the Sunrise checkout does not contain the pinned commit")
    if destination.exists():
        shutil.rmtree(destination)
    destination.mkdir(parents=True)
    archive = subprocess.Popen(["git", "-c", "core.autocrlf=false", "-C", str(sunrise), "archive", "--format=tar", revision], stdout=subprocess.PIPE)
    run(["tar", "-x", "-C", str(destination)], stdin=archive.stdout)
    if archive.wait():
        raise SystemExit("git archive failed")
    for path in sorted(destination.rglob("*")):
        if path.is_symlink():
            target = path.resolve()
            if not target.is_relative_to(destination.resolve()) or not target.is_file():
                raise SystemExit(f"unsupported source symlink: {path.relative_to(destination)}")
            data = target.read_bytes()
            path.unlink()
            path.write_bytes(data)
    (destination / ".horizon-revision").write_text(revision + "\n")


def generated_directory(cargo_output, manifest):
    """Find the selected client's OUT_DIR from the current Cargo invocation."""
    messages = [json.loads(line) for line in cargo_output.splitlines()]
    package_ids = {
        message["package_id"] for message in messages
        if message["reason"] == "compiler-artifact"
        and Path(message["manifest_path"]) == manifest
    }
    for message in messages:
        if message["reason"] == "build-script-executed" and message["package_id"] in package_ids:
            return Path(message["out_dir"])
    raise SystemExit(f"Cargo did not report the build script output directory for {manifest}")


def inline_generated(root, generated):
    """Replace the build-script includes with their content, paths made relative to the includer."""
    count = 0
    for path in sorted((root / CLIENT_SRC).rglob("*.rs")):
        text = path.read_text(encoding="utf-8")
        if "OUT_DIR" not in text:
            continue

        def replace(match):
            nonlocal count
            if match["name"] not in INLINED:
                return match[0]
            body = (generated / match["name"]).read_text(encoding="utf-8")
            body = re.sub(
                r'#\[path = "([^"]+)"\]',
                lambda m: '#[path = "%s"]' % os.path.relpath(root / "crates" / m[1].split("/crates/", 1)[1], path.parent),
                body,
            )
            count += 1
            return body

        updated = INCLUDE.sub(replace, text)
        if updated != text:
            path.write_text(updated, encoding="utf-8")
    return count


PATH_MOD = re.compile(
    r'(?P<attrs>(?:[ \t]*#\[[^\]\n]*\][ \t]*\n)*)'
    r'[ \t]*#\[path = "(?P<path>[^"]+)"\][ \t]*\n'
    r'(?P<more>(?:[ \t]*#\[[^\]\n]*\][ \t]*\n)*)'
    r'[ \t]*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+;[ \t]*\n'
)


def flatten_paths(root):
    """The mixin tool refuses `#[path]` with `..`. Sunrise uses it to pull sibling folders into a module:
    copy those files next to the includer; modules reaching outside the crate (test fixtures) are dropped."""
    sources = [(root / CLIENT_SRC).resolve()]
    if S == "sunrise":
        sources.extend((root / "crates" / crate / "src").resolve() for crate in (
            "sunrise-client-gameplay", "sunrise-gameplay", "sunrise-gameplay-common",
        ))
    copied = dropped = 0
    rust_sources = ((path, src) for src in sources for path in sorted(src.rglob("*.rs")))
    for path, src in rust_sources:
        text = path.read_text(encoding="utf-8")
        if '#[path = "' not in text:
            continue

        def replace(match):
            nonlocal copied, dropped
            target = match["path"]
            if ".." not in Path(target).parts:
                return match[0]
            resolved = (path.parent / target).resolve()
            if not resolved.is_relative_to(src) or not resolved.is_file():
                dropped += 1
                return ""
            local = path.parent / "__linked" / resolved.name
            local.parent.mkdir(exist_ok=True)
            shutil.copyfile(resolved, local)
            copied += 1
            return match[0].replace(f'"{target}"', f'"__linked/{resolved.name}"')

        updated = PATH_MOD.sub(replace, text)
        if updated != text:
            path.write_text(updated, encoding="utf-8")
    return copied, dropped


LOCAL_INCLUDE = re.compile(r'^[ \t]*include!\("(?P<file>[^"]+\.rs)"\);[ \t]*$', re.M)


def inline_local_includes(root):
    """`include!("file.rs")` is invisible to the mixin tool; paste the file where it is included."""
    sources = [root / CLIENT_SRC]
    if S == "sunrise":
        sources.extend(root / "crates" / name / "src" for name in (
            "sunrise-client-gameplay", "sunrise-gameplay", "sunrise-gameplay-common",
        ))
    pasted = 0
    for path, src in ((path, src) for src in sources for path in sorted(src.rglob("*.rs"))):
        if path.name.endswith("_tests.rs") or not path.exists():
            continue
        text = path.read_text(encoding="utf-8")

        def replace(match):
            nonlocal pasted
            target = (path.parent / match["file"]).resolve()
            if not target.is_relative_to(src.resolve()) or not target.is_file():
                return match[0]
            pasted += 1
            body = target.read_text(encoding="utf-8")
            target.unlink()
            return body

        updated = LOCAL_INCLUDE.sub(replace, text)
        if updated != text:
            path.write_text(updated, encoding="utf-8")
    return pasted


MARKER = re.compile(rf"^[ \t]*#\[{S}_mod_api_macros::replaceable\][ \t]*\n", re.M)


def strip_markers(root):
    """`#[replaceable]` only reserves a function-replacement slot for the launcher's build; the
    mixin tool refuses unexpanded attribute macros, and a source-level check does not need the slot."""
    removed = 0
    for path in sorted((root / "crates").rglob("*.rs")):
        text = path.read_text(encoding="utf-8", errors="ignore")
        if "replaceable" not in text:
            continue
        updated, count = MARKER.subn("", text)
        if count:
            path.write_text(updated, encoding="utf-8")
            removed += count
    return removed


def strip_parity_fixture_attributes(root):
    # The parity harness enables these lint allowances, but the normal client build does not.
    # The mixin index skips entire modules carrying unresolved cfg_attr attributes.
    crate_root = root / CLIENT_SRC / "lib.rs"
    text = crate_root.read_text(encoding="utf-8")
    updated = re.sub(
        r"(?m)^#\[cfg_attr\(\s*sunrise_parity_fixtures,\s*"
        r"allow\(dead_code, unused_imports, unused_macros\)\s*\)\]\n", "", text,
    )
    if updated != text:
        crate_root.write_text(updated, encoding="utf-8")


def specialize_compiled_client_cfg(original, indexed, messages):
    """Expose known-active client modules to the conservative source index, using rustc evidence.

    Only the indexed copy changes. Unknown cfgs and the SDK replacement gate remain untouched.
    A source name or a declared/default feature is not evidence that the checked build enabled it.
    """
    gameplay = {"sunrise-client-gameplay", "sunrise-gameplay", "sunrise-gameplay-common"}
    resolved = {}
    for line in messages.splitlines():
        try:
            message = json.loads(line)
        except json.JSONDecodeError:
            continue
        if not isinstance(message, dict):
            continue
        if message.get("reason") != "compiler-artifact" or "lib" not in message.get("target", {}).get("kind", []):
            continue
        manifest = message.get("manifest_path")
        if not manifest:
            continue
        try:
            relative = Path(manifest).resolve().relative_to(original.resolve())
        except ValueError:
            continue
        if len(relative.parts) != 3 or relative.parts[0] != "crates" or relative.parts[2] != "Cargo.toml":
            continue
        package = relative.parts[1]
        if package not in gameplay:
            continue
        enabled = "client" in message.get("features", [])
        if package in resolved and resolved[package] != enabled:
            raise SystemExit(f"ambiguous compiled client feature for {package}")
        resolved[package] = enabled
    pattern = re.compile(r'(?m)^[ \t]*#\[cfg\(\s*feature\s*=\s*"client"\s*\)\][ \t]*\n')
    removed = 0
    for package, enabled in resolved.items():
        if not enabled:
            continue
        for path in sorted((indexed / "crates" / package / "src").rglob("*.rs")):
            text = path.read_text(encoding="utf-8")
            updated, count = pattern.subn("", text)
            if count:
                path.write_text(updated, encoding="utf-8")
                removed += count
    return removed


def ensure_mixins_tool(compat):
    """The mixin tool Sunrise runs: the pinned horizon-mixins revision plus Sunrise's one patch."""
    work = ROOT / ".local" / f"horizon-mixins-{S}"
    revision = compat["mixins_revision"]
    if not (work / ".git").exists():
        work.parent.mkdir(parents=True, exist_ok=True)
        run(["git", "init", str(work)], stdout=sys.stderr)
        run(["git", "-C", str(work), "remote", "add", "origin", compat["mixins_repository"]])
    head = subprocess.run(["git", "-C", str(work), "rev-parse", "--verify", "HEAD"], capture_output=True, text=True)
    if head.returncode != 0 or head.stdout.strip() != revision:
        run(["git", "-C", str(work), "fetch", "--depth", "1", "origin", revision], stdout=sys.stderr)
        run(["git", "-C", str(work), "checkout", "--detach", "--force", revision], stdout=sys.stderr)
    return work


def command_freeze(args):
    """Write where each injection lives in the Sunrise tree, so a bundle can be generated without one."""
    platform = load_platform()
    manifest = tomllib.loads((BUNDLE / "horizon-mixin.toml").read_text(encoding="utf-8"))
    load_text_rules(platform)
    rules = platform.get("injection", {})
    rows = {}
    for injection in manifest["injection"]:
        rule = rules.get(injection["id"], {})
        if rule.get("drop") or "target" in rule:
            continue
        crate, modules, owner, function, found = resolve(args.sunrise, injection["target"])
        if [f for f in found if f[0] == crate and f[1] == modules]:
            rows[injection["id"]] = rename_deep(injection["target"])
            continue
        best = choose_candidate(found)
        if best is None:
            raise SystemExit(f"injection {injection['id']}: no unique Sunrise target; add it to platform.toml")
        rows[injection["id"]] = "::".join([best[0], *best[1], *([best[2]] if best[2] else []), function])
    lines = ["# Where each injection's target lives in the pinned Sunrise tree (python tools/sunrise.py freeze).",
             "# Rules in platform.toml win over these.", "[target]"]
    lines += [f"{key} = {json.dumps(value)}" for key, value in sorted(rows.items())]
    (PLATFORM / "targets.toml").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"froze {len(rows)} targets")


def command_stage(args):
    compat = target_compat()
    revision = compat["revision"]
    original = OUT / "original" / revision
    indexed = OUT / "indexed" / revision
    if not original.exists():
        export_sunrise(args.sunrise, revision, original)
    check_target = OUT / "check-original"
    compiler_messages = ""
    if args.generated is None:
        result = run(["cargo", "check", "-p", CLIENT, "--lib", "--locked", "-j", str(args.jobs),
                      "--target-dir", str(check_target), "--message-format=json-render-diagnostics"],
                     cwd=original, stdout=subprocess.PIPE, text=True)
        generated = generated_directory(result.stdout, original / "crates" / CLIENT / "Cargo.toml")
        compiler_messages = result.stdout
    else:
        generated = args.generated
    if indexed.exists():
        shutil.rmtree(indexed)
    shutil.copytree(original, indexed, symlinks=True, ignore=shutil.ignore_patterns("target"))
    if S == "horizon":
        manifest = indexed / "crates/horizon-client-lib/Cargo.toml"
        text = manifest.read_text(encoding="utf-8")
        benchmark = '\n[[bin]]\nname = "chunk_install_bench"\npath = "../horizon-client/examples/chunk_install_bench.rs"\n'
        manifest.write_text(text.replace(benchmark, "\n"), encoding="utf-8")
    print(f"inlined {inline_generated(indexed, generated)} generated includes", file=sys.stderr)
    print(f"pasted {inline_local_includes(indexed)} local includes", file=sys.stderr)
    print(f"stripped {strip_markers(indexed)} replaceable markers", file=sys.stderr)
    if S == "sunrise":
        strip_parity_fixture_attributes(indexed)
        print(f"specialized {specialize_compiled_client_cfg(original, indexed, compiler_messages)} "
              "client cfg attributes from compiler artifacts", file=sys.stderr)
    print("linked/dropped #[path] modules: %d/%d" % flatten_paths(indexed), file=sys.stderr)
    command_generate(argparse.Namespace(sunrise=indexed, stage=True))
    # The launcher names the mod-render crate by its package; in source it is the `mod_render` library.
    for path in (OUT / "mods").rglob("*"):
        if path.is_file() and path.suffix in (".rs", ".toml"):
            text = path.read_text(encoding="utf-8")
            if f"{S}_mod_render::" in text:
                path.write_text(text.replace(f"{S}_mod_render::", "mod_render::"), encoding="utf-8")
    retarget_for_stage(OUT / "mods")
    tool = ensure_mixins_tool(compat)
    cli_target = OUT / "mixins-cli"
    patch = ROOT / compat["mixins_patch"]
    if patch.exists() and not (tool / ".patched").exists():
        run(["git", "-C", str(tool), "apply", str(patch)])
        (tool / ".patched").write_text(compat["mixins_revision"])
    run(["cargo", "build", "--locked", "-p", "horizon-mixins-cli", "--target-dir", str(cli_target)], cwd=tool, stdout=sys.stderr)
    cli = cli_target / "debug" / "horizon-mixins"
    base = ["--workspace", str(indexed), "--mods", str(OUT / "mods")]
    run([str(cli), "plan", *base, "--out", str(OUT / "plan.json")])
    run([str(cli), "apply", *base, "--out", str(OUT / "modded")])
    prepare_build(OUT / "modded")
    add_mod_crate(OUT / "modded", OUT / "mods" / "draimhorizon", compat)
    relax_for_launcher_access(OUT / "modded")
    if args.check:
        # Not --locked: the staged workspace gains the mod crate, so its lock file changes.
        # Render adapters are injected into a separate crate, outside CLIENT's dependency graph.
        render = ["-p", "horizon-mod-render"] if S == "horizon" else []
        run(["cargo", "check", "-p", CLIENT, *render, "--lib", "-j", str(args.jobs),
             "--target-dir", str(OUT / "check-modded")], cwd=OUT / "modded")
        print(f"{CLIENT} compiles with the bundle applied")


# The launcher (smod) and the source stage name a few targets differently. The launcher's function
# index spells a trait as `HumanoidSetup`; the source declares `impl anim::HumanoidSetup for Game`
# and the mixin tool wants the trait path exactly as written there.
STAGE_TARGETS = {
    "as HumanoidSetup>::before_arm_pose": "as anim::HumanoidSetup>::before_arm_pose",
}


def retarget_for_stage(mods):
    """Apply STAGE_TARGETS to the generated manifest of the source stage (smod keeps its own spelling)."""
    for path in mods.rglob("horizon-mixin.toml"):
        text = path.read_text(encoding="utf-8")
        updated = text
        for launcher, source in STAGE_TARGETS.items():
            updated = updated.replace(launcher, source)
        if updated != text:
            path.write_text(updated, encoding="utf-8")


# What the launcher grants a native mod and the source stage must grant by patching the client source
# (file, pattern, replacement, reason). Without them the check fails on access, not on a bad target.
LAUNCHER_ACCESS = [
    (f"crates/{CLIENT}/src/lib.rs", r"^#!\[forbid\(unsafe_code\)\]\n", "",
     "the launcher compiles mod modules without this lint; ghost_render.rs erases a pointer with `unsafe`"),
]

if S == "horizon":
    # The Horizon terrain bridge still reads the engine minimap.
    LAUNCHER_ACCESS += [
        ("crates/horizon-client/src/game/blocks/maps/mod.rs", r"^fn packed_rgba\(", "pub(crate) fn packed_rgba(",
         "the SDK lists the map color helper used by map_art_view.rs"),
        ("crates/horizon-client-render/src/minimap.rs", r"^    tiles: FxHashMap", "    pub tiles: FxHashMap",
         "the launcher's internals expose Minimap::tiles to terrain_bridge.rs"),
        ("crates/horizon-client-render/src/minimap.rs", r"^struct Tile \{", "pub struct Tile {", "...and its Tile type"),
        ("crates/horizon-client-render/src/minimap.rs", r"^    (color|height|depth|scanned): ", r"    pub \1: ", "...and the Tile fields it reads"),
    ]


def relax_for_launcher_access(modded):
    for name, pattern, replacement, reason in LAUNCHER_ACCESS:
        path = modded / name
        text = path.read_text(encoding="utf-8")
        updated, count = re.subn(pattern, replacement, text, flags=re.M)
        if not count:
            raise SystemExit(f"{name}: `{pattern}` not found ({reason}); update LAUNCHER_ACCESS")
        path.write_text(updated, encoding="utf-8")


def add_mod_crate(modded, bundle, compat):
    """The launcher builds `mod_draimhorizon` (platforms/sunrise/smod/lib.rs plus overlay/crate/*.rs) as the
    mod crate that game-side code calls into; add it to the staged workspace as a path crate so the source
    check compiles those calls, and make the crates that use it depend on it."""
    crate = modded / "crates" / "mod-draimhorizon"
    (crate / "src").mkdir(parents=True)
    version = tomllib.loads((bundle / "horizon-mixin.toml").read_text(encoding="utf-8"))["mod"]["version"]
    (crate / "Cargo.toml").write_text(
        f'[package]\nname = "mod-draimhorizon"\nversion = "{version}"\nedition = "2024"\npublish = false\n\n'
        '[dependencies]\nmod_api = { package = "' + f'{S}-mod-api", path = "../{S}-mod-api" }}\n'
        + mod_dependencies(),
        encoding="utf-8")
    files = sorted((bundle / "crate").glob("*.rs"))
    lib = mod_entry_source() + "".join(f"pub mod {f.stem};\n" for f in files)
    (crate / "src" / "lib.rs").write_text(lib, encoding="utf-8")
    for path in files:
        shutil.copyfile(path, crate / "src" / path.name)
    # Every package whose sources call the mod crate (the game crates, and a bundled crate such as the
    # relay client that re-exports a file the mod crate owns), wherever the mixin tool placed it.
    users = {manifest.parent for manifest in modded.rglob("Cargo.toml")
             if "target" not in manifest.relative_to(modded).parts and manifest.parent != crate
             and any("mod_draimhorizon" in p.read_text(encoding="utf-8", errors="ignore")
                     for p in (manifest.parent / "src").rglob("*.rs"))}
    # <product>-client-lib compiles <product>-client's files through `#[path]`, so it needs the dependency too.
    users |= {modded / "crates" / f"{CLIENT}-lib"} if modded / "crates" / CLIENT in users else set()
    for package in sorted(users):
        manifest = package / "Cargo.toml"
        text = manifest.read_text(encoding="utf-8")
        path = Path(os.path.relpath(crate, package)).as_posix()
        manifest.write_text(text.replace("[dependencies]\n", f'[dependencies]\nmod_draimhorizon = {{ package = "mod-draimhorizon", path = "{path}" }}\n', 1), encoding="utf-8")
    root = modded / "Cargo.toml"
    root.write_text(root.read_text(encoding="utf-8").replace("members = [\n", 'members = [\n    "crates/mod-draimhorizon",\n', 1), encoding="utf-8")
    print(f"mod crate added; used by {', '.join(sorted(p.relative_to(modded).as_posix() for p in users))}", file=sys.stderr)


def prepare_build(modded):
    """The build script of sunrise-client regenerates the includes that were pasted into the
    source for the mixin tool; the pasted copies are the source of truth for this check."""
    script = modded / "crates" / CLIENT / "build.rs"
    text = script.read_text(encoding="utf-8")
    if S == "sunrise" and "sunrise_mod_api_gen::generate" not in text:
        # Split Dev keeps API generation in the gameplay crates. This entry crate
        # only generates parity fixtures; none of its pasted includes need freezing.
        if "sunrise_game_discovery::parity_fixtures::write_crate_table" not in text:
            raise SystemExit("sunrise-client/build.rs changed: update prepare_build")
        for path in (modded / CLIENT_SRC).rglob("*.rs"):
            if any(match["name"] in INLINED for match in INCLUDE.finditer(path.read_text(encoding="utf-8"))):
                raise SystemExit("Sunrise entry crate still has generated API includes")
        return
    call = re.search(rf"    {S}_mod_api_gen::generate\([^;]*\)\s*\.expect\(\"generating native mod API\"\);\n", text)
    if call is None:
        raise SystemExit(f"{CLIENT}/build.rs changed: update prepare_build")
    script.write_text(text.replace(call[0], ""), encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    freeze_parser = sub.add_parser("freeze")
    freeze_parser.add_argument("--sunrise", type=Path, required=True, help="the staged Sunrise tree (target/sunrise/indexed/<revision>)")
    freeze_parser.set_defaults(run=command_freeze)
    stage_parser = sub.add_parser("stage")
    stage_parser.add_argument("--sunrise", type=Path, required=True, help="Sunrise Git checkout holding the pinned commit")
    stage_parser.add_argument("--generated", type=Path, help="OUT_DIR of a previous sunrise-client build (skips the baseline check)")
    stage_parser.add_argument("--jobs", type=int, default=2)
    stage_parser.add_argument("--check", action="store_true", help="cargo check the modified sunrise-client after applying")
    stage_parser.set_defaults(run=command_stage)
    generate_parser = sub.add_parser("generate")
    generate_parser.add_argument("--sunrise", type=Path, help="Sunrise checkout, to resolve moved targets")
    generate_parser.set_defaults(run=command_generate)
    smod_parser = sub.add_parser("smod")
    smod_parser.add_argument("--sunrise", type=Path, help="Sunrise checkout, to resolve moved targets")
    smod_parser.set_defaults(run=command_smod)
    check_parser = sub.add_parser("smod-check", help="validate the packed .smod against the SDK (the tool compiles it)")
    check_parser.add_argument("--smod", type=Path, help="default: target/draimhorizons-<version>.smod")
    check_parser.add_argument("--sdk", type=Path, help="default: .local/sdk-<revision[:7]>")
    check_parser.add_argument("--fetch", action="store_true", help="download the SDK release sdk-<revision> first (SHA-256 verified)")
    check_parser.set_defaults(run=command_smod_check)
    public_parser = sub.add_parser("public-check", help="compile and test public Hooks without game-side mixins")
    public_parser.add_argument("--sdk", type=Path)
    public_parser.add_argument("--fetch", action="store_true", help="fetch verified SDK API sources")
    public_parser.set_defaults(run=command_public_check)
    registry_parser = sub.add_parser("registry-check", help="build the public crate and explicit native adapters through the official SDK registry route")
    registry_parser.add_argument("--sdk", type=Path)
    registry_parser.add_argument("--fetch", action="store_true", help="fetch the verified SDK tool/build data")
    registry_parser.set_defaults(run=command_registry_check)
    resolve_parser = sub.add_parser("resolve")
    resolve_parser.add_argument("--sunrise", type=Path, required=True)
    resolve_parser.set_defaults(run=command_resolve)
    args = parser.parse_args()
    args.run(args)


if __name__ == "__main__":
    main()
