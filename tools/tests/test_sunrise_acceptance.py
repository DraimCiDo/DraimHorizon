import hashlib
import json
import shutil
from pathlib import Path
import subprocess
import sys
import tempfile
import tomllib
import unittest
import zipfile

ROOT = Path(__file__).resolve().parents[2]
TOOL = ROOT / "tools/sunrise_acceptance.py"


class AcceptanceTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.artifact = self.root / "fixture.smod"
        self.report = self.root / "report.json"
        checkout = self.root / "checkout"
        checkout.mkdir()
        (checkout / "tools").mkdir()
        self.tool = checkout / "tools" / TOOL.name
        shutil.copyfile(TOOL, self.tool)
        for name in ("compatibility.json", "Cargo.toml"):
            shutil.copyfile(ROOT / name, checkout / name)
        self.dev = json.loads((checkout / "compatibility.json").read_text())["sunrise"]["revision"]
        self.version = tomllib.loads((checkout / "Cargo.toml").read_text())["package"]["version"]

        def git(*args):
            return subprocess.check_output(
                ["git", "-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
                 "-c", "commit.gpgsign=false", *args], cwd=checkout, text=True).strip()

        git("init", "-q", "--template=")
        self.baseline_artifact = self.root / "baseline.smod"
        for build in ("baseline", "candidate"):
            (checkout / "build").write_text(build, encoding="utf-8")
            git("add", "compatibility.json", "Cargo.toml", "build")
            git("commit", "-qm", build)
            if build == "baseline":
                self.baseline_commit = git("rev-parse", "HEAD")
                self.baseline_digest = self.pack_into(self.baseline_artifact, content="baseline")
            else:
                self.commit = git("rev-parse", "HEAD")
        self.baseline = {"baseline-commit": self.baseline_commit, "baseline-artifact": self.baseline_artifact,
                         "baseline-full-sha256": self.baseline_digest}
        self.pack()

    def pack_into(self, path, name="DraimHorizon", revision=None, content="candidate"):
        with zipfile.ZipFile(path, "w") as archive:
            archive.writestr("sunrise-mod.toml", f'id="draimhorizon"\nname="{name}"\n'
                             f'version="{self.version}"\n[native]\nsunrise="{revision or self.dev}"\n')
            archive.writestr("fixture", content)
        return hashlib.sha256(path.read_bytes()).hexdigest()

    def pack(self, name="DraimHorizon", revision=None):
        self.digest = self.pack_into(self.artifact, name, revision)

    def invoke(self, action, code, **overrides):
        args = {"commit": self.commit, "artifact": self.artifact, "full-sha256": self.digest, **overrides}
        command = [sys.executable, str(self.tool), action, str(self.report)]
        for key, value in args.items():
            command.extend(["--" + key, str(value)])
        result = subprocess.run(command, cwd=self.root, capture_output=True, text=True)
        self.assertEqual(result.returncode, code, result.stdout + result.stderr)
        return result.stdout + result.stderr

    def draft(self, **args):
        self.assertIn("no launcher", self.invoke("init", 0, **args))
        data = json.loads(self.report.read_text(encoding="utf-8"))
        self.assertEqual(data["candidate"]["full_sha256"], self.digest)
        for key, profile in data["profiles"].items():
            profile["alias"] = "isolated-" + key
        return data

    def save(self, data):
        self.report.write_text(json.dumps(data), encoding="utf-8")

    def test_artifact_identity_before_report(self):
        for args, message in (({"commit": "main"}, "full candidate"), ({"commit": "f" * 40}, "locally available"),
                              ({"full-sha256": "0" * 64}, "differs from the expected")):
            with self.subTest(args=args):
                self.assertIn(message, self.invoke("init", 1, **args))
                self.assertFalse(self.report.exists())
        for name, revision, message in (("DraimHorizon Test Preview", self.dev, "Test Preview"),
                                        ("DraimHorizon", "0" * 40, "revision differs")):
            self.pack(name, revision)
            self.assertIn(message, self.invoke("init", 1))
            self.assertFalse(self.report.exists())

    def test_fresh_and_upgrade_matrix_is_not_preflight_acceptance(self):
        data = self.draft()
        self.save(data)
        self.assertIn("Manual matrix incomplete.", self.invoke("check", 1))
        self.invoke("init", 1)
        self.assertEqual(data, json.loads(self.report.read_text(encoding="utf-8")))
        legacy_upgrade = data["profiles"]["upgraded"]
        del legacy_upgrade["baseline"]
        legacy_upgrade["previous_version"] = ""
        self.save(data)
        self.assertIn("Manual matrix incomplete.", self.invoke("check", 1))

    def test_complete_upgrade_uses_verified_distinct_artifacts_even_at_the_same_version(self):
        data = self.draft(**self.baseline)
        profiles = data["profiles"]
        baseline = profiles["upgraded"]["baseline"]
        self.assertEqual(baseline, {"commit": self.baseline_commit, "full_sha256": self.baseline_digest,
                                    "version": self.version, "sunrise_dev": self.dev})
        self.assertEqual(baseline["version"], data["candidate"]["version"])
        for profile in profiles.values():
            profile["observed_dev"] = self.dev
            for row in profile["cases"].values():
                row.update(status="pass", evidence="Synthetic fixture: expected and observed behavior matched.")
        self.save(data)
        self.assertIn("verified baseline", self.invoke("check", 1))
        self.assertIn("reported pass by the tester", self.invoke("check", 0, **self.baseline))
        for key, value in list(baseline.items()):
            with self.subTest(key=key):
                baseline[key] = "other"
                self.save(data)
                self.assertIn("Report baseline identity", self.invoke("check", 1, **self.baseline))
                baseline[key] = value
        profiles["upgraded"]["cases"]["saved_files"]["status"] = "fail"
        self.save(data)
        self.assertIn("saved_files | pass | fail", self.invoke("check", 1, **self.baseline))

    def test_baseline_options_verify_commit_full_digest_and_metadata(self):
        self.assertIn("all three baseline", self.invoke("init", 1, **{"baseline-commit": self.baseline_commit}))
        for overrides, message in (
            ({"baseline-commit": "main"}, "full baseline"),
            ({"baseline-commit": "f" * 40}, "locally available"),
            ({"baseline-full-sha256": "0" * 64}, "differs from the expected"),
            ({"baseline-commit": self.commit}, "both differ"),
            ({"baseline-artifact": self.artifact, "baseline-full-sha256": self.digest}, "both differ"),
        ):
            with self.subTest(overrides=overrides):
                self.assertIn(message, self.invoke("init", 1, **{**self.baseline, **overrides}))
                self.assertFalse(self.report.exists())
        for name, revision, message in (("DraimHorizon Test Preview", self.dev, "Test Preview"),
                                        ("DraimHorizon", "0" * 40, "differs from the baseline")):
            digest = self.pack_into(self.baseline_artifact, name, revision, content="wrong")
            self.assertIn(message, self.invoke("init", 1, **{**self.baseline, "baseline-full-sha256": digest}))
            self.assertFalse(self.report.exists())

    def test_reinstall_cannot_be_reported_as_an_upgrade(self):
        data = self.draft()
        for profile in data["profiles"].values():
            profile["observed_dev"] = self.dev
            for row in profile["cases"].values():
                row.update(status="pass", evidence="Synthetic fixture: same build installed again.")
        data["profiles"]["upgraded"].pop("baseline", None)
        data["profiles"]["upgraded"]["previous_version"] = self.version
        self.save(data)
        self.assertIn("baseline", self.invoke("check", 1))

    def test_reports_cannot_be_substituted_and_live_passes_need_a_launcher(self):
        data = self.draft()
        fresh = data["profiles"]["fresh"]
        for key, old in list(data["candidate"].items()):
            data["candidate"][key] = "other"
            self.save(data)
            self.assertIn("Report identity", self.invoke("check", 1))
            data["candidate"][key] = old
        receipt = fresh["cases"]["fee_net_receipt_fixture_or_existing_observation"]
        receipt.update(status="pass", evidence="Existing anonymized receipt fixture.")
        self.save(data)
        self.assertIn("pass | blocked", self.invoke("check", 1))
        row = fresh["cases"]["smp_auction_cancel_stale_review"]
        row.update(status="pass", evidence="Native review cancelled without submitting.")
        self.save(data)
        self.assertIn("observed pinned Dev", self.invoke("check", 1))
        fresh["observed_dev"] = self.dev
        self.save(data)
        self.assertIn("without a successful launcher", self.invoke("check", 1))
        fresh["cases"]["launcher_load"].update(status="pass", evidence="Loaded on the pinned Dev.")
        row["evidence"] = " "
        self.save(data)
        self.assertIn("Supply sanitized", self.invoke("check", 1))

    def test_live_fail_requires_attempted_revision_and_upgrade_source(self):
        data = self.draft(**self.baseline)
        upgraded = data["profiles"]["upgraded"]
        upgraded["cases"]["launcher_load"].update(status="fail", evidence="Launcher rejected the test package.")
        self.save(data)
        self.assertIn("observed pinned Dev", self.invoke("check", 1))
        upgraded["observed_dev"] = self.dev
        self.save(data)
        self.assertIn("verified baseline", self.invoke("check", 1))
        self.assertIn("launcher_load | blocked | fail", self.invoke("check", 1, **self.baseline))
        self.assertIn("local_map_drag", upgraded["cases"])
        self.assertIn("local_waypoint_edit_save_cancel", upgraded["cases"])

    def test_distinct_profiles_and_explicit_complete_rows(self):
        data = self.draft()
        upgraded = data["profiles"]["upgraded"]
        upgraded["alias"] = data["profiles"]["fresh"]["alias"].upper()
        self.save(data)
        self.assertIn("distinct anonymous", self.invoke("check", 1))
        upgraded["alias"] = "upgrade"
        upgraded["cases"]["launcher_load"].update(status="pass", evidence="Loaded fixture profile.")
        upgraded["observed_dev"] = self.dev
        self.save(data)
        self.assertIn("verified baseline", self.invoke("check", 1))
        del upgraded["cases"]["smp_auction_manual_next_previous"]
        self.save(data)
        self.assertIn("Missing or unexpected cases", self.invoke("check", 1))
