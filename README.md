# Hackforum

One repository for the Hackforum Rust server and Tauri desktop connection client.

## Layout

- `server/` — Axum server, SQLite schema, and browser interface.
- `client/` — Tauri desktop app and server-address screen.
- `Dockerfile`, `compose.yaml` — container build, LAN-accessible port, and durable database volume.
- `Dockerfile.build-all`, `build-all.sh` — Docker-based builds for Linux, Windows, Android, and multi-architecture server images (macOS is not included).

## Run the server with Docker

From this directory:

```sh
docker compose up -d --build
```

On this computer open <http://127.0.0.1:3000>. Other devices on the same
network can open <http://192.168.1.149:3000> (replace that example with this
computer's current LAN IP). Check the server with
`curl -i http://127.0.0.1:3000/health`.
The database lives in the Docker volume `hackforum-workspace_forum-data`; it
survives container rebuilds and `docker compose down`.

The Docker port is published on all host interfaces. Allow inbound TCP port
`3000` through this computer's firewall if needed, and keep devices on the same
trusted LAN. Do not configure router port forwarding to expose this HTTP server
to the public internet; it is not configured for internet-facing security.

```sh
docker compose logs -f
docker compose down
```

To erase this new installation's database, use `docker compose down -v`. This
does not touch the previous project data.

## Build and run the desktop app

Install the system libraries required by Tauri for your OS, then from this
directory:

```sh
cargo install tauri-cli --version "^2" --locked
cargo tauri dev --manifest-path client/src-tauri/Cargo.toml
```

The client defaults to `127.0.0.1:3000` for this computer. From another
computer, enter this host's LAN IP and port, for example
`192.168.1.149:3000`. Desktop installers can be produced with:

```sh
cargo tauri build --manifest-path client/src-tauri/Cargo.toml
```

## Build all supported platforms in Docker

From the workspace root, run:

```sh
./build-all.sh
```

Docker downloads the build toolchains and SDKs on the first run. The script
builds the Linux x64 and ARM64 server binaries, a Windows x64 server executable,
a Linux `.deb`, a Windows x64 NSIS installer, Android debug APKs for the
supported ABIs, and a multi-architecture Docker image archive. Artifacts are
copied into `dist/`. macOS is intentionally excluded.

The Windows installer is cross-compiled with NSIS; Windows MSI installers are
not produced. Android APKs are debug-signed for testing/sideloading, not
Play-Store release. Publishing Android builds requires your own signing
keystore. The generated Android client allows cleartext HTTP to connect to a
LAN server; use only on a trusted network.

The initial Docker build is large and may take several minutes. It requires
Docker with Buildx and internet access to download Rust, Android, and Windows
build dependencies.

## Try the forum

Click the terminal area, then type commands; the input is shown inline without
a visible textbox:

```text
/register neo followthewhiterabbit
/login neo followthewhiterabbit
/new the matrix
/threads
/join 1
wake up
```

Open a second browser window, make another account, and join the same thread to
test live chat.

## User commands

- `/register username password`
- `/login username password`
- `/logout`
- `/threads`
- `/new title`
- `/join id`, `/leave`, `/disconnect`, `/clear`, `/help`

Passwords are hashed with Argon2; sessions expire after seven days. Usernames
are 3–20 ASCII letters, digits, or underscores. Threads are limited to 80
characters; posts to 500 characters, with a half-second per-connection rate
limit.

Before exposing this service publicly, put it behind HTTPS, enable a `Secure`
session cookie, add login/registration rate limits and moderation, and arrange
database backups.

