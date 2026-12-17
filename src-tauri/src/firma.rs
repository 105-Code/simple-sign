// Adaptado de KuantaSign (https://github.com/michaelilama/kuantasign), GPL-3.0-or-later,
// a su vez derivado de Firmador (https://codeberg.org/firmador/firmador).
//! Motor de firma de SimpleSign: PAdES (Firma Digital CR) con la tarjeta por PKCS#11.
//! Mismo formato que el Firmador (FirmadorPAdES.java). Ver la prueba en ../prueba-firma.
#![allow(dead_code)]
use anyhow::{anyhow, bail, Context, Result};
use cms::cert::{CertificateChoices, IssuerAndSerialNumber};
use cms::content_info::ContentInfo;
use cms::signed_data::{
    CertificateSet, EncapsulatedContentInfo, SignedData, SignerIdentifier, SignerInfo, SignerInfos,
};
use const_oid::db::rfc5911::{ID_DATA, ID_SIGNED_DATA};
use const_oid::ObjectIdentifier;
use der::asn1::{Any, OctetString, SetOfVec};
use der::{Decode, DecodePem, Encode, Sequence};
use sha2::{Digest, Sha256};
use spki::AlgorithmIdentifierOwned;

use x509_cert::attr::Attribute;
use x509_cert::ext::pkix::name::GeneralName;
use x509_cert::serial_number::SerialNumber;
use x509_cert::Certificate;

const HUECO: usize = 16384; // bytes reservados para el CMS (se escriben en hexadecimal: el doble)

const OID_SHA256: ObjectIdentifier = ObjectIdentifier::new_unwrap("2.16.840.1.101.3.4.2.1");
const OID_RSA: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.1.1");
const OID_CONTENT_TYPE: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.9.3");
const OID_MESSAGE_DIGEST: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.9.4");
const OID_SIGNING_CERT_V2: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.9.16.2.47");
const OID_TIMESTAMP_TOKEN: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.9.16.2.14");

// ───────────────────────────── quién firma ─────────────────────────────

trait Firmante {
    /// Certificado de firma y su cadena (sin la raíz si no hace falta).
    fn certificado(&self) -> &Certificate;
    fn cadena(&self) -> &[Certificate];
    /// Firma RSA PKCS#1 v1.5 con SHA-256 sobre `datos` (la tarjeta calcula el hash).
    fn firmar(&mut self, datos: &[u8]) -> Result<Vec<u8>>;
}

/// Tarjeta de Firma Digital por PKCS#11 (controlador oficial: IDEMIA o Athena).
struct Tarjeta {
    sesion: cryptoki::session::Session,
    llave: cryptoki::object::ObjectHandle,
    cert: Certificate,
    cadena: Vec<Certificate>,
}

fn controlador_por_defecto() -> Vec<String> {
    let propio = crate::config::actual().controlador_tarjeta;
    if !propio.trim().is_empty() { return vec![propio]; }
    let rutas: Vec<&str> = if cfg!(target_os = "macos") {
        vec!["/Library/SCMiddleware/libidop11.dylib", "/Library/Application Support/Athena/libASEP11.dylib"]
    } else if cfg!(target_os = "windows") {
        vec!["C:\\Windows\\System32\\idoPKCS.dll", "C:\\Program Files\\Smart Card Middleware\\bin\\idoPKCS.dll", "C:\\Windows\\System32\\asepkcs.dll"]
    } else {
        vec!["/usr/lib/SCMiddleware/libidop11.so", "/usr/lib/x64-athena/libASEP11.so"]
    };
    rutas.into_iter().map(String::from).collect()
}

impl Tarjeta {
    pub fn abrir(ruta: Option<&str>, cadena: Vec<Certificate>, pin: &str) -> Result<Self> {
        use cryptoki::context::{CInitializeArgs, Pkcs11};
        use cryptoki::object::{Attribute as A, AttributeType, ObjectClass};
        use cryptoki::session::UserType;
        use cryptoki::types::AuthPin;

        let candidatos: Vec<String> = match ruta { Some(r) => vec![r.to_string()], None => controlador_por_defecto() };
        let lib = candidatos.iter().find(|p| std::path::Path::new(p).exists())
            .ok_or_else(|| anyhow!("No se encontró el controlador de la tarjeta (probé: {})", candidatos.join(", ")))?;
        let pkcs11 = Pkcs11::new(lib)?;
        pkcs11.initialize(CInitializeArgs::OsThreads)?;
        let slot = *pkcs11.get_slots_with_token()?.first().ok_or_else(|| anyhow!("No hay tarjeta en el lector"))?;
        let sesion = pkcs11.open_ro_session(slot)?;

        // El certificado de FIRMA (la tarjeta también trae el de autenticación).
        let mut elegido: Option<(Certificate, Vec<u8>)> = None;
        for obj in sesion.find_objects(&[A::Class(ObjectClass::CERTIFICATE)])? {
            let attrs = sesion.get_attributes(obj, &[AttributeType::Value, AttributeType::Id])?;
            let (mut valor, mut id) = (vec![], vec![]);
            for a in attrs { match a { A::Value(v) => valor = v, A::Id(i) => id = i, _ => {} } }
            let Ok(cert) = Certificate::from_der(&valor) else { continue };
            let cn = cert.tbs_certificate.subject.to_string();
            if cn.contains("(FIRMA)") || elegido.is_none() { elegido = Some((cert, id)); }
        }
        let (cert, id) = elegido.ok_or_else(|| anyhow!("La tarjeta no tiene certificado de firma"))?;

        sesion.login(UserType::User, Some(&AuthPin::new(pin.to_string()))).map_err(|e| if format!("{e:?}").contains("PinIncorrect") { anyhow!("PIN incorrecto") } else if format!("{e:?}").contains("PinLocked") { anyhow!("La tarjeta está bloqueada por intentos fallidos de PIN") } else { anyhow!("No se pudo entrar a la tarjeta: {e}") })?;
        let llave = *sesion.find_objects(&[A::Class(ObjectClass::PRIVATE_KEY), A::Id(id)])?.first()
            .ok_or_else(|| anyhow!("No se encontró la llave privada del certificado de firma"))?;
        Ok(Tarjeta { sesion, llave, cert, cadena })
    }
}

