<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useEditorState } from "../stores/editorState";

const editor = useEditorState();
const repoName = ref("");
const repoDesc = ref("");
const repoPrivate = ref(false);
const repoInfo = ref<{ full_name: string; clone_url: string } | null>(null);
const cloneUrl = ref("");
const clonePath = ref("");
const status = ref<string | null>(null);
const isAuthed = computed(() => editor.backend.authState.value === "authenticated");

watch(
  () => editor.backend.authState.value,
  (state) => {
    if (state === "authenticated") status.value = null;
  }
);

async function syncNow() {
  status.value = null;
  if (!isAuthed.value) {
    status.value = "请先完成 GitHub 登录";
    return;
  }
  try {
    await editor.syncNow();
    status.value = "同步成功";
  } catch (err: any) {
    status.value = err?.toString?.() ?? "同步失败";
  }
}

async function createRepo() {
  status.value = null;
  if (!isAuthed.value) {
    status.value = "请先完成 GitHub 登录";
    return;
  }
  if (!repoName.value.trim()) {
    status.value = "请输入仓库名称";
    return;
  }
  try {
    const info = await editor.backend.createRepo(
      repoName.value.trim(),
      repoDesc.value.trim() || undefined,
      repoPrivate.value,
      true
    );
    repoInfo.value = { full_name: info.full_name, clone_url: info.clone_url };
    cloneUrl.value = info.clone_url;
    status.value = `已创建：${info.full_name}`;
  } catch (err: any) {
    status.value = err?.toString?.() ?? "创建仓库失败";
  }
}

async function cloneRepo() {
  status.value = null;
  if (!isAuthed.value) {
    status.value = "请先完成 GitHub 登录";
    return;
  }
  if (!cloneUrl.value.trim() || !clonePath.value.trim()) {
    status.value = "请填写 Clone URL 和本地路径";
    return;
  }
  try {
    await editor.backend.cloneRepo(cloneUrl.value.trim(), clonePath.value.trim());
    editor.repoPath.value = clonePath.value.trim();
    status.value = "克隆完成并已设置仓库路径";
  } catch (err: any) {
    status.value = err?.toString?.() ?? "克隆失败";
  }
}
</script>

<template>
  <section class="card panel-stack">
    <h3 class="panel-title">Git 同步</h3>
    <div class="field">
      <label>仓库路径</label>
      <input v-model="editor.repoPath.value" placeholder="/path/to/repo" />
    </div>
    <div class="field">
      <label>GitHub Token</label>
      <input v-model="editor.githubToken.value" placeholder="可选：手动覆盖 token" />
    </div>
    <div class="field">
      <label>
        <input type="checkbox" v-model="editor.autoSyncEnabled.value" />
        自动同步
      </label>
    </div>
    <button class="button ghost" :disabled="!isAuthed" @click="syncNow">立即同步</button>
    <hr class="section-divider" />
    <h4 class="panel-title">创建仓库</h4>
    <div class="field">
      <label>仓库名称</label>
      <input v-model="repoName" placeholder="my-markdown-notes" />
    </div>
    <div class="field">
      <label>描述</label>
      <input v-model="repoDesc" placeholder="可选" />
    </div>
    <div class="field">
      <label>
        <input type="checkbox" v-model="repoPrivate" />
        私有仓库
      </label>
    </div>
    <button class="button ghost" :disabled="!isAuthed" @click="createRepo">创建仓库</button>
    <div v-if="repoInfo" class="section-block">
      <div>仓库：{{ repoInfo.full_name }}</div>
      <div>Clone URL：{{ repoInfo.clone_url }}</div>
    </div>
    <hr class="section-divider" />
    <h4 class="panel-title">克隆到本地</h4>
    <div class="field">
      <label>Clone URL</label>
      <input v-model="cloneUrl" placeholder="https://github.com/user/repo.git" />
    </div>
    <div class="field">
      <label>本地路径</label>
      <input v-model="clonePath" placeholder="/path/to/repo" />
    </div>
    <button class="button ghost" :disabled="!isAuthed" @click="cloneRepo">克隆并设置路径</button>
    <p v-if="status" class="status">{{ status }}</p>
  </section>
</template>
