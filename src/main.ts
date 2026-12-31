import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { Editor } from "./editor";
import { ask } from "./question";

interface MarkdownDocument {
  path: string;
  name: string;
  folder: string;
  source: string;
  format: { bom: boolean; crlf: boolean };
  version: string;
  html: string;
}

const element = (id: string) => document.getElementById(id)!;
const article = element("document");
const empty = element("empty");
const notice = element("notice");
const viewer = element("scroller");
const editorHost = element("editor");
const modeButton = element("mode");
const saveButton = element("save");

/** El documento abierto, tal como está en disco. */
let current: MarkdownDocument | null = null;
/** Se crea la primera vez que se edita, para no demorar la apertura. */
let editor: Editor | null = null;
let editing = false;
let dirty = false;
let saving: Promise<boolean> | null = null;

function showNotice(message: string) {
  notice.textContent = message;
  notice.hidden = false;
}

function updateStatus() {
  dirty = current !== null && editor !== null && editor.text !== current.source;
  element("unsaved").hidden = !dirty;
  saveButton.hidden = !dirty;
  modeButton.hidden = current === null;
  modeButton.textContent = editing ? "Ver" : "Editar";
  if (current) void getCurrentWindow().setTitle(`${dirty ? "● " : ""}${current.name} - Markup`);
}

// --- Ver ---

function scrollToFragment(fragment: string) {
  let id = fragment;
  try {
    id = decodeURIComponent(fragment);
  } catch {
    // Un "%" suelto no es un escape válido: se busca el texto tal cual.
  }
  article.querySelector(`[id="${CSS.escape(id)}"]`)?.scrollIntoView();
}

async function highlightCode() {
  const blocks = article.querySelectorAll<HTMLElement>("pre code[class*='language-']");
  if (blocks.length === 0) return;
  const { default: hljs } = await import("highlight.js/lib/common");
  for (const block of blocks) {
    const language = /language-(\S+)/.exec(block.className)?.[1];
    if (language && hljs.getLanguage(language)) hljs.highlightElement(block);
  }
}

function showHtml(html: string) {
  // Rust ya sanitizó este HTML (ver src-tauri/src/markdown.rs).
  article.innerHTML = html;
  void highlightCode();
}

function show(next: MarkdownDocument) {
  const scrollTop = current?.path === next.path ? viewer.scrollTop : 0;
  current = next;
  notice.hidden = true;
  empty.hidden = true;
  article.hidden = false;
  showHtml(next.html);
  viewer.scrollTop = scrollTop;
  if (editor) editor.text = next.source;
  element("file-name").textContent = next.name;
  element("file-folder").textContent = next.folder;
  updateStatus();
}

// --- Editar ---

const scrollRatio = (box: HTMLElement) =>
  box.scrollTop / Math.max(1, box.scrollHeight - box.clientHeight);

function setScrollRatio(box: HTMLElement, ratio: number) {
  box.scrollTop = ratio * (box.scrollHeight - box.clientHeight);
}

async function toggleMode() {
  if (!current) return;
  const { path } = current;
  if (editing && editor) {
    const ratio = scrollRatio(editor.scroller);
    const html = await invoke<string>("render_document", { path, source: editor.text });
    if (current.path !== path) return;
    showHtml(html);
    editing = false;
    editorHost.hidden = true;
    viewer.hidden = false;
    setScrollRatio(viewer, ratio);
    viewer.focus();
  } else {
    const ratio = scrollRatio(viewer);
    const { createEditor } = await import("./editor");
    if (!editor) {
      editor = createEditor(editorHost, updateStatus);
      editor.text = current.source;
    }
    editing = true;
    viewer.hidden = true;
    editorHost.hidden = false;
    const { scroller } = editor;
    requestAnimationFrame(() => setScrollRatio(scroller, ratio));
    editor.focus();
  }
  updateStatus();
}

// --- Guardar ---

