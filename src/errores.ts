export type Problema = { titulo: string; ayuda: string; detalle: string };

/** Traduce los errores técnicos del motor de firma a frases que cualquier persona entienda. */
export function explicar(e: unknown): Problema {
  const t = String(e);
  const caso = (titulo: string, ayuda: string): Problema => ({ titulo, ayuda, detalle: t });
  if (/PIN incorrecto/i.test(t)) return caso("El PIN no es correcto.", "Revise que escribió bien el PIN. Si se equivoca varias veces seguidas, la tarjeta se bloquea.");
  if (/bloqueada/i.test(t)) return caso("La tarjeta está bloqueada.", "Se escribió mal el PIN demasiadas veces. Debe desbloquearla con la entidad que se la entregó.");
  if (/tarjeta en el lector|Inserte la tarjeta/i.test(t)) return caso("No encontramos su tarjeta.", "Inserte la tarjeta en el lector, espere unos segundos e intente de nuevo.");
  if (/controlador de la tarjeta/i.test(t)) return caso("Falta el programa de la tarjeta.", "Instale el controlador de Firma Digital de su tarjeta y vuelva a intentarlo.");
  if (/sello de tiempo|largo plazo|conexi[oó]n/i.test(t)) return caso("No hay conexión con el servidor de firma.", "Revise su internet e intente de nuevo. El documento no se firmó.");
  if (/No se pudo (abrir|leer) el (PDF|archivo)/i.test(t)) return caso("No se pudo abrir el documento.", "Verifique que sea un PDF válido y que no esté abierto en otro programa.");
  return caso("No se pudo firmar el documento.", "Intente de nuevo. Si sigue igual, comuníquese con soporte y muéstreles el detalle.");
}
