# Contributing

Start with a [bug report, feature request or documentation issue](https://github.com/frzxw/orbit/issues/new/choose). In **ELI5**, explain the change in everyday language, as if the reader has never used Orbit. Fork the repository, create a focused branch and use Conventional Commits.

Describe the problem and expected behavior before large changes. Keep provider fixtures synthetic and test both missing and malformed responses. Use a separate profile with fictional names for screenshots. Submit changes through a pull request. Both Windows and Ubuntu checks must pass against the current main branch. Resolve review threads before merging.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

On Windows, run `scripts/package.ps1`. On a desktop at 100% scaling, run `tests/windows-smoke.ps1 -Executable .\target\x86_64-pc-windows-msvc\release\orbit.exe` in Windows PowerShell. Run `tests/windows-auto.ps1` with the same executable argument in a new Windows PowerShell process to test automatic navigation. Keep the pointer away from the right edge and close other Orbit widgets during that test. The script simulates window activation and checks which parts of the layered window respond to clicks.

The smoke test uses a temporary profile and synthetic Antigravity CLI. Run `tests/windows-setup.ps1` in a fresh process for the optional migration helper.

On Linux, `cargo run --locked -- --demo` renders a PNG in the working directory. Add `--accounts`, `--editor` or `--widget` for other views. Capture README previews from the Windows executable. Keep identifying information out of published images.

Please read the [code of conduct](CODE_OF_CONDUCT.md) and [security policy](SECURITY.md). Contributions are licensed under MIT.
