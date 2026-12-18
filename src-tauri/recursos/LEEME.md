# Certificados de la jerarquía nacional

Certificados **públicos** (sin claves privadas) de la jerarquía de Firma Digital de Costa Rica. Se incluyen en el programa con `include_str!` y se usan para armar la cadena de confianza y la validación a largo plazo (`firma.rs`, `ltv.rs`).

## Origen

Los emite el MICITT (DCFD) y el Banco Central (CA SINPE). El repositorio oficial es `http://www.firmadigital.go.cr/repositorio/` (alterno: `http://www.micit.go.cr/firmadigital/repositorio/`). Las URL exactas salen de la extensión «CA Issuers» de cada certificado, salvo la raíz, que se autofirma y no la trae.

Página oficial del BCCR con los enlaces de descarga y las huellas (SHA-1) para verificar: [Certificados de la autoridad certificadora (CA)](https://www.bccr.fi.cr/cr/es/firma-digital/informacion-general/certificados-de-la-autoridad-certificadora-ca.html). También: [certificados y listas de revocación](https://www.bccr.fi.cr/firma-digital/información-general/certificados-y-listas-de-revocación).

## Verificación (2026-12-18)

- **Cadena:** `openssl verify` valida las firmas de los cuatro certificados hasta la raíz (la CA SINPE pasa por la política de persona física). Todos están vigentes y son CA (`CA:TRUE`).
- **Raíz y política de persona física:** idénticas, byte a byte en su huella SHA-256, a las que sirve `http://www.firmadigital.go.cr/repositorio/`, y coinciden con la huella SHA-1 y el serial de la página del BCCR.
- **Política de sellado de tiempo:** **no es** la que publican hoy el repositorio y la página (serial `…04`, emitida en 2015, vence 2031). Es una reemisión posterior (serial `…05`, emitida en febrero de 2026, vence 2038), firmada por la misma raíz. Es auténtica por la cadena, pero falta confirmar con el BCCR que es la vigente para los sellos de tiempo.
- **CA SINPE persona física:** no está en la página ni en el repositorio con ese nombre. Solo se verificó la cadena hasta la raíz.

Estos archivos llegaron con la versión inicial del proyecto, adaptada de [KuantaSign](https://github.com/michaelilama/kuantasign); no se registró desde dónde se descargó cada uno.

| Archivo | Certificado | Vence | Huella SHA-256 |
|---------|-------------|-------|----------------|
| `raiz-nacional-v2.pem` | CA RAIZ NACIONAL - COSTA RICA v2 | 2039-02-24 | `FD:9E:A7:30:94:8E:C2:58:75:FD:3C:4A:77:88:15:F5:7F:22:61:F7:39:BE:89:8D:D7:20:FA:2E:07:EF:7C:42` |
| `politica-persona-fisica-v2.pem` | CA POLITICA PERSONA FISICA - COSTA RICA v2 | 2031-02-25 | `32:C2:8E:68:4A:28:3D:F1:5D:A7:61:B8:B8:E7:9A:9E:D7:2D:81:DD:B5:57:82:4A:82:3A:3F:06:9A:7E:77:DD` |
| `politica-sellado-tiempo-v2.pem` | CA POLITICA SELLADO DE TIEMPO - COSTA RICA v2 | 2038-02-08 | `49:3D:7D:6F:ED:3D:25:46:18:38:BB:10:2C:DD:A2:6C:52:E8:FE:D6:A6:E2:18:B3:67:E8:A0:88:77:7D:B1:BD` |
| `sinpe-persona-fisica-v2-2031.pem` | CA SINPE - PERSONA FISICA v2 | 2031-01-28 | `3A:D3:C0:4F:06:E0:CC:C3:ED:8F:1C:BA:77:7F:1E:D9:85:B0:9A:DF:FC:E9:CF:C1:8B:18:CA:1F:95:1D:F9:ED` |

## Verificar o actualizar

```bash
openssl x509 -in archivo.pem -noout -subject -dates -fingerprint -sha256
```

Antes de 2031 hay que reemplazar los certificados que vencen y publicar una versión nueva. Al renovar la CA SINPE, el nombre del archivo lleva el año de vencimiento, así que conviene renombrarlo y actualizar las referencias en `firma.rs` y `ltv.rs`.
