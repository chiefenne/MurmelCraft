- **Bills of materials with every release.** `tools/sbom.sh` writes a
  CycloneDX 1.6 file for each program and release target; Executables
  attaches them to the release and lists them in `SHA256SUMS.txt`.
- **Known vulnerabilities stop a release.** `tools/vulncheck.sh` checks the
  lock file against the RustSec advisories, in CI on every push and pull
  request, once a day, and before each release.
- **Updated dependencies:** `serde_json` 1.0.157 (RUSTSEC-2026-0649, -0650,
  -0659: deeply nested JSON could end the MCP server) and
  `pin-project-lite` 0.2.19 (0.2.18 was withdrawn).
- **The Windows programs build again:** the compiler ran out of stack on
  the STEP reader (`step-io`); it gets 64 MiB now.
- **The Mac disk images get a size of their own**, with 200 MB to spare:
  after a build stopped because the image had no space left.