impl Firmante for Tarjeta {
    fn certificado(&self) -> &Certificate { &self.cert }
    fn cadena(&self) -> &[Certificate] { &self.cadena }
    fn firmar(&mut self, datos: &[u8]) -> Result<Vec<u8>> {
        Ok(self.sesion.sign(&cryptoki::mechanism::Mechanism::Sha256RsaPkcs, self.llave, datos)?)
    }
}

// ───────────────────────────── PDF ─────────────────────────────

/// Escribe un objeto de lopdf como texto PDF (solo lo que aparece en catálogo y páginas).
pub(crate) fn objeto_a_texto(o: &lopdf::Object) -> String {
    use lopdf::Object::*;
    match o {
        Null => "null".into(),
        Boolean(b) => if *b { "true".into() } else { "false".into() },
        Integer(i) => i.to_string(),
        Real(r) => format!("{r}"),
        Name(n) => format!("/{}", std::string::String::from_utf8_lossy(n)),
        String(s, _) => format!("<{}>", hex::encode(s)),
        Array(a) => format!("[{}]", a.iter().map(objeto_a_texto).collect::<Vec<_>>().join(" ")),
        Dictionary(d) => dict_a_texto(d),
        Reference((n, g)) => format!("{n} {g} R"),
        Stream(_) => "null".into(),
    }
}
pub(crate) fn dict_a_texto(d: &lopdf::Dictionary) -> String {
    let mut s = String::from("<<");
    for (k, v) in d.iter() { s.push_str(&format!(" /{} {}", String::from_utf8_lossy(k), objeto_a_texto(v))); }
    s.push_str(" >>");
    s
}

struct Preparado { bytes: Vec<u8>, inicio_contents: usize, fin_contents: usize }

/// Dónde se dibuja la firma: página (1 = primera) y recuadro en puntos PDF (origen abajo-izquierda).
#[derive(Clone, Copy)]
pub struct Recuadro { pub pagina: u32, pub x1: f64, pub y1: f64, pub x2: f64, pub y2: f64 }

/// Texto PDF en WinAnsi (para tildes y eñes con Helvetica).
fn texto_pdf(t: &str) -> String {
    let mut s = String::from("(");
    for c in t.chars() {
        let b: u32 = c as u32;
        match c {
            '(' | ')' | '\\' => { s.push('\\'); s.push(c); }
            _ if b < 128 => s.push(c),
            _ if b < 256 => s.push_str(&format!("\\{:03o}", b)),
            _ => s.push('?'),
        }
    }
    s.push(')');
    s
}

/// Ancho aproximado de un texto en Helvetica (en unidades de 1 pt de tamaño).
fn ancho_texto(t: &str, negrita: bool) -> f64 {
    t.chars().map(|c| match c {
        'i' | 'l' | 'j' | '.' | ',' | ':' | '\'' | ' ' | '|' => 0.28,
        'I' | 'f' | 't' | 'r' | '-' | '(' | ')' => 0.36,
        'M' | 'W' | 'm' | 'w' => 0.85,
        'A'..='Z' => if negrita { 0.72 } else { 0.68 },
        '0'..='9' => 0.56,
        _ => if negrita { 0.58 } else { 0.54 },
    }).sum()
}

/// Círculo con curvas de Bézier (centro, radio).
fn circulo(cx: f64, cy: f64, r: f64) -> String {
    let k = 0.5523 * r;
    format!("{:.2} {:.2} m {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c ",
        cx + r, cy,
        cx + r, cy + k, cx + k, cy + r, cx, cy + r,
        cx - k, cy + r, cx - r, cy + k, cx - r, cy,
        cx - r, cy - k, cx - k, cy - r, cx, cy - r,
        cx + k, cy - r, cx + r, cy - k, cx + r, cy)
}

/// Rectángulo con esquinas redondeadas (radios: abajo-izq, abajo-der, arriba-der, arriba-izq).
fn rect_redondo(x: f64, y: f64, w: f64, h: f64, r: [f64; 4]) -> String {
    let k = 0.5523;
    let [bi, bd, ad, ai] = r;
    format!(
        "{:.2} {:.2} m {:.2} {:.2} l {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c {:.2} {:.2} l {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c {:.2} {:.2} l {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c {:.2} {:.2} l {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c h ",
        x + bi, y,
        x + w - bd, y, x + w - bd + bd * k, y, x + w, y + bd - bd * k, x + w, y + bd,
        x + w, y + h - ad, x + w, y + h - ad + ad * k, x + w - ad + ad * k, y + h, x + w - ad, y + h,
        x + ai, y + h, x + ai - ai * k, y + h, x, y + h - ai + ai * k, x, y + h - ai,
        x, y + bi, x, y + bi - bi * k, x + bi - bi * k, y, x + bi, y,
    )
}

/// "MICHAEL ADRIAN ILAMA ARAYA" → "Michael Adrian Ilama Araya".
fn nombre_propio(n: &str) -> String {
    n.split_whitespace().map(|p| {
        let mut cs = p.chars();
        match cs.next() { Some(f) => f.to_uppercase().collect::<String>() + &cs.as_str().to_lowercase(), None => String::new() }
    }).collect::<Vec<_>>().join(" ")
}

