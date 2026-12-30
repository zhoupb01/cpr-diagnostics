# 体检台

Codex Proxy RS 插件 `zhoupb.diagnostics`。打开插件后，在 CPR 顶部切换「账号测试」和「代理 IP 体检」。

## 安装

1. 使用 CPR `>=3.70.0, <4.0.0`。在「插件管理」→「安装」→「GitHub」填写 `zhoupb01/cpr-diagnostics`，也可上传对应平台的 `.tar.gz`。确认信任后安装并启用。
2. 打开插件的「高级设置」，保持「请求开始」「每次尝试」「上游 WebSocket 事件」「请求完成与用量」开启。
3. **把「请求开始」和「每次尝试」两个中间件的「插件失败时」都改成「交给后续处理」并保存。** 宿主默认拒绝请求。改后，插件出错时新请求仍能继续，已发往上游的请求不受此设置保护。

## 账号测试

账号按 CPR 分组展示（支持筛选、折叠、按组勾选异常或全组账号），每张卡片显示健康标记、最后使用时间和最近 24 小时或 7 天的缓存命中率。健康标记来自已有的 OpenAI 请求，监测 `gpt-6.2-sol` 和 `gpt-6.3-astra`，不额外消耗额度。连续 3 次没看到标记显示「没了」，最近一小时缺过但未达 3 次显示「时有时无」。

勾选账号，在「测试台」选客户端 Key 和模型，填题目，点「开始测试」。测试台会展示每个 Key 绑定的分组并在勾号时自动切到覆盖所选账号的 Key。每次测试固定使用选中的账号，**用量和费用计入所选 Key**。点击回答可查看耗时、Token 用量和原始响应。刷新页面后答题结果清空。

## 代理 IP 体检

每行粘贴一条代理，如 `host:port`、`host:port:user:password` 或 `socks5h://user:password@host:port`。选择自动、SOCKS5 或 HTTP，点「开始检测」。按评级筛选后可复制代理链接。

Cloudflare 用于测试连通性、延迟和出口 IP。插件向 IPinfo、ip-api 和 ProxyCheck 查询 IP 信息，其中 ip-api 使用 HTTP。代理体检不读写账号状态，不保存代理凭据或结果。

## 开发和打包

需要 Docker、Node.js 24 和 Corepack。项目使用 pnpm 12.6.0，Rust 1.99.1 在容器中运行。SDK 和打包工具固定为 CPR v3.70.0。

在仓库根目录运行以下命令。预览使用模拟数据，默认打开「账号测试」。可在横幅切换页面，或在预览地址后加 `?page=proxy-checker`。

```bash
(cd frontend && corepack pnpm install && corepack pnpm dev)
```

检查并生成 Linux 安装包和 SHA-256 校验文件。

```bash
(cd frontend && corepack pnpm install && corepack pnpm typecheck && corepack pnpm lint && corepack pnpm build)
scripts/cargo test --locked
scripts/cargo clippy --all-targets
scripts/package x86_64-unknown-linux-gnu
(cd dist && shasum -a 256 -c zhoupb.diagnostics-0.2.0-x86_64-unknown-linux-gnu.tar.gz.sha256)
```

ARM64 服务器使用 `scripts/package aarch64-unknown-linux-gnu`。产物在 `dist/`。

[MIT 许可证](LICENSE)
