import type { Problema } from "../errores";

export function Aviso({ p, tipo = "error" }: { p: Problema; tipo?: "error" }) {
  return (
    <div className={tipo} role="alert">
      <strong>{p.titulo}</strong>
      <span>{p.ayuda}</span>
      <details><summary>Detalle para soporte</summary><code>{p.detalle}</code></details>
    </div>
  );
}
