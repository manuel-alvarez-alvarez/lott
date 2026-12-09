# OpenSpec sends usage data by default.
export OPENSPEC_TELEMETRY := "0"

guard := "scripts/guard.sh"

# Run each local check. `docs/guardrails.md` describes them.
check: fmt-check lint test spec layers deps links commits

# Run `just check` once for each tree. A tree that passed before runs the commit check only.
check-once:
    @scripts/check-once.sh

# Check the format.
fmt-check:
    @{{guard}} "Rust code has the rustfmt format." "Run 'cargo fmt --all'." \
        cargo fmt --all --check

# Run Clippy. A warning is an error.
lint:
    @{{guard}} "Clippy gives no warning." "Correct the code at each location that Clippy shows." \
        cargo clippy --workspace --all-targets --all-features --locked -- -D warnings

# Run the tests of the crates and of the guardrails.
test:
    @{{guard}} "Each test passes." "Correct the code or the test that failed." \
        cargo nextest run --workspace --all-features --locked
    @{{guard}} "Each documentation test passes." "Correct the code or the example that failed." \
        cargo test --workspace --all-features --locked --doc
    @{{guard}} "Each guardrail test passes." "Correct the guardrail or the test that failed." \
        node --test scripts/guardrails.test.mjs

# Validate the OpenSpec tree in strict mode.
spec:
    @{{guard}} "Each OpenSpec change and spec is valid in strict mode." "Correct each item that the validator shows. See docs/spec-workflow.md." \
        openspec validate --all --strict --no-interactive

# Check the layer rules between the crates.
layers:
    @node scripts/check-layers.mjs

# Check the dependencies.
deps: advisories licences

# Check the dependencies for known vulnerabilities.
advisories:
    @{{guard}} "No dependency has a security advisory." "Update the dependency with 'cargo update', or replace it." \
        cargo deny --locked --all-features check advisories

# Check the licences of the dependencies.
licences:
    @{{guard}} "Each dependency has a licence in the allow-list of deny.toml." "Replace the dependency. Add a licence to the list only if Apache-2.0 distribution permits it." \
        cargo deny --locked --all-features check licenses

# Check the relative links in the Markdown pages.
links:
    @{{guard}} "Each relative link in a Markdown page points to a file and heading that exist." "Correct the path or the heading of each link in the list." \
        lychee --offline --include-fragments=anchor-only --hidden --extensions md --root-dir "$PWD" --no-progress .

# Write the gallery of the approach `current` into gallery/current. `docs/gallery.md` tells the options.
gallery *options:
    @cargo run --quiet -p lott-tui --example gallery -- {{options}}

# Check the commit messages of the branch.
commits:
    @scripts/check-commits.sh
