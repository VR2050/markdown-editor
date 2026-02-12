import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";

export type CompletionItem = {
  label: string;
  kind: string;
};

export type AuthState = "unauthenticated" | "pending" | "authenticated" | "error";

export type DeviceFlowPayload = {
  verification_uri: string;
  user_code: string;
  device_code: string;
  interval: number;
  expires_in: number;
  verification_uri_complete?: string | null;
};

export type RepoInfo = {
  full_name: string;
  clone_url: string;
  html_url: string;
  ssh_url: string;
  default_branch: string;
};

export type GithubUser = {
  login: string;
  name?: string | null;
  avatar_url: string;
  html_url: string;
};

export type ClipboardImagePayload = {
  markdown: string;
  rel_path: string;
  abs_path: string;
  data_url: string;
};

export function useTauriBackend() {
  const backendError = ref<string | null>(null);
  const authState = ref<AuthState>("unauthenticated");
  const authError = ref<string | null>(null);
  const deviceInfo = ref<DeviceFlowPayload | null>(null);
  const currentUser = ref<GithubUser | null>(null);
  const authPolling = ref(false);
  const sessionToken = ref<string | null>(null);
  const isTauri = typeof invoke === "function";

  function normalizeBackendError(err: unknown): string {
    const raw = String(err ?? "").replace(/^Error:\s*/i, "").trim();
    const lower = raw.toLowerCase();

    if (lower.includes("device flow polling already running")) {
      return "授权确认正在进行，请勿重复点击。";
    }
    if (lower.includes("github token expired")) {
      return "登录已过期（30天），请重新登录 GitHub。";
    }
    if (lower.includes("github token not found")) {
      return "未检测到 GitHub 登录，请先完成登录。";
    }
    if (
      lower.includes("could not resolve host")
      || lower.includes("sendrequest")
      || lower.includes("connect")
      || lower.includes("timed out")
      || lower.includes("timeout")
    ) {
      return "网络连接异常，请检查网络或代理配置后重试。";
    }
    if (lower.includes("name already exists on this account")) {
      return "仓库名称已存在，请更换名称。";
    }
    if (lower.includes("head is detached")) {
      return "当前仓库处于 detached HEAD，请先切换到分支后再同步。";
    }
    if (lower.includes("not a git repository")) {
      return "当前路径不是 Git 仓库，请先克隆或选择正确仓库目录。";
    }
    return raw || "操作失败，请重试。";
  }

  function safeInvoke<T>(command: string, payload?: Record<string, unknown>) {
    if (!isTauri) {
      backendError.value = "请使用 Tauri 应用窗口运行，不要用浏览器打开。";
      return Promise.reject(new Error(backendError.value));
    }
    return invoke<T>(command, payload).catch((err) => {
      const message = normalizeBackendError(err);
      backendError.value = message;
      return Promise.reject(message);
    });
  }

  async function parseMarkdown(md: string) {
    return safeInvoke<string>("parse_markdown", { input: md });
  }

  async function processClipboardImage(assetsDir = "assets", baseDir?: string) {
    return safeInvoke<ClipboardImagePayload | null>("process_clipboard_image", {
      assetsDir,
      baseDir,
    });
  }

  async function checkToken() {
    const ok = await safeInvoke<boolean>("github_token_is_valid");
    authState.value = ok ? "authenticated" : "unauthenticated";
    if (ok) {
      try {
        currentUser.value = await safeInvoke<GithubUser>("github_get_current_user");
      } catch {
        // Do not downgrade auth state if profile request fails.
        currentUser.value = null;
      }
    } else {
      currentUser.value = null;
    }
  }

  async function startDeviceFlow(clientId: string, scope = "repo") {
    authState.value = "pending";
    authError.value = null;
    const payload = await safeInvoke<DeviceFlowPayload>("github_device_flow_start", {
      clientId,
      scope,
    });
    deviceInfo.value = payload;
  }

  async function pollDeviceFlow(clientId: string, timeoutSec = 600) {
    if (!deviceInfo.value) return;
    if (authPolling.value) return;
    authPolling.value = true;
    try {
      const token = await safeInvoke<string>("github_device_flow_poll", {
        clientId,
        deviceCode: deviceInfo.value.device_code,
        interval: deviceInfo.value.interval,
        timeout: timeoutSec,
      });
      sessionToken.value = token;
      authState.value = "authenticated";
      authError.value = null;
      deviceInfo.value = null;
      try {
        currentUser.value = await safeInvoke<GithubUser>("github_get_user_with_token", { token });
      } catch {
        await checkToken();
      }
    } catch (err: any) {
      authState.value = "error";
      authError.value = err?.toString?.() ?? "auth error";
    } finally {
      authPolling.value = false;
    }
  }

  async function logout() {
    await safeInvoke<void>("github_logout");
    authState.value = "unauthenticated";
    currentUser.value = null;
    sessionToken.value = null;
  }

  async function setToken(token: string) {
    await safeInvoke<void>("github_set_token", { token });
    await checkToken();
  }

  async function syncNow(
    repoPath: string,
    strategy: "ours" | "theirs" = "theirs",
    token?: string
  ) {
    return safeInvoke<void>("sync_now", { repoPath, strategy, token });
  }

  async function startAutoSync(
    repoPath: string,
    strategy: "ours" | "theirs" = "theirs",
    token?: string
  ) {
    return safeInvoke<void>("start_auto_sync", { repoPath, strategy, token });
  }

  async function stopAutoSync() {
    return safeInvoke<void>("stop_auto_sync");
  }

  async function getCompletions(workspace: string, prefix: string, limit = 50) {
    return safeInvoke<CompletionItem[]>("get_completions", { workspace, prefix, limit });
  }

  async function openFile(path: string) {
    return safeInvoke<string>("open_file", { path });
  }

  async function saveFile(path: string, content: string) {
    return safeInvoke<void>("save_file", { path, content });
  }

  async function listRecentFiles() {
    return safeInvoke<string[]>("list_recent_files");
  }

  async function removeRecentFile(path: string) {
    return safeInvoke<string[]>("remove_recent_file_record", { path });
  }

  async function clearRecentFiles() {
    return safeInvoke<string[]>("clear_recent_file_records");
  }

  async function listFilesInDir(dir: string, markdownOnly = false, limit = 200) {
    return safeInvoke<string[]>("list_files_in_dir", { dir, markdownOnly, limit });
  }

  async function getTheme() {
    return safeInvoke<string | null>("get_theme");
  }

  async function setTheme(theme: string) {
    return safeInvoke<void>("set_theme", { theme });
  }

  async function createRepo(
    name: string,
    description?: string,
    privateRepo?: boolean,
    autoInit = true
  ) {
    return safeInvoke<RepoInfo>("github_create_repo", {
      name,
      description,
      private: privateRepo,
      autoInit,
      token: sessionToken.value ?? undefined,
    });
  }

  async function cloneRepo(cloneUrl: string, localPath: string, token?: string) {
    return safeInvoke<void>("github_clone_repo", { cloneUrl, localPath, token });
  }

  async function openInBrowser(url: string) {
    return safeInvoke<void>("github_open_in_browser", { url });
  }

  return {
    backendError,
    authState,
    authError,
    deviceInfo,
    currentUser,
    sessionToken,
    parseMarkdown,
    processClipboardImage,
    checkToken,
    startDeviceFlow,
    pollDeviceFlow,
    logout,
    setToken,
    syncNow,
    startAutoSync,
    stopAutoSync,
    getCompletions,
    openFile,
    saveFile,
    listRecentFiles,
    removeRecentFile,
    clearRecentFiles,
    listFilesInDir,
    getTheme,
    setTheme,
    createRepo,
    cloneRepo,
    openInBrowser,
  };
}
