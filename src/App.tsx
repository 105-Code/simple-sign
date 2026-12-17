import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import * as pdfjs from "pdfjs-dist";
import workerUrl from "pdfjs-dist/build/pdf.worker.min.mjs?url";
import "./App.css";

pdfjs.GlobalWorkerOptions.workerSrc = workerUrl;

type Caja = { x1: number; y1: number; x2: number; y2: number }; // píxeles sobre la página mostrada
const ESCALA = 1.4;
const RAZON = 211 / 59; // proporción del sello (ancho/alto)

type Config = { servidor_sellado_tiempo: string; controlador_tarjeta: string; logo: string; telefono: string; sitio_web: string };

type Problema = { titulo: string; ayuda: string; detalle: string };

/** Traduce los errores técnicos del motor de firma a frases que cualquier persona entienda. */
function explicar(e: unknown): Problema {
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

function Aviso({ p, tipo = "error" }: { p: Problema; tipo?: "error" }) {
  return (
    <div className={tipo} role="alert">
      <strong>{p.titulo}</strong>
      <span>{p.ayuda}</span>
      <details><summary>Detalle para soporte</summary><code>{p.detalle}</code></details>
    </div>
  );
}

const Check = () => (
  <svg className="icono" viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7.5" fill="none" stroke="currentColor" strokeWidth="2.6" strokeLinecap="round" strokeLinejoin="round" /></svg>
);

function Ajustes({ cerrar }: { cerrar: () => void }) {
  const [cfg, setCfg] = useState<Config | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [guardado, setGuardado] = useState(false);

  useEffect(() => { invoke<Config>("leer_config").then(setCfg); }, []);

  async function guardar() {
    if (!cfg) return;
    try { await invoke("guardar_config", { nueva: cfg }); setError(null); setGuardado(true); setTimeout(cerrar, 700); }
    catch (e) { setError(String(e)); }
  }
  const vista = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    if (!cfg) return;
    let cancelado = false;
    const t = setTimeout(async () => {
      try {
        const bytes = await invoke<ArrayBuffer>("previsualizar_sello", { cfg });
        const d = await pdfjs.getDocument({ data: new Uint8Array(bytes) }).promise;
        const p = await d.getPage(1);
        const v = p.getViewport({ scale: 2 * (window.devicePixelRatio || 1) });
        const c = vista.current;
        if (cancelado || !c) return;
        c.width = v.width; c.height = v.height;
        await p.render({ canvasContext: c.getContext("2d")!, viewport: v, canvas: c }).promise;
      } catch { /* la vista previa es solo de ayuda */ }
    }, 250);
    return () => { cancelado = true; clearTimeout(t); };
  }, [cfg?.logo, cfg?.telefono, cfg?.sitio_web]);

  async function elegirLogo() {
    const r = await open({ multiple: false, filters: [{ name: "Imagen PNG", extensions: ["png"] }] });
    if (typeof r === "string" && cfg) setCfg({ ...cfg, logo: r });
  }
  async function restaurar() { setCfg(await invoke<Config>("config_por_defecto")); setGuardado(false); }
  if (!cfg) return null;

  return (
    <div className="fondo">
      <form className="dialogo ancho" onSubmit={e => { e.preventDefault(); guardar(); }}>
        <h2>Ajustes</h2>
        <div className="cuerpo">
          <h3>Conexión y tarjeta</h3>
          <label className="campo"><span>Servidor de sello de tiempo</span>
            <input value={cfg.servidor_sellado_tiempo} onChange={e => setCfg({ ...cfg, servidor_sellado_tiempo: e.target.value })} />
          </label>
          <label className="campo"><span>Controlador de la tarjeta<small>Vacío = se detecta solo</small></span>
            <input value={cfg.controlador_tarjeta} onChange={e => setCfg({ ...cfg, controlador_tarjeta: e.target.value })} />
          </label>

          <h3>Datos en la firma <small>(opcionales)</small></h3>
          <div className="campo"><span>Logo<small>Imagen PNG</small></span>
            <div className="fila">
              <input readOnly aria-label="Logo" value={cfg.logo} placeholder="Sin logo" />
              <button type="button" onClick={elegirLogo}>Elegir…</button>
              {cfg.logo && <button type="button" onClick={() => setCfg({ ...cfg, logo: "" })}>Quitar</button>}
            </div>
          </div>
          <label className="campo"><span>Teléfono</span>
            <input value={cfg.telefono} onChange={e => setCfg({ ...cfg, telefono: e.target.value })} />
          </label>
          <label className="campo"><span>Página web</span>
            <input value={cfg.sitio_web} onChange={e => setCfg({ ...cfg, sitio_web: e.target.value })} />
          </label>
          <div className="vista-sello">
            <small>Así se verá la firma</small>
            <canvas ref={vista} />
          </div>
        </div>
        {error && <p className="error" role="alert">{error}</p>}
        {guardado && <p className="exito-mini" role="status"><Check /> Guardado</p>}
        <div className="botones separados">
          <button type="button" onClick={restaurar}>Reset</button>
          <div className="derecha">
            <button type="button" onClick={cerrar}>Cancelar</button>
            <button className="principal">Guardar</button>
          </div>
        </div>
      </form>
    </div>
  );
}