/// Logo opcional del sello (PNG), ya convertido a RGB (+ transparencia) para incrustarlo en el PDF.
pub struct Logo { ancho: u32, alto: u32, rgb: Vec<u8>, alfa: Option<Vec<u8>> }

const LOGO_MAX_BYTES: u64 = 200 * 1024;
const LOGO_MAX_LADO: u32 = 400;

pub fn cargar_logo(ruta: &str) -> Result<Logo> {
    let peso = std::fs::metadata(ruta).context("No se pudo abrir el logo")?.len();
    if peso > LOGO_MAX_BYTES {
        return Err(anyhow!("El logo pesa demasiado ({} KB). Use una imagen de máximo {} KB.", peso / 1024, LOGO_MAX_BYTES / 1024));
    }
    let archivo = std::fs::File::open(ruta).context("No se pudo abrir el logo")?;
    let mut dec = png::Decoder::new(std::io::BufReader::new(archivo));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut lector = dec.read_info().context("El logo no es una imagen PNG válida")?;
    let (w, h) = (lector.info().width, lector.info().height);
    if w > LOGO_MAX_LADO || h > LOGO_MAX_LADO {
        return Err(anyhow!("El logo es muy grande ({w}×{h}). Use una imagen de máximo {LOGO_MAX_LADO}×{LOGO_MAX_LADO} píxeles."));
    }
    let mut buf = vec![0; lector.output_buffer_size().ok_or_else(|| anyhow!("Logo demasiado grande"))?];
    let info = lector.next_frame(&mut buf).context("El logo no es una imagen PNG válida")?;
    let datos = &buf[..info.buffer_size()];
    let (mut rgb, mut alfa) = (Vec::new(), Vec::new());
    match info.color_type {
        png::ColorType::Rgb => rgb.extend_from_slice(datos),
        png::ColorType::Rgba => for p in datos.chunks_exact(4) { rgb.extend_from_slice(&p[..3]); alfa.push(p[3]); },
        png::ColorType::Grayscale => for &g in datos { rgb.extend_from_slice(&[g, g, g]); },
        png::ColorType::GrayscaleAlpha => for p in datos.chunks_exact(2) { rgb.extend_from_slice(&[p[0]; 3]); alfa.push(p[1]); },
        _ => return Err(anyhow!("Formato de logo no compatible")),
    }
    Ok(Logo { ancho: info.width, alto: info.height, rgb, alfa: if alfa.is_empty() { None } else { Some(alfa) } })
}

fn contacto_de(cfg: &crate::config::Config) -> String {
    [
        (!cfg.telefono.is_empty()).then(|| format!("Tel. {}", cfg.telefono)),
        (!cfg.sitio_web.is_empty()).then(|| cfg.sitio_web.clone()),
    ].into_iter().flatten().collect::<Vec<_>>().join(" \u{B7} ")
}

/// PDF de una sola página con el sello tal como quedaría (con datos de ejemplo), para la vista previa.
pub fn previsualizar(cfg: &crate::config::Config) -> Result<Vec<u8>> {
    use lopdf::{dictionary, Document, Object, Stream};
    let (ancho, alto) = (211.0, 59.0);
    let logo = if cfg.logo.trim().is_empty() { None } else { cargar_logo(cfg.logo.trim()).ok() };
    let flujo = apariencia(ancho, alto, "Nombre Apellido Apellido", &chrono::Local::now().format("%d/%m/%Y %H:%M").to_string(), logo.as_ref(), &contacto_de(cfg));
    let mut doc = Document::with_version("1.5");
    let fuente = |n: &str| dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => n, "Encoding" => "WinAnsiEncoding" };
    let mut recursos = dictionary! { "Font" => dictionary! { "Helv" => fuente("Helvetica"), "HelvB" => fuente("Helvetica-Bold") } };
    if let Some(l) = &logo {
        let imagen = |ancho: u32, alto: u32, espacio: &str, datos: &[u8]| -> Result<Stream> {
            Ok(Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => ancho as i64, "Height" => alto as i64,
                "ColorSpace" => espacio, "BitsPerComponent" => 8, "Filter" => "FlateDecode" }, zlib(datos)?))
        };
        let mut img = imagen(l.ancho, l.alto, "DeviceRGB", &l.rgb)?;
        if let Some(a) = &l.alfa {
            let id = doc.add_object(imagen(l.ancho, l.alto, "DeviceGray", a)?);
            img.dict.set("SMask", Object::Reference(id));
        }
        let id = doc.add_object(img);
        recursos.set("XObject", dictionary! { "Logo" => id });
    }
    let contenido = doc.add_object(Stream::new(dictionary! {}, flujo.into_bytes()));
    let paginas = doc.new_object_id();
    let pagina = doc.add_object(dictionary! { "Type" => "Page", "Parent" => paginas, "MediaBox" => vec![0.into(), 0.into(), ancho.into(), alto.into()],
        "Resources" => recursos, "Contents" => contenido });
    doc.objects.insert(paginas, dictionary! { "Type" => "Pages", "Kids" => vec![pagina.into()], "Count" => 1 }.into());
    let raiz = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => paginas });
    doc.trailer.set("Root", raiz);
    let mut salida = Vec::new();
    doc.save_to(&mut salida)?;
    Ok(salida)
}

fn zlib(d: &[u8]) -> Result<Vec<u8>> {
    use std::io::Write;
    let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    e.write_all(d)?;
    Ok(e.finish()?)
}

