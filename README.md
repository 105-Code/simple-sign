# SimpleSign

Programa de escritorio gratuito y de código abierto para firmar PDFs con la **firma digital de Costa Rica** (Firma Digital, BCCR / GAUDI). Se abre el PDF, se dibuja dónde va la firma, se escribe el PIN de la tarjeta y se obtiene el PDF firmado. Sin jerga, sin cuentas, sin nube.

![Ventana principal](docs/screenshots/visor.png)

## Por qué

Abogados y otros profesionales en Costa Rica deben firmar PDFs con su tarjeta nacional. Las herramientas existentes son pesadas o confusas para quien no es técnico. SimpleSign es un visor mínimo, al estilo Acrobat Reader, hecho para una sola tarea, con una guía paso a paso y mensajes de error en lenguaje sencillo.

## Características

- **Formato oficial:** PAdES-LTV, como exige la *Política de Formatos Oficiales* de Costa Rica (La Gaceta 95, 2013). Cada firma incluye un sello de tiempo de la TSA nacional (SINPE) y datos de revocación (OCSP/CRL) incrustados, así que se puede validar incluso años después.
- **Sello visible** con el nombre del firmante y la fecha, en el lugar que se dibuje. El recuadro conserva las proporciones del sello, así que nunca se deforma.
- **Logo, teléfono y sitio web opcionales** en el sello, con vista previa en Ajustes.
- **Privado por diseño:** la clave privada nunca sale de la tarjeta ni se guarda en disco. El PIN, los certificados y el contenido de los documentos nunca se registran. Sin telemetría.
- **Errores claros:** PIN incorrecto, tarjeta ausente, falta de internet y problemas similares se explican en español sencillo, con un detalle técnico plegable para soporte.
- **Se conservan las firmas anteriores** del documento al firmar de nuevo.
- **Instalador pequeño**, pocas dependencias, licencia GPL.

## Cómo funciona

1. **Abrir** un PDF. Se muestra con [`pdfjs-dist`](https://github.com/mozilla/pdf.js).
2. **Arrastrar** un recuadro en la página donde irá la firma.
3. **Presionar «Firmar»** y escribir el PIN de la tarjeta.
4. El motor en Rust entonces:
   1. Agrega al PDF, como actualización incremental, un campo de firma y la apariencia del sello.
   2. Calcula el hash del documento (SHA-256) y hace que la **tarjeta lo firme por PKCS#11** (RSA PKCS#1 v1.5), construyendo una firma CAdES separada.
   3. Pide un **sello de tiempo** a la TSA del SINPE y lo incrusta en la firma.
   4. Agrega un **diccionario DSS** (cadenas de certificados y respuestas OCSP/CRL) para la validación a largo plazo. Si este paso falla, el documento **no** se firma, como exige la política oficial.
5. El resultado se guarda junto al original como `<nombre> (firmado).pdf`. El original nunca se modifica.

La lógica de firma vive en Rust (`src-tauri/src/`), nunca en el frontend:

| Archivo | Función |
|---------|---------|
| `firma.rs` | Sello visible, sesión PKCS#11, firma CMS/CAdES, sello de tiempo |
| `ltv.rs` | Datos de validación a largo plazo (DSS con OCSP/CRL) |
| `config.rs` | Lectura, escritura y validación de `config.json` |
| `lib.rs` | Comandos de Tauri que usa la interfaz |
| `src/App.tsx` | Visor y diálogo del PIN |
| `src/componentes/` | Ajustes y avisos de error |
| `src/errores.ts` | Traducción de errores técnicos a mensajes sencillos |

## Requisitos

- Windows (el instalador publicado). El código es multiplataforma, pero las compilaciones para macOS no forman parte del proceso de publicación.
- Una **tarjeta de Firma Digital** de Costa Rica y un lector de tarjetas.
- El **middleware PKCS#11** oficial instalado (IDEMIA / Athena). SimpleSign lo busca en los lugares habituales:
  - Windows: `C:\Windows\System32\idoPKCS.dll`, `C:\Program Files\Smart Card Middleware\bin\idoPKCS.dll`, `asepkcs.dll`
  - macOS: `/Library/SCMiddleware/libidop11.dylib`, `/Library/Application Support/Athena/libASEP11.dylib`
- Acceso a internet al firmar (sello de tiempo y revisión de revocación).

## Ajustes

Se abren con **Ajustes** en la app. Los valores se validan y se aplican de inmediato, sin reiniciar. Se guardan en `config.json` en la carpeta de configuración de la app, que se crea sola con valores que funcionan.

| Ajuste | Por defecto | Notas |
|--------|-------------|-------|
| Servidor de sello de tiempo | TSA del SINPE (`http://tsa.sinpe.fi.cr/tsaHttp/`) | Debe ser de la jerarquía nacional para cumplir la política |
| Controlador de la tarjeta | vacío (autodetectar) | Ruta de la biblioteca PKCS#11 |
| Logo | ninguno | Solo PNG, máx. 200 KB y 400×400 px |
| Teléfono / Sitio web | vacío | Se muestran en una línea extra del sello |

![Ajustes](docs/screenshots/ajustes.png)

## Desarrollo

Requiere [Rust](https://rustup.rs), Node.js 22 y [pnpm](https://pnpm.io).

```bash
pnpm install
pnpm tauri dev      # ejecutar en desarrollo, sin instalar
pnpm tauri build    # generar el instalador del sistema actual

cargo check  --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml
cargo fmt    --manifest-path src-tauri/Cargo.toml
```

**Publicación:** al subir un tag `vX.Y.Z`, GitHub Actions compila el instalador de Windows y lo publica. El tag debe coincidir con la versión de `package.json`, `src-tauri/tauri.conf.json` y `src-tauri/Cargo.toml`, o el workflow falla.

**Microsoft Store:** el mismo workflow genera además un paquete `.msix` (manifiesto en `src-tauri/msix/`), disponible como artefacto de la ejecución para subirlo a Partner Center. La Store lo firma, así que no se incluye en la release de GitHub.

## Privacidad

Política completa: [PRIVACIDAD.md](PRIVACIDAD.md).

- La clave privada se queda en la tarjeta.
- Nada del PIN, los certificados ni los documentos se guarda ni se registra.
- Las únicas conexiones de red van al servidor nacional de sello de tiempo y a los servicios de revocación de certificados, necesarios para una firma válida a largo plazo.

## Créditos y licencia

GPL-3.0-or-later (ver [LICENSE](LICENSE)). El motor de firma está adaptado de [KuantaSign](https://github.com/michaelilama/kuantasign), derivado a su vez de [Firmador](https://codeberg.org/firmador/firmador), y conserva sus avisos de autoría y licencia.
