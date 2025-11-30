# Dockerfile for building QA Form Filler WASM modules
FROM rust:1.91-bookworm

# Install wasm-pack and wasm-opt
RUN cargo install wasm-pack
RUN apt-get update && apt-get install -y binaryen && rm -rf /var/lib/apt/lists/*

# Set working directory
WORKDIR /app

# Add wasm32 target
RUN rustup target add wasm32-unknown-unknown

# Default command
CMD ["bash", "-c", "./scripts/build.sh"]
