# Autofile

[![GitHub Release](https://img.shields.io/github/v/release/joekhoobyar/autofile)](https://github.com/joekhoobyar/autofile/releases/latest) [![GitHub Actions Workflow Status](https://img.shields.io/github/actions/workflow/status/joekhoobyar/autofile/ci.yml)](https://github.com/joekhoobyar/autofile/actions) [![Documentation Status](https://img.shields.io/github/deployments/joekhoobyar/autofile/github-pages?label=docs)](https://autofile.dev) [![Artifact Hub](https://img.shields.io/endpoint?url=https://artifacthub.io/badge/repository/autofile)](https://artifacthub.io/packages/search?repo=autofile)

Autofile is an open-source self-hosted document management application that turns your documents into indexed and searchable archives. It has a blazing fast backend written in Rust, stores document files in S3-compatible object storage, and keeps structured metadata and search indexes in PostgreSQL.

For installation guides, concepts, configuration, and API reference, see the full documentation at [autofile.dev](https://autofile.dev/).

![document grid basic](docs/assets/document-grid-basic.png)

The project is built as two containers:

- `autofile-api`: Rust/Axum API, background workers, PostgreSQL migrations, S3 file storage, and document processing tools.
- `autofile-ui`: React/Vite frontend served by nginx.

## ✨ Features

- Upload and manage documents and document files.
- Organize documents with cabinets and tags.
- Define document types and metadata types.
- Build document indexes and index templates.
- Run classifier blocks for document classification workflows.
- Store files in S3-compatible storage such as RustFS.
- Process document previews, text, OCR, and thumbnails through background jobs.
- Manage users with JWT/cookie-based authentication.

## 🧰 Tech Stack

- API: Rust, Axum, Tokio, Diesel, Diesel Async, Apalis
- UI: React, TypeScript, Vite, PrimeReact, TanStack Query
- Data: PostgreSQL, Redis, S3-compatible object storage
- Local services: Docker Compose, RustFS
- Images: Docker Buildx/Bake, multi-platform `linux/amd64` and `linux/arm64`

## 🚀 Installation

Autofile supports two installation methods:

- Helm for Kubernetes deployments.
- Docker Compose for local development and evaluation.

Install the published Helm chart from GHCR:

```bash
helm upgrade --install autofile oci://ghcr.io/joekhoobyar/charts/autofile
```

Run locally with Docker Compose from the repository root:

```bash
docker compose up
```

For complete installation instructions, see [Installation](https://autofile.dev/getting-started/installation/).

## 🐳 Docker Compose Quick Start

This starts:

- PostgreSQL on the internal Compose network
- Redis on the internal Compose network
- RustFS at `http://localhost:9000`
- RustFS console at `http://localhost:9001`
- ClamAV (`clamav:3310` on the internal Compose network) for virus-scanning tests
- API at `http://localhost:8000`
- UI at `http://localhost:5173`

ClamAV may take several minutes to download and load signatures on first startup. Virus scanning stays off until an administrator enables it in application settings.

RustFS uses the default local credentials from `docker-compose.yml`:

```text
username: autofile-dev-access
password: autofile-dev-secret
```

The `rustfs-init` service creates the local bucket `autofile-documents` automatically.

## 👤 Default Admin User

On a fresh installation, Autofile creates a default admin user when no non-system users exist:

```text
username: admin
email: admin@example.com
password: admin123!
```

Open the UI at `http://localhost:5173` and sign in with the default credentials.

The default admin must change this password before using other authenticated features.

## ⚙️ Configuration

The API is configured with environment variables.

| Variable | Required | Default | Description |
| --- | --- | --- | --- |
| `APP_MODE` | No | unset | Application mode. Compose sets `development`. |
| `BIND_ADDR` | No | `0.0.0.0:8000` | API bind address. |
| `DATABASE_URL` | Yes | none | PostgreSQL connection string. |
| `REDIS_URL` | No | `redis://127.0.0.1:6379/` | Redis connection string for background jobs. |
| `REDIS_RESPONSE_TIMEOUT_MS` | No | `2000` | Valkey command-response timeout in milliseconds for all background job queues. Must be a positive integer. Requires an API restart. |
| `AWS_ENDPOINT_URL_S3` | No | AWS default | S3 endpoint override. Required for RustFS. |
| `AWS_ACCESS_KEY_ID` | Yes for RustFS/local | none | S3 access key. |
| `AWS_SECRET_ACCESS_KEY` | Yes for RustFS/local | none | S3 secret key. |
| `AWS_REGION` | Usually | AWS SDK default | S3 region. |
| `S3_BUCKET` | Yes | none | Bucket for document files. |
| `JWT_SECRET` | Yes | none | Secret used to sign JWTs. Use a strong value in production. |
| `ALLOWED_ORIGINS` | No | `http://localhost:5173` | Comma-separated CORS origins. |
| `MAX_UPLOAD_SIZE_MB` | No | `100` | Maximum size in megabytes for a single uploaded file. Applies to both document and document-file uploads. Requires a restart. Invalid values prevent startup. |
| `MALWARE_SCANNER_PROVIDER` | No | `disabled` | Malware scanner provider: `clamav`, `external` (external `clamd` endpoint), or `disabled`. Invalid values prevent startup. |
| `CLAMAV_HOST` | No | `clamav` | Hostname of the ClamAV `clamd` endpoint. Used when the provider is `clamav` or `external`. |
| `CLAMAV_PORT` | No | `3310` | Port of the ClamAV `clamd` endpoint. Invalid values prevent startup. |
| `CLAMAV_CONNECT_TIMEOUT_SECONDS` | No | `5` | Timeout in seconds for connecting to `clamd`. Invalid values prevent startup. |
| `CLAMAV_SCAN_TIMEOUT_SECONDS` | No | `120` | Timeout in seconds for a single scan. Invalid values prevent startup. |
| `MALWARE_SCANNER_FAILURE_POLICY` | No | `closed` | Scanner failure policy: `closed` marks failed scans as `scan_error` and blocks file use, `open` marks them `not_required` so processing continues. |
| `RUST_LOG` | No | Rust tracing default | Logging filter, for example `info`. |

Virus scanning also requires enabling it in application settings (`virus_scanning_enabled`); scanner environment variables alone do not scan uploads. See [Configuration](https://autofile.dev/admin/configuration/).

## 🛠️ Development

### API

Here is a sample set of environment variables:

```shell
# Autofile
export DATABASE_URL='postgres://autofile:@localhost:5432/autofile'
export JWT_SECRET='asuperduperupersecret'
export APP_MODE='development'
export RUST_LOG=info

# RustFS / Minio Configuration
export AWS_ENDPOINT_URL_S3='http://localhost:9000'
export S3_BUCKET='autofile-documents'
export AWS_ACCESS_KEY_ID='admin'
export AWS_SECRET_ACCESS_KEY='admin'
export AWS_REGION='us-east-1'
```

From `api/`:

```bash
cargo run
```

The API expects PostgreSQL, Redis, S3 credentials, `S3_BUCKET`, and `JWT_SECRET` to be available in the environment. For most development, running the full Compose stack is simpler.

Run API tests:

```bash
cd api
cargo test --locked --all-targets
```

### UI

UI development requires Node.js 24. The repository's `.nvmrc` selects that version, and npm rejects other major versions.

From `ui/`:

```bash
npm install
VITE_API_HOST=http://localhost:8000 npm run dev
```

Test the UI:

```bash
cd ui
npm test
```

Build the UI:

```bash
cd ui
npm run build
```

Lint the UI:

```bash
cd ui
npm run lint
```

## 📦 Container Images

The project uses Docker Buildx Bake through `docker-bake.hcl`.

The API image is built on two reusable base images:

- `autofile-api-rust-base`: Rust toolchain, native build dependencies, and `cargo-chef`.
- `autofile-api-runtime-base`: runtime document-processing dependencies such as LibreOffice, Pandoc, Poppler, Tesseract, WeasyPrint, TeX, and `tini`.

Build and push both API base images:

```bash
make image TARGET=base
```

Build and push just one base image:

```bash
make image TARGET=autofile-api-rust-base
make image TARGET=autofile-api-runtime-base
```

Builds are single-platform. By default, Bake uses `ARCH=amd64`, which maps to `linux/amd64`; CI also builds with `ARCH=arm64` on a native ARM64 runner.

Build and push the default ad-hoc image set:

```bash
make image
```

The Makefile tags ad-hoc images with the short Git SHA and architecture suffix, for example `<git-sha>-amd64`. If the working tree is dirty, it appends `-dirty` before the architecture suffix.

Build a release image set manually:

```bash
RELEASE_TAG=v0.2.0 make image TARGET=release
```

The release group publishes architecture-specific tags for each image:

- `latest-amd64` or `latest-arm64`
- the release tag plus architecture suffix, for example `v0.2.0-amd64`
- the Git SHA plus architecture suffix

By default, the bake file publishes images to GHCR under `ghcr.io/joekhoobyar`. Override the repo variables if you want to publish to another registry.

Final API builds use `BASE_TAG=latest` by default for both API base images, resolved as architecture-specific base tags such as `latest-amd64` or `latest-arm64`.

## 🏷️ Releases

GitHub Actions builds and pushes images from `.github/workflows/release.yml`.

The workflow builds `amd64` and `arm64` images on native GitHub-hosted runners, then publishes multi-architecture manifest tags in a final job.

Release builds run when a Git tag matching `v*` is pushed:

```bash
git tag v0.2.0
git push origin v0.2.0
```

Tag-triggered release builds push:

- `ghcr.io/joekhoobyar/autofile-api:latest`
- `ghcr.io/joekhoobyar/autofile-api:<tag>`
- `ghcr.io/joekhoobyar/autofile-api:<git-sha>`
- `ghcr.io/joekhoobyar/autofile-ui:latest`
- `ghcr.io/joekhoobyar/autofile-ui:<tag>`
- `ghcr.io/joekhoobyar/autofile-ui:<git-sha>`

Manual workflow dispatch can build ad-hoc app images, both API base images, or either API base image individually. Ad-hoc app builds push architecture-specific Git SHA tags and a final multi-architecture Git SHA manifest tag.

## 📄 License

Autofile is licensed under the GNU Affero General Public License v3.0 only. See [LICENSE](LICENSE).