/// Sello visible: recuadro blanco de bordes redondeados con tres líneas (quién firmó, nombre y
/// fecha). Diseño de referencia 211×59 (hecho en Lienzo); todo escala con el tamaño del recuadro.
fn apariencia(ancho: f64, alto: f64, nombre: &str, fecha: &str, logo: Option<&Logo>, contacto: &str) -> String {
    let e = (ancho / 211.0).min(alto / 59.0);
    let radio = 6.0 * e;
    let pad = 11.0 * e;
    let tinta = "0.078 0.125 0.102";
    let gris = "0.357 0.400 0.380";
    let borde = "0.851 0.886 0.871";
    let dato = format!("Fecha {fecha}");
    let marco = rect_redondo(0.5, 0.5, ancho - 1.0, alto - 1.0, [radio; 4]);
    let mut c = format!("q 1 1 1 rg {marco}f Q\nq {borde} RG {:.2} w {marco}S Q\n", 0.8 * e);

    // Con logo: cuadro a la izquierda y el texto se corre a la derecha.
    let mut x_texto = pad;
    if let Some(l) = logo {
        let caja_alto = alto - 16.0 * e;
        let caja_ancho = 44.0 * e;
        let esc = (caja_ancho / l.ancho as f64).min(caja_alto / l.alto as f64);
        let (w, h) = (l.ancho as f64 * esc, l.alto as f64 * esc);
        c.push_str(&format!("q {w:.2} 0 0 {h:.2} {:.2} {:.2} cm /Logo Do Q\n", pad, (alto - h) / 2.0));
        x_texto = pad + caja_ancho + 8.0 * e;
    }
    let disponible = ancho - x_texto - pad;
    let t_et = 8.0 * e;
    let t_nombre = (13.5 * e).min(disponible / ancho_texto(nombre, true));
    let t_dato = (8.8 * e).min(disponible / ancho_texto(&dato, false));
    // Distancias desde el borde superior (como en el diseño); la línea base queda ~0.8 del tamaño más abajo.
    let y_et = alto - 8.0 * e - 0.8 * t_et;
    let y_nombre = alto - 18.0 * e - 0.8 * t_nombre;
    let y_dato = alto - 34.5 * e - 0.8 * t_dato;
    let t_contacto = (8.0 * e).min(disponible / ancho_texto(contacto, false).max(1.0));
    let y_contacto = alto - 44.0 * e - 0.8 * t_contacto;
    c.push_str("BT\n");
    c.push_str(&format!("{gris} rg /Helv {t_et:.2} Tf 1 0 0 1 {x_texto:.2} {y_et:.2} Tm {} Tj\n", texto_pdf("Firmado digitalmente por")));
    c.push_str(&format!("{tinta} rg /HelvB {t_nombre:.2} Tf 1 0 0 1 {x_texto:.2} {y_nombre:.2} Tm {} Tj\n", texto_pdf(nombre)));
    c.push_str(&format!("{tinta} rg /Helv {t_dato:.2} Tf 1 0 0 1 {x_texto:.2} {y_dato:.2} Tm {} Tj\n", texto_pdf(&dato)));
    if !contacto.is_empty() {
        c.push_str(&format!("{gris} rg /Helv {t_contacto:.2} Tf 1 0 0 1 {x_texto:.2} {y_contacto:.2} Tm {} Tj\n", texto_pdf(contacto)));
    }
    c.push_str("ET\n");
    c
}

