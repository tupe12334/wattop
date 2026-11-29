# Releasing

Releases are automatic. Commit messages drive the version. Every merge with a releasable change (`feat`, `fix`, or a breaking change) runs one workflow. It merges the release PR, tags the version, publishes the crate and builds the app. Any push to `main` merges the open release PR. Runs queue one after another, because of the concurrency group `release`.

Workflow files: [.github/workflows/release.yml](../.github/workflows/release.yml) and [.github/workflows/ci.yml](../.github/workflows/ci.yml). Release settings: [release-please-config.json](../release-please-config.json) and [.release-please-manifest.json](../.release-please-manifest.json).

## Flow

```mermaid
flowchart TD
    A["Conventional commits merge to main"] --> B["release-please opens or updates the release PR"]
    B --> C["Same job squash-merges the release PR at once"]
    C --> D["Same job runs release-please again: tag and GitHub release"]
    D --> E["publish-crate job<br/>environment: release"]
    D --> F["app-bundle job<br/>macOS runner"]
    E --> G["Short-lived token from crates.io Trusted Publishing"]
    G --> H["cargo publish -p wattop"]
    F --> I["cargo tauri build --bundles app"]
    I --> J["Verify signature, then zip and dmgbuild dmg uploaded to the GitHub release"]
```

The two jobs after release-please run in parallel. A failed crate publish does not stop the app upload.

## Versioning

release-please reads the commit types. Only these types appear in the changelog: `feat`, `fix` and `docs`. See [release-please-config.json](../release-please-config.json).

- `feat` bumps the minor version.
- `fix` bumps the patch version.
- While the version is below 1.0.0, a breaking change bumps the minor version.

The package list in the config covers the root crate only. The config does not list `app/Cargo.toml` or `app/tauri.conf.json`. Check their version fields in the release PR.

## Publish to crates.io

The job uses Trusted Publishing. It has no stored token.

