<script setup lang="ts">
import { computed, ref } from "vue";
import { useEditorState } from "../stores/editorState";

const editor = useEditorState();
const query = ref("");
const collapsed = ref(false);

const filtered = computed(() => {
  const q = query.value.toLowerCase().trim();
  if (!q) return editor.outline.value;
  return editor.outline.value.filter((i) => i.text.toLowerCase().includes(q));
});

function toggle() {
  collapsed.value = !collapsed.value;
}

function jump(line: number) {
  editor.jumpToLine(line);
}
</script>

<template>
  <section class="card">
    <div class="outline-header">
      <h3 class="panel-title">大纲</h3>
      <button class="button ghost" @click="toggle">
        {{ collapsed ? "展开" : "折叠" }}
      </button>
    </div>
    <input v-model="query" class="outline-search" placeholder="搜索标题" />
    <div v-if="collapsed" class="hint">已折叠</div>
    <ul v-else-if="filtered.length" class="outline-list">
      <li v-for="item in filtered" :key="item.id" :style="{ marginLeft: `${(item.level - 1) * 10}px` }">
        <button class="outline-item" @click="jump(item.line)">
          {{ item.text }}
        </button>
      </li>
    </ul>
    <div v-else class="hint">暂无标题</div>
  </section>
</template>
