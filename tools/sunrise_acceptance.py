import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]
CASES = (
    "launcher_load", "preferences", "saved_files", "local_map_drag", "local_waypoint_edit_save_cancel",
    "local_death_marker_and_map_claim_settings", "authorized_claim_info_read_only",
    "local_schematic_capture_place_ghost_verify", "local_map_art_draft",
    "smp_auction_title_numberless_rows", "smp_auction_manual_next_previous",
    "smp_auction_cancel_stale_review", "smp_chat_moderator_admin_vs_ordinary",
    "fee_net_receipt_fixture_or_existing_observation",
)
PROFILES = ("fresh", "upgraded")
GIT_ENV = {**os.environ, "GIT_NO_LAZY_FETCH": "1", "GIT_TERMINAL_PROMPT": "0"}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def commit_file(commit, name, role):
    result = subprocess.run(["git", "show", f"{commit}:{name}"], cwd=ROOT, capture_output=True, env=GIT_ENV)
    require(result.returncode == 0, f"{role.capitalize()} or {name} not present in this checkout.")
    return result.stdout.decode("utf-8")


def identity(commit, artifact, expected, role="candidate"):
    require(re.fullmatch(r"[a-f0-9]{40}", commit), f"Use the full {role} Git commit SHA.")
    obj = subprocess.run(["git", "cat-file", "-t", commit], cwd=ROOT, capture_output=True, env=GIT_ENV)
    require(obj.stdout.strip() == b"commit", f"{role.capitalize()} must be a locally available commit.")
    pin = json.loads(commit_file(commit, "compatibility.json", role))["sunrise"]
    require(pin["channel"] == "dev" and re.fullmatch(r"[0-9a-f]{40}", pin["revision"]),
            f"{role.capitalize()} has no pinned Sunrise Dev revision.")
    version = tomllib.loads(commit_file(commit, "Cargo.toml", role))["package"]["version"]
    require(re.fullmatch(r"[0-9a-fA-F]{64}", expected), "Expected Full SHA-256 must be 64 hex digits.")
    require(artifact.suffix.lower() == ".smod", "Select the Full Sunrise .smod.")
    with artifact.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
        require(digest == expected.lower(), "Artifact differs from the expected Full SHA-256.")
        with zipfile.ZipFile(stream) as archive:
            require(archive.namelist().count("sunrise-mod.toml") == 1, "Missing or duplicate Sunrise manifest.")
            info = archive.getinfo("sunrise-mod.toml")
            require(info.file_size <= 2 * 1024 * 1024, "Oversized Sunrise manifest.")
            manifest = tomllib.loads(archive.read(info).decode("utf-8"))
    require(manifest.get("id") == "draimhorizon" and manifest.get("name") == "DraimHorizon",
            "Wrong package identity; the Test Preview is not the Full package.")
    require(manifest.get("version") == version and manifest["native"].get("sunrise") == pin["revision"],
            f"Artifact version or Sunrise Dev revision differs from the {role}.")
    return {"commit": commit, "version": version, "sunrise_dev": pin["revision"], "full_sha256": digest}


def template(target, baseline=None):
    return {"candidate": target, "profiles": {
        profile: {"alias": "", "observed_dev": "", **({"baseline": baseline} if profile == "upgraded" else {}),
                  "cases": {case: {"status": "blocked", "evidence": "Not run."} for case in CASES}}
        for profile in PROFILES}}


def check(report, target, baseline=None):
    require(report["candidate"] == target, "Report identity does not match the candidate and artifact.")
    profiles = report["profiles"]
    require(isinstance(profiles, dict) and set(profiles) == set(PROFILES), "Use both fresh and upgraded profiles.")
    aliases = set()
    for profile in PROFILES:
        run = profiles[profile]
        alias = run["alias"]
        require(isinstance(alias, str) and re.fullmatch(r"[a-zA-Z0-9_-]{1,48}", alias)
                and alias.casefold() not in aliases, "Supply two distinct anonymous profile aliases, not paths.")
        aliases.add(alias.casefold())
        cases = run["cases"]
        require(isinstance(cases, dict) and set(cases) == set(CASES), f"Missing or unexpected cases in {profile}.")
        for case, row in cases.items():
            status, evidence = row["status"], row["evidence"]
            require(status in ("pass", "fail", "blocked"), f"Invalid status: {profile}/{case}.")
            require(isinstance(evidence, str) and evidence.strip() and
                    (status == "blocked" or evidence.strip() != "Not run."),
                    f"Supply sanitized observations or a blocker: {profile}/{case}.")
        live = {row["status"] for key, row in cases.items()
                if key != "fee_net_receipt_fixture_or_existing_observation"}
        if live.intersection({"pass", "fail"}):
            require(run["observed_dev"] == target["sunrise_dev"],
                    f"A live result requires the observed pinned Dev revision: {profile}. Use blocked if unavailable.")
            if profile == "upgraded":
                require(baseline is not None,
                        "An upgraded live result requires a verified baseline commit and Full package; use blocked if unavailable.")
                require(run.get("baseline") == baseline,
                        "Report baseline identity does not match the baseline commit and Full package.")
        if cases["launcher_load"]["status"] != "pass":
            require("pass" not in live,
                    f"A live case cannot pass without a successful launcher load: {profile}.")

    print("Manual observations only (not an independent live verification):")
    print("Case | fresh | upgraded")
    incomplete = False
    for case in CASES:
        statuses = [profiles[p]["cases"][case]["status"] for p in PROFILES]
        print(f"{case} | {' | '.join(statuses)}")
        incomplete |= statuses != ["pass", "pass"]
    print("Manual matrix incomplete." if incomplete else "All matrix rows reported pass by the tester.")
    return int(incomplete)


def main():
    parser = argparse.ArgumentParser(description="Prepare/check an offline manual Sunrise acceptance record; "
                                     "never launches a client, reads a profile or runs live tests.")
    parser.add_argument("action", choices=("init", "check"))
    parser.add_argument("report", type=Path, help="Local UTF-8 JSON with sanitized observations only")
    parser.add_argument("--commit", required=True, help="Full candidate commit available in this repository")
    parser.add_argument("--artifact", type=Path, required=True, help="Exact Full .smod from that candidate")
    parser.add_argument("--full-sha256", required=True, help="Independent expected digest of that candidate's Full build")
    parser.add_argument("--baseline-commit", help="Full Git commit of the build used before upgrading")
    parser.add_argument("--baseline-artifact", type=Path, help="Exact pre-upgrade Full .smod")
    parser.add_argument("--baseline-full-sha256", help="Independent expected digest of the pre-upgrade Full build")
    args = parser.parse_args()
    target = identity(args.commit, args.artifact, args.full_sha256)
    baseline = None
    inputs = (args.baseline_commit, args.baseline_artifact, args.baseline_full_sha256)
    if any(value is not None for value in inputs):
        require(all(inputs), "Supply all three baseline options together.")
        baseline = identity(*inputs, role="baseline")
        require(baseline["commit"] != target["commit"] and baseline["full_sha256"] != target["full_sha256"],
                "The baseline commit and Full SHA-256 must both differ from the candidate.")
    if args.action == "init":
        with args.report.open("x", encoding="utf-8") as file:
            json.dump(template(target, baseline), file, indent=2)
            file.write("\n")
        print("Draft created; no launcher or gameplay tests have been run.")
        return 0
    return check(json.loads(args.report.read_text(encoding="utf-8")), target, baseline)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, KeyError, TypeError, zipfile.BadZipFile) as error:
        sys.exit(f"Invalid acceptance input: {error}")