fn preparar_pdf(original: &[u8], nombre: &str, _cedula: &str, recuadro: Option<Recuadro>) -> Result<Preparado> {
    let doc = lopdf::Document::load_mem(original).context("No se pudo leer el PDF")?;
    let raiz_ref = doc.trailer.get(b"Root")?.as_reference()?;
    let mut catalogo = doc.get_object(raiz_ref)?.as_dict()?.clone();
    let paginas = doc.get_pages();
    let num = recuadro.map(|r| r.pagina).unwrap_or(1);
    let pagina_id = *paginas.get(&num).ok_or_else(|| anyhow!("El PDF no tiene la página {num}"))?;
    let mut pagina = doc.get_object(pagina_id)?.as_dict()?.clone();

    let base = doc.max_id + 1;
    let (id_firma, id_campo, id_form, id_ap, id_logo, id_alfa) = (base, base + 1, base + 2, base + 3, base + 4, base + 5);
    let cfg = crate::config::actual();
    // El logo es opcional: si no se puede leer, se firma sin él.
    let logo = if cfg.logo.is_empty() { None } else { cargar_logo(&cfg.logo).ok() };
    let contacto = contacto_de(&cfg);

    let mut annots = match pagina.get(b"Annots") {
        Ok(lopdf::Object::Array(a)) => a.clone(),
        Ok(lopdf::Object::Reference(r)) => doc.get_object(*r)?.as_array()?.clone(),
        _ => vec![],
    };
    annots.push(lopdf::Object::Reference((id_campo, 0)));
    pagina.set("Annots", lopdf::Object::Array(annots));
    // Se conserva el formulario que ya tenga el documento (con sus firmas anteriores) y solo se agrega el campo nuevo.
    let mut acro = match catalogo.get(b"AcroForm") {
        Ok(lopdf::Object::Dictionary(d)) => d.clone(),
        Ok(lopdf::Object::Reference(r)) => doc.get_object(*r)?.as_dict()?.clone(),
        _ => lopdf::Dictionary::new(),
    };
    let mut campos = match acro.get(b"Fields") {
        Ok(lopdf::Object::Array(a)) => a.clone(),
        Ok(lopdf::Object::Reference(r)) => doc.get_object(*r)?.as_array()?.clone(),
        _ => vec![],
    };
    campos.push(lopdf::Object::Reference((id_campo, 0)));
    acro.set("Fields", lopdf::Object::Array(campos));
    acro.set("SigFlags", lopdf::Object::Integer(3));
    catalogo.set("AcroForm", lopdf::Object::Reference((id_form, 0)));

    let ahora = chrono::Local::now();
    let fecha = format!("D:{}{}'{}'", ahora.format("%Y%m%d%H%M%S"), &ahora.format("%:z").to_string()[..3], &ahora.format("%:z").to_string()[4..]);
    let marcador_br = "/ByteRange [0 0000000000 0000000000 0000000000]";
    let contents = format!("/Contents <{}>", "0".repeat(HUECO * 2));

    let mut agregado: Vec<u8> = b"\n".to_vec();
    let mut offsets: Vec<(u32, usize)> = vec![];
    let escribir = |id: u32, cuerpo: String, agregado: &mut Vec<u8>, offsets: &mut Vec<(u32, usize)>| {
        offsets.push((id, original.len() + agregado.len()));
        agregado.extend_from_slice(format!("{id} 0 obj\n{cuerpo}\nendobj\n").as_bytes());
    };
    let escribir_bin = |id: u32, dic: String, datos: &[u8], agregado: &mut Vec<u8>, offsets: &mut Vec<(u32, usize)>| {
        offsets.push((id, original.len() + agregado.len()));
        agregado.extend_from_slice(format!("{id} 0 obj\n{dic}\nstream\n").as_bytes());
        agregado.extend_from_slice(datos);
        agregado.extend_from_slice(b"\nendstream\nendobj\n");
    };
    escribir(id_firma, format!("<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /ETSI.CAdES.detached {marcador_br} {contents} /M ({fecha}) /Name <{}> >>", hex::encode(nombre)), &mut agregado, &mut offsets);
    match recuadro {
        Some(r) => {
            let (ancho, alto) = ((r.x2 - r.x1).abs(), (r.y2 - r.y1).abs());
            let legible = nombre_propio(&nombre.split(',').find_map(|p| p.trim().strip_prefix("CN=")).unwrap_or(nombre).replace(" (FIRMA)", ""));
            let fecha_vista = ahora.format("%d/%m/%Y %H:%M").to_string();
            let flujo = apariencia(ancho, alto, &legible, &fecha_vista, logo.as_ref(), &contacto);
            let recursos_logo = if logo.is_some() { format!("/XObject << /Logo {id_logo} 0 R >> ") } else { String::new() };
            if let Some(l) = &logo {
                let alfa = match &l.alfa {
                    Some(a) => { let z = zlib(a)?; escribir_bin(id_alfa, format!("<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>", l.ancho, l.alto, z.len()), &z, &mut agregado, &mut offsets); true }
                    None => false,
                };
                let z = zlib(&l.rgb)?;
                let sm = if alfa { format!("/SMask {id_alfa} 0 R ") } else { String::new() };
                escribir_bin(id_logo, format!("<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 {sm}/Filter /FlateDecode /Length {} >>", l.ancho, l.alto, z.len()), &z, &mut agregado, &mut offsets);
            }
            escribir(id_ap, format!("<< /Type /XObject /Subtype /Form /BBox [0 0 {ancho:.2} {alto:.2}] /Resources << {recursos_logo}/Font << /Helv << /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >> /HelvB << /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >> >> >> /Length {} >>\nstream\n{flujo}endstream", flujo.len()), &mut agregado, &mut offsets);
            escribir(id_campo, format!("<< /Type /Annot /Subtype /Widget /FT /Sig /T (SimpleSign{id_firma}) /V {id_firma} 0 R /Rect [{:.2} {:.2} {:.2} {:.2}] /F 4 /AP << /N {id_ap} 0 R >> /P {} {} R >>", r.x1.min(r.x2), r.y1.min(r.y2), r.x1.max(r.x2), r.y1.max(r.y2), pagina_id.0, pagina_id.1), &mut agregado, &mut offsets);
        }
        None => escribir(id_campo, format!("<< /Type /Annot /Subtype /Widget /FT /Sig /T (SimpleSign{id_firma}) /V {id_firma} 0 R /Rect [0 0 0 0] /F 132 /P {} {} R >>", pagina_id.0, pagina_id.1), &mut agregado, &mut offsets),
    }
    escribir(id_form, dict_a_texto(&acro), &mut agregado, &mut offsets);
    escribir(pagina_id.0, dict_a_texto(&pagina), &mut agregado, &mut offsets);
    escribir(raiz_ref.0, dict_a_texto(&catalogo), &mut agregado, &mut offsets);

    // Referencias de esta actualización: del mismo tipo (tabla o flujo) que usa el documento, para no mezclarlos.
    let prev = encontrar_startxref(original)?;
    let mut extras = String::new();
    if let Ok(info) = doc.trailer.get(b"Info") { extras.push_str(&format!(" /Info {}", objeto_a_texto(info))); }
    if let Ok(idd) = doc.trailer.get(b"ID") { extras.push_str(&format!(" /ID {}", objeto_a_texto(idd))); }
    escribir_xref(&mut agregado, original.len(), &mut offsets, id_alfa + 1, raiz_ref, prev, &extras, usa_xref_flujo(original, prev));

    let mut bytes = original.to_vec();
    bytes.extend_from_slice(&agregado);

    // Dónde quedó el hueco: de '<' a '>' inclusive se excluye del hash.
    let pos_contents = buscar(&bytes, original.len(), b"/Contents <")? + "/Contents ".len();
    let inicio_contents = pos_contents;
    let fin_contents = pos_contents + HUECO * 2 + 2;
    let br = format!("/ByteRange [0 {:010} {:010} {:010}]", inicio_contents, fin_contents, bytes.len() - fin_contents);
    let pos_br = buscar(&bytes, original.len(), marcador_br.as_bytes())?;
    bytes[pos_br..pos_br + br.len()].copy_from_slice(br.as_bytes());
    Ok(Preparado { bytes, inicio_contents, fin_contents })
}