- The job runs in the GitHub environment `release`.
- The job asks for an OIDC token with `id-token: write`.
- [rust-lang/crates-io-auth-action](https://github.com/rust-lang/crates-io-auth-action) exchanges that token for a short-lived crates.io token.
- The token is passed to `cargo publish` for that step only.

The crates.io crate settings must match the workflow. Set the repository to `tupe12334/wattop`, the workflow file to `release.yml`, and the environment to `release`.

## App bundle

The app job builds the app with `cargo tauri build --bundles app`. Tauri signs it with the identity `-` (ad-hoc) unless the signing secrets exist, see [Signing and notarization](#signing-and-notarization). A `codesign --verify` step checks the seal. It zips the app, and builds the .dmg with [dmgbuild](https://dmgbuild.readthedocs.io) from [app/dmg/settings.py](../app/dmg/settings.py). The layout and background come from [app/dmg/background.tiff](../app/dmg/background.tiff), made by [app/dmg/make_background.py](../app/dmg/make_background.py). It names the files `Wattop-<tag>-aarch64.app.zip` and `Wattop-<tag>-aarch64.dmg`, and uploads both to the release with `gh release upload`.

## Signing and notarization

When all six secrets below exist, the app job:

1. Imports the Developer ID certificate into a temporary keychain. Tauri signs the app and the `wattop` sidecar with hardened runtime.
2. Notarizes the app with Apple and staples the ticket. The zip and the .dmg contain the stapled app.
3. Signs, notarizes and staples the .dmg.
4. Checks the result with `spctl` and `xcrun stapler validate`. The job fails on a rejection.

Without the secrets, the job builds an ad-hoc signed app and does not notarize it. Forks and pull requests never get the secrets. The job fails if only some secrets exist.

The job builds the desktop widget with `./widget/build.sh` before the app build. Tauri copies the widget into the app and does not sign it, so the script signs it. With the secrets, the job first imports the certificate into a second temporary keychain, and the script signs the widget with the Developer ID identity and hardened runtime. Without the secrets, the script signs the widget ad-hoc. A step after the app build checks that the widget kept its App Sandbox entitlement. See [Desktop widget: build](widget.md#build).

The app needs no entitlements file. It starts `ioreg`, `pmset`, `sysctl`, `curl` and `osascript` as child processes. Each child keeps its own signature, so hardened runtime does not block them.

The secrets live in the GitHub environment `release`. The `app-bundle` job uses that environment. Create the environment first, in Settings, Environments, if it does not exist. If it has required reviewers, the app job waits for approval.

| Secret | Value |
| --- | --- |
| `APPLE_CERTIFICATE` | Base64 of the Developer ID Application `.p12` |
| `APPLE_CERTIFICATE_PASSWORD` | Password you set when you exported the `.p12` |
| `APPLE_SIGNING_IDENTITY` | Full identity name, for example `Developer ID Application: Ofek Gabay (TEAMID)` |
| `APPLE_API_ISSUER` | App Store Connect issuer ID |
| `APPLE_API_KEY` | App Store Connect key ID |
| `APPLE_API_KEY_P8` | Contents of `AuthKey_<key id>.p8` |

To create each value:

1. **Certificate.** In Xcode, open Settings, Accounts, select the team, click Manage Certificates, then add **Developer ID Application**. Or create it at developer.apple.com, Certificates. Only the Account Holder can create this certificate type.
2. **`.p12` file.** In Keychain Access, find the "Developer ID Application: ..." certificate under My Certificates. Right-click it, choose Export, and save it as `cert.p12`. Set a password. Then encode the file: `base64 -i cert.p12 -o cert.p12.b64`.
3. **Signing identity.** Copy the certificate name from Keychain Access. Or run `security find-identity -v -p codesigning`.
4. **API key.** In App Store Connect, open Users and Access, Integrations, App Store Connect API. Create a key with the Developer role or higher. Note the key ID and the Issuer ID on that page. Download the `.p8` file. Apple lets you download it once.

Set each secret from a file. Do not type a value on the command line:

```sh
gh secret set APPLE_CERTIFICATE --env release < cert.p12.b64
gh secret set APPLE_CERTIFICATE_PASSWORD --env release < cert-password.txt
gh secret set APPLE_SIGNING_IDENTITY --env release < signing-identity.txt
gh secret set APPLE_API_ISSUER --env release < api-issuer.txt
gh secret set APPLE_API_KEY --env release < api-key-id.txt
gh secret set APPLE_API_KEY_P8 --env release < AuthKey_<key id>.p8
```

Each file must hold only its value. Delete the files after you set the secrets.

## One run per merge

Events made with `GITHUB_TOKEN` start no other workflow. So the release PR starts no CI, and its merge starts no new run. The `release-please` job therefore does every step in one run:

1. release-please opens or updates the release PR.
2. The job finds the open release PR by its label `autorelease: pending`. It merges that PR at once with `gh pr merge --squash --delete-branch`. It does not use the release-please outputs `prs_created` or `pr`, because they are empty for an unchanged open release PR.
3. The job runs release-please again. It finds the merged PR by its label `autorelease: pending`, tags the version and creates the GitHub release.
4. If the tag is missing, because the lookup of the merged PR lagged, the job waits 15 seconds and runs release-please once more. If that run also makes no release, the job fails with an error. The next push to `main` tags it. A re-run of the same run finds nothing to do.
5. The publish jobs run in the same run.

The release PR does not wait for CI. It changes only the version and the changelog. The commits it releases already passed CI on their own pull requests.

The publish jobs check out the new release tag, not the triggering commit. The version bump is in the release PR's merge commit.

If `main` gets a ruleset or branch protection later, add GitHub Actions as a bypass actor. The release run merges the release PR with `GITHUB_TOKEN`, and no check runs on that PR.

The workflow uses a concurrency group, `release`, so two quick merges run one after the other.

## Repository setting

Turn on **Allow GitHub Actions to create pull requests**. Repository settings: Actions, General, Workflow permissions. release-please needs it to open the release PR.
