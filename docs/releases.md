# Releasing Orbit

Use semantic versioning. Increment the patch for compatible fixes, the minor for features and the major for breaking changes after 1.0. During 0.x, document breaking changes in a minor release. Never replace a published tag. Publish a new patch to correct a release.

1. Set the package version in Cargo.toml, refresh Cargo.lock with `cargo check`, update CHANGELOG.md and verify third-party notices. The Windows resource and installer read the package version.
2. Open a pull request. Use the ELI5 section to explain the impact. Wait for both required checks, including installer tests. Merge through the protected main branch.
3. Choose the green main run and check that its commit is the one being released. Download its Windows, Linux and macOS artifacts, or rebuild the Windows packages from that commit with the commands below on a clean x64 Windows account. Install NSIS 3 first.

```powershell
./scripts/package.ps1
./scripts/installer.ps1
./tests/windows-installer.ps1 -Executable ./target/x86_64-pc-windows-msvc/release/orbit.exe
```

4. Run the desktop checks in CONTRIBUTING.md. Compare both packages against the tested executable. Check the bundled notices, file versions, release notes and SHA-256 files. Disclose signing status and data migrations.
5. Create a draft GitHub release targeting the verified commit. Use the package version prefixed with `v`. Attach the installer, portable ZIP, Linux and macOS archives, their checksum files and a combined `SHA256SUMS.txt`. Keep asset names stable for the README download links. Review the draft, publish it and verify both downloads and the tag against the tested commit.
6. For a regression, warn users in the release notes, point the latest release to a verified version where appropriate and prepare a fix. Check data-format compatibility before recommending a downgrade.

## Windows setup checks

Use a disposable Windows account with no existing Orbit registration or shortcuts. The installer test exercises the current user's real Start Menu, Desktop and Installed apps entry. It checks shortcut targets and conflicts, update preferences, file contents, version metadata and removal. Run an interactive pass before distribution to review the English terms and component choices. Check the previous release upgrade with a copy of test data.

For unattended setup, use `/S` with the installer. Add `/NODESKTOP` to skip the desktop shortcut or `/DESKTOP` to restore it. Omit both to keep the last choice. The default for a fresh install is on. Use the registered QuietUninstallString to remove the installed edition silently. Quit the tray app and close the CLI first. Provide the bundled terms and privacy notice to users when skipping setup screens.
