# Local scans for free/local caves, and the feedback proxy — plan

Follow-up to `2026-11-29-free-mode.md` (spec: `docs/superpowers/specs/2026-11-29-free-tier-and-oplog-design.md`).
Two independent workstreams; they touch different files and run in parallel.

**User decisions (2026-11-29):**
- "for free and local caves, the scans folder needs to be supported locally."
- Scan pages for a local cave live in a **per-cave browser store (IndexedDB), travel in the `.cavecad` file, and a cave
  with a project folder also reads and writes its `scans/` folder.** (Chosen over real-folder-only and browser-only.)
- "we also need to address the feedback key issue": the feedback relay key is baked into the public web bundle
  (`VITE_FEEDBACK_KEY`); it must not be.

## A. Feedback proxy (server holds the key)

- New public route `POST /api/feedback` in `apps/server`. Body: the report zip bytes (`application/zip` or
  `application/octet-stream`), `?name=` for the file name. Anyone may send (free users too).
- The server forwards to the Apps Script relay (`FEEDBACK_ENDPOINT` + `FEEDBACK_KEY`, server environment only) in the
  relay's existing format (`POST ${endpoint}?k=${key}`, `text/plain`, base64 body) and answers `{ok}` or
  `{ok:false, error}` with the relay's error codes (`key`, `too-big`, `busy`, `bad-zip`, `no-report`).
- Limits: body cap 10 MB; per-IP 10 per hour (reuse the `ipKey` helper in `requests.ts`); global 200 per hour.
  Same CSRF guard as the rest of the API (cross-site refused; desktop origin allowed without a bearer for this one path).
- Web: `lib/feedback.ts` posts to the server route; `VITE_FEEDBACK_ENDPOINT`/`VITE_FEEDBACK_KEY` and the two
  GitHub secrets lines in `.github/workflows/web.yml` go away; the key never appears in a build.
- Docs: `deploy/README.md` and `tools/feedback-receiver/README.md` say the endpoint and key are server environment
  variables now, and that the old key (public in earlier bundles) must be rotated after this deploys.
- Tests: server tests for the route (forward, error mapping, size cap, per-IP and global limits, cross-site refusal, key
  never in a response); `tests/` check that no source file or built bundle references `VITE_FEEDBACK_KEY`.

## B. Local scans

- A per-cave local page store (IndexedDB), keyed by the cave's shelf record id; pages are blobs by path with size,
  type and added-at; a pure module (`lib/local-pages.ts`) holds key building, quota/limit decisions and merging so it
  is testable in node.
- `cannotAdd()` no longer blocks free users or local caves: only "open a cave first" and "samples can't keep scans".
  A cave that is on the server (member, has a room) still uploads as today.
- Adding to a local cave: pages (PDFs split to JPEG pages as now) are shown at once and stored locally; storage is
  persistent when the browser grants it (`navigator.storage.persist()`); quota errors are reported in the panel.
- Opening a cave restores its pages; closing or switching clears the in-memory pages; removing a page deletes it
  from the local store.
- `.cavecad` save includes the cave's local pages (existing "Scans in file" toggle); opening a `.cavecad` puts its
  pages into the local store.
- A cave with a project folder (browser folder handle, or the desktop app's real path) reads its `scans/` folder as it
  does today and also writes added pages there when the primitives exist (handle `createWritable`, or an existing
  desktop write command). If a new Tauri command would be needed, stop and report instead of building it.
- Free users see no mention of the server or members in the Scans panel or Handbook (`:::member` blocks stay).
- Tests: node tests for `lib/local-pages.ts`; browser walk-through by the controller.

## Acceptance (both)

`cd apps/server && node --test`, `cd apps/web && npm test && npx svelte-check` all green; code index current; no
unrelated files committed (stage by path only).
