import { onMounted, ref, watch } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import { useTauriBackend } from "../composables/useTauriBackend";
import { EditorView } from "@codemirror/view";

let state: ReturnType<typeof createState> | null = null;

type AssetsMap = Record<string, { abs: string; data: string }>;

type OutlineItem = {
  id: string;
  level: number;
  text: string;
  line: number;
};

type Stats = {
  words: number;
  paragraphs: number;
  readTime: number;
};

const THEMES = ["github-dark", "github-light", "solarized", "anime", "bocchi-rock"] as const;

type Theme = (typeof THEMES)[number];

function createState() {
  const backend = useTauriBackend();
  const repoPath = ref<string>("");
  const workspace = ref<string>("");
  const autoSyncEnabled = ref(false);
  const githubToken = ref<string>("");
  const markdown = ref<string>("# Markdown Editor\n\nStart typing...");
  const html = ref<string>("");
  const filePath = ref<string>("");
  const recentFiles = ref<string[]>([]);
  const assetsMap = ref<AssetsMap>({});
  const outline = ref<OutlineItem[]>([]);
  const stats = ref<Stats>({ words: 0, paragraphs: 0, readTime: 0 });
  const theme = ref<Theme>("github-dark");
  const editorView = ref<EditorView | null>(null);
  let previewRequestSeq = 0;
  let lastPreviewInput = "";

  watch(
    () => autoSyncEnabled.value,
    async (enabled) => {
      if (enabled && repoPath.value) {
        await backend.startAutoSync(repoPath.value, "theirs", githubToken.value || undefined);
      } else {
        await backend.stopAutoSync();
      }
    }
  );

  async function initAuth(clientId: string) {
    await backend.checkToken();
    if (backend.authState.value === "unauthenticated") {
      await backend.startDeviceFlow(clientId, "repo");
    }
  }

  async function completeLogin(clientId: string) {
    await backend.pollDeviceFlow(clientId, 600);
  }

  function patchLocalImageSrc(htmlText: string) {
    let output = htmlText;
    for (const [rel, info] of Object.entries(assetsMap.value)) {
      const fileSrc = info.data || convertFileSrc(info.abs);
      output = output.replaceAll(`src=\"${rel}\"`, `src=\"${fileSrc}\"`);
      output = output.replaceAll(`src='${rel}'`, `src='${fileSrc}'`);
    }
    return output;
  }

  function dirname(path: string): string {
    const normalized = path.replace(/\\/g, "/");
    const idx = normalized.lastIndexOf("/");
    if (idx <= 0) return "";
    return normalized.slice(0, idx);
  }

  function extractOutline(text: string) {
    const lines = text.split("\n");
    const items: OutlineItem[] = [];
    for (let i = 0; i < lines.length; i++) {
      const line = lines[i];
      const m = /^(#{1,6})\s+(.*)$/.exec(line);
      if (m) {
        items.push({
          id: `${i}-${m[2]}`,
          level: m[1].length,
          text: m[2].trim(),
          line: i + 1
        });
      }
    }
    outline.value = items;
  }

  function calcStats(text: string) {
    const paragraphs = text.split(/\n\s*\n/).filter((p) => p.trim().length > 0).length;
    const cjk = text.match(/[\u4e00-\u9fff]/g)?.length ?? 0;
    const words = text
      .replace(/[^\p{L}\p{N}\s]/gu, " ")
      .trim()
      .split(/\s+/)
      .filter(Boolean).length;
    const total = words + cjk;
    const readTime = Math.max(1, Math.ceil(total / 200));
    stats.value = { words: total, paragraphs, readTime };
  }

  async function refreshPreview() {
    await refreshPreviewFrom(markdown.value);
  }

  async function refreshPreviewFrom(text: string) {
    if (text === lastPreviewInput) return;
    const requestId = ++previewRequestSeq;
    const raw = await backend.parseMarkdown(text);
    if (requestId !== previewRequestSeq) return;
    const patched = patchLocalImageSrc(raw);
    html.value = patched;
    lastPreviewInput = text;
    extractOutline(text);
    calcStats(text);
  }

  async function tryPasteImage(): Promise<boolean> {
    const baseDir = filePath.value ? dirname(filePath.value) : (repoPath.value || "");
    const payload = await backend.processClipboardImage("assets", baseDir || undefined);
    if (!payload) return false;
    assetsMap.value[payload.rel_path] = {
      abs: payload.abs_path,
      data: payload.data_url
    };
    markdown.value += `\n${payload.markdown}\n`;
    await refreshPreview();
    return true;
  }

  async function requestCompletions(prefix: string) {
    if (!workspace.value) return [];
    return backend.getCompletions(workspace.value, prefix, 50);
  }

  async function openFile(path: string) {
    const content = await backend.openFile(path);
    markdown.value = content;
    filePath.value = path;
    recentFiles.value = await backend.listRecentFiles();
    await refreshPreview();
  }

  async function saveFile() {
    if (!filePath.value) return;
    await backend.saveFile(filePath.value, markdown.value);
    recentFiles.value = await backend.listRecentFiles();
  }

  async function saveFileAs(path: string) {
    await backend.saveFile(path, markdown.value);
    filePath.value = path;
    recentFiles.value = await backend.listRecentFiles();
  }

  async function syncNow() {
    if (!repoPath.value) return;
    await backend.syncNow(repoPath.value, "theirs", githubToken.value || undefined);
  }

  async function setTheme(next: Theme) {
    theme.value = next;
    document.documentElement.dataset.theme = next;
    await backend.setTheme(next);
  }

  async function loadTheme() {
    const stored = await backend.getTheme();
    if (stored && (THEMES as readonly string[]).includes(stored)) {
      theme.value = stored as Theme;
    }
    document.documentElement.dataset.theme = theme.value;
  }

  async function toggleTheme() {
    const idx = THEMES.indexOf(theme.value);
    await setTheme(THEMES[(idx + 1) % THEMES.length]);
  }

  function setEditorView(view: EditorView | null) {
    editorView.value = view;
  }

  function jumpToLine(line: number) {
    const view = editorView.value;
    if (!view) return;
    const lineInfo = view.state.doc.line(line);
    view.dispatch({ selection: { anchor: lineInfo.from }, scrollIntoView: true });
    view.focus();
  }

  onMounted(async () => {
    recentFiles.value = await backend.listRecentFiles();
    await loadTheme();
    await refreshPreview();
    await backend.checkToken();
  });

  return {
    backend,
    repoPath,
    workspace,
    autoSyncEnabled,
    githubToken,
    markdown,
    html,
    filePath,
    recentFiles,
    assetsMap,
    outline,
    stats,
    theme,
    refreshPreview,
    refreshPreviewFrom,
    tryPasteImage,
    requestCompletions,
    openFile,
    saveFile,
    saveFileAs,
    syncNow,
    setTheme,
    toggleTheme,
    setEditorView,
    jumpToLine,
    init: initAuth,
    completeLogin,
  };
}

export function useEditorState() {
  if (!state) state = createState();
  return state;
}
