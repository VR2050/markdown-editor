<script setup lang="ts">
import { onMounted, onBeforeUnmount, ref, watch } from "vue";
import { EditorState, Text } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { defaultKeymap } from "@codemirror/commands";
import { history, historyKeymap, undo, redo } from "@codemirror/commands";
import { markdown } from "@codemirror/lang-markdown";
import {
  autocompletion,
  CompletionContext,
  acceptCompletion,
  snippet,
  startCompletion
} from "@codemirror/autocomplete";
import { useEditorState } from "../stores/editorState";

const editor = useEditorState();
let view: EditorView | null = null;
let debounceTimer: number | null = null;
let applyingExternalDoc = false;
const EDITOR_FONT_SIZE_KEY = "editor_font_size_px";
const EDITOR_COLLAPSED_KEY = "layout_editor_collapsed";
const PREVIEW_COLLAPSED_KEY = "layout_preview_collapsed";
const editorFontSize = ref<number>(14);
const editorCollapsed = ref(false);
const previewCollapsed = ref(false);

const MRU_KEY = "completion_mru";

function loadMru(): Record<string, number> {
  try {
    const raw = localStorage.getItem(MRU_KEY);
    return raw ? JSON.parse(raw) : {};
  } catch {
    return {};
  }
}

function saveMru(mru: Record<string, number>) {
  localStorage.setItem(MRU_KEY, JSON.stringify(mru));
}

function touchMru(label: string) {
  const mru = loadMru();
  mru[label] = (mru[label] ?? 0) + 1;
  saveMru(mru);
}

function debouncePreview(text: string) {
  if (debounceTimer) window.clearTimeout(debounceTimer);
  if (previewCollapsed.value) return;
  const len = text.length;
  const wait = len < 8_000 ? 180 : len < 30_000 ? 320 : 520;
  debounceTimer = window.setTimeout(async () => {
    await new Promise<void>((resolve) => {
      const idle = (window as any).requestIdleCallback as
        | ((cb: () => void, opts?: { timeout: number }) => number)
        | undefined;
      if (idle) {
        idle(() => resolve(), { timeout: 250 });
      } else {
        requestAnimationFrame(() => resolve());
      }
    });
    await editor.refreshPreviewFrom(text);
  }, wait);
}

