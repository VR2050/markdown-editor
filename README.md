# Markdown Editor（Tauri + Vue + Rust）

一个本地优先的 Markdown 编辑器，集成 GitHub 登录、仓库同步、图片粘贴入库、自动补全与多主题工作台。

## 1. 项目定位

本项目目标是提供一套「写作 + 版本管理 + 发布同步」的一体化桌面体验：

- 本地打开/编辑/保存 Markdown
- 实时预览（支持图片）
- GitHub Device Flow 登录
- 一键创建仓库、克隆仓库、同步（上传/更新/删除）
- 自动同步与冲突策略
- 面向写作的人机工程细节（大纲、统计、命令面板、主题）

适合：技术文档、知识库、个人博客素材、项目说明文档维护。

---

## 2. 核心功能

### 2.1 编辑与预览

- CodeMirror 编辑器
- Markdown 实时预览
- 编辑区/预览区可单独收起
- 编辑字号调节（快捷键 + 按钮）
- 文件打开、保存、另存为
- 最近文件记录
- 目录扫描与文件列表

### 2.2 图片与素材

- 支持直接粘贴剪贴板图片
- 自动落盘到 `assets/`（可跟随当前文件目录）
- 自动插入 Markdown 图片语法
- 同步时图片会随仓库一起提交

### 2.3 GitHub 集成

- OAuth Device Flow 登录（只需 Client ID）
- 登录后显示当前用户信息（头像、用户名）
- 创建 GitHub 仓库
- 克隆仓库到本地
- 手动同步与自动同步
- 支持冲突策略（ours / theirs）

### 2.4 登录会话与安全

- 登录状态持久化，默认有效期 30 天
- 超时自动失效并提示重新登录
- 支持主动退出登录
- Token 读取链路已统一，避免“已登录却读不到 token”

### 2.5 可用性与性能

- Device Flow 轮询单实例锁，避免重复并发请求
- 异步组件加载、前端 chunk 拆分
- 预览在空闲时段调度，降低输入卡顿
- 左侧栏、编辑区、预览区支持布局收起

### 2.6 主题

- `github-dark`
- `github-light`
- `solarized`
- `anime`
- `bocchi-rock`（孤独摇滚风致敬）

> 说明：`bocchi-rock` 为氛围致敬主题，未使用官方角色原图。

---

## 3. 技术栈

- 前端：Vue 3 + TypeScript + Vite
- 桌面：Tauri 2
- 后端：Rust
- 编辑器：CodeMirror 6
- Git 能力：`git2`
- HTTP：`reqwest`

---

## 4. 目录结构（关键）

```text
markdown-editor/
├─ src/                       # 前端源码
│  ├─ components/             # UI 组件
│  ├─ composables/            # Tauri 调用封装
│  ├─ stores/                 # 应用状态
│  ├─ styles/                 # 全局样式与主题
│  └─ assets/                 # 主题素材（含角色插画）
├─ src-tauri/                 # Rust/Tauri 后端
│  ├─ src/commands/           # Tauri 命令
│  ├─ src/sync.rs             # 同步逻辑
│  └─ tauri.conf.json         # Tauri 配置
├─ scripts/
│  └─ build-windows.sh        # Linux 下交叉构建 Windows exe
└─ README.md
```

---

## 5. 环境要求

### 5.1 通用

- Node.js 18+
- npm 9+
- Rust stable（建议最新稳定版）
- Tauri v2 依赖环境（按官方文档安装）

### 5.2 Linux 构建 deb

- 需安装 Tauri Linux 构建依赖（webkit2gtk 等，按发行版安装）

### 5.3 Linux 交叉构建 Windows exe

- `x86_64-pc-windows-gnu` target
- `mingw-w64` 工具链

---

## 6. 快速开始（开发）

```bash
npm install
npm run tauri:dev
```

应用启动后：

1. 在左侧登录面板输入 GitHub OAuth App `Client ID`
2. 点击“启动授权”
3. 浏览器授权完成后返回应用
4. 设置仓库路径并开始编辑/同步

---

## 7. GitHub OAuth（Device Flow）配置

在 GitHub 创建 OAuth App：

1. 打开 `Settings -> Developer settings -> OAuth Apps`
2. 新建应用并勾选 `Enable Device Flow`
3. 拿到 `Client ID`

注意：

- Device Flow 不依赖 callback 回跳结果（即使填了 callback URL）
- 该项目实际登录流程是：应用请求 device code -> 浏览器授权 -> 应用轮询换 token

---

## 8. 同步机制说明

### 8.1 为什么有时需要先克隆

本项目同步基于本地 Git 仓库执行：

- 若本地路径不是 Git 仓库，无法直接同步
- 推荐流程：先“创建仓库”或填写现有 `clone url`，再“克隆并设置路径”

### 8.2 提交与推送逻辑

- 自动 stage 全部变更（含删除）
- 无变更时不生成空提交
- 先 fetch + merge，再 push 当前分支

---

## 9. 打包与发布

### 9.1 Linux deb

```bash
npm run tauri:build -- --bundles deb
```

产物：

- `src-tauri/target/release/bundle/deb/Markdown Editor_0.1.0_amd64.deb`

### 9.2 Windows 便携版 exe（Linux 交叉构建）

```bash
npm run tauri:build:win-exe
# 或
./scripts/build-windows.sh
```

产物：

- `src-tauri/target/x86_64-pc-windows-gnu/release/markdown-editor.exe`
- `src-tauri/target/x86_64-pc-windows-gnu/release/markdown-editor-windows-x64.zip`

### 9.3 Windows 安装包（建议在 Windows 主机）

```powershell
npm run tauri:build
```

产物目录：

- `src-tauri/target/release/bundle/`

---

## 10. 常见问题（FAQ）

### Q1：授权后一直“请求中”

原因通常是重复触发轮询或网络问题。

处理：

- 当前版本已加轮询单实例锁
- 检查网络 / 代理 / DNS
- 重新走一次 Device Flow

### Q2：明明有头像但操作提示 `github token not found`

原因是历史版本 token 读取链路分叉。

处理：

- 当前版本已统一 token 入口
- 若从旧版本迁移，建议先退出登录再重登一次

### Q3：同步失败提示不是 Git 仓库

需要先克隆仓库或将路径设置到本地 Git 仓库目录。

### Q4：图片能否同步到 GitHub

可以。粘贴图片会写入本地文件并在 Markdown 中插入引用，随后作为普通文件随 Git 提交推送。

---

## 11. 脚本命令

```bash
npm run dev
npm run build
npm run tauri:dev
npm run tauri:build
npm run tauri:build:win-exe
npm run test:smoke
```

---

## 12. 项目现状评估（当前版本）

- 功能完整度：8/10
- 稳定性：7/10
- 性能：7.5/10
- 发布就绪度：7.5/10

短板：

- `codemirror` 主包体仍较大
- 缺少端到端 UI 自动化测试

建议下一步：

1. 进一步按场景拆分编辑器能力（按需加载）
2. 增加登录/同步/仓库操作的集成测试
3. 加入 CI 自动打包与发布流程

---

## 13. 许可证与素材说明

- 代码许可证：请按你的仓库实际 LICENSE 文件为准
- 主题素材中的角色插画为项目内原创/二创风格素材，不代表任何官方角色立绘
