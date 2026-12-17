# simple-sign

App de escritorio (macOS + Windows) para firmar PDFs con la firma digital de Costa Rica (GAUDI / BCCR). Visor simple tipo Acrobat Reader: abrir PDF, elegir dónde va la firma, generar el PDF firmado. Público objetivo: abogados con poca experiencia informática → la UI debe ser mínima y sin jerga.

## Stack

- Tauri 2 (Rust en `src-tauri/`) + React + TypeScript + Vite en `src/`
- pnpm como gestor de paquetes
- `pdfjs-dist` para renderizar el PDF en el frontend
- La firma criptográfica vive en Rust, nunca en el frontend

## Comandos

```bash
. "$HOME/.cargo/env"        # si cargo no está en el PATH
pnpm install
pnpm tauri dev              # desarrollo
pnpm tauri build            # instalador del SO actual
cargo check --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml
cargo fmt --manifest-path src-tauri/Cargo.toml
```

## Estructura del motor de firma

`src-tauri/src/firma.rs` (sello visible de 3 líneas diseñado en Lienzo, sin logos; firma PAdES por PKCS#11 + sello de tiempo SINPE; API: `titular()`, `firmar_pdf(pdf, recuadro, pin)`) y `ltv.rs` (DSS con OCSP/CRL), adaptados de KuantaSign. Certificados de la jerarquía nacional en `src-tauri/recursos/`. Compilan pero **no se han probado con una tarjeta real**; el único test (`ltv_sobre_pdf`) está `#[ignore]`. Comandos Tauri en `lib.rs`: `leer_pdf`, `titular`, `firmar`, `leer_config`, `guardar_config`, `config_por_defecto`. Si falla la validación a largo plazo (LTV) no se firma. Ícono de la app y sello diseñados en el proyecto «SimpleSign – sello visible y logos» de Lienzo.

## Configuración

`src-tauri/src/config.rs`: `config.json` en la carpeta de configuración de la app (la crea sola con valores por defecto). Campos: `servidor_sellado_tiempo` (por defecto la TSA del SINPE; debe ser de la jerarquía nacional) y `controlador_tarjeta` (ruta PKCS#11; vacío = autodetectar). Se edita desde la pantalla «Ajustes» de la app (validada, se aplica sin reiniciar).

## Reglas

- Multiplataforma desde el inicio: nada que solo funcione en macOS. Rutas con `std::path`/APIs de Tauri, no strings.
- La clave privada nunca sale del token/tarjeta ni se guarda en disco. No registrar PIN, certificados ni contenido de PDFs en logs.
- Configuración simple: un solo archivo editable por el usuario; valores por defecto que funcionen sin tocar nada.
- Textos de UI en español de Costa Rica, frases cortas, sin tecnicismos.
- Mantener dependencias al mínimo; el instalador debe ser pequeño.
- Permisos de Tauri (`capabilities/`) lo más restrictivos posible.
- Versión: al cambiarla (o antes de crear un tag `vX.Y.Z`), actualizar las tres a la vez: `package.json`, `src-tauri/tauri.conf.json` y `src-tauri/Cargo.toml` (luego `cargo check` para refrescar `Cargo.lock`). El workflow de release falla si el tag no coincide con `tauri.conf.json`.

## Pendiente de investigar (no asumir)

- Cómo se accede a la tarjeta/token de firma digital en macOS y Windows (PKCS#11 vs. APIs nativas: CryptoTokenKit/Keychain en macOS, CNG/CAPI en Windows) y qué driver/middleware requiere cada SO.
- Requisitos exactos de la política de firma de Costa Rica (formato PAdES, perfil, algoritmos, sello de tiempo/TSA, cadena de certificados y validación).
- Qué ofrece GAUDI/BCCR como API o servicio frente a firmar localmente.
- Crate de Rust para escribir la firma PAdES en el PDF (o implementarla).

## Hallazgos (investigación 2026-12-16, fuentes secundarias; verificar contra las oficiales)

- Formato oficial para PDF: **PAdES-LTV** (PAdES Long Term), según la Política de Formatos Oficiales (La Gaceta 95, 20/05/2013, v1.0; puede haber versión más nueva). Fuentes: [Archivo Nacional](https://www.archivonacional.go.cr/index.php?option=com_content&view=article&id=142), [Política v1.0](https://www.setena.go.cr/Downloads/documentos/Firma%20Digital/3-Politica%20de%20Formato%20Oficial%20Firma%20Digital%20v1.0.pdf).
- Acceso a la tarjeta: middleware PKCS#11 de IDEMIA/Idopte (descarga en soportefirmadigital.com). Windows: almacén de certificados del sistema (CNG) o `idoPKCS.dll`; macOS: ruta explícita a la librería PKCS#11 (Tokend ya está obsoleto).
- El "Agente GAUDI" es la app oficial del BCCR; las APIs REST de firma/validación del BCCR son para entidades, no públicas.
- Referencia abierta existente: [carlos-jenkins/firmador](https://github.com/carlos-jenkins/firmador) (firmador.libre.cr, Java, Linux/macOS/Windows). Revisar su código antes de implementar.
- Política oficial (leída completa): el formato debe incluir hash firmado, certificado del firmante, **sello de tiempo de una TSA del Sistema Nacional**, cadenas de certificación e **información de revocación** (OCSP/CRL). Perfil sugerido: PAdES Baseline (ETSI TS 103 172).
- Referencia clave: [michaelilama/kuantasign](https://github.com/michaelilama/kuantasign) (Tauri 2 + Rust, GPLv3, derivado de [firmador/firmador](https://codeberg.org/firmador/firmador), creado oct-2026, sin verificar que funcione). Receta que usa y que sirve de guía:
  - Crates: `cryptoki`, `cms`, `x509-cert`, `der`, `lopdf`, `sha2`, `ureq`.
  - Firma: `SubFilter /ETSI.CAdES.detached`, RSA PKCS#1 v1.5 + SHA-256 (la tarjeta hace el hash con `Sha256RsaPkcs`), atributo `signing-certificate-v2`.
  - TSA: `http://tsa.sinpe.fi.cr/tsaHttp/` (token en atributo no firmado `id-aa-timeStampToken`).
  - LTV: tras firmar, actualización incremental con diccionario DSS (certs + OCSP del SINPE para el firmante, CRL para las CA; CRL máx. 300 KB).
  - Drivers PKCS#11: macOS `/Library/SCMiddleware/libidop11.dylib` o `/Library/Application Support/Athena/libASEP11.dylib`; Windows `C:\Windows\System32\idoPKCS.dll`, `C:\Program Files\Smart Card Middleware\bin\idoPKCS.dll` o `asepkcs.dll`.
  - Certificados de la jerarquía nacional (raíz, política, CA SINPE) embebidos como PEM.
- **Licencia (decidido 2026-12-16): GPL-3.0-or-later.** Se puede adaptar código de KuantaSign/Firmador conservando sus avisos de autoría/licencia; toda dependencia nueva debe ser compatible con GPLv3. `LICENSE` está en la raíz.
- Firma digital móvil: no compatible con el Firmador del BCCR (fuente: BDO, sin verificar).

Documentar aquí cada hallazgo confirmado, con la fuente.