/// ¿La última tabla de referencias del documento es un flujo (`N 0 obj << /Type /XRef`) y no una tabla clásica?
pub(crate) fn usa_xref_flujo(pdf: &[u8], inicio: usize) -> bool {
    pdf.get(inicio..).map(|r| !r.trim_ascii_start().starts_with(b"xref")).unwrap_or(false)
}

/// Escribe la sección de referencias de una actualización incremental y su `startxref`.
/// `siguiente_id` es el primer número de objeto libre; si `flujo`, el propio flujo usa ese número.
pub(crate) fn escribir_xref(agregado: &mut Vec<u8>, base: usize, offsets: &mut Vec<(u32, usize)>, siguiente_id: u32, raiz: (u32, u16), prev: usize, extras: &str, flujo: bool) {
    let inicio_xref = base + agregado.len();
    let generacion = |id: u32| if id == raiz.0 { raiz.1 } else { 0 };
    if flujo {
        offsets.push((siguiente_id, inicio_xref));
        offsets.sort();
        let mut datos: Vec<u8> = vec![];
        let mut indice = String::new();
        for (id, off) in offsets.iter() {
            indice.push_str(&format!("{id} 1 "));
            datos.push(1);
            datos.extend_from_slice(&(*off as u32).to_be_bytes());
            datos.extend_from_slice(&generacion(*id).to_be_bytes());
        }
        agregado.extend_from_slice(format!("{siguiente_id} 0 obj\n<< /Type /XRef /Size {} /W [1 4 2] /Index [{}] /Root {} {} R /Prev {prev}{extras} /Length {} >>\nstream\n",
            siguiente_id + 1, indice.trim_end(), raiz.0, raiz.1, datos.len()).as_bytes());
        agregado.extend_from_slice(&datos);
        agregado.extend_from_slice(b"\nendstream\nendobj\n");
    } else {
        offsets.sort();
        agregado.extend_from_slice(b"xref\n");
        for (id, off) in offsets.iter() { agregado.extend_from_slice(format!("{id} 1\n{off:010} {:05} n \n", generacion(*id)).as_bytes()); }
        agregado.extend_from_slice(format!("trailer\n<< /Size {siguiente_id} /Root {} {} R /Prev {prev}{extras} >>\n", raiz.0, raiz.1).as_bytes());
    }
    agregado.extend_from_slice(format!("startxref\n{inicio_xref}\n%%EOF\n").as_bytes());
}

fn buscar(h: &[u8], desde: usize, aguja: &[u8]) -> Result<usize> {
    h[desde..].windows(aguja.len()).position(|w| w == aguja).map(|p| p + desde).ok_or_else(|| anyhow!("no se encontró {}", String::from_utf8_lossy(aguja)))
}
pub(crate) fn encontrar_startxref(pdf: &[u8]) -> Result<usize> {
    let pos = pdf.windows(9).rposition(|w| w == b"startxref").ok_or_else(|| anyhow!("PDF sin startxref"))?;
    let resto = String::from_utf8_lossy(&pdf[pos + 9..]);
    Ok(resto.split_whitespace().next().ok_or_else(|| anyhow!("startxref vacío"))?.parse()?)
}

// ───────────────────────────── CMS (PAdES) ─────────────────────────────

#[derive(Sequence)]
struct IssuerSerial { issuer: Vec<GeneralName>, serial: SerialNumber }
#[derive(Sequence)]
struct EssCertIdV2 { cert_hash: OctetString, issuer_serial: IssuerSerial }
#[derive(Sequence)]
struct SigningCertificateV2 { certs: Vec<EssCertIdV2> }

fn atributo(oid: ObjectIdentifier, valor: Any) -> Result<Attribute> {
    let mut values = SetOfVec::new();
    values.insert(valor)?;
    Ok(Attribute { oid, values })
}

fn sha256_alg() -> AlgorithmIdentifierOwned { AlgorithmIdentifierOwned { oid: OID_SHA256, parameters: None } }

fn armar_cms(f: &mut dyn Firmante, hash_doc: &[u8], con_sello: bool) -> Result<Vec<u8>> {
    let cert = f.certificado().clone();
    let tbs = &cert.tbs_certificate;

    let scv2 = SigningCertificateV2 { certs: vec![EssCertIdV2 {
        cert_hash: OctetString::new(Sha256::digest(cert.to_der()?).to_vec())?,
        issuer_serial: IssuerSerial { issuer: vec![GeneralName::DirectoryName(tbs.issuer.clone())], serial: tbs.serial_number.clone() },
    }]};

    let mut firmados = SetOfVec::new();
    firmados.insert(atributo(OID_CONTENT_TYPE, Any::encode_from(&ID_DATA)?)?)?;
    firmados.insert(atributo(OID_MESSAGE_DIGEST, Any::encode_from(&OctetString::new(hash_doc.to_vec())?)?)?)?;
    firmados.insert(atributo(OID_SIGNING_CERT_V2, Any::encode_from(&scv2)?)?)?;

    // Se firma el DER de los atributos como SET (tag 0x31), no como [0].
    let firma = f.firmar(&firmados.to_der()?)?;

    let mut no_firmados = None;
    if con_sello {
        let token = pedir_sello(&firma)?;
        let mut s = SetOfVec::new();
        s.insert(atributo(OID_TIMESTAMP_TOKEN, Any::from_der(&token)?)?)?;
        no_firmados = Some(s);
    }

    let signer = SignerInfo {
        version: cms::content_info::CmsVersion::V1,
        sid: SignerIdentifier::IssuerAndSerialNumber(IssuerAndSerialNumber { issuer: tbs.issuer.clone(), serial_number: tbs.serial_number.clone() }),
        digest_alg: sha256_alg(),
        signed_attrs: Some(firmados),
        signature_algorithm: AlgorithmIdentifierOwned { oid: OID_RSA, parameters: Some(Any::null()) },
        signature: OctetString::new(firma)?,
        unsigned_attrs: no_firmados,
    };

    let mut certs = CertificateSet(SetOfVec::new());
    certs.0.insert(CertificateChoices::Certificate(cert.clone()))?;
    for c in f.cadena() { let _ = certs.0.insert(CertificateChoices::Certificate(c.clone())); }

    let mut algs = SetOfVec::new();
    algs.insert(sha256_alg())?;
    let mut infos = SetOfVec::new();
    infos.insert(signer)?;
    let sd = SignedData {
        version: cms::content_info::CmsVersion::V1,
        digest_algorithms: algs,
        encap_content_info: EncapsulatedContentInfo { econtent_type: ID_DATA, econtent: None },
        certificates: Some(certs),
        crls: None,
        signer_infos: SignerInfos(infos),
    };
    Ok(ContentInfo { content_type: ID_SIGNED_DATA, content: Any::encode_from(&sd)? }.to_der()?)
}

