# 体检台

Codex Proxy RS 插件 `zhoupb.diagnostics`。打开插件后，在 CPR 顶部切换「账号测试」和「代理 IP 体检」。

## 安装

1. 使用 CPR `>=3.70.0, <4.0.0`。在「插件管理」→「安装」→「GitHub」填写 `zhoupb01/cpr-diagnostics`，也可上传对应平台的 `.tar.gz`。确认信任后安装并启用。
2. 打开插件的「高级设置」，保持「每次尝试」中间件与「请求完成与用量」观察事件开启。
3. **把「每次尝试」中间件的「插件失败时」改成「交给后续处理」并保存。** 宿主默认拒绝请求。改后，插件出错时新请求仍能继续，已发往上游的请求不受此设置保护。

## 账号测试

账号按 CPR 分组展示（支持筛选、折叠、按组勾选异常或全组账号），每张卡片显示降智状态、最后使用时间和最近 24 小时或 7 天的缓存命中率。

- **被动降智预警**：监听正常的 `gpt-6.3-astra` 与 `gpt-6.2-astra` 生成请求（客户端未显式指定 `top_p` 时），读取上游返回的 `response.top_p`，不额外消耗额度。`1.0` 判为正常，`0.98` 判为异常：最近 1 小时出现 1～2 次显示「疑似降智」，连续 3 次显示「top_p 异常」。
- **指纹测降智**：内置 [Dubias / lmfpd](https://github.com/Ikaleio/dubias)（MIT）离线指纹库。勾选账号并在测试台切到「指纹测降智」，选择客户端 Key、模型和采样轮数（3 轮带置信度，1 轮快速初筛），点「开始测降智」。插件使用 `low` 推理串行采集随机整数序列并在本地比对，命中 `gpt-5.6-luna` 即标红「已降智」，确认未降智则清除旧的被动预警。
- **自定义发题**：切到「自定义发题」可向指定账号发送任意题目（默认附带糖果逻辑题）并查看耗时、Token 用量、`top_p` 与原始响应。

每次主动测试固定使用选中的账号，**用量和费用计入所选 Key**。刷新页面后测试台明细清空，账号卡片上的降智预警与指纹识别结果保留在插件状态中。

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
(cd dist && shasum -a 256 -c zhoupb.diagnostics-0.3.0-x86_64-unknown-linux-gnu.tar.gz.sha256)
```

ARM64 服务器使用 `scripts/package aarch64-unknown-linux-gnu`。产物在 `dist/`。

指纹识别核心与参考库数据来自 [Ikaleio/dubias](https://github.com/Ikaleio/dubias)（`lmfpd`，MIT 许可证，见 [backend/data/LICENSE](backend/data/LICENSE)）。

[MIT 许可证](LICENSE)
