# SimpleSign

Programa de escritorio (macOS y Windows) para firmar PDFs con la firma digital de Costa Rica. Se abre el PDF, se marca dónde va la firma y se genera el documento firmado en formato PAdES con validación a largo plazo.

Requiere la tarjeta de Firma Digital, el lector y el controlador oficial (IDEMIA o Athena) instalado.

## Desarrollo

```bash
pnpm install
pnpm tauri dev
```

## Licencia

GPL-3.0-or-later. El motor de firma está adaptado de [KuantaSign](https://github.com/michaelilama/kuantasign), derivado de [Firmador](https://codeberg.org/firmador/firmador).