// ───────────────────────────── sello de tiempo (TSA SINPE) ─────────────────────────────

#[derive(Sequence)]
struct MessageImprint { hash_algorithm: AlgorithmIdentifierOwned, hashed_message: OctetString }
#[derive(Sequence)]
struct TimeStampReq { version: u8, message_imprint: MessageImprint, nonce: der::asn1::Uint, cert_req: bool }

fn pedir_sello(firma: &[u8]) -> Result<Vec<u8>> {
    let nonce = { let mut n = rand::random::<[u8; 8]>(); n[0] &= 0x7f; n[0] |= 0x01; n };
    let req = TimeStampReq {
        version: 1,
        message_imprint: MessageImprint { hash_algorithm: sha256_alg(), hashed_message: OctetString::new(Sha256::digest(firma).to_vec())? },
        nonce: der::asn1::Uint::new(&nonce)?,
        cert_req: true,
    };
    let resp = ureq::post(&crate::config::actual().servidor_sellado_tiempo).set("Content-Type", "application/timestamp-query").send_bytes(&req.to_der()?)
        .map_err(|e| anyhow!("No se pudo contactar el servidor de sello de tiempo: {e}"))?;
    let mut cuerpo = vec![];
    std::io::Read::read_to_end(&mut resp.into_reader(), &mut cuerpo)?;
    // TimeStampResp ::= SEQUENCE { status PKIStatusInfo, timeStampToken ContentInfo OPTIONAL }
    let partes: Vec<Any> = Vec::<Any>::from_der(&cuerpo).map_err(|e| anyhow!("respuesta del TSA ilegible: {e}"))?;
    let estado: Vec<Any> = partes.first().ok_or_else(|| anyhow!("TSA sin estado"))?.decode_as()?;
    let codigo: u8 = estado.first().ok_or_else(|| anyhow!("TSA sin código"))?.decode_as()?;
    if codigo > 1 { bail!("El TSA del SINPE rechazó el pedido (estado {codigo})"); }
    Ok(partes.get(1).ok_or_else(|| anyhow!("TSA sin sello"))?.to_der()?)
}


// ───────────────────────────── uso desde la app ─────────────────────────────

fn cadena_cr() -> Vec<Certificate> {
    [include_str!("../recursos/sinpe-persona-fisica-v2-2031.pem"), include_str!("../recursos/politica-persona-fisica-v2.pem")]
        .iter().filter_map(|p| Certificate::from_pem(p.as_bytes()).ok()).collect()
}

/// Nombre de quien firmaría con la tarjeta puesta (sin pedir PIN), para mostrarlo en la ventana.
pub fn titular() -> Result<String> {
    use cryptoki::context::{CInitializeArgs, Pkcs11};
    use cryptoki::object::{Attribute as A, AttributeType, ObjectClass};
    let candidatos = controlador_por_defecto();
    let lib = candidatos.iter().find(|p| std::path::Path::new(p).exists())
        .ok_or_else(|| anyhow!("No está instalado el controlador de la tarjeta de Firma Digital"))?;
    let pkcs11 = Pkcs11::new(lib)?;
    let _ = pkcs11.initialize(CInitializeArgs::OsThreads);
    let slot = *pkcs11.get_slots_with_token()?.first().ok_or_else(|| anyhow!("Inserte la tarjeta de Firma Digital en el lector"))?;
    let sesion = pkcs11.open_ro_session(slot)?;
    let mut nombre = None;
    for obj in sesion.find_objects(&[A::Class(ObjectClass::CERTIFICATE)])? {
        for a in sesion.get_attributes(obj, &[AttributeType::Value])? {
            if let A::Value(v) = a { if let Ok(c) = Certificate::from_der(&v) { let s = c.tbs_certificate.subject.to_string(); if s.contains("(FIRMA)") || nombre.is_none() { nombre = Some(s); } } }
        }
    }
    let s = nombre.ok_or_else(|| anyhow!("La tarjeta no tiene certificado de firma"))?;
    let cn = s.split(',').find_map(|p| p.trim().strip_prefix("CN=")).unwrap_or(&s).replace(" (FIRMA)", "");
    Ok(nombre_propio(&cn))
}

