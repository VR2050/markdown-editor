<script setup lang="ts">
import { defineAsyncComponent, onMounted, ref, watch } from "vue";

const CommandPalette = defineAsyncComponent(() => import("./components/CommandPalette.vue"));
const SyncPanel = defineAsyncComponent(() => import("./components/SyncPanel.vue"));
const CompletionPanel = defineAsyncComponent(() => import("./components/CompletionPanel.vue"));
const EditorPane = defineAsyncComponent(() => import("./components/EditorPane.vue"));
const FilePanel = defineAsyncComponent(() => import("./components/FilePanel.vue"));
const AuthPanel = defineAsyncComponent(() => import("./components/AuthPanel.vue"));
const OutlinePanel = defineAsyncComponent(() => import("./components/OutlinePanel.vue"));
const StatsPanel = defineAsyncComponent(() => import("./components/StatsPanel.vue"));

const SIDEBAR_COLLAPSED_KEY = "layout_sidebar_collapsed";
const sidebarCollapsed = ref(false);

onMounted(() => {
  sidebarCollapsed.value = localStorage.getItem(SIDEBAR_COLLAPSED_KEY) === "1";
});

watch(sidebarCollapsed, (next) => {
  localStorage.setItem(SIDEBAR_COLLAPSED_KEY, next ? "1" : "0");
});
</script>

<template>
  <div class="app-frame">
    <header class="app-header card">
      <div>
        <h1 class="app-title">Markdown Editor</h1>
        <p class="app-subtitle">本地写作、GitHub 同步、智能补全一体化工作台</p>
      </div>
      <div class="header-actions">
        <button
          class="button ghost compact"
          @click="sidebarCollapsed = !sidebarCollapsed"
          :title="sidebarCollapsed ? '展开左侧工具栏' : '收起左侧工具栏'"
        >
          {{ sidebarCollapsed ? "展开工具栏" : "收起工具栏" }}
        </button>
        <div class="badge">Tauri + Vue</div>
      </div>
    </header>

    <div class="app-shell" :class="{ 'sidebar-collapsed': sidebarCollapsed }">
      <aside class="sidebar" v-show="!sidebarCollapsed">
        <div class="sidebar-intro card">
          <div class="panel-title">工作区</div>
          <p>先登录，再选择仓库路径，最后开始编辑与同步。</p>
        </div>

        <div class="sidebar-scroll">
          <FilePanel />
          <AuthPanel />
          <SyncPanel />
          <OutlinePanel />
          <StatsPanel />
          <CompletionPanel />
        </div>
      </aside>
      <EditorPane />
    </div>

    <div class="footer">Powered by Tauri + Vue</div>
  </div>
  <CommandPalette />
</template>
