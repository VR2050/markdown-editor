<script setup lang="ts">
import { computed, onMounted, onBeforeUnmount, ref } from "vue";
import { useEditorState } from "../stores/editorState";

const editor = useEditorState();
const open = ref(false);
const query = ref("");
const selected = ref(0);

const commands = computed(() => {
  const items = [
    { id: "save", label: "保存", run: () => editor.saveFile() },
    { id: "paste-image", label: "插入图片", run: () => editor.tryPasteImage() },
    { id: "theme-dark", label: "主题：GitHub Dark", run: () => editor.setTheme("github-dark") },
    { id: "theme-light", label: "主题：GitHub Light", run: () => editor.setTheme("github-light") },
    { id: "theme-solar", label: "主题：Solarized", run: () => editor.setTheme("solarized") },
    { id: "theme-anime", label: "主题：二次元", run: () => editor.setTheme("anime") },
    { id: "theme-bocchi", label: "主题：孤独摇滚风", run: () => editor.setTheme("bocchi-rock") },
    { id: "toggle-theme", label: "切换主题", run: () => editor.toggleTheme() }
  ];
  const q = query.value.toLowerCase();
  return items.filter((i) => i.label.toLowerCase().includes(q));
});

function openPalette() {
  open.value = true;
  query.value = "";
  selected.value = 0;
}

function closePalette() {
  open.value = false;
}

function runSelected() {
  const cmd = commands.value[selected.value];
  if (!cmd) return;
  cmd.run();
  closePalette();
}

function onKey(e: KeyboardEvent) {
  if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
    e.preventDefault();
    open.value ? closePalette() : openPalette();
  }
  if (!open.value) return;
  if (e.key === "Escape") {
    e.preventDefault();
    closePalette();
  }
  if (e.key === "ArrowDown") {
    e.preventDefault();
    selected.value = Math.min(selected.value + 1, commands.value.length - 1);
  }
  if (e.key === "ArrowUp") {
    e.preventDefault();
    selected.value = Math.max(selected.value - 1, 0);
  }
  if (e.key === "Enter") {
    e.preventDefault();
    runSelected();
  }
}

onMounted(() => window.addEventListener("keydown", onKey));
onBeforeUnmount(() => window.removeEventListener("keydown", onKey));
</script>

<template>
  <div v-if="open" class="palette-backdrop" @click="closePalette">
    <div class="palette" @click.stop>
      <input
        v-model="query"
        class="palette-input"
        placeholder="输入命令..."
        autofocus
      />
      <ul class="palette-list">
        <li
          v-for="(cmd, index) in commands"
          :key="cmd.id"
          :class="['palette-item', index === selected ? 'active' : '']"
          @click="cmd.run(); closePalette()"
        >
          {{ cmd.label }}
        </li>
      </ul>
    </div>
  </div>
</template>
