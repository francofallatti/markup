import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { markdown, markdownLanguage } from "@codemirror/lang-markdown";
import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import { highlightSelectionMatches, search, searchKeymap } from "@codemirror/search";
import { EditorState } from "@codemirror/state";
import { drawSelection, EditorView, keymap } from "@codemirror/view";
import { tags } from "@lezer/highlight";

const theme = EditorView.theme({
  "&": { height: "100%", color: "var(--ink)", backgroundColor: "var(--paper)" },
  "&.cm-focused": { outline: "none" },
  ".cm-scroller": { fontFamily: "var(--mono)", fontSize: "0.9375rem", lineHeight: "1.65" },
  ".cm-content": {
    maxWidth: "54rem",
    margin: "0 auto",
    padding: "2.5rem 1.5rem 6rem",
    caretColor: "var(--accent)",
  },
  ".cm-cursor": { borderLeftColor: "var(--accent)", borderLeftWidth: "2px" },
  ".cm-selectionBackground, &.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground":
    { backgroundColor: "color-mix(in srgb, var(--accent) 28%, transparent)" },
  ".cm-panels": {
    backgroundColor: "var(--raised)",
    color: "var(--ink)",
    fontFamily: "var(--ui)",
    borderColor: "var(--line)",
  },
  ".cm-textfield, .cm-button": {
    backgroundColor: "var(--paper)",
    backgroundImage: "none",
    color: "var(--ink)",
    border: "1px solid var(--line)",
    borderRadius: "4px",
  },
  ".cm-searchMatch": { backgroundColor: "color-mix(in srgb, var(--warning) 30%, transparent)" },
  ".cm-searchMatch-selected": { outline: "2px solid var(--warning)" },
});

const highlighting = HighlightStyle.define([
  { tag: tags.heading, color: "var(--accent)", fontWeight: "700" },
  { tag: tags.strong, fontWeight: "700" },
  { tag: tags.emphasis, fontStyle: "italic" },
  { tag: tags.strikethrough, textDecoration: "line-through" },
  { tag: [tags.link, tags.url], color: "var(--accent)" },
  { tag: tags.monospace, color: "var(--code-string)" },
  { tag: [tags.quote, tags.processingInstruction, tags.contentSeparator, tags.meta], color: "var(--muted)" },
]);

const spanish = EditorState.phrases.of({
  Find: "Buscar",
  Replace: "Reemplazar",
  next: "siguiente",
  previous: "anterior",
  all: "todos",
  "match case": "mayúsculas",
  "by word": "palabra entera",
  regexp: "regex",
  replace: "reemplazar",
  "replace all": "reemplazar todos",
  close: "cerrar",
});

export function createEditor(host: HTMLElement, onChange: () => void) {
  // En un shadow root CodeMirror no inserta etiquetas <style>, que la CSP bloquea.
  const root = host.attachShadow({ mode: "open" });
  const extensions = [
    history(),
    drawSelection(),
    search({ top: true }),
    highlightSelectionMatches(),
    markdown({ base: markdownLanguage }),
    syntaxHighlighting(highlighting),
    EditorView.lineWrapping,
    EditorView.contentAttributes.of({ "aria-label": "Código Markdown" }),
    EditorView.updateListener.of((update) => update.docChanged && onChange()),
    keymap.of([...defaultKeymap, ...historyKeymap, ...searchKeymap, indentWithTab]),
    spanish,
    theme,
  ];
  const view = new EditorView({ parent: root, root });

  return {
    get text() {
      return view.state.doc.toString();
    },
    /** Reemplaza el contenido y olvida el historial de deshacer. */
    set text(doc: string) {
      view.setState(EditorState.create({ doc, extensions }));
    },
    get scroller() {
      return view.scrollDOM;
    },
    focus: () => view.focus(),
  };
}

export type Editor = ReturnType<typeof createEditor>;
