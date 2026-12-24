# Making a release

A release is the annotated Git tag `v<version>` on `main` plus a GitHub
release whose notes are that version's section of
[CHANGELOG.md](../CHANGELOG.md). Versions follow semantic versioning; before
1.0 a minor step (0.1 to 0.2) may change file formats and tool inputs.

The minor version follows the milestone of the UI spec that is done
(0.6.0 after V0.6), and 1.0.0 is the V1.0 milestone. 0.7.0, 0.8.0,
0.9.0, 0.10.0, 0.11.0 and 0.12.0 were the maintainer's exceptions while V1.0 was in progress: 0.7.0 a
minor step released together with Foehncraft 1.3.0 and KoflCraft 0.3.0,
0.8.0 for patch picking, the SpaceMouse and new file format versions,
0.9.0 for the geometry apart from the results, surface and datum values
and Kraxn on Linux, 0.9.1 a patch for the search and Kraxn 0.2.0, 0.9.2 a patch for the signed Mac programs, 0.10.0 for the Run monitor, Fluent import, the free orbit and the redesigned model tree, 0.10.1 a patch for comparing runs in the Run monitor, 0.11.0 for Prepare for meshing, schlieren images and Kraxn 0.2.1, 0.12.0 for the chat panel, Ratsch and the richer image export.

1. In a pull request (branch `release-v<version>-changelog`):
   - set `version` in `[workspace.package]` of `Cargo.toml` and run
     `cargo build` so `Cargo.lock` follows;
   - move every fragment of `changelog.d/` into a new section
     `## <version> (YYYY-MM-DD) – <title>` of `CHANGELOG.md`: a paragraph
     "In one paragraph", the highlights, the known limits and all changes
     grouped by topic; delete the fragments (keep `changelog.d/README.md`);
   - add the version's row at the top of the `## Summary` table;
   - update the status block of the README.
2. Merge it when CI is green.
3. Run the **Release** workflow on `main` (Actions ▸ Release ▸ Run workflow,
   or through the GitHub API) with `version` = the number without the `v`,
   first with *dry run* checked (it prints the notes and the commit it would
   tag), then without. It refuses a version whose changelog section is
   missing or that differs from `Cargo.toml`.

To publish at a set time, give *publish_at* a UTC time up to 8.5 hours
ahead, for example `2026-11-28T09:00:00Z` (10:00 in Vienna in winter). The
workflow then creates the release as a draft at the current `main`, the
Executables job builds that commit and attaches the programs to the draft,
and the job *publish* waits until that second, pushes the annotated tag and
publishes the release. Cancel the run before then to call the release off;
the draft stays and can be deleted by hand. A second run waits behind a
running one, so cancel the first before starting it again.

Tags cannot be pushed from the cloud sessions; the workflow creates them.
Locally, after the release: `git checkout main && git pull --tags`.

## Executables

After it creates the release, the Release workflow starts **Executables**
(`.github/workflows/executables.yml`), which builds the programs and
attaches them to the release in about 15 minutes:

| File | Contents |
|---|---|
| `murmelcraft-<version>-macos-universal.dmg` | `MurmelCraft.app` (Apple silicon and Intel) with `murmel`, `murmel-mcp` and `ratsch` inside it, and `Ratsch.app`, the chat window of its own (from 0.12.0) |
| `murmelcraft-<version>-macos-universal.tar.gz` | `murmelcraft`, `murmel`, `murmel-mcp`, `ratsch` |
| `murmelcraft-<version>-linux-x86_64.tar.gz` | the same three programs |
| `murmelcraft-<version>-linux-aarch64.tar.gz` | the same three programs for 64-bit ARM Linux |
| `murmelcraft-<version>-windows-x86_64.zip` | the same three programs (`.exe`) |
| `kraxn-macos-universal.dmg` | `Kraxn.app`, the installer of all three programs ([kraxn.md](kraxn.md)) |
| `kraxn-linux-x86_64.tar.gz`, `kraxn-linux-aarch64.tar.gz` | `kraxn` |
| `kraxn-windows-x86_64.exe` | Kraxn, one file |
| `SHA256SUMS.txt` | the SHA-256 of each file |

To attach them to a release that exists already, run Executables by hand
with `tag` = `v<version>` and *upload* checked (unchecked, it only builds,
and the files are an artifact of the run). When GitHub has no free Mac with
Apple silicon ("The job was not acquired by Runner"), no file is attached;
run it with `mac_runner` = `macos-15-intel` then, which builds the same
universal programs. A pull request that changes
`executables.yml` builds everything without uploading. The Mac builds are
signed with the Apple Developer ID and notarized (next section).

## Bills of materials and known vulnerabilities

Every release carries a software bill of materials (SBOM) per program and
target, `<program>-<version>-<target>.cdx.json` (CycloneDX 1.6), made from
`Cargo.lock` and listed in `SHA256SUMS.txt`. The workflow **Known
vulnerabilities** checks the lock file against the RustSec advisories on
every push and pull request and once a day; the Release workflow does not
start before it passes. By hand:

```sh
cargo install cargo-cyclonedx --locked --version 0.5.10   # once
cargo install cargo-deny --locked --version 0.22.3        # once
tools/sbom.sh --target all-release --out target/sbom      # without --target: this machine
tools/vulncheck.sh --target all-release
```

When it finds something, update the crate (`cargo update -p <crate>`). Only
when no fixed version exists, add an exception to `deny.toml` with the last
day it holds and the reason; it fails again after that day.

## Signing the Mac programs

The macOS job of Executables signs `MurmelCraft.app`, `Kraxn.app`, the
programs in them and the two `.dmg` files with the *Developer ID
Application* certificate (hardened runtime, secure timestamp), sends them
to Apple's notary service, staples the tickets to the apps and the `.dmg`
files and ends with `spctl --assess`, which must say "Notarized Developer
ID". The job fails when Apple does not accept a file; its log prints
Apple's reasons. The same secrets are set in Foehncraft and KoflCraft.

| Repository secret | What it holds |
|---|---|
| `APPLE_CERT_P12_BASE64` | the `.p12` export of the signing identities (certificate with its private key), base64 on one line; the job picks the *Developer ID Application* one by itself |
| `APPLE_CERT_PASSWORD` | the password chosen for that `.p12` file |
| `APPLE_API_KEY_P8_BASE64` | the App Store Connect API key (`AuthKey_<id>.p8`), base64 on one line |
| `APPLE_API_KEY_ID`, `APPLE_API_ISSUER_ID` | the key's ID and the issuer ID from App Store Connect ▸ Users and Access ▸ Integrations |
| `APPLE_TEAM_ID` | the team ID (not used by the job, kept for reference) |

Without the secrets (a fork, for example) the job signs ad hoc only and
skips the notarization; macOS then asks once before the first start
(README, "Download a release"). The certificate is valid for five years;
when it runs out, make a new *Developer ID Application* certificate at
developer.apple.com, export it and set the two `APPLE_CERT_…` secrets
again:

```sh
read -s "?New password for all.p12: " PW; echo
security export -k ~/Library/Keychains/login.keychain-db -t identities -f pkcs12 -P "$PW" -o ~/Downloads/all.p12
for R in MurmelCraft KoflCraft Foehncraft; do
  openssl base64 -A -in ~/Downloads/all.p12 | gh secret set APPLE_CERT_P12_BASE64 -R chiefenne/$R
  printf %s "$PW" | gh secret set APPLE_CERT_PASSWORD -R chiefenne/$R
done
unset PW; rm ~/Downloads/all.p12
```
