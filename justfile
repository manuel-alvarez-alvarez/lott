# Run each local check.
check: fmt-check lint test

# Check the format.
fmt-check:
    cargo fmt --all --check

# Run Clippy. A warning is an error.
lint:
    cargo clippy --workspace --all-targets --all-features --locked -- -D warnings

# Run the tests.
test:
    cargo test --workspace --all-features --locked
