# AquaPilot V2（Rust workspace）

AquaPilot 当前唯一实现：用 Rust 重写的污水处理数字孪生与 **AI 全程自动化**平台。
核心定位：人只定目标、划边界、接管异常；感知、估计、预测、规划、护栏、执行、审计、复盘由 AI 全程驱动。所有数值由确定性内核计算，LLM 只负责在已过护栏的候选里选择与解释，所有动作受硬约束、护栏、审计与回滚保护。

> 根目录的冻结 TypeScript V1 原型与 `legacy.rs` 只读兼容层已在 v0.2.13 删除；本目录是唯一活跃实现。历史记录见 `../docs/V2-v0.2.12.md` 及更早版本说明。

## Workspace

| Crate | 职责 |
| --- | --- |
| `crates/aquapilot-domain` | 拓扑、单元、共享领域类型 |
| `crates/aquapilot-model` | ASM1 / ASM2d / ADM1 / Takács / 泥线 / BSM2 单元 |
| `crates/aquapilot-engine` | 拓扑编译、ASM1 仿真引擎 |
| `crates/aquapilot-service` | Axum API/SSE、SQLite、worker、AI 闭环、planning、EKF、MPC、autolab、工业网关、field safety、内嵌控制台 |
| `crates/aquapilot-cli` | `aquapilot-v2`：`serve`、CLI 仿真、MCP、网关检查、一致性 `backup` |

当前版本 **v0.2.28**，290 tests，见 `../docs/V2-v0.2.28.md` 与 `../CHANGELOG.md`。

运维体检：`./target/release/aquapilot-v2 doctor --db ./aquapilot.sqlite` 输出只读 JSON 报告（数据库完整性/持久性/auth/AI/网关）。

控制台源码在 `crates/aquapilot-service/web/src/`，改完运行 `python3 crates/aquapilot-service/web/build.py` 生成内嵌 `index.html`（CI 用 `build.py --check` 校验）。

依赖审计：`cargo audit`（CI 强制；上游例外记录在 `.cargo/audit.toml` 与 `../SECURITY.md`）。

本地模型（v0.2.18）：`AQUAPILOT_LOCAL_MODEL_URL=http://127.0.0.1:11434 ./target/release/aquapilot-v2 serve ...`（Ollama/LM Studio/llama.cpp/vLLM 等，OpenAI 兼容，无需 Key；模型名留空自动发现；详见 `.env.example`）。不配置任何模型端点时使用本地确定性规则，后端纯 CPU，3D 控制台需浏览器 WebGL2。

## Quick start

```bash
cargo run --release -p aquapilot-cli -- serve \
  --bind 127.0.0.1:5173 \
  --db ./aquapilot.sqlite \
  --queue-capacity 32
```

打开 <http://127.0.0.1:5173/>。`/`、`/api/health`、`/api/auth-required`、`/api/openapi.json`、`/api/v1/presets` 公开；`/api/metrics` 与 `/api/v1/*` 读接口在开启鉴权时需要 Viewer（`AQUAPILOT_TOKENS` / `AQUAPILOT_API_TOKEN`）。旧版 `/api/snapshot`、`/api/topology`、`/api/standards`、`/api/limits`、`/api/history/snapshots` 已删除并返回 404。

```bash
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo audit
cargo build --release -p aquapilot-cli

# 一致性备份
./target/release/aquapilot-v2 backup --db ./aquapilot.sqlite --out ./aquapilot-backup.sqlite
```

## 验收与边界

- `../scripts/coverage_v2.py`（11/11）、`journeys_v2.py`（5/5）、`rollback_drill.py`（V2 备份恢复）、`soak_v2.py`（冒烟）、`soak_v3.py --accelerated-equivalent`（加速等效，非真实 24 h）。
- 软件能力门已满足，但 **真实 24 h wall-clock soak 仍待 v0.3.0**；加速等效 soak 不冒充真实 24 h。
- **生产 Cutover 仍 NO-GO**：同厂 BOD5 实验室校验、物理 PLC/DCS 现场联调、正式标准认证属于使用方/第三方现场门（`PENDING_SITE_DATA`），开发者不伪造。
- 中文总览见 `../README.zh-CN.md`；API 见 `../docs/V2-API.md`；UI 见 `../docs/V2-UI.md`；AI 路线图见 `../docs/V2-AI-AUTOMATION-PLAN.md`；标准台账见 `../docs/INDUSTRIAL-STANDARDS.md`。