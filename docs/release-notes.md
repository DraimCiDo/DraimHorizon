# DraimHorizon 1.12.0

- Horizon SMP recognizes the updated auction layout, opens verified native listing reviews and routes sale receipts with a consistent fee and net amount to Trade. Staff badges are cosmetic and use the incoming chat event and sender identity.
- Sunrise Full includes waypoint editing on the explored map, last-death navigation, map and claim settings, local schematic capture, preview and verification, and local Map Art drafts.
- Translation navigation follows the visible page after a resize. Save and Cancel stay visible at compact GUI sizes, and hidden inventory search releases keyboard focus.
- This build targets Horizon Nightly `c666da0` and uses its native reconnect setting, retry tracker and refusal policy. Horizon's native policy declines ordinary kicks.

## Sunrise Full acceptance

Use the `sunrise-full-<commit>` artifact from the candidate's `sunrise-verify` run. Record the full commit, the Full `.smod` SHA-256 and the Sunrise Dev revision. Use the SHA-256 from the candidate's verified CI artifact as the reference for a separately downloaded or copied package.

```sh
python tools/sunrise_acceptance.py init observations.json --commit COMMIT --artifact candidate.smod --full-sha256 DIGEST --baseline-commit PREVIOUS --baseline-artifact baseline.smod --baseline-full-sha256 PREVIOUS_DIGEST
python tools/sunrise_acceptance.py check observations.json --commit COMMIT --artifact candidate.smod --full-sha256 DIGEST --baseline-commit PREVIOUS --baseline-artifact baseline.smod --baseline-full-sha256 PREVIOUS_DIGEST
```

Run the cases in issue #101 on two isolated profiles, one fresh and one upgraded from the recorded baseline. Use a distinct previous commit and Full package, with an independently obtained digest for the baseline. Enter anonymous profile aliases, the observed Dev revision, and sanitized observations for each case. Mark an unavailable case blocked. The ledger validates package identity and report consistency. A live result comes from the Launcher's behavior and the tester's observations.

Use an authorized world for map, claim and schematic checks. On SMP use read-only actions or stop at the native review screen. Use fixtures or existing authorized observations for fee and net receipts.
