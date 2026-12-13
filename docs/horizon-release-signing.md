# Signing DraimHorizon Horizon releases

The release pipeline currently produces only Sunrise `.smod` packages. This workflow does **not** make a Horizon `.hmod` release and does not bypass the paused Horizon compatibility check. Once a compatible `.hmod` is built, checked, and uploaded to an existing GitHub Release, the **Sign Horizon .hmod release** workflow signs that release asset.

## One-time key setup (on your own trusted computer)

Install `minisign` and `gh`, then generate one **unencrypted** minisign signing key so GitHub Actions can sign non-interactively. The key must be stored as an encrypted GitHub Actions secret; never commit it or put it in build artifacts.

```bash
sudo pacman -S minisign github-cli
umask 077
mkdir -p ~/.config/draimhorizon/signing
cd ~/.config/draimhorizon/signing
minisign -G -W -p draimhorizon.pub -s draimhorizon.key
```

Back up `draimhorizon.key` securely offline. Losing it requires manual key recovery/rotation with the registry maintainers.

Create a GitHub environment named `horizon-signing` under repository Settings > Environments. Protect it with required reviewers if available and restrict deployment branches to `main`. Inside this environment, configure:

- Secret `MINISIGN_PRIVATE_KEY_B64`: base64 of the **entire** `draimhorizon.key` file, no line breaks.
- Variable `MINISIGN_PUBLIC_KEY`: last line of `draimhorizon.pub` (the `RW...` line).

To set via GitHub CLI (run locally, never paste the private key into a PR or issue):

```bash
base64 -w 0 < draimhorizon.key | gh secret set -R DraimCiDo/DraimHorizon --env horizon-signing MINISIGN_PRIVATE_KEY_B64
gh variable set -R DraimCiDo/DraimHorizon --env horizon-signing MINISIGN_PUBLIC_KEY --body "$(tail -n 1 draimhorizon.pub)"
```

## Sign an existing release

1. Make sure a verified `draimhorizons-<version>.hmod` is attached to a published GitHub Release. Signing is disabled until Horizon build/release packaging is restored.
2. Open **Actions > Sign Horizon .hmod release > Run workflow** on `main`.
3. Enter the existing release tag, for example `v0.46.0` only if that tag actually contains a `.hmod`.
4. The workflow downloads the exact `.hmod`, signs it with Minisign, verifies the signature against the public key, and attaches `<filename>.minisig` to that same release.
5. In the Horizon Registry submission, paste the `RW...` public key and attach the `.minisig` file downloaded from the Release. The `.hmod` must be the same exact bytes.

The workflow intentionally does not overwrite existing `.minisig` assets and does not regenerate signing keys. It fails if no `.hmod` or more than one `.hmod` is present, if secrets are absent, or if signature verification fails.

Check locally before submission:

```bash
minisign -V -P "$(tail -n 1 draimhorizon.pub)" -m draimhorizons-<version>.hmod -x draimhorizons-<version>.hmod.minisig
cargo horizon-mod check draimhorizons-<version>.hmod --key "$(tail -n 1 draimhorizon.pub)" --signature draimhorizons-<version>.hmod.minisig
```

Do not upload an unvalidated `.hmod`; the signature proves file provenance, not compatibility or safety.