async function writeToDisk(): Promise<boolean> {
  if (!current || !editor || !dirty) return true;
  const target = current;
  const source = editor.text;
  const write = (expected: string | null) =>
    invoke<string | null>("save_document", {
      path: target.path,
      source,
      format: target.format,
      expected,
    });
  try {
    let version = await write(target.version);
    if (version === null) {
      const choice = await ask(
        `Otro programa cambió ${target.name}`,
        "Si lo sobrescribís, se pierden los cambios que hizo ese programa.",
        { overwrite: "Sobrescribir", cancel: "Cancelar" },
      );
      if (choice !== "overwrite") return false;
      version = await write(null);
    }
    target.source = source;
    target.version = version!;
    notice.hidden = true;
    return true;
  } catch (error) {
    showNotice(String(error));
    return false;
  } finally {
    updateStatus();
  }
}

/** Guarda de a una vez: dos escrituras simultáneas parecerían un cambio de otro programa. */
function save(): Promise<boolean> {
  saving ??= writeToDisk().finally(() => (saving = null));
  return saving;
}

/** Pregunta qué hacer con los cambios sin guardar. `true` si se puede dejar el documento. */
async function canLeave(): Promise<boolean> {
  if (saving) await saving;
  if (!dirty || !current) return true;
  const choice = await ask(
    `¿Guardar los cambios en ${current.name}?`,
    "Si no los guardás, se pierden.",
    { save: "Guardar", discard: "No guardar", cancel: "Cancelar" },
  );
  // Si se siguió escribiendo durante el guardado, todavía hay cambios que cuidar.
  if (choice === "save") return (await save()) && !dirty;
  return choice === "discard";
}

// --- Abrir ---

/** Ejecuta un comando de Rust que puede devolver un documento para mostrar. */
async function load(command: string, args?: Record<string, unknown>) {
  try {
    const next = await invoke<MarkdownDocument | null>(command, args);
    if (!next) return null;
    const wasDirty = dirty;
    if (!(await canLeave())) return null;
    // Se acaba de guardar este mismo archivo: `next` es anterior a ese guardado.
    if (wasDirty && !dirty && current?.path === next.path) return current;
    show(next);
    return next;
  } catch (error) {
    showNotice(String(error));
    return null;
  }
}

async function followLink(event: MouseEvent) {
  const link = (event.target as Element).closest("a");
  if (!link) return;
  event.preventDefault();
  const href = link.getAttribute("href");
  if (!href || !current || event.button > 1) return;
  if (href.startsWith("#")) {
    scrollToFragment(href.slice(1));
    return;
  }
  const next = await load("follow_link", { from: current.path, href });
  const fragment = href.split("#")[1];
  if (next && fragment) scrollToFragment(fragment);
}

const shortcuts: Record<string, () => unknown> = {
  "ctrl+o": () => load("pick_document"),
  "ctrl+e": toggleMode,
  "ctrl+s": save,
  "ctrl+r": reload,
  f5: reload,
};

function reload() {
  if (current) void load("open_document", { path: current.path });
}

article.addEventListener("click", followLink);
article.addEventListener("auxclick", followLink);
element("open").addEventListener("click", () => load("pick_document"));
modeButton.addEventListener("click", toggleMode);
saveButton.addEventListener("click", save);

window.addEventListener("keydown", (event) => {
  if (event.altKey || event.shiftKey) return;
  const action = shortcuts[`${event.ctrlKey ? "ctrl+" : ""}${event.key.toLowerCase()}`];
  if (!action) return;
  event.preventDefault();
  if (!event.repeat && !document.querySelector("dialog[open]")) action();
});

void getCurrentWebview().onDragDropEvent(({ payload }) => {
  if (payload.type === "drop" && payload.paths[0]) {
    void load("open_document", { path: payload.paths[0] });
  }
});

void getCurrentWindow().onCloseRequested(async (event) => {
  if (!(await canLeave())) event.preventDefault();
});

// La ventana arranca oculta para que no se vea un destello en blanco.
try {
  await load("initial_document");
  empty.hidden = current !== null;
} finally {
  await getCurrentWindow().show();
  viewer.focus();
}
