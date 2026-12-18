import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import * as pdfjs from "pdfjs-dist";
import { Check } from "./Check";

type Config = { servidor_sellado_tiempo: string; controlador_tarjeta: string; logo: string; telefono: string; sitio_web: string };

export function Ajustes({ cerrar }: { cerrar: () => void }) {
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
