# simple-sign

App de escritorio (se publica para Windows) para firmar PDFs con la firma digital de Costa Rica. Visor simple: abrir PDF, elegir dónde va la firma, generar el PDF firmado. Público: abogados con poca experiencia informática, así que la UI es mínima y sin jerga.

## Stack

Tauri 2 (Rust en `src-tauri/`) + React + TypeScript + Vite en `src/`, pnpm, `pdfjs-dist` para renderizar. Licencia GPL-3.0-or-later: toda dependencia nueva debe ser compatible.

## Comandos

```bash
. "$HOME/.cargo/env"   # si cargo no está en el PATH
pnpm tauri dev
cargo check --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml
cargo fmt --manifest-path src-tauri/Cargo.toml
```

## Estructura

- `src-tauri/src/firma.rs`: sello visible, firma PAdES por PKCS#11, sello de tiempo SINPE. `ltv.rs`: DSS con OCSP/CRL; si falla, no se firma. Adaptados de KuantaSign.
- `src-tauri/src/config.rs`: `config.json` editable desde «Ajustes», con valores por defecto.
- `src-tauri/src/lib.rs`: comandos de Tauri. `src/App.tsx`: visor y firma; `src/componentes/`: Ajustes, avisos; `src/errores.ts`: mensajes de error en lenguaje sencillo.
- `src-tauri/recursos/`: certificados de la jerarquía nacional.
- `src-tauri/msix/`: manifiesto y script del paquete para la Microsoft Store.
- Ícono y sello: proyecto «SimpleSign – sello visible y logos» de Lienzo.

## Reglas

- La firma se hace en Rust, no en el frontend. La clave privada no sale de la tarjeta ni se guarda en disco; PIN, certificados y contenido de PDFs no van a los logs.
- Nada que solo funcione en un SO: rutas con `std::path` o APIs de Tauri.
- Textos de UI en español de Costa Rica, frases cortas, sin tecnicismos.
- Pocas dependencias; permisos de Tauri (`capabilities/`) lo más restrictivos posible.
- Versión en tres archivos: `package.json`, `tauri.conf.json` y `Cargo.toml` (luego `cargo check` para `Cargo.lock`). El workflow valida el tag contra `tauri.conf.json`; el MSIX agrega el `.0` solo.
