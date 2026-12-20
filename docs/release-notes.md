## DraimHorizon 1.4.4

The offline Sunrise Full acceptance ledger now checks the identity of the supplied pre-upgrade package. Reinstalling the candidate no longer counts as an upgrade. The helper cannot tell which package was installed and does not access the launcher, a server or a player profile.

With Python 3.11+ and Git, use the local checkout containing the candidate. Replace COMMIT with its full Git SHA and DIGEST with the **independently obtained Full-build SHA-256 for that exact commit**. Do not copy the digest of the unverified local download. The tool checks the locally recorded Dev pin, package manifest/version and actual archive bytes; it cannot establish build provenance or publication by itself.

```
python tools/sunrise_acceptance.py init observations.json --commit COMMIT --artifact candidate.smod --full-sha256 DIGEST --baseline-commit PREVIOUS --baseline-artifact baseline.smod --baseline-full-sha256 PREVIOUS_DIGEST
python tools/sunrise_acceptance.py check observations.json --commit COMMIT --artifact candidate.smod --full-sha256 DIGEST --baseline-commit PREVIOUS --baseline-artifact baseline.smod --baseline-full-sha256 PREVIOUS_DIGEST
```

For an upgrade, supply all three baseline options to both commands. Use the full previous commit from the local checkout, its exact Full `.smod`, and an independently obtained digest for that commit's Full build. The baseline commit and archive digest must both differ from the candidate's, but the version strings can match. The ledger records the verified baseline metadata, not local paths. For a blocked draft with no baseline available, omit the baseline options. Older blocked reports still open, but a `previous_version` string alone cannot validate a live upgrade result.

Between commands, use two isolated profiles: an empty one and a separate copy upgraded from the recorded baseline build. Fill in their anonymous aliases, the candidate Dev revision actually observed and per-case pass/fail/blocked results. Leave the recorded candidate and baseline metadata unchanged. Use blocked when a required build or observation is unavailable. Include minimal steps, expected vs actual and sanitized evidence (or the blocker). Never paste raw logs, account names, server addresses, tokens or local paths. For fee/net evidence, identify whether it was a fixture or an existing authorized observation.

Exercise local-world cases in an authorized test world. On supported SMP, inspect read-only data or cancel native review. Never purchase, list, bid or make a claim for a test. Missing access or unsupported features stay blocked. Check prints a side-by-side matrix and exits zero only for a complete tester-reported pass; that is not independent verification. An init success says nothing about client behavior.
