# Ashok Babu Bavireddy: portfolio

My portfolio site and its API, written in Rust.

Live site: https://notashock.github.io/portfolio/

## How it fits together

| Folder | What it is |
| --- | --- |
| `crates/web` | The site. [Leptos](https://leptos.dev) compiled to WebAssembly, served by GitHub Pages. |
| `crates/api` | The API. [Axum](https://github.com/tokio-rs/axum) and MongoDB, plus the Gemini-backed assistant. |
| `crates/shared` | The data types both sides use, so the JSON can't drift apart. |
| `backend` | The previous Node API. It stays until the Rust API is live, see below. |

The API host sleeps when idle. The site shows the last copy it saved in the browser while it fetches a new one, and retries for about a minute while the server wakes.

## Run it

You need [Rust](https://rustup.rs) and [Trunk](https://trunkrs.dev).

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --locked

trunk serve                  # the site, at http://localhost:8080/portfolio/
cargo run -p portfolio-api   # the API, reads .env
cargo test --workspace
```

The site talks to the deployed API. To use a local one, set `PORTFOLIO_API_URL=http://localhost:8000` for `trunk serve`. The API listens on port 8000 unless `PORT` says otherwise.

## API settings

| Variable | Needed | Meaning |
| --- | --- | --- |
| `MONGO_URI` | yes | MongoDB connection string |
| `PORT` | no | Defaults to 8000. Render sets it. |
| `ADMIN_TOKEN` | for writes | A long random string. Without it, every write is refused. |
| `GEMINI_API_KEY` | for the chat | Google AI Studio key |
| `GEMINI_MODEL` | no | Defaults to `gemini-3.6-flash` |
| `ALLOWED_ORIGINS` | no | Comma-separated sites that may call the API. Defaults to the live site and `http://localhost:8080`. |

## API routes

`{kind}` is `projects`, `skills`, `experience` or `certificates`.

| Route | Who |
| --- | --- |
| `GET /{kind}`, `GET /{kind}/{id}` | anyone |
| `POST /{kind}`, `PUT /{kind}/{id}`, `DELETE /{kind}/{id}` | `Authorization: Bearer <ADMIN_TOKEN>` |
| `POST /mcp` | anyone, 20 questions a minute in total |
| `GET /health` | anyone |

## Deploy

**Site:** a push to `master` runs the checks and publishes to GitHub Pages.

**API on Render:** the dashboard can't switch a Node service to Rust, so create a new web service from this repository with the Rust language, leave the root directory empty, and use

- build command: `cargo build --release --locked -p portfolio-api`
- start command: `./target/release/portfolio-api`
- health check path: `/health`

Then point the site at it: in the GitHub repository's settings, add an Actions variable `PORTFOLIO_API_URL` with the new address, and run the deploy again.

The Rust API answers the same read and chat routes as the Node one and reads the same collections, so the site works with either. Once it is live, delete `backend/`.

## Licences

The code is under the MIT License. The Anek fonts are under the [SIL Open Font License](crates/web/static/fonts/OFL.txt).
