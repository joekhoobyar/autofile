# Background Jobs

Autofile uses Valkey-backed background jobs for document processing work.

## Valkey

The API connects to Valkey through `REDIS_URL`. The Docker Compose stack provides a Valkey service automatically.

## Job Queues

The API starts in-process workers for fast, medium, and slow jobs. These queues let Autofile process document-related work without blocking normal API requests.

## Processing Work

Background jobs handle work such as preview generation, text extraction, OCR, thumbnails, and document page processing.

## Virus Scan Job

When an upload requests virus scanning, the API stores the file and enqueues a virus scan job instead of the normal post-upload processing jobs. The worker marks the file `scanning`, streams the stored object to the configured `clamd` endpoint, and records the verdict:

- `clean` enqueues the normal page-processing and thumbnail jobs for the file.
- `infected` blocks the file without enqueueing further processing.
- Scan failures mark the file `scan_error` under the fail-closed policy (or `not_required` under the fail-open policy, which then enqueues normal processing).

If post-upload enqueueing fails after a clean scan, the file is reset to `scan_error` so the next retry can recover instead of leaving it stuck.  ClamAV signature databases are large and take time to initialize, so avoid sending scan jobs to ClamAV before it is ready.

## Operations

Each API pod normally uses four Valkey connections: one for enqueueing jobs and one for each of the three queue workers. If a worker exits unexpectedly, the API logs `Queue worker exited` with the queue, worker name, and result, then starts a replacement after five seconds using a fresh connection. This lets a worker recover even when the previous connection remains open but stops responding. This is separate from retries of individual jobs.

If processing stalls, capture the API logs and check the queue before restarting. API readiness checks PostgreSQL only. Run these read-only commands against the same Valkey database as the API, substituting `medium` or `slow` as needed:

```text
LLEN autofile-fast:active
ZRANGE autofile-fast:workers 0 -1 WITHSCORES
```

Compare samples a minute apart. A growing backlog with no advancing worker heartbeat scores suggests workers have stopped or lost connectivity. If scores advance, check for long-running jobs and downstream failures.

Also check:

- Valkey connectivity.
- S3 bucket access.
