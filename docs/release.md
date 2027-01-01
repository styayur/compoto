# CI and release operations

Compoto v0.x restarts numbering. Follow the [frozen gates](../RESEARCH_BACKLOG.md). Build from the approved, CI-verified main SHA only. Run manual Windows CI to check the DSW transfer before tagging. The tag job compares package, Cargo and Tauri versions, checks both desktop signatures and the standalone CLI, and requests Latest explicitly. Confirm the resulting API tag, download hashes and signer again after publication.

### Merge a release change

An owner PR that changes release notes or the Tauri package manifest must be merged through the normal protected GitHub PR interface by an authorized user or client. The repository's automated merge job deliberately leaves it open. [GitHub's event rules](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/trigger-a-workflow) can suppress push workflows after a merge made with GITHUB_TOKEN. A green PR or manual run cannot supply that missing event. After merging, check for a successful push run of CI on the exact main commit **before** dispatching a manual installer check on that ref. Both use the same concurrency group. The release workflow independently verifies the main push requirement.

If an eligible change reached main without a push run, keep the version untagged. Submit any necessary correction and its evidence through a new protected PR. Repeat all native checks on the new merge commit. Do not modify the existing release source guard.

`ci.yml` runs frozen pnpm install, typecheck, tests, build, Rust fmt, clippy and tests on Ubuntu and Windows. Windows additionally compiles/tests/clippies the `desktop` feature, which includes the Tauri commands omitted from core-only builds. Main pushes and manual CI runs produce an NSIS installer artifact; PRs do not run the heavyweight installer packaging step.

`scanner-integration.yml` is manual and does not block ordinary PRs. It explicitly installs pinned Semgrep, Trivy, TruffleHog, Bandit and Gitleaks versions, verifies the TruffleHog archive checksum, downloads the Trivy database and executes the ignored provider smoke test against the synthetic fixture. TruffleHog credential verification is disabled in this test. Scanner CLIs are never bundled into the app.

`dependencies.yml` runs pinned cargo-audit 0.22.2, cargo-deny 0.20.2 and `pnpm audit --prod --audit-level high` on PR/push/manual and weekly. `deny.toml` lists permitted licenses/sources, denies wildcard dependencies and unknown sources, and warns on duplicate versions/yanked crates. Unmaintained *direct* dependencies fail; transitive maintenance advisories remain a review signal. Actual vulnerabilities are not globally ignored.

If an advisory needs an exception, record the exact ID/package, applicability rationale, owner, tracking issue and expiry/review date in the tool's config and this document. Registry/advisory-service outages should be rerun; do not permanently disable the job or silently ignore all warnings. Official policy reference: [cargo-deny advisories configuration](https://embarkstudios.github.io/cargo-deny/checks/advisories/cfg.html).

## Verification after publication

Run CI manually with the optional `published_sha` field set to the full commit of the approved tag. The separate Windows job downloads the actual Latest release on a fresh hosted runner, checks the live tag and version, API digests, checksum manifest, certificate and signatures, then installs and exercises those downloads including recovery after uninstall. The normal build jobs continue to test the checked-out source. Their artifacts cannot establish the integrity of published downloads.

Independent release review was waived by the project owner on 2026-12-26 for the Genesis through Equivalence work. Record this as a waiver. Branch protection, native CI, algorithmic validation, release approval, signature and download checks still apply.

## Publishing

A `vX.Y.Z` tag triggers the release workflow. The tag commit must be reachable from main and have successful CI from a push to main. An authorized manual run uses the current main commit and produces an Actions artifact. The signing job runs the frozen install, frontend tests, Rust checks and signed MSVC NSIS build with a read-only GitHub token. The tag-only publisher verifies the artifact from the same workflow attempt, checks its digests, and confirms that the live tag still resolves to the build commit. It creates a new release for an existing tag. An existing release for that tag fails the publication gate. Re-run all jobs to regenerate a signed artifact for a new attempt.

Compoto v0.5.0 and the earlier DSW v1.x releases use an RSA-3072/SHA-256 **self-signed** Authenticode publisher certificate. Its public copy is `docs/release/DSW-self-signed.cer`, thumbprint `31060FB6F043C9ED8886E8F46E488163FD4C755A`, valid until 2028-09-27. It is not a public-CA certificate and does not remove SmartScreen or establish independently verified publisher identity. Do not automatically import it into Trusted Root stores. Signatures have no timestamp; verification is limited by certificate validity.

