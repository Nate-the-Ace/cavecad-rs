# Signing and notarizing the Mac app

`desktop.yml` signs the Mac app with a **Developer ID Application** certificate and has Apple notarize it, so it opens
without a warning. The update key (`TAURI_SIGNING_PRIVATE_KEY`) is separate and unchanged.

## GitHub secrets

| Secret | What it is |
|---|---|
| `APPLE_CERTIFICATE` | The certificate with its private key (`.p12`), as base64 |
| `APPLE_CERTIFICATE_PASSWORD` | The password typed when exporting the `.p12` |
| `APPLE_API_KEY_P8` | The App Store Connect API key file (`AuthKey_….p8`) |
| `APPLE_API_KEY_ID` | That key's Key ID |
| `APPLE_API_ISSUER` | The Issuer ID shown above the list of keys |

## Setting them up

1. Xcode > Settings > Accounts > the team > Manage Certificates > **+** > **Developer ID Application**.
2. App Store Connect > Users and Access > Integrations > App Store Connect API > Team Keys: make a key with the
   **Developer** role. The `.p8` can be downloaded only once; keep it somewhere safe.
3. Keychain Access > My Certificates > right-click the Developer ID certificate > Export, as `.p12` with a password.
4. Set the secrets. Commands without a file ask for the value:

       base64 -i DeveloperID.p12 | gh secret set APPLE_CERTIFICATE -R Nate-the-Ace/cavecad-rs
       gh secret set APPLE_CERTIFICATE_PASSWORD -R Nate-the-Ace/cavecad-rs
       gh secret set APPLE_API_KEY_P8 -R Nate-the-Ace/cavecad-rs < AuthKey_XXXXXXXXXX.p8
       gh secret set APPLE_API_KEY_ID -R Nate-the-Ace/cavecad-rs
       gh secret set APPLE_API_ISSUER -R Nate-the-Ace/cavecad-rs

5. Delete the exported `.p12`.

Try it on the test channel first: `gh workflow run desktop.yml --ref <branch> -f channel=dev`.

## When it breaks

- **A secret is not set**: the Mac build stops before building and names it.
- **Certificate does not match provided identity**: the `.p12` is another kind, such as Apple Development.
- **Apple refuses the app**: the build log has Apple's reasons. A missing entitlement does not show here; it shows as a
  feature that fails in the signed app only, and belongs in `apps/desktop/src-tauri/Entitlements.plist`.
