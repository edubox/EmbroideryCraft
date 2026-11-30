#!/usr/bin/env node
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Convierte docs/manual/manual.md en docs/manual/manual.pdf usando Edge (o
// Chrome) en modo headless y el protocolo DevTools para controlar la impresión.
//
// Uso:
//   node scripts/manual-pdf.mjs
//   node scripts/manual-pdf.mjs --input docs/manual/manual.md --output docs/manual/manual.pdf
//   node scripts/manual-pdf.mjs --lang en        (idioma del HTML y del pie de página)
//   node scripts/manual-pdf.mjs --keep-html      (deja el HTML intermedio para depurar)
//
// Requisitos: Node 22 o superior (WebSocket global) y Microsoft Edge o Chrome.
// No usa dependencias de npm: el Markdown se convierte con un subconjunto propio
// pensado para el manual (títulos, párrafos, listas, tablas, citas, figuras,
// código en línea, negritas, cursivas, enlaces y anclas internas).

import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const AQUI = path.dirname(fileURLToPath(import.meta.url));
const RAIZ = path.resolve(AQUI, "..");

function opciones(argv) {
  const o = {
    input: path.join(RAIZ, "docs", "manual", "manual.md"),
    output: path.join(RAIZ, "docs", "manual", "manual.pdf"),
    browser: process.env.EC_BROWSER || "",
    lang: "",
    keepHtml: false,
  };
  for (let i = 2; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--input") o.input = path.resolve(argv[++i]);
    else if (a === "--output") o.output = path.resolve(argv[++i]);
    else if (a === "--browser") o.browser = argv[++i];
    else if (a === "--lang") o.lang = argv[++i].toLowerCase();
    else if (a === "--keep-html") o.keepHtml = true;
    else if (a === "--help" || a === "-h") {
      console.log("Uso: node scripts/manual-pdf.mjs [--input md] [--output pdf] [--browser exe] [--lang es|en] [--keep-html]");
      process.exit(0);
    } else {
      console.error(`Opción desconocida: ${a}`);
      process.exit(2);
    }
  }
  return o;
}

const opt = opciones(process.argv);

// El idioma se puede forzar con --lang; si no, se deduce del nombre del archivo
// (manual.md -> es, manual.en.md -> en).
const IDIOMA = opt.lang || (/\.en\.md$/i.test(opt.input) ? "en" : "es");
const TEXTOS = {
  es: {
    titulo: "EmbroideryCraft — Manual de usuario",
    pie: "EmbroideryCraft · Manual de usuario",
    pagina: "Página",
    de: "de",
  },
  en: {
    titulo: "EmbroideryCraft — User Manual",
    pie: "EmbroideryCraft · User Manual",
    pagina: "Page",
    de: "of",
  },
};
const T = TEXTOS[IDIOMA] || TEXTOS.es;

// ---------------------------------------------------------------------------
// Markdown -> HTML
// ---------------------------------------------------------------------------

const escapar = (s) =>
  s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

const escaparAtributo = (s) =>
  escapar(s).replace(/"/g, "&quot;");

function slug(texto) {
  return texto
    .toLowerCase()
    .trim()
    .replace(/<[^>]*>/g, "")
    .replace(/[`*_]/g, "")
    .replace(/[^\p{L}\p{N}\s-]/gu, "")
    .replace(/\s+/g, "-")
    .replace(/^-+|-+$/g, "");
}

/** Texto plano de un fragmento Markdown, para calcular el ancla. */
function textoPlano(md) {
  return md
    .replace(/!\[[^\]]*\]\([^)]*\)/g, "")
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/`([^`]*)`/g, "$1")
    .replace(/\*\*([^*]*)\*\*/g, "$1")
    .replace(/\*([^*]*)\*/g, "$1");
}

const anclas = new Map();

function anclaUnica(titulo) {
  const base = slug(textoPlano(titulo)) || "seccion";
  const n = anclas.get(base) || 0;
  anclas.set(base, n + 1);
  return n === 0 ? base : `${base}-${n}`;
}

const CODIGO_ABRE = "\uE000";
const CODIGO_CIERRA = "\uE001";

/** Formato en línea sobre texto ya escapado. */
function enLinea(texto) {
  const codigos = [];
  const guardar = (html) => {
    codigos.push(html);
    return `${CODIGO_ABRE}${codigos.length - 1}${CODIGO_CIERRA}`;
  };

  let s = escapar(texto);
  s = s.replace(/`([^`]+)`/g, (_m, c) => guardar(`<code>${c}</code>`));

  // Enlaces [texto](destino). El destino puede ser un ancla o una URL.
  s = s.replace(/\[([^\]]+)\]\(([^)\s]+)\)/g, (_m, etiqueta, destino) => {
    const dentro = enLinea(etiqueta);
    const href = escaparAtributo(destino);
    const externo = /^https?:/i.test(destino);
    const extra = externo ? ' class="externo"' : "";
    return `<a href="${href}"${extra}>${dentro}</a>`;
  });

  // Negritas, cursivas y código dentro de negritas.
  s = s.replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>");
  s = s.replace(/(^|[^*])\*([^*\n]+)\*(?!\*)/g, "$1<em>$2</em>");

  // Autorreferencias <https://...>
  s = s.replace(
    /&lt;(https?:\/\/[^\s&]+)&gt;/g,
    '<a href="$1" class="externo">$1</a>',
  );

  // Restituir los fragmentos de código (pueden estar dentro de <strong>).
  s = s.replace(
    new RegExp(`${CODIGO_ABRE}(\\d+)${CODIGO_CIERRA}`, "g"),
    (_m, i) => codigos[Number(i)],
  );
  return s;
}

function celdasDeFila(linea) {
  return linea
    .trim()
    .replace(/^\|/, "")
    .replace(/\|$/, "")
    .split("|")
    .map((c) => c.trim());
}

function esSeparadorDeTabla(linea) {
  return /^\|?[\s:-]*-{2,}[\s:|-]*\|?$/.test(linea.trim()) && linea.includes("-");
}

function imagenSuelta(linea) {
  const m = linea.trim().match(/^!\[([^\]]*)\]\(([^)\s]+)\)$/);
  return m ? { alt: m[1], src: m[2] } : null;
}

function convertir(md) {
  const lineas = md.replace(/\r\n?/g, "\n").split("\n");
  const html = [];
  const referencias = [];
  const pendientes = [];
  let i = 0;

  // Pila de listas: { tipo, sangria, liAbierto }
  const pila = [];
  const cerrarListas = (hastaSangria = -1) => {
    while (pila.length && pila[pila.length - 1].sangria > hastaSangria) {
      const nivel = pila.pop();
      if (nivel.liAbierto) html.push("</li>");
      html.push(nivel.tipo === "ol" ? "</ol>" : "</ul>");
    }
  };
  const cerrarParrafo = () => {
    if (pendientes.length) {
      const texto = pendientes.join(" ");
      html.push(`<p>${enLinea(texto)}</p>`);
      pendientes.length = 0;
    }
  };

  while (i < lineas.length) {
    const linea = lineas[i];
    const limpia = linea.trim();

    // Línea en blanco: cierra el párrafo, pero no la lista (puede ser suelta).
    if (!limpia) {
      cerrarParrafo();
      i++;
      continue;
    }

    // Título.
    const titulo = linea.match(/^(#{1,3})\s+(.*)$/);
    if (titulo) {
      cerrarParrafo();
      cerrarListas(-1);
      const nivel = titulo[1].length;
      const id = anclaUnica(titulo[2]);
      html.push(`<h${nivel} id="${escaparAtributo(id)}">${enLinea(titulo[2])}</h${nivel}>`);
      i++;
      continue;
    }

    // Separador horizontal: en el PDF los capítulos ya empiezan en página nueva.
    if (/^-{3,}$/.test(limpia)) {
      cerrarParrafo();
      cerrarListas(-1);
      html.push('<hr class="separador">');
      i++;
      continue;
    }

    // Tabla.
    if (limpia.startsWith("|") && i + 1 < lineas.length && esSeparadorDeTabla(lineas[i + 1])) {
      cerrarParrafo();
      cerrarListas(-1);
      const cabecera = celdasDeFila(limpia);
      i += 2;
      const filas = [];
      while (i < lineas.length && lineas[i].trim().startsWith("|")) {
        filas.push(celdasDeFila(lineas[i]));
        i++;
      }
      html.push("<table>");
      html.push("<thead><tr>");
      for (const c of cabecera) html.push(`<th>${enLinea(c)}</th>`);
      html.push("</tr></thead><tbody>");
      for (const fila of filas) {
        html.push("<tr>");
        for (const c of fila) html.push(`<td>${enLinea(c)}</td>`);
        html.push("</tr>");
      }
      html.push("</tbody></table>");
      continue;
    }

    // Imagen suelta -> figura con pie.
    const img = imagenSuelta(linea);
    if (img) {
      cerrarParrafo();
      cerrarListas(-1);
      referencias.push(img.src);
      html.push(
        `<figure><img src="${escaparAtributo(img.src)}" alt="${escaparAtributo(img.alt)}">` +
          `<figcaption>${enLinea(img.alt)}</figcaption></figure>`,
      );
      i++;
      continue;
    }

    // Cita.
    if (limpia.startsWith(">")) {
      cerrarParrafo();
      cerrarListas(-1);
      const trozos = [];
      while (i < lineas.length && lineas[i].trim().startsWith(">")) {
        trozos.push(lineas[i].trim().replace(/^>\s?/, ""));
        i++;
      }
      html.push(`<blockquote><p>${enLinea(trozos.join(" "))}</p></blockquote>`);
      continue;
    }

    // Elemento de lista.
    const elemento = linea.match(/^(\s*)([-*]|\d+\.)\s+(.*)$/);
    if (elemento) {
      cerrarParrafo();
      const sangria = elemento[1].replace(/\t/g, "    ").length;
      const tipo = /^\d+\.$/.test(elemento[2]) ? "ol" : "ul";

      // Cierra niveles más profundos y listas del mismo nivel con otro tipo.
      while (pila.length && pila[pila.length - 1].sangria > sangria) {
        const nivel = pila.pop();
        if (nivel.liAbierto) html.push("</li>");
        html.push(nivel.tipo === "ol" ? "</ol>" : "</ul>");
      }

      if (!pila.length || pila[pila.length - 1].sangria < sangria) {
        html.push(tipo === "ol" ? "<ol>" : "<ul>");
        pila.push({ tipo, sangria, liAbierto: false });
      } else {
        const cima = pila[pila.length - 1];
        if (cima.tipo !== tipo) {
          if (cima.liAbierto) html.push("</li>");
          html.push(cima.tipo === "ol" ? "</ol>" : "</ul>");
          pila.pop();
          html.push(tipo === "ol" ? "<ol>" : "<ul>");
          pila.push({ tipo, sangria, liAbierto: false });
        } else if (cima.liAbierto) {
          html.push("</li>");
        }
      }

      html.push(`<li>${enLinea(elemento[3])}`);
      pila[pila.length - 1].liAbierto = true;
      i++;
      continue;
    }

    // Continuación de un elemento de lista (línea sangrada).
    if (pila.length && /^\s+/.test(linea)) {
      html.push(" " + enLinea(limpia));
      i++;
      continue;
    }

    // Párrafo normal: cierra la lista si seguía abierta.
    cerrarListas(-1);
    pendientes.push(limpia);
    i++;
  }

  cerrarParrafo();
  cerrarListas(-1);

  // Comprobar que los enlaces internos tienen destino.
  const destinos = new Set([...anclas.keys()]);
  // anclaUnica guarda el contador, no los ids finales; se reconstruye abajo.
  for (const [base, veces] of [...anclas]) {
    for (let k = 0; k < veces; k++) destinos.add(k === 0 ? base : `${base}-${k}`);
  }
  const enlacesInternos = [...md.matchAll(/\]\(#([^)\s]+)\)/g)].map((m) => m[1]);
  const rotos = [...new Set(enlacesInternos)].filter((a) => !destinos.has(a));
  if (rotos.length) {
    console.warn(`Aviso: ${rotos.length} enlace(s) internos sin destino en el texto:`);
    for (const a of rotos) console.warn(`  #${a}`);
  }

  const faltan = referencias.filter((r) => !/^https?:/i.test(r) && !fs.existsSync(path.resolve(path.dirname(opt.input), r)));
  if (faltan.length) {
    console.warn(`Aviso: ${faltan.length} imagen(es) no encontradas junto al Markdown:`);
    for (const f of faltan) console.warn(`  ${f}`);
  }

  return { cuerpo: html.join("\n"), anclas: destinos.size, rotos, faltan };
}

// ---------------------------------------------------------------------------
// HTML con estilos de impresión
// ---------------------------------------------------------------------------

function paginaHtml(cuerpo, baseUrl) {
  return `<!DOCTYPE html>
<html lang="${escaparAtributo(IDIOMA)}">
<head>
<meta charset="utf-8">
<title>${escaparAtributo(T.titulo)}</title>
<base href="${escaparAtributo(baseUrl)}">
<style>
  @page { size: A4; }
  html { -webkit-print-color-adjust: exact; print-color-adjust: exact; }
  body {
    margin: 0;
    font-family: "Segoe UI", "Noto Sans", "Helvetica Neue", Arial, sans-serif;
    font-size: 10.6pt;
    line-height: 1.52;
    color: #1b2433;
  }
  h1 {
    font-size: 25pt;
    line-height: 1.12;
    margin: 46mm 0 9pt;
    color: #14213a;
    font-weight: 700;
    letter-spacing: -0.02em;
    break-after: avoid;
  }
  h1::after {
    content: "";
    display: block;
    width: 44mm;
    height: 2.2mm;
    margin-top: 9mm;
    border-radius: 1.1mm;
    background: #2f6fdf;
  }
  h2 {
    font-size: 17pt;
    color: #14213a;
    margin: 24pt 0 11pt;
    padding-bottom: 5pt;
    border-bottom: 1.2pt solid #dbe3ef;
    break-after: avoid;
    break-inside: avoid;
  }
  /* La portada y el índice acaban en página propia; el resto fluye. */
  h2:first-of-type,
  h2:nth-of-type(2) {
    break-before: page;
    margin-top: 0;
  }
  h3 {
    font-size: 12.6pt;
    color: #22457f;
    margin: 16pt 0 6pt;
    break-after: avoid;
  }
  p { margin: 0 0 7pt; orphans: 3; widows: 3; }
  ul, ol { margin: 0 0 8pt; padding-left: 16pt; }
  li { margin: 0 0 2.5pt; }
  li > ul, li > ol { margin-top: 3pt; margin-bottom: 3pt; }
  a { color: #1a5fb4; text-decoration: none; }
  a.externo { color: #1a5fb4; }
  strong { color: #101a2c; }
  code {
    font-family: "Cascadia Mono", Consolas, "Courier New", monospace;
    font-size: 9pt;
    background: #f1f4f9;
    border-radius: 2px;
    padding: 0 2px;
  }
  hr.separador { display: none; }
  blockquote {
    margin: 9pt 0 11pt;
    padding: 7pt 10pt;
    background: #f5f8fd;
    border-left: 2.5pt solid #4a8fe0;
    color: #25324a;
    break-inside: avoid;
  }
  blockquote p { margin: 0; }
  figure {
    margin: 9pt 0 13pt;
    break-inside: avoid;
    text-align: center;
  }
  figure img {
    display: block;
    max-width: 100%;
    max-height: 190mm;
    margin: 0 auto;
    border: 0.7pt solid #d5dce8;
    border-radius: 3px;
    background: #fff;
  }
  figcaption {
    font-size: 8.6pt;
    color: #6b7689;
    margin-top: 4pt;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    margin: 6pt 0 11pt;
    font-size: 9.4pt;
    line-height: 1.4;
  }
  thead { display: table-header-group; }
  tr { break-inside: avoid; }
  th {
    background: #eef3fb;
    color: #16233d;
    text-align: left;
    font-weight: 600;
    padding: 4pt 6pt;
    border: 0.6pt solid #ccd6e5;
  }
  td {
    padding: 3.5pt 6pt;
    border: 0.6pt solid #d7dfeb;
    vertical-align: top;
  }
  tbody tr:nth-child(even) td { background: #fafbfd; }
</style>
</head>
<body>
${cuerpo}
</body>
</html>
`;
}

// ---------------------------------------------------------------------------
// Edge/Chrome headless + DevTools Protocol
// ---------------------------------------------------------------------------

function buscarNavegador(preferido) {
  const candidatos = [
    preferido,
    "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe",
    "C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe",
    "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
    "C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe",
    "/usr/bin/microsoft-edge",
    "/usr/bin/google-chrome",
    "/usr/bin/chromium",
  ].filter(Boolean);
  for (const c of candidatos) {
    if (fs.existsSync(c)) return c;
  }
  throw new Error(
    "No se encontró Edge ni Chrome. Indica la ruta con --browser o la variable EC_BROWSER.",
  );
}

async function abrirCdp(navegador) {
  const perfil = fs.mkdtempSync(path.join(os.tmpdir(), "ec-manual-pdf-"));
  const hijo = spawn(
    navegador,
    [
      "--headless=new",
      "--disable-gpu",
      "--no-first-run",
      "--no-default-browser-check",
      "--disable-extensions",
      "--disable-sync",
      "--disable-background-networking",
      "--disable-component-update",
      "--disable-features=Translate,MediaRouter,OptimizationHints",
      `--user-data-dir=${perfil}`,
      "--remote-debugging-port=0",
      "about:blank",
    ],
    { stdio: ["ignore", "ignore", "pipe"], windowsHide: true },
  );

  const url = await new Promise((resolve, reject) => {
    let buffer = "";
    const limite = setTimeout(
      () => reject(new Error("Edge no anunció el puerto de depuración en 25 s")),
      25000,
    );
    hijo.stderr.on("data", (d) => {
      buffer += d.toString();
      const m = buffer.match(/DevTools listening on (ws:\/\/\S+)/);
      if (m) {
        clearTimeout(limite);
        resolve(m[1]);
      }
    });
    hijo.on("error", (e) => {
      clearTimeout(limite);
      reject(e);
    });
    hijo.on("exit", (c) => {
      clearTimeout(limite);
      reject(new Error(`Edge terminó antes de arrancar (código ${c})`));
    });
  });

  return { hijo, perfil, url };
}

function clienteCdp(ws) {
  let siguiente = 0;
  const pendientes = new Map();
  const oyentes = new Set();

  ws.addEventListener("message", (ev) => {
    const msg = JSON.parse(ev.data);
    if (msg.id && pendientes.has(msg.id)) {
      const { resolve, reject } = pendientes.get(msg.id);
      pendientes.delete(msg.id);
      if (msg.error) reject(new Error(`${msg.error.message} (${msg.error.code})`));
      else resolve(msg.result);
    } else if (msg.method) {
      for (const o of oyentes) o(msg);
    }
  });

  const enviar = (method, params = {}, sessionId) => {
    const id = ++siguiente;
    const carga = { id, method, params };
    if (sessionId) carga.sessionId = sessionId;
    ws.send(JSON.stringify(carga));
    return new Promise((resolve, reject) => pendientes.set(id, { resolve, reject }));
  };

  const esperarEvento = (method, sessionId, ms = 30000) =>
    new Promise((resolve, reject) => {
      const limite = setTimeout(() => {
        oyentes.delete(oyente);
        reject(new Error(`Tiempo de espera agotado esperando ${method}`));
      }, ms);
      const oyente = (msg) => {
        if (msg.method === method && (!sessionId || msg.sessionId === sessionId)) {
          clearTimeout(limite);
          oyentes.delete(oyente);
          resolve(msg.params);
        }
      };
      oyentes.add(oyente);
    });

  return { enviar, esperarEvento };
}

async function imprimir(url, pdf, navegador) {
  const { hijo, perfil, url: wsUrl } = await abrirCdp(navegador);
  const ws = new WebSocket(wsUrl);
  await new Promise((resolve, reject) => {
    ws.addEventListener("open", resolve, { once: true });
    ws.addEventListener("error", () => reject(new Error("No se pudo conectar con Edge")), {
      once: true,
    });
  });

  const cdp = clienteCdp(ws);
  let sessionId;
  try {
    const { targetId } = await cdp.enviar("Target.createTarget", { url: "about:blank" });
    ({ sessionId } = await cdp.enviar("Target.attachToTarget", {
      targetId,
      flatten: true,
    }));
    await cdp.enviar("Page.enable", {}, sessionId);

    const cargada = cdp.esperarEvento("Page.loadEventFired", sessionId, 45000);
    await cdp.enviar("Page.navigate", { url }, sessionId);
    await cargada;

    // Espera a fuentes e imágenes antes de imprimir.
    try {
      await cdp.enviar(
        "Runtime.evaluate",
        {
          expression: `(async () => {
            if (document.fonts && document.fonts.ready) { try { await document.fonts.ready; } catch (e) {} }
            const imgs = Array.from(document.images);
            await Promise.all(imgs.map(i => (i.complete && i.naturalWidth > 0) ? null :
              new Promise(r => { i.addEventListener('load', r, {once:true}); i.addEventListener('error', r, {once:true}); })));
            return imgs.length;
          })()`,
          awaitPromise: true,
          returnByValue: true,
        },
        sessionId,
      );
    } catch (e) {
      console.warn(`Aviso: no se pudo comprobar la carga de imágenes (${e.message})`);
    }

    const pie =
      '<div style="width:100%;font-family:\'Segoe UI\',Arial,sans-serif;font-size:8.5px;color:#7b869b;text-align:center;">' +
      `${T.pie}&nbsp;&nbsp;·&nbsp;&nbsp;${T.pagina} ` +
      '<span class="pageNumber"></span> ' + T.de + ' <span class="totalPages"></span></div>';

    const base = {
      printBackground: true,
      paperWidth: 8.27,
      paperHeight: 11.69,
      marginTop: 0.5,
      marginBottom: 0.62,
      marginLeft: 0.58,
      marginRight: 0.58,
      scale: 1,
      displayHeaderFooter: true,
      headerTemplate: "<span></span>",
      footerTemplate: pie,
      preferCSSPageSize: false,
    };

    const variantes = [
      { ...base, generateDocumentOutline: true, generateTaggedPDF: true },
      { ...base, generateDocumentOutline: true },
      base,
    ];
    let resultado = null;
    let ultimoError = null;
    for (const v of variantes) {
      try {
        resultado = await cdp.enviar("Page.printToPDF", v, sessionId);
        break;
      } catch (e) {
        ultimoError = e;
      }
    }
    if (!resultado) throw ultimoError || new Error("printToPDF falló");

    fs.writeFileSync(pdf, Buffer.from(resultado.data, "base64"));
  } finally {
    try { ws.close(); } catch (e) { /* ignorar */ }
    try { hijo.kill(); } catch (e) { /* ignorar */ }
    spawnSync("taskkill", ["/PID", String(hijo.pid), "/T", "/F"], { stdio: "ignore" });
    setTimeout(() => {
      try { fs.rmSync(perfil, { recursive: true, force: true }); } catch (e) { /* ignorar */ }
    }, 1200);
  }
}

// ---------------------------------------------------------------------------
// Principal
// ---------------------------------------------------------------------------

const md = fs.readFileSync(opt.input, "utf8");
const { cuerpo, anclas: totalAnclas, rotos, faltan } = convertir(md);
const baseUrl = pathToFileURL(path.dirname(opt.input) + path.sep).href;
const html = paginaHtml(cuerpo, baseUrl);

const htmlTemporal = path.join(
  os.tmpdir(),
  `ec-manual-${process.pid}.html`,
);
fs.writeFileSync(htmlTemporal, html, "utf8");

const navegador = buscarNavegador(opt.browser);
console.log(`Convirtiendo ${path.relative(RAIZ, opt.input)} → ${path.relative(RAIZ, opt.output)}`);
console.log(`Navegador: ${navegador}`);

try {
  await imprimir(pathToFileURL(htmlTemporal).href, opt.output, navegador);
} finally {
  if (!opt.keepHtml) {
    try { fs.unlinkSync(htmlTemporal); } catch (e) { /* ignorar */ }
  } else {
    console.log(`HTML intermedio: ${htmlTemporal}`);
  }
}

const bytes = fs.statSync(opt.output).size;
const pdf = fs.readFileSync(opt.output);
const paginas = (pdf.toString("latin1").match(/\/Type\s*\/Page\b/g) || []).length;
const enlaces = (pdf.toString("latin1").match(/\/Subtype\s*\/Link\b/g) || []).length;
console.log(
  `PDF listo: ${(bytes / 1024).toFixed(0)} KB, ${paginas} páginas, ${enlaces} enlaces internos/externos`,
);
console.log(
  `Anclas generadas: ${totalAnclas}; enlaces rotos: ${rotos.length}; imágenes ausentes: ${faltan.length}`,
);
if (faltan.length) process.exitCode = 0;
