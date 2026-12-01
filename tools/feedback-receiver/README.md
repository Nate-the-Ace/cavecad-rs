# Feedback receiver

Google Apps Script that receives Help > Send Feedback reports. Owned by
**cavecad.app@gmail.com**. Logic is in `Logic.gs` (tested:
`node --test 'tools/feedback-receiver/test/**/*.test.js'`); `Code.gs` wires it to Drive,
Sheets and Mail.

## One-time setup (signed in as cavecad.app@gmail.com)

1. Drive: create a folder `CaveCAD Feedback`. Copy its ID from the URL.
2. Sheets: create `CaveCAD Feedback triage`. Copy its ID from the URL.
3. script.google.com > New project `CaveCAD Feedback`. Add files `Logic.gs`
   and `Code.gs` with this folder's contents.
4. Project Settings > Script properties: `KEY` (a long random string, e.g.
   `python3 -c "import secrets;print(secrets.token_urlsafe(32))"`),
   `FOLDER_ID`, `SHEET_ID`.
5. Triggers: select `installTriggers` in the editor's function menu and
   press Run (approve the permissions it asks for). It creates the
   `onStatusEdit` on-edit trigger and the daily `purgeOld` trigger.
6. Deploy > New deployment > Web app. Execute as: Me. Who has access:
   Anyone. Copy the `/exec` URL. Authorise Drive, Sheets, Mail when asked.
7. On the CaveCAD server set the environment variables `FEEDBACK_ENDPOINT` = the
   `/exec` URL and `FEEDBACK_KEY` = the KEY (see `apps/server/.env.example`). The apps
   send reports to the server's `POST /api/feedback`, which forwards them here; the
   key is never in a web or desktop build and is not a GitHub secret.
8. Share the folder and the Sheet with your personal account and anyone
   you trust with cave locations. Anyone with access sees every report.
9. For tests, make a second deployment (Deploy > New deployment) and a
   second folder/Sheet pair; point a local build at it by editing
   `FeedbackConfig.js` locally (never commit it).

Redeploying after a code change: Deploy > Manage deployments > edit >
Version: New. The `/exec` URL stays the same.

## Rotating the KEY

**The old KEY was public in earlier web and desktop bundles. After deploying the server
proxy, rotate it:** change the `KEY` script property in the Apps Script project to a new
random string, set that value only as `FEEDBACK_KEY` in the server environment, and
restart the server. Until then anyone who read an old bundle can post reports directly.

## Reading a report

`drawing.dxf`'s image entities reference scans by their path relative to the
cave folder (e.g. `scans/p1.png`), so on its own the drawing shows no
imagery. To see it, copy `drawing.dxf` into the report's own `cave/` folder
before opening it there — QCAD/CaveCAD then resolves each relative path
against the drawing's folder and finds the scans alongside it.
