# Política de privacidad de SimpleSign

Última actualización: 18 de diciembre de 2026

SimpleSign es un programa de escritorio para firmar PDFs con la firma digital de Costa Rica. Esta política explica qué información usa el programa y qué no.

## Qué no hacemos

- No recopilamos datos personales ni usamos telemetría, estadísticas de uso ni analítica.
- No tenemos servidores propios ni cuentas de usuario.
- No enviamos tus documentos, tu PIN ni tus certificados a ningún servidor nuestro ni de terceros distintos de los indicados abajo.
- No guardamos el PIN, los certificados ni el contenido de los documentos en archivos ni en registros (logs).
- La clave privada nunca sale de tu tarjeta de firma digital.

## Qué se queda en tu computadora

- Los documentos que abres y los documentos firmados se leen y se guardan solo en tu equipo. El original nunca se modifica.
- Los ajustes del programa (servidor de sello de tiempo, controlador de la tarjeta, logo, teléfono y sitio web del sello) se guardan en un archivo `config.json` en la carpeta de configuración de la aplicación. Puedes borrarlo en cualquier momento.

## Conexiones de red

Para que la firma siga siendo válida a largo plazo, como exige la política oficial de Costa Rica, el programa se conecta a:

- **El servidor de sello de tiempo del SINPE** (por defecto `tsa.sinpe.fi.cr`), al que envía una huella (hash) de la firma, no el documento.
- **Los servicios de revocación de certificados** (OCSP y CRL) de la jerarquía nacional, a los que consulta el estado de los certificados.

Estos servicios son operados por terceros y se rigen por sus propias políticas. SimpleSign no envía nada más.

## Menores de edad

SimpleSign no está dirigido a menores de edad y no recopila información de nadie.

## Cambios

Si esta política cambia, se publicará aquí con una nueva fecha de actualización.

## Contacto

Dudas o reportes: https://github.com/105-Code/simple-sign/issues