Encrypted PFX and its password are separate repository Actions secrets, `WINDOWS_CERTIFICATE` and `WINDOWS_CERTIFICATE_PASSWORD`. The ephemeral runner imports the key into CurrentUser/My, verifies the expected public certificate, signs the application and installer through Tauri's custom sign command, then removes the runner private key. PFX/P12 files are ignored by Git; neither the password nor private key belongs in the repository or release assets.

`scripts/verify-windows-signature.ps1` checks the PE digest via WinVerifyTrust and accepts only success or the expected untrusted-root status, checks the exact signer thumbprint, and validates the certificate in an isolated custom-root chain. It never changes a trust store. A local tampered-EXE regression check returned TRUST_E_BAD_DIGEST and was rejected. The release job verifies the installer, extracts its payload with 7-Zip, and verifies both the desktop application and the CLI shipped inside it. Tauri restores the unsigned build executable after bundling, so that restored file is not used as proof of packaged signing. For Compoto, `SHA256SUMS.txt` covers the installer, standalone CLI, public certificate, `THIRD_PARTY_NOTICES.txt` and `LICENSE`. This verifies integrity against the published certificate; users must still obtain the certificate/checksums from a source they trust.

Local MSVC builds require Visual Studio C++ Build Tools and WebView2. `scripts/build-windows-gnu.ps1` remains available for machines with the GNU toolchain/MinGW. A successful local build is not evidence that hosted GitHub Actions has run; inspect the actual workflow run before publishing a release.

## Dependency review on 2026-09-27

Local cargo-audit passed with seven informational warnings: RUSTSEC-2024-0370 (proc-macro-error), RUSTSEC-2025-0075/0080/0081/0098/0100 (UNIC crates), and RUSTSEC-2024-0429 (glib iterator soundness). They are transitive dependencies of the desktop stack; glib is a non-Windows GTK dependency. These warnings remain visible and have no ignore entries. Review the upstream Tauri dependency graph when updating the desktop stack; the audit passing does not mean these warnings are resolved.

The license allowlist explicitly includes `Apache-2.0 WITH LLVM-exception` for target-lexicon's declared license. Duplicated transitive versions are warnings, not hidden. Check locally with `cargo deny --manifest-path src-tauri/Cargo.toml --config deny.toml --locked check`.

## Windows executable manifests

`build.rs` and `windows-app.manifest` embed Common Controls v6, long-path awareness and asInvoker into both the desktop executable and unit-test executables. Tauri's default resource hook targets binaries only; desktop library tests also need the manifest to load the dialog stack. Microsoft documents the Common Controls v6 requirement for [TaskDialogIndirect](https://learn.microsoft.com/en-us/windows/win32/api/commctrl/nf-commctrl-taskdialogindirect).

MSVC receives `/MANIFEST:EMBED` and `/MANIFESTINPUT`. GNU compiles one resource with `windres` and uses a build-local GCC `-B` prefix for `default-manifest.o`. This avoids conflicting application/default manifests with newer MinGW linkers and never changes installed toolchain files. Set `WINDRES` to the resource compiler executable when it is not on PATH. The app remains asInvoker; no elevation is requested.

## Windows notice and provenance checks from 0.2.1

Run `python scripts/check_notices.py` before packaging. To refresh the reviewed snapshot, enumerate the desktop graph with `cargo tree --manifest-path src-tauri/Cargo.toml --locked --features desktop --target x86_64-pc-windows-msvc --edges normal` and traverse production and optional edges from the root pnpm importer. Use the verified Cargo archives and the locked pnpm store. Retain notices in nested directories, including Monaco and Unicode. For files missing in the packaged crate, use the repository at the .cargo_vcs_info.json revision. Check the static x64 WebView2 loader against the matching Microsoft NuGet archive and retain its own license and notices. Review all additions, changes and license choices before updating the text index and security/notice-inputs.json. Hash UTF-8 files with LF line endings. The release check validates this frozen review and its references. It cannot establish authorship or detect every statically linked object.

The signed and unsigned install tests check the seven installed notice resources and removal. The separate provenance job receives no signing secrets and only attests the release files from the same run and attempt. Verify each downloaded asset with `gh attestation verify FILE --repo styayur/compoto --signer-workflow styayur/compoto/.github/workflows/release.yml --source-ref refs/tags/v0.2.1`, substituting the published tag. Check the source digest against the approved main commit. This does not establish a reproducible build or public CA trust.