export default function App() {
  const [ruta, setRuta] = useState<string | null>(null);
  const [doc, setDoc] = useState<pdfjs.PDFDocumentProxy | null>(null);
  const [pagina, setPagina] = useState(1);
  const [caja, setCaja] = useState<Caja | null>(null);
  const [pidiendoPin, setPidiendoPin] = useState(false);
  const [pin, setPin] = useState("");
  const [verPin, setVerPin] = useState(false);
  const [trabajando, setTrabajando] = useState(false);
  const [error, setError] = useState<Problema | null>(null);
  const [listo, setListo] = useState<string | null>(null);
  const [ajustes, setAjustes] = useState(false);

  const canvas = useRef<HTMLCanvasElement>(null);
  const vista = useRef<pdfjs.PageViewport | null>(null);
  const inicio = useRef<{ x: number; y: number } | null>(null);

  async function abrir() {
    const elegido = await open({ multiple: false, filters: [{ name: "PDF", extensions: ["pdf"] }] });
    if (typeof elegido !== "string") return;
    try {
      const bytes = await invoke<ArrayBuffer>("leer_pdf", { ruta: elegido });
      const d = await pdfjs.getDocument({ data: new Uint8Array(bytes) }).promise;
      setDoc(d); setRuta(elegido); setPagina(1); setCaja(null); setListo(null); setError(null);
    } catch (e) {
      setError(explicar(`No se pudo abrir el PDF. ${e}`));
    }
  }

  useEffect(() => {
    if (!doc || !canvas.current) return;
    let cancelado = false;
    (async () => {
      const p = await doc.getPage(pagina);
      const v = p.getViewport({ scale: ESCALA });
      vista.current = v;
      const c = canvas.current!;
      const dpr = window.devicePixelRatio || 1;
      c.width = v.width * dpr; c.height = v.height * dpr;
      c.style.width = `${v.width}px`; c.style.height = `${v.height}px`;
      const ctx = c.getContext("2d")!;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      if (!cancelado) await p.render({ canvasContext: ctx, viewport: v, canvas: c }).promise;
    })();
    return () => { cancelado = true; };
  }, [doc, pagina]);

  const punto = (e: React.PointerEvent) => {
    const r = e.currentTarget.getBoundingClientRect();
    return { x: Math.max(0, Math.min(e.clientX - r.left, r.width)), y: Math.max(0, Math.min(e.clientY - r.top, r.height)) };
  };
  const abajo = (e: React.PointerEvent) => {
    e.currentTarget.setPointerCapture(e.pointerId);
    inicio.current = punto(e); setCaja(null); setListo(null);
  };
  const mueve = (e: React.PointerEvent) => {
    if (!inicio.current) return;
    const p = punto(e), i = inicio.current;
    const r = e.currentTarget.getBoundingClientRect();
    const sx = p.x >= i.x ? 1 : -1, sy = p.y >= i.y ? 1 : -1;
    // La esquina se queda en el punto de la diagonal del sello más cercano al mouse (crece al ritmo del mouse).
    const dx = Math.abs(p.x - i.x), dy = Math.abs(p.y - i.y);
    let w = (dx + dy / RAZON) / (1 + 1 / (RAZON * RAZON));
    w = Math.min(w, sx > 0 ? r.width - i.x : i.x, (sy > 0 ? r.height - i.y : i.y) * RAZON);
    setCaja({ x1: i.x, y1: i.y, x2: i.x + sx * w, y2: i.y + sy * (w / RAZON) });
  };
  const arriba = () => {
    inicio.current = null;
    setCaja(c => (c && Math.abs(c.x2 - c.x1) > 60 ? c : null));
  };

  const firmar = useCallback(async () => {
    if (!ruta || !caja || !vista.current) return;
    const v = vista.current;
    const [x1, y1] = v.convertToPdfPoint(caja.x1, caja.y1);
    const [x2, y2] = v.convertToPdfPoint(caja.x2, caja.y2);
    setTrabajando(true); setError(null);
    try {
      const salida = await invoke<string>("firmar", { ruta, pagina, x1, y1, x2, y2, pin });
      setListo(salida); setPidiendoPin(false);
    } catch (e) {
      setError(explicar(e));
    } finally {
      setPin(""); setTrabajando(false);
    }
  }, [ruta, caja, pagina, pin]);

  if (!doc) {
    return (
      <main className="inicio">
        <h1>SimpleSign</h1>
        <p>Firme sus documentos PDF con su firma digital.</p>
        <button className="grande" onClick={abrir}>Abrir un PDF</button>
        <button className="enlace" onClick={() => setAjustes(true)}>Ajustes</button>
        {error && <Aviso p={error} />}
        {ajustes && <Ajustes cerrar={() => setAjustes(false)} />}
      </main>
    );
  }

  const rect = caja && {
    left: Math.min(caja.x1, caja.x2), top: Math.min(caja.y1, caja.y2),
    width: Math.abs(caja.x2 - caja.x1), height: Math.abs(caja.y2 - caja.y1),
  };

  return (
    <div className="visor">
      <div className="barra">
      <header>
        <div><button onClick={abrir}>Abrir otro</button> <button onClick={() => setAjustes(true)}>Ajustes</button></div>
        <div className="paginas">
          <button aria-label="Primera página" title="Primera página" disabled={pagina <= 1} onClick={() => { setPagina(1); setCaja(null); }}>«</button>
          <button aria-label="Página anterior" title="Página anterior" disabled={pagina <= 1} onClick={() => { setPagina(pagina - 1); setCaja(null); }}>‹</button>
          <span>Página {pagina} de {doc.numPages}</span>
          <button aria-label="Página siguiente" title="Página siguiente" disabled={pagina >= doc.numPages} onClick={() => { setPagina(pagina + 1); setCaja(null); }}>›</button>
          <button aria-label="Última página" title="Última página" disabled={pagina >= doc.numPages} onClick={() => { setPagina(doc.numPages); setCaja(null); }}>»</button>
        </div>
        <button className="principal" disabled={!caja || trabajando} onClick={() => setPidiendoPin(true)}>Firmar</button>
      </header>
      {listo ? (
        <div className="exito" role="status">
          <Check />
          <div>
            <strong>Documento firmado</strong>
            <span>Se guardó junto al original como:</span>
            <code>{listo.split(/[\\/]/).pop()}</code>
          </div>
          <button className="principal" onClick={abrir}>Firmar otro documento</button>
        </div>
      ) : (
        <ol className="pasos" aria-label="Pasos para firmar">
          <li className="hecho"><b><Check /></b>Documento abierto</li>
          <li className={caja ? "hecho" : "actual"}><b>{caja ? <Check /> : "2"}</b>Marque dónde va la firma{!caja && <small>Arrastre el mouse sobre la página</small>}</li>
          <li className={caja ? "actual" : ""}><b>3</b>Presione «Firmar»{caja && <small>Ya puede continuar</small>}</li>
        </ol>
      )}
      {error && !pidiendoPin && <Aviso p={error} />}
      </div>
      <div className="hoja">
        <div className="pagina" onPointerDown={abajo} onPointerMove={mueve} onPointerUp={arriba}>
          <canvas ref={canvas} />
          {rect && <div className="caja" style={rect}><span>Aquí irá la firma</span></div>}
        </div>
      </div>

      {ajustes && <Ajustes cerrar={() => setAjustes(false)} />}

      {pidiendoPin && (
        <div className="fondo" onKeyDown={e => { if (e.key === "Escape" && !trabajando) { setPidiendoPin(false); setPin(""); setError(null); } }}>
          <form className="dialogo" role="dialog" aria-modal="true" aria-labelledby="t-pin" aria-busy={trabajando}
            onSubmit={e => { e.preventDefault(); firmar(); }}>
            <h2 id="t-pin">Escriba el PIN de su firma</h2>
            <p>Su tarjeta debe estar en el lector.</p>
            <div className="fila">
              <input type={verPin ? "text" : "password"} autoFocus autoComplete="off" value={pin} aria-label="PIN"
                onChange={e => setPin(e.target.value)} placeholder="PIN" disabled={trabajando} />
              <button type="button" onClick={() => setVerPin(!verPin)} aria-pressed={verPin}>{verPin ? "Ocultar" : "Mostrar"}</button>
            </div>
            {error && <Aviso p={error} />}
            {trabajando && <p className="progreso" role="status"><span className="giro" aria-hidden="true" />Firmando… no retire la tarjeta. Puede tardar unos segundos.</p>}
            <div className="botones">
              <button type="button" disabled={trabajando} onClick={() => { setPidiendoPin(false); setPin(""); setError(null); }}>Cancelar</button>
              <button className="principal" disabled={!pin || trabajando}>{trabajando ? "Firmando…" : "Firmar"}</button>
            </div>
          </form>
        </div>
      )}
    </div>
  );
}
