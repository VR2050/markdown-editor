<script setup lang="ts">
import { ref } from "vue";
import { useEditorState } from "../stores/editorState";

const editor = useEditorState();
const prefix = ref("");
const items = ref<{ label: string; kind: string }[]>([]);

async function search() {
  items.value = await editor.requestCompletions(prefix.value);
}
</script>

<template>
  <section class="card panel-stack">
    <h3 class="panel-title">补全测试</h3>
    <div class="field">
      <label>Workspace</label>
      <input v-model="editor.workspace.value" placeholder="/path/to/workspace" />
    </div>
    <div class="field">
      <label>前缀</label>
      <input v-model="prefix" placeholder="输入前缀" />
    </div>
    <button class="button ghost" @click="search">查询</button>
    <ul v-if="items.length" class="list-box completion-list">
      <li v-for="item in items" :key="item.label">{{ item.label }}</li>
    </ul>
  </section>
</template>
