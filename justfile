# Build the page first, then the server with the page inside it.
build:
    cd crates/ui && trunk build --release
    cargo build --release -p sccache-dash

test:
    cargo test -p sccache-dash -p sccache-dash-api

run:
    cargo run -p sccache-dash
