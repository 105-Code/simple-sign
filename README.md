# SimpleSign

Free, open-source desktop app for signing PDF documents with the **Costa Rican digital signature** (Firma Digital, BCCR / GAUDI). Open a PDF, draw where the signature goes, enter your card PIN, and get a signed PDF. No jargon, no accounts, no cloud.

> 🇨🇷 **En español:** programa de escritorio para firmar PDFs con la firma digital de Costa Rica. Se abre el documento, se marca dónde va la firma, se escribe el PIN y listo. La interfaz está en español.

![Main window](docs/screenshots/visor.png)

## Why

Lawyers and other professionals in Costa Rica must sign PDFs with their national smart card. The existing tools are heavy or confusing for non-technical people. SimpleSign is a minimal, Acrobat-Reader-style viewer built for exactly one task, with a step-by-step guide and plain-language error messages.

## Features

- **Official format:** PAdES-LTV, as required by Costa Rica's *Política de Formatos Oficiales* (La Gaceta 95, 2013). Each signature includes a trusted timestamp from the national TSA (SINPE) and embedded revocation data (OCSP/CRL), so it can still be validated years later.
- **Visible stamp** with the signer's name and date, placed wherever you draw it. The box keeps the stamp's proportions so it is never distorted.
- **Optional logo, phone number and website** in the stamp, with a live preview in Settings.
- **Private by design:** the private key never leaves the smart card and is never written to disk. The PIN, certificates and document contents are never logged. No telemetry.
- **Friendly errors:** wrong PIN, missing card, no internet and similar problems are explained in plain Spanish, with a collapsible technical detail for support.
- **Small installer**, minimal dependencies, GPL licensed.

## How it works

1. **Open** a PDF. It is rendered with [`pdfjs-dist`](https://github.com/mozilla/pdf.js).
2. **Drag** a box on the page where the signature should go.
3. **Press "Firmar"** and enter the card PIN.
4. The Rust backend then:
   1. Appends a signature field and the stamp's appearance to the PDF as an incremental update.
   2. Hashes the document (SHA-256) and has the **card sign it through PKCS#11** (RSA PKCS#1 v1.5), building a CAdES detached signature.
   3. Requests a **timestamp** from the SINPE TSA and embeds it in the signature.
   4. Appends a **DSS dictionary** (certificate chains plus OCSP/CRL responses) for long-term validation. If this step fails, the document is **not** signed, as the official policy requires.
5. The result is saved next to the original as `<name> (firmado).pdf`. The original is never modified.

Signing logic lives in Rust (`src-tauri/src/`), never in the frontend:

| File | Role |
|------|------|
| `firma.rs` | Visible stamp, PKCS#11 session, CMS/CAdES signature, timestamp |
| `ltv.rs` | Long-term validation data (DSS with OCSP/CRL) |
| `config.rs` | `config.json` read/write and validation |
| `lib.rs` | Tauri commands exposed to the UI |
| `src/App.tsx` | The whole UI (viewer, PIN dialog, Settings) |

## Requirements

- Windows (the released installer). The code is cross-platform, but macOS builds are not currently part of the release pipeline.
- A Costa Rican **Firma Digital smart card** and a card reader.
- The official **PKCS#11 middleware** installed (IDEMIA / Athena). SimpleSign looks for it in the usual places:
  - Windows: `C:\Windows\System32\idoPKCS.dll`, `C:\Program Files\Smart Card Middleware\bin\idoPKCS.dll`, `asepkcs.dll`
  - macOS: `/Library/SCMiddleware/libidop11.dylib`, `/Library/Application Support/Athena/libASEP11.dylib`
- Internet access when signing (timestamp and revocation checks).

## Settings

Open **Ajustes** in the app. Values are validated and applied immediately, with no restart. They are stored in `config.json` in the app's configuration folder, which is created automatically with working defaults.

| Setting | Default | Notes |
|---------|---------|-------|
| Timestamp server | SINPE TSA (`http://tsa.sinpe.fi.cr/tsaHttp/`) | Must belong to the national hierarchy to comply with the policy |
| Card driver | empty (auto-detect) | Path to the PKCS#11 library |
| Logo | none | PNG only, max 200 KB and 400×400 px |
| Phone / Website | empty | Shown on an extra line of the stamp |

![Settings](docs/screenshots/ajustes.png)

## Development

Requires [Rust](https://rustup.rs), Node.js 22 and [pnpm](https://pnpm.io).

```bash
pnpm install
pnpm tauri dev      # run in development, no install needed
pnpm tauri build    # build the installer for your OS

cargo check  --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml
cargo fmt    --manifest-path src-tauri/Cargo.toml
```

**Releases:** pushing a tag `vX.Y.Z` builds the Windows installer in GitHub Actions and publishes it. The tag must match the version in `package.json`, `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`, or the workflow fails.

## Status

The signing engine compiles and its logic follows the official policy, but **it has not yet been tested end to end with a real smart card**. Treat early releases as beta and verify signed documents in a validator before relying on them. Reports are very welcome.

## Privacy

- The private key stays on the card.
- Nothing about your PIN, certificates or documents is stored or logged.
- The only network requests go to the national timestamp server and to certificate revocation services, which are required for a valid long-term signature.

## Credits and license

GPL-3.0-or-later (see [LICENSE](LICENSE)). The signing engine is adapted from [KuantaSign](https://github.com/michaelilama/kuantasign), itself derived from [Firmador](https://codeberg.org/firmador/firmador), and keeps their attribution and license notices.