/// Firma el PDF con la tarjeta: PAdES con sello de tiempo del SINPE y, si viene, sello visible.
pub fn firmar_pdf(original: &[u8], recuadro: Option<Recuadro>, pin: &str) -> Result<Vec<u8>> {
    let mut t = Tarjeta::abrir(None, cadena_cr(), pin)?;
    let nombre = t.certificado().tbs_certificate.subject.to_string();
    let cedula = nombre.split(',').find_map(|p| p.trim().to_uppercase().strip_prefix("SERIALNUMBER=").map(String::from)).unwrap_or_default();
    let mut p = preparar_pdf(original, &nombre, &cedula, recuadro)?;
    let mut h = Sha256::new();
    h.update(&p.bytes[..p.inicio_contents]);
    h.update(&p.bytes[p.fin_contents..]);
    let cms = armar_cms(&mut t, &h.finalize(), true)?;
    let hexa = hex::encode(&cms);
    if hexa.len() > HUECO * 2 { bail!("La firma no cabe en el documento"); }
    p.bytes[p.inicio_contents + 1..p.inicio_contents + 1 + hexa.len()].copy_from_slice(hexa.as_bytes());
    // Validación a largo plazo (cadenas completas + no revocación). La política oficial la exige:
    // si no se puede completar, no se entrega un documento a medias.
    crate::ltv::agregar(&p.bytes).context("No se pudo completar la validación a largo plazo (¿hay conexión a internet?). El documento no se firmó")
}

#[cfg(test)]
mod pruebas_sello {
    use super::*;

    /// Genera un PDF con el sello visible (sin firmar) en la ruta de SELLO_PRUEBA, para revisarlo a ojo.
    #[test]
    fn sello_visible() {
        use lopdf::{Dictionary, Document, Object};
        let mut doc = Document::with_version("1.5");
        let paginas = doc.new_object_id();
        let mut d = Dictionary::new();
        d.set("Type", "Page"); d.set("Parent", paginas);
        d.set("MediaBox", vec![0.into(), 0.into(), 400.into(), 200.into()]);
        let pagina = doc.add_object(d);
        let mut d = Dictionary::new();
        d.set("Type", "Pages"); d.set("Kids", vec![pagina.into()]); d.set("Count", 1);
        doc.objects.insert(paginas, Object::Dictionary(d));
        let mut d = Dictionary::new();
        d.set("Type", "Catalog"); d.set("Pages", paginas);
        let raiz = doc.add_object(d);
        doc.trailer.set("Root", raiz);
        let mut bytes = vec![];
        doc.save_to(&mut bytes).unwrap();
        let rec = Recuadro { pagina: 1, x1: 20.0, y1: 60.0, x2: 231.0, y2: 119.0 };
        let p = preparar_pdf(&bytes, "CN=NOMBRE APELLIDO APELLIDO (FIRMA),SERIALNUMBER=CPF-01-2345-6789", "x", Some(rec)).unwrap();
        if let Ok(ruta) = std::env::var("SELLO_PRUEBA") { std::fs::write(ruta, p.bytes).unwrap(); }
    }

    /// Un documento que ya tiene una firma debe conservarla en el formulario al agregar otra,
    /// y el ByteRange de cada firma debe apuntar a su hueco real.
    #[test]
    fn segunda_firma_conserva_la_primera() {
        use lopdf::{Dictionary, Document, Object};
        let mut doc = Document::with_version("1.5");
        let paginas = doc.new_object_id();
        let mut d = Dictionary::new();
        d.set("Type", "Page"); d.set("Parent", paginas);
        d.set("MediaBox", vec![0.into(), 0.into(), 400.into(), 200.into()]);
        let pagina = doc.add_object(d);
        let mut d = Dictionary::new();
        d.set("Type", "Pages"); d.set("Kids", vec![pagina.into()]); d.set("Count", 1);
        doc.objects.insert(paginas, Object::Dictionary(d));
        let mut d = Dictionary::new();
        d.set("Type", "Catalog"); d.set("Pages", paginas);
        let raiz = doc.add_object(d);
        doc.trailer.set("Root", raiz);
        let mut bytes = vec![];
        doc.save_to(&mut bytes).unwrap();
        let rec = Recuadro { pagina: 1, x1: 20.0, y1: 60.0, x2: 231.0, y2: 119.0 };
        let nombre = "CN=NOMBRE APELLIDO (FIRMA),SERIALNUMBER=CPF-01-2345-6789";
        let uno = preparar_pdf(&bytes, nombre, "x", Some(rec)).unwrap();
        let dos = preparar_pdf(&uno.bytes, nombre, "x", Some(rec)).unwrap();
        let d2 = Document::load_mem(&dos.bytes).unwrap();
        let raiz = d2.trailer.get(b"Root").unwrap().as_reference().unwrap();
        let cat = d2.get_object(raiz).unwrap().as_dict().unwrap();
        let acro = d2.get_object(cat.get(b"AcroForm").unwrap().as_reference().unwrap()).unwrap().as_dict().unwrap();
        assert_eq!(acro.get(b"Fields").unwrap().as_array().unwrap().len(), 2, "se perdió la firma anterior del formulario");
        // El hueco de cada firma empieza en '<' y termina en '>'.
        for (ini, fin) in [(uno.inicio_contents, uno.fin_contents), (dos.inicio_contents, dos.fin_contents)] {
            assert_eq!(dos.bytes[ini], b'<');
            assert_eq!(dos.bytes[fin - 1], b'>');
        }
    }

    /// Prepara (sin firmar) un PDF real y lo guarda para inspeccionarlo:
    /// `PREP_ENTRADA=… PREP_SALIDA=… cargo test preparar_archivo -- --ignored`
    #[test]
    #[ignore]
    fn preparar_archivo() {
        let entrada = std::env::var("PREP_ENTRADA").expect("PREP_ENTRADA");
        let salida = std::env::var("PREP_SALIDA").expect("PREP_SALIDA");
        let bytes = std::fs::read(entrada).unwrap();
        let rec = Recuadro { pagina: 1, x1: 20.0, y1: 60.0, x2: 231.0, y2: 119.0 };
        let p = preparar_pdf(&bytes, "CN=PRUEBA (FIRMA),SERIALNUMBER=CPF-01-0000-0000", "x", Some(rec)).unwrap();
        std::fs::write(salida, p.bytes).unwrap();
    }
}
