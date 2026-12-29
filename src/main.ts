import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";

interface MarkdownDocument {
  path: string;
  name: string;
  folder: string;
  html: string;
}

const element = (id: string) => document.getElementById(id)!;
const article = element("document");
const empty = element("empty");
const notice = element("notice");
const scroller = element("scroller");

let current: MarkdownDocument | null = null;

function showNotice(message: string) {
  notice.textContent = message;
  notice.hidden = false;
}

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

function show(next: MarkdownDocument) {
  const isReload = current?.path === next.path;
  const scrollTop = isReload ? scroller.scrollTop : 0;
  current = next;
  notice.hidden = true;
  empty.hidden = true;
  article.hidden = false;
  // Rust ya sanitizó este HTML (ver src-tauri/src/markdown.rs).
  article.innerHTML = next.html;
  scroller.scrollTop = scrollTop;
  element("file-name").textContent = next.name;
  element("file-folder").textContent = next.folder;
  void getCurrentWindow().setTitle(`${next.name} - Markup`);
  void highlightCode();
}

/** Ejecuta un comando de Rust que puede devolver un documento para mostrar. */
async function load(command: string, args?: Record<string, unknown>) {
  try {
    const next = await invoke<MarkdownDocument | null>(command, args);
    if (next) show(next);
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

article.addEventListener("click", followLink);
article.addEventListener("auxclick", followLink);
element("open").addEventListener("click", () => load("pick_document"));

window.addEventListener("keydown", (event) => {
  const key = event.key.toLowerCase();
  if (event.ctrlKey && key === "o") {
    event.preventDefault();
    void load("pick_document");
  } else if (key === "f5" || (event.ctrlKey && key === "r")) {
    event.preventDefault();
    if (current) void load("open_document", { path: current.path });
  }
});

void getCurrentWebview().onDragDropEvent(({ payload }) => {
  if (payload.type === "drop" && payload.paths[0]) {
    void load("open_document", { path: payload.paths[0] });
  }
});

// La ventana arranca oculta para que no se vea un destello en blanco.
try {
  await load("initial_document");
  empty.hidden = current !== null;
} finally {
  await getCurrentWindow().show();
  scroller.focus();
}
