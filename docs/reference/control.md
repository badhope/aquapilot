# 控制与状态估计参考对照（do-mpc / acados / IDAES / pyPESTO）

参考仓只读在仓库外：
- `aquapilot-refs/do-mpc`（LGPL-3.0；仅测绘参考，不复制源码、不引入 Python/CasADi 运行时）
- `aquapilot-refs/acados`（BSD-2-Clause；仅测绘参考，不引入 C/HPIPM 运行时）

## 1. AquaPilot MPC 现状（v0.2.53）

| 能力 | 参考实现 | AquaPilot 落点 | 结论 |
|---|---|---|---|
| 多步预测控制 | do-mpc `MPC` / acados OCP | `mpc.rs` 多阶段线性化 QP，Clarabel 求解（Apache-2.0） | 已有，保持 Rust 原生 |
| 约束 | do-mpc `set_resource_limit` / acados bounds | 5 个控制量上下限 + 步长约束 + 6 类出水软约束 | 已有 |
| 软约束 | acados slack / do-mpc soft bounds | `n_slack = 6`，`SLACK_PENALTY` | 已有 |
| 鲁棒多情景 | do-mpc robust multi-scenario | `scenarios`：normal / storm / low_temp / shock_load / fan_fault 后验校核 | 已有 |
| 求解时间上限 | acados `time_tot` | Clarabel `time_limit(5.0)`，超时保持当前控制 | 已有 |
| 终端成本/终端约束 | do-mpc terminal cost / acados terminal bounds | `MpcObjective.terminal_effluent_weight`（终端出水权重倍增）+ `terminal_limit_scale`（终端出水裕度缩放，[0.5,1.0]） | v0.2.53 新增，默认关闭保持原数值 |
| 扰动闭环回归 | do-mpc closed-loop | `solve()` 首步在完整 ASM2d 全厂复核 + guardrail | 已有 |
| 约束 MHE / 传感器故障联合估计 | do-mpc MHE | `estimation.rs` 现有 EKF 传感器故障隔离 + 置信守卫 | 部分；联合 MHE 待 Wave A 后续 |
| DAE 初始化 | IDAES | 当前固定步/隐式状态初始化 | 待 Wave A 后续 |
| 参数 profile/MCMC | pyPESTO | `uncertainty.rs` + 标定报告 | v0.2.51 已完成 |

## 2. 终端约束实现说明

- `terminal_effluent_weight`（默认 `0.0`）：在最后一控制阶段的 6 个出水归一化项上把权乘 `(1 + terminal_effluent_weight)`，逼近终端代价；不改变前面阶段。
- `terminal_limit_scale`（默认 `1.0`，允许 `0.5..=1.0`）：最后一阶段软约束右端 `EFFLUENT_MARGIN * scale`，收紧终端出水裕度。
- 默认参数下 QP 权重与约束右端逐项不变，原有 6 个 MPC 测试不回归；新增 `terminal_constraint_parameters_validate_and_solve` 覆盖合法求解与非法参数拒绝。

## 3. 不引入运行时结论

do-mpc 为 LGPL-3.0 且依赖 Python/CasADi，引入会影响离线单二进制分发并带来许可证传递；acados 为 C 工具链 + CasADi 代码生成。当前 Rust `mpc.rs` + Clarabel 已覆盖本项目所需约束 QP、软约束、多情景与终端调节，因此只做能力对照，不替换运行时。
