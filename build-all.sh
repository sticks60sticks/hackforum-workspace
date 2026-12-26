#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
IMAGE="hackforum-platform-builder:local"

command -v docker >/dev/null || {
  echo "Docker is required to build platform artifacts." >&2
  exit 1
}
docker info >/dev/null

echo "Building the platform-builder Docker image (first run downloads SDKs and toolchains)..."
docker build \
  --platform linux/amd64 \
  --file "$ROOT/Dockerfile.build-all" \
  --tag "$IMAGE" \
  "$ROOT"

echo "Building platform artifacts in Docker..."
docker run --rm --init \
  --platform linux/amd64 \
  --volume "$ROOT:/workspace" \
  --volume "$ROOT/target/build-home:/root" \
  --workdir /workspace \
  --env "HOST_UID=$(id -u)" \
  --env "HOST_GID=$(id -g)" \
  "$IMAGE"

mkdir -p "$ROOT/dist/docker"
echo "Building multi-architecture server image archive..."
docker buildx build \
  --platform linux/amd64,linux/arm64 \
  --tag hackforum-server:latest \
  --output "type=oci,dest=$ROOT/dist/docker/hackforum-server.oci.tar" \
  --file "$ROOT/Dockerfile" \
  "$ROOT"

chown "$(id -u):$(id -g)" "$ROOT/dist/docker/hackforum-server.oci.tar"
echo
echo "All artifacts are in $ROOT/dist"

