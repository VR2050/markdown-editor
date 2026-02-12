<script setup lang="ts">
import { ref } from "vue";
import { useEditorState } from "../stores/editorState";

const editor = useEditorState();
const newPath = ref("");
const status = ref<string | null>(null);
const dirPath = ref("");
const markdownOnly = ref(true);
const dirFiles = ref<string[]>([]);

async function openPath() {
  status.value = null;
  if (!newPath.value) {
    status.value = "请先输入文件路径";
    return;
  }
  try {
    await editor.openFile(newPath.value.trim());
    status.value = "文件已打开";
  } catch (err: any) {
    status.value = err?.toString?.() ?? "打开失败";
  }
}

async function saveAs() {
  status.value = null;
  if (!newPath.value) {
    status.value = "请先输入文件路径";
    return;
  }
  try {
    await editor.saveFileAs(newPath.value.trim());
    status.value = "保存成功";
  } catch (err: any) {
    status.value = err?.toString?.() ?? "保存失败";
  }
}

async function openRecent(path: string) {
  status.value = null;
  try {
    await editor.openFile(path);
    newPath.value = path;
    status.value = "文件已打开";
  } catch (err: any) {
    status.value = err?.toString?.() ?? "打开失败";
  }
}

async function removeRecent(path: string) {
  status.value = null;
  try {
    editor.recentFiles.value = await editor.backend.removeRecentFile(path);
    status.value = "已删除记录";
  } catch (err: any) {
    status.value = err?.toString?.() ?? "删除记录失败";
  }
}

async function clearRecent() {
  status.value = null;
  try {
    editor.recentFiles.value = await editor.backend.clearRecentFiles();
    status.value = "最近文件记录已清空";
  } catch (err: any) {
    status.value = err?.toString?.() ?? "清空记录失败";
  }
}

async function scanDir() {
  status.value = null;
  if (!dirPath.value.trim()) {
    status.value = "请先输入目录路径";
    return;
  }
  try {
    dirFiles.value = await editor.backend.listFilesInDir(
      dirPath.value.trim(),
      markdownOnly.value,
      300
    );
    status.value = `已加载 ${dirFiles.value.length} 个文件`;
  } catch (err: any) {
    status.value = err?.toString?.() ?? "读取目录失败";
  }
}
</script>

<template>
  <section class="card panel-stack">
    <h3 class="panel-title">文件</h3>
    <div class="field">
      <label>当前文件</label>
      <input v-model="editor.filePath.value" placeholder="/path/to/file.md" />
    </div>
    <div class="field">
      <label>操作路径</label>
      <input v-model="newPath" placeholder="/path/to/file.md" />
    </div>
    <div class="field">
      <label>目录路径</label>
      <input v-model="dirPath" placeholder="/path/to/dir" />
      <label>
        <input type="checkbox" v-model="markdownOnly" />
        仅显示 Markdown/TXT
      </label>
      <button class="button ghost" @click="scanDir">读取目录文件列表</button>
    </div>
    <div class="row-actions wrap">
      <button class="button ghost" @click="openPath">打开</button>
      <button class="button" @click="editor.saveFile">保存</button>
      <button class="button secondary" @click="saveAs">另存为</button>
    </div>
    <p v-if="status" class="status">{{ status }}</p>
    <div v-if="dirFiles.length" class="section-block">
      <div class="badge">Directory Files</div>
      <ul class="list-box file-list">
        <li v-for="path in dirFiles" :key="`dir-${path}`">
          <button class="button ghost file-open-btn" @click="openRecent(path)">
            {{ path }}
          </button>
        </li>
      </ul>
    </div>
    <div v-if="editor.recentFiles.value.length" class="section-block">
      <div class="section-head">
        <div class="badge">Recent</div>
        <button class="button ghost" @click="clearRecent">清空记录</button>
      </div>
      <ul class="list-box file-list">
        <li v-for="path in editor.recentFiles.value" :key="path">
          <div class="file-row">
            <button class="button ghost file-open-btn" @click="openRecent(path)">
              {{ path }}
            </button>
            <button class="icon-button" title="删除这条记录" aria-label="删除这条记录" @click="removeRecent(path)">×</button>
          </div>
        </li>
      </ul>
    </div>
  </section>
</template>
