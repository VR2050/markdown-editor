<script setup lang="ts">
import { useEditorState } from "../stores/editorState";

const editor = useEditorState();
</script>

<template>
  <section class="card">
    <h3 class="panel-title">写作统计</h3>
    <div class="stats">
      <div class="stat">
        <div class="stat-label">字数</div>
        <div class="stat-value">{{ editor.stats.value.words }}</div>
      </div>
      <div class="stat">
        <div class="stat-label">段落</div>
        <div class="stat-value">{{ editor.stats.value.paragraphs }}</div>
      </div>
      <div class="stat">
        <div class="stat-label">阅读时间</div>
        <div class="stat-value">{{ editor.stats.value.readTime }} min</div>
      </div>
    </div>
  </section>
</template>