function isInFence(doc: Text, pos: number) {
  const before = doc.sliceString(0, pos);
  const fences = before.match(/```/g);
  return (fences?.length ?? 0) % 2 === 1;
}

type Option = {
  label: string;
  type?: string;
  apply?: any;
  detail?: string;
  info?: string;
  boost?: number;
};

function withApply(label: string, text: string, detail?: string): Option {
  return {
    label,
    detail,
    apply: (view: EditorView, _completion: any, from: number, to: number) => {
      view.dispatch({ changes: { from, to, insert: text } });
      touchMru(label);
    }
  };
}

function withSnippet(label: string, template: string, detail?: string): Option {
  const applySnippet = snippet(template);
  return {
    label,
    detail,
    apply: (view: EditorView, completion: any, from: number, to: number) => {
      applySnippet(view, completion, from, to);
      touchMru(label);
    }
  };
}

function markdownSuggestions(prefix: string): Option[] {
  const pool = [
    withSnippet("heading 1", "# $1", "snippet"),
    withSnippet("heading 2", "## $1", "snippet"),
    withSnippet("heading 3", "### $1", "snippet"),
    withSnippet("bold", "**$1**", "snippet"),
    withSnippet("italic", "*$1*", "snippet"),
    withSnippet("link", "[$1]($2)", "snippet"),
    withSnippet("image", "![$1]($2)", "snippet"),
    withSnippet("blockquote", "> $1", "snippet"),
    withSnippet("code block", "```\n$0\n```", "snippet"),
    withSnippet("task list", "- [ ] $1", "snippet"),
    withSnippet("unordered list", "- $1", "snippet"),
    withSnippet("ordered list", "1. $1", "snippet"),
    withSnippet("table", "| Header | Header |\n| --- | --- |\n| Cell | Cell |", "snippet"),
    withApply("horizontal rule", "---\n", "keyword")
  ];

  if (!prefix) return pool;
  return pool.filter((item) => item.label.toLowerCase().startsWith(prefix.toLowerCase()));
}

function rankOptions(options: Option[]): Option[] {
  const mru = loadMru();
  return options
    .map((o) => ({
      ...o,
      boost: (o.boost ?? 0) + (mru[o.label] ?? 0) * 5
    }))
    .sort((a, b) => (b.boost ?? 0) - (a.boost ?? 0));
}

function completionSource(context: CompletionContext) {
  if (isInFence(context.state.doc, context.pos)) return null;

  const word = context.matchBefore(/[\w\-]+/);
  const prefix = word?.text ?? "";

  if (!context.explicit && (!word || word.from === word.to)) return null;

  const local = markdownSuggestions(prefix);

  return editor.requestCompletions(prefix).then((items) => {
    const remote = items.map((item) => ({ label: item.label, type: item.kind }));
    const options = rankOptions([...local, ...remote]);
    return {
      from: word ? word.from : context.pos,
      options
    };
  });
}

function shouldTriggerOnChar(doc: Text, pos: number, ch: string): boolean {
  if (!"#->".includes(ch)) return false;
  const line = doc.lineAt(pos);
  const before = doc.sliceString(line.from, pos);
  return before.trim() === ch;
}

function loadEditorFontSize() {
  const raw = localStorage.getItem(EDITOR_FONT_SIZE_KEY);
  const parsed = raw ? Number(raw) : NaN;
  editorFontSize.value = Number.isFinite(parsed) ? Math.min(22, Math.max(12, parsed)) : 14;
  document.documentElement.style.setProperty("--editor-font-size", `${editorFontSize.value}px`);
}

function setEditorFontSize(next: number) {
  editorFontSize.value = Math.min(22, Math.max(12, next));
  localStorage.setItem(EDITOR_FONT_SIZE_KEY, String(editorFontSize.value));
  document.documentElement.style.setProperty("--editor-font-size", `${editorFontSize.value}px`);
}

function increaseEditorFont() {
  setEditorFontSize(editorFontSize.value + 1);
}

function decreaseEditorFont() {
  setEditorFontSize(editorFontSize.value - 1);
}

function resetEditorFont() {
  setEditorFontSize(14);
}

function loadLayoutState() {
  editorCollapsed.value = localStorage.getItem(EDITOR_COLLAPSED_KEY) === "1";
  previewCollapsed.value = localStorage.getItem(PREVIEW_COLLAPSED_KEY) === "1";
  if (editorCollapsed.value && previewCollapsed.value) {
    previewCollapsed.value = false;
  }
}

function toggleEditorPane() {
  if (!editorCollapsed.value && previewCollapsed.value) {
    return;
  }
  editorCollapsed.value = !editorCollapsed.value;
}

function togglePreviewPane() {
  if (!previewCollapsed.value && editorCollapsed.value) {
    return;
  }
  previewCollapsed.value = !previewCollapsed.value;
}

onMounted(async () => {
  loadEditorFontSize();
  loadLayoutState();
  await editor.refreshPreview();

  const startState = EditorState.create({
    doc: editor.markdown.value,
    extensions: [
      history(),
      keymap.of([
        ...defaultKeymap,
        ...historyKeymap,
        { key: "Tab", run: acceptCompletion },
        { key: "Ctrl-Space", run: startCompletion },
        { key: "Mod-z", run: undo },
        { key: "Mod-y", run: redo },
        { key: "Mod-Shift-z", run: redo },
        { key: "Mod-=", run: () => { increaseEditorFont(); return true; } },
        { key: "Mod--", run: () => { decreaseEditorFont(); return true; } },
        { key: "Mod-s", run: () => { void editor.saveFile(); return true; } },
        { key: "Mod-Shift-s", run: () => { void editor.saveFileAs(editor.filePath.value || "untitled.md"); return true; } }
      ]),
      markdown(),
      autocompletion({ override: [completionSource] }),
      EditorView.domEventHandlers({
        paste: (event, view) => {
          const items = event.clipboardData?.items;
          const hasImage = !!items && Array.from(items).some((i) => i.type.startsWith("image/"));
          if (!hasImage) return false;
          event.preventDefault();
          void (async () => {
            const ok = await editor.tryPasteImage();
            if (ok) {
              const md = editor.markdown.value;
              view.dispatch({
                changes: { from: 0, to: view.state.doc.length, insert: md }
              });
            }
          })();
          return true;
        }
      }),
      EditorView.updateListener.of((update) => {
        if (update.docChanged) {
          if (applyingExternalDoc) {
            applyingExternalDoc = false;
            return;
          }
          const text = update.state.doc.toString();
          editor.markdown.value = text;
          debouncePreview(text);

          const tr = update.transactions[0];
          const changes = tr?.changes;
          if (changes && changes.inserted.length === 1) {
            const inserted = changes.inserted.toString();
            const pos = changes.to;
            if (view && shouldTriggerOnChar(update.state.doc, pos, inserted)) {
              startCompletion(view);
            }
          }
        }
      }),
      EditorView.theme({
        "&": { height: "100%" },
        ".cm-content": { fontFamily: "var(--font-mono)", fontSize: "var(--editor-font-size, 14px)" },
        ".cm-editor": { background: "transparent" },
        ".cm-scroller": { padding: "12px" }
      })
    ]
  });

  const parent = document.querySelector("#cm-editor");
  if (parent) {
    view = new EditorView({ state: startState, parent });
    editor.setEditorView(view);
    view.focus();
  }
});

onBeforeUnmount(() => {
  if (view) view.destroy();
  editor.setEditorView(null);
  if (debounceTimer) window.clearTimeout(debounceTimer);
});

watch(editorCollapsed, (next) => {
  localStorage.setItem(EDITOR_COLLAPSED_KEY, next ? "1" : "0");
});

watch(previewCollapsed, async (next) => {
  localStorage.setItem(PREVIEW_COLLAPSED_KEY, next ? "1" : "0");
  if (!next) {
    await editor.refreshPreview();
  }
});

watch(
  () => editor.markdown.value,
  (next) => {
    if (!view) return;
    const current = view.state.doc.toString();
    if (current === next) return;
    applyingExternalDoc = true;
    view.dispatch({
      changes: { from: 0, to: view.state.doc.length, insert: next },
    });
  }
);

async function pasteImage() {
  await editor.tryPasteImage();
}
</script>

<template>
  <section class="main">
    <div class="editor-head">
      <div class="panel-title">编辑器</div>
      <div class="row-actions">
        <button
          class="icon-button"
          :title="editorCollapsed ? '展开编辑区' : '收起编辑区'"
          @click="toggleEditorPane"
        >
          {{ editorCollapsed ? "＋" : "×" }}
        </button>
        <button
          class="icon-button"
          :title="previewCollapsed ? '展开预览区' : '收起预览区'"
          @click="togglePreviewPane"
        >
          {{ previewCollapsed ? "＋" : "×" }}
        </button>
      </div>
    </div>
    <div
      class="editor-grid"
      :class="{
        'editor-only': previewCollapsed,
        'preview-only': editorCollapsed
      }"
    >
      <div id="cm-editor" class="cm-host" v-show="!editorCollapsed"></div>
      <div class="preview" v-show="!previewCollapsed" v-html="editor.html.value"></div>
    </div>
    <div class="toolbar">
      <button class="button ghost" @click="pasteImage">粘贴图片</button>
      <div class="editor-font-tools">
        <button class="button ghost" title="减小字号 (Ctrl/Cmd -)" @click="decreaseEditorFont">A-</button>
        <button class="button ghost" title="恢复默认字号" @click="resetEditorFont">A</button>
        <button class="button ghost" title="增大字号 (Ctrl/Cmd +)" @click="increaseEditorFont">A+</button>
      </div>
      <div class="hint">快捷键：Ctrl/Cmd + K 命令面板，Ctrl/Cmd + S 保存</div>
    </div>
  </section>
</template>
