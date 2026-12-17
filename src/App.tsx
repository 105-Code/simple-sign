import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import * as pdfjs from "pdfjs-dist";
import workerUrl from "pdfjs-dist/build/pdf.worker.min.mjs?url";
import "./App.css";

pdfjs.GlobalWorkerOptions.workerSrc = workerUrl;

type Caja = { x1: number; y1: number; x2: number; y2: number }; // píxeles sobre la página mostrada
const ESCALA = 1.4;

type Config = { servidor_sellado_tiempo: string; controlador_tarjeta: string; logo: string; telefono: string; sitio_web: string };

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
        <label>Servidor de sello de tiempo
          <input value={cfg.servidor_sellado_tiempo} onChange={e => setCfg({ ...cfg, servidor_sellado_tiempo: e.target.value })} />
        </label>
        <label>Controlador de la tarjeta <small>(déjelo vacío para que se detecte solo)</small>
          <input value={cfg.controlador_tarjeta} onChange={e => setCfg({ ...cfg, controlador_tarjeta: e.target.value })} />
        </label>
        <label>Logo en la firma <small>(opcional, imagen PNG)</small>
          <div className="fila">
            <input readOnly value={cfg.logo} placeholder="Sin logo" />
            <button type="button" onClick={elegirLogo}>Elegir…</button>
            {cfg.logo && <button type="button" onClick={() => setCfg({ ...cfg, logo: "" })}>Quitar</button>}
          </div>
        </label>
        <label>Teléfono en la firma <small>(opcional)</small>
          <input value={cfg.telefono} onChange={e => setCfg({ ...cfg, telefono: e.target.value })} />
        </label>
        <label>Página web en la firma <small>(opcional)</small>
          <input value={cfg.sitio_web} onChange={e => setCfg({ ...cfg, sitio_web: e.target.value })} />
        </label>
        <div className="vista-sello">
          <small>Así se verá la firma</small>
          <canvas ref={vista} />
        </div>
        {error && <p className="error">{error}</p>}
        {guardado && <p className="exito">✔ Guardado</p>}
        <div className="botones">
          <button type="button" onClick={restaurar}>Restaurar valores originales</button>
          <button type="button" onClick={cerrar}>Cancelar</button>
          <button className="principal">Guardar</button>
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
  const [trabajando, setTrabajando] = useState(false);
  const [error, setError] = useState<string | null>(null);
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
      setError(`No se pudo abrir el PDF. ${e}`);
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
    const p = punto(e);
    setCaja({ x1: inicio.current.x, y1: inicio.current.y, x2: p.x, y2: p.y });
  };
  const arriba = () => {
    inicio.current = null;
    setCaja(c => (c && Math.abs(c.x2 - c.x1) > 30 && Math.abs(c.y2 - c.y1) > 15 ? c : null));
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
      setError(String(e));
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
        {error && <p className="error">{error}</p>}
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
      <header>
        <div><button onClick={abrir}>Abrir otro</button> <button onClick={() => setAjustes(true)}>Ajustes</button></div>
        <div className="paginas">
          <button disabled={pagina <= 1} onClick={() => { setPagina(pagina - 1); setCaja(null); }}>‹</button>
          <span>Página {pagina} de {doc.numPages}</span>
          <button disabled={pagina >= doc.numPages} onClick={() => { setPagina(pagina + 1); setCaja(null); }}>›</button>
        </div>
        <button className="principal" disabled={!caja || trabajando} onClick={() => setPidiendoPin(true)}>Firmar</button>
      </header>
      <p className="ayuda">
        {listo ? "" : caja ? "Listo. Presione «Firmar»." : "Arrastre el mouse sobre el documento para marcar dónde va la firma."}
      </p>
      {listo && <p className="exito">✔ Documento firmado y guardado en:<br /><code>{listo}</code></p>}
      {error && !pidiendoPin && <p className="error">{error}</p>}
      <div className="hoja">
        <div className="pagina" onPointerDown={abajo} onPointerMove={mueve} onPointerUp={arriba}>
          <canvas ref={canvas} />
          {rect && <div className="caja" style={rect} />}
        </div>
      </div>

      {ajustes && <Ajustes cerrar={() => setAjustes(false)} />}

      {pidiendoPin && (
        <div className="fondo">
          <form className="dialogo" onSubmit={e => { e.preventDefault(); firmar(); }}>
            <h2>Escriba el PIN de su firma</h2>
            <p>Su tarjeta debe estar en el lector.</p>
            <input type="password" autoFocus value={pin} onChange={e => setPin(e.target.value)} placeholder="PIN" />
            {error && <p className="error">{error}</p>}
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
