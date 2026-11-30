# Public ChatGPT native observation

This separate Windows probe observes `https://chatgpt.com/` in a real WRY child
WebView2 under a native parent window. It shares the production native security
helper, navigation policy and vendored WRY fixes from source
`52785ca2a1c5412f2a5b9466a19275c5f39b2542`. It is not the complete DNMINH app and it
does not replace its fixture tests or manual acceptance checks.

## Run and evidence

On Windows with WebView2 installed:

```powershell
cargo build --locked --manifest-path tests/ai-browser-native/Cargo.toml --bin public_probe
node scripts/probe-chatgpt-native.cjs
```

The separate `chatgpt-live-native.yml` workflow runs only for pushes to
`test/chatgpt-live-native`, with a ten-minute job limit. It does not trigger or
modify the installer workflow. The artifact contains only:

- `report.json`: native load/error status, sanitized current HTTPS origin,
  security settings, engine version, source commit, timing and capture status.
- `chatgpt-native-public.png`: pixels captured using the native WebView2
  `CapturePreview` API, for visual review.

The observer waits up to 90 seconds for navigation, then allows 12 seconds after
the latest completion before capture. The launcher has a 150-second timeout.
Each run creates an empty temporary profile, and deletes it after the native
process exits. Profile contents and raw process logs are never uploaded.

## Interpretation

`probeCompleted: true` means the passive observation produced a native report and
valid PNG. It **does not mean ChatGPT is usable**. A challenge, login screen,
service error, failed network navigation or blank page is a possible real result.
Review the image together with the native navigation status. HTTP 200 and
`lastCompletedSuccess: true` only describe navigation; a challenge can have both.
`visualClassification` remains `pending_human_review` in the report, and every
authentication, login, session-persistence and performance acceptance field is
always false.

The probe never signs in, fills forms, sends chats, reads DOM/HTML/text, reads
cookies or tokens, inspects response bodies, or enables native web messaging for
a positive-control test. There is no custom UA, browser-security override or
challenge bypass. The anonymous webpage receives the normal browser's network
requests. Popups and downloads are additionally denied because this probe has no
interactive user. Native CapturePreview copies rendered pixels; it does not
extract page contents through JavaScript.

An anonymous public-page render cannot establish that OpenAI or an identity
provider permits an embedded authentication flow. Real login, authenticated
chat, account switching and long conversations still require explicit manual
acceptance on the release app.

Native API reference:
[Microsoft WebView2 CapturePreview](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2#capturepreview).
