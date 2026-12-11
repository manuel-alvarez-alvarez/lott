## Decisions

- **Source.** The script builds from the checkout. Release downloads are out of scope.
- **Default directory.** `~/.local/bin`. The option `--prefix <dir>` changes it. The option names the directory of the program, not a prefix with `bin/`. Reason: the goal says `--prefix <dir>` installs into `<dir>`.
- **One script.** `--uninstall` is an option of the same script, so that both actions share the directory logic.
- **Purge.** `--uninstall` removes the binary only. `--purge` also removes the state and cache directories of the capability `configuration`. The configuration file stays.
- **Build output.** The script builds with `cargo build --release --locked -p lott` in the checkout. It reads the program from `$CARGO_TARGET_DIR/release/lott`, or `target/release/lott` when the variable is not set.
- **Tests.** A test puts a stub `cargo` first on `PATH`, so that no test makes a release build.
