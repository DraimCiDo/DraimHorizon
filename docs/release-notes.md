## DraimHorizon 1.4.3

An offline tool prepares and compares manual Sunrise Full acceptance records. Shipping and gameplay behavior are unchanged. No launcher, server or player profile is accessed.

With Python 3.11+ and Git, use the local checkout containing the candidate. Replace COMMIT with its full Git SHA and DIGEST with the **independently obtained Full-build SHA-256 for that exact commit**. Do not copy the digest of the unverified local download. The tool checks the locally recorded Dev pin, package manifest/version and actual archive bytes; it cannot establish build provenance or publication by itself.

```
python tools/sunrise_acceptance.py init observations.json --commit COMMIT --artifact candidate.smod --full-sha256 DIGEST
python tools/sunrise_acceptance.py check observations.json --commit COMMIT --artifact candidate.smod --full-sha256 DIGEST
```

Between commands, use two isolated profiles: an empty one and a separate copy upgraded from the recorded previous build. Fill in their anonymous aliases, the Dev revision actually observed and per-case pass/fail/blocked results. A live pass or fail requires the pinned Dev revision and, for the upgrade, its previous version. Use blocked if these cannot be identified. Include minimal steps, expected vs actual and sanitized evidence (or the blocker). Never paste raw logs, account names, server addresses, tokens or local paths. For fee/net evidence, identify whether it was a fixture or an existing authorized observation.

Exercise local-world cases in an authorized test world. On supported SMP, inspect read-only data or cancel native review. Never purchase, list, bid or make a claim for a test. Missing access or unsupported features stay blocked. Check prints a side-by-side matrix and exits zero only for a complete tester-reported pass; that is not independent verification. An init success says nothing about client behavior.
