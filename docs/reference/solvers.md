# Batch 2 — 数值求解器参考与 spike（B2-N1）

更新时间：2026-12-30；对应 v0.2.49。参考仓只读克隆在仓库外 `../aquapilot-refs/`，不入公开仓。

## 参考仓与许可证

| 参考 | 本地克隆 | commit | 许可证（已核对 LICENSE 文件） | 功能测绘 |
|---|---|---|---|---|
| diffsol | `../aquapilot-refs/diffsol` | `5f49ac1`（2024-05-07，crate 0.1.5） | MIT | Rust ODE/半显式 DAE，`OdeBuilder`，支持 nalgebra/faer 矩阵与可选 SUNDIALS 后端；含 BDF/SDIRK 类刚性算法与灵敏度接口骨架 |
| SUNDIALS | `../aquapilot-refs/sundials` | `312fc0f`（2026-09-03） | BSD-3-Clause | C 求解器套件（CVODE/IDA/ARKODE 等），LLNL 维护；Ada/工程级；需 C/CMake 工具链，不能直接作为纯 Rust 依赖 |
| procr | 未克隆（`git ls-remote` 目标仓库不存在） | — | 未核对（crates.io 存在 `procr 0.1.0`，但未查 LICENSE） | crates.io 描述为纯 Rust 过程工程/污水仿真求解器（ASM1/Takacs/曝气），v0.1.0 太早期；不引入为生产依赖，后续如需要只借鉴其 API 形态 |

## Spike 实现（`aquapilot-engine/src/adaptive.rs`）

新增不接入生产主路径的 Dormand-Prince RK45 自适应步长 + 嵌入 5(4) 误差控制（`rk45_integrate`），用于与本产品固定步长积分器做精度/步数/耗时对照；默认不改变 `simulate` / ADM1 / ASM2d 路径，保留现有求解器作为回退。

基准场景：ASM1 批式 CSTR（13 状态，24 h，20 °C，初始 SS=120、XBH=1500、XBA=200、SO=2、SNO=1、SNH=25、S_ALK=220 mg/L，默认 IWA 参数）。
- 参考固定步长 RK4：`dt = 1e-3 h`，24000 步。
- 自适应 RK45：`rtol=1e-5, atol=1e-5, initial_dt=1e-2 h, max_dt=0.25 h`。

实测（`cargo test -p aquapilot-engine --locked asm1_batch_solver_spike -- --nocapture`，本机 debug）：
- 固定 RK4：24000 步，约 54–68 ms；
- RK45：124 步、9 次拒绝、799 次 RHS 调用，约 0.57–0.70 ms；
- 相对固定 RK4 参考的最大相对误差 `9.562e-6`。

## 结论（B2-N1）

1. **ASM1 非刚性/弱刚性批式**：自适应 RK45 在同等/更好精度下把步数压低约 190×、耗时降低约 80–100×，值得在 v0.2.50 作为 **可选的显式自适应求解器** 接入 ASM1 单池/低刚性场景；默认仍保留现有固定步长回退，避免 oracle 数值漂移。
2. **ADM1/全厂刚性系统**：显式 RK45 受稳定性步长限制，不能替代现有隐式/算子分裂 ADM1 路径；v0.2.50 应优先评估 diffsol（MIT、纯 Rust）隐式算法或实现 Rosenbrock/BDF 型自适应隐式求解器，先用 BSM2/ADM1 oracle 锁定再决定是否替换。
3. **SUNDIALS**：BSD-3 但为 C/CMake 依赖，与“轻量、国内环境优先、纯 Rust 可部署”取向不一致；仅作算法对照，不引入生产。
4. **procr**：仓库地址未确认、版本过早，不引入；其 ASM1/Takacs API 可作后续命名参考。
5. 本轮未改生产路径；下一步 v0.2.50 按上述结论做隐式刚性自适应 + 可选配置、全回归与性能对比。


## v0.2.50 — B2-N2 可选自适应求解器接入（ASM1）

- `Simulator` 新增 `SolverMode { FixedStep, AdaptiveRk45 }` 与 `set_solver_mode` / `solver_mode`；默认仍是 `FixedStep`，原有路径逐位不变。
- `AdaptiveRk45` 在每个外层层步内对 13 组分 ASM1 反应器做 Dormand-Prince 5(4) 自适应积分（`rtol=1e-5, atol=1e-6, max_dt=dt_h`），DO 含 `KLa*(S_O_sat - S_O)` 项并夹在 `[0, S_O_sat]`；澄清池/控制器仍保持原算子分裂。
- CLI：`aquapilot-v2 simulate <topology> --solver fixed|adaptive` 可选（默认 fixed）。
- 实测（单好氧池 60 min，粗固定步 `dt_min=1.0` vs 细参考 `dt_min=0.05`）：固定步最大相对误差 `9.017e-4`，RK45 自适应 `3.873e-5`（约 23× 更准）。
- 批量：`simulate_batch_ordered(topology, cases, solver_mode, workers)` 提供 std-only 并行批量（固定输入顺序），6 个不同时长 case 顺序/结果与串行一致；尚未替换 service study worker 的队列执行路径（后续 Batch 5/性能轮接入）。
- 边界：ADM1/全厂刚性求解器仍走原隐式/算子分裂路径；diffsol 隐式算法接入与 BSM2 全回归待后续（B2-N2 的刚性部分）。
