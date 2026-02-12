<script setup lang="ts">
import { computed, ref } from "vue";
import { useEditorState } from "../stores/editorState";

const editor = useEditorState();
const clientId = ref("");
const statusText = ref("");

const isAuthed = computed(() => editor.backend.authState.value === "authenticated");
const isPending = computed(() => editor.backend.authState.value === "pending");

async function start() {
  if (!clientId.value) {
    editor.backend.authState.value = "error";
    editor.backend.authError.value = "请先填写 GitHub Client ID";
    return;
  }
  try {
    statusText.value = "正在请求设备码并打开浏览器...";
    if (editor.backend.authState.value === "authenticated") {
      await editor.backend.checkToken();
      statusText.value = "已登录";
      return;
    }
    await editor.init(clientId.value.trim());
    const url = editor.backend.deviceInfo.value?.verification_uri_complete
      || editor.backend.deviceInfo.value?.verification_uri;
    if (url) {
      await editor.backend.openInBrowser(url);
    }
    statusText.value = "请在浏览器完成授权，正在等待结果...";
    await editor.completeLogin(clientId.value.trim());
    statusText.value = "登录成功";
  } catch (err: any) {
    editor.backend.authState.value = "error";
    editor.backend.authError.value = err?.toString?.() ?? "启动授权失败";
    statusText.value = "";
  }
}

async function finishLogin() {
  if (!clientId.value) return;
  if (editor.backend.authState.value === "pending") return;
  try {
    await editor.completeLogin(clientId.value.trim());
    statusText.value = "登录成功";
  } catch (err: any) {
    editor.backend.authState.value = "error";
    editor.backend.authError.value = err?.toString?.() ?? "授权确认失败";
    statusText.value = "";
  }
}

async function logout() {
  try {
    await editor.backend.logout();
    statusText.value = "已退出登录";
  } catch (err: any) {
    editor.backend.authError.value = err?.toString?.() ?? "退出登录失败";
  }
}

function openAuthorizePage() {
  const url = editor.backend.deviceInfo.value?.verification_uri_complete
    || editor.backend.deviceInfo.value?.verification_uri;
  if (!url) return;
  void editor.backend.openInBrowser(url);
}

async function copyUserCode() {
  const code = editor.backend.deviceInfo.value?.user_code;
  if (!code) return;
  try {
    await navigator.clipboard.writeText(code);
  } catch {
    editor.backend.authError.value = "复制验证码失败，请手动复制";
  }
}

async function copyAuthUrl() {
  const url = editor.backend.deviceInfo.value?.verification_uri_complete
    || editor.backend.deviceInfo.value?.verification_uri;
  if (!url) return;
  try {
    await navigator.clipboard.writeText(url);
  } catch {
    editor.backend.authError.value = "复制授权链接失败，请手动复制";
  }
}
</script>

<template>
  <section class="card panel-stack">
    <h3 class="panel-title">GitHub 登录</h3>
    <div class="field">
      <label>Client ID</label>
      <input v-model="clientId" placeholder="Ov23..." />
    </div>
    <div class="field">
      <button class="button" :disabled="isPending" @click="start">
        {{ isPending ? "授权处理中..." : "启动授权" }}
      </button>
    </div>
    <div v-if="editor.backend.deviceInfo" class="card section-card">
      <p>打开链接：{{ editor.backend.deviceInfo.verification_uri }}</p>
      <p>验证码：<strong>{{ editor.backend.deviceInfo.user_code }}</strong></p>
      <p v-if="editor.backend.deviceInfo.verification_uri_complete">
        一键链接：{{ editor.backend.deviceInfo.verification_uri_complete }}
      </p>
      <div class="field">
        <button class="button secondary" @click="openAuthorizePage">打开授权页面</button>
      </div>
      <div class="field row-actions">
        <button class="button secondary" @click="copyUserCode">复制验证码</button>
        <button class="button secondary" @click="copyAuthUrl">复制链接</button>
      </div>
      <button class="button secondary" :disabled="isPending" @click="finishLogin">手动重试确认</button>
    </div>
    <p v-if="isAuthed" class="badge">Authenticated</p>
    <p v-if="statusText" class="status success">{{ statusText }}</p>
    <div v-if="editor.backend.currentUser.value" class="card section-card user-card">
      <div class="user-row">
        <img
          :src="editor.backend.currentUser.value.avatar_url"
          alt="avatar"
          width="36"
          height="36"
          class="user-avatar"
        />
        <div>
          <div class="user-name">
            {{ editor.backend.currentUser.value.name || editor.backend.currentUser.value.login }}
          </div>
          <div class="user-login">
            @{{ editor.backend.currentUser.value.login }}
          </div>
        </div>
      </div>
      <div class="field">
        <button class="button secondary" @click="logout">退出登录</button>
      </div>
    </div>
    <p class="subtle-note">
      设备流不依赖回调地址；你配置的 callback URL 仅用于 OAuth 网页回调场景。
    </p>
    <p v-if="editor.backend.authError" class="status error">
      {{ editor.backend.authError }}
    </p>
    <p v-if="editor.backend.backendError" class="status error">
      {{ editor.backend.backendError }}
    </p>
  </section>
</template>
