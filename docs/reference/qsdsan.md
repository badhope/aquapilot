# QSDsan 对标笔记

- 参考仓：`https://github.com/QSD-Group/QSDsan`
- 只读克隆：`../aquapilot-refs/QSDsan`（`--depth 1`）
- Commit：`fbf33d4b74a3baf3b60c3d5e5463db3a293d5eb5`
- License：University of Illinois/NCSA Open Source License（宽松，可参考/借鉴；本仓只做独立重写，不复制代码）
- 技术栈：Python 3 / numpy / scipy / thermosteam / biosteam
- 主要对照文件：
  - `qsdsan/process_models/_asm1.py`、`qsdsan/data/process_data/_asm1.tsv`
  - `qsdsan/process_models/_asm2d.py`、`qsdsan/data/process_data/_asm2d.tsv`
  - `qsdsan/process_models/_adm1.py`、`qsdsan/data/process_data/_adm1.tsv`
  - `qsdsan/unit_operations/dynamic/_bioreactor.py`、`_clarifier.py`、`_sludge_treatment.py`
- 后续（Batch 1）还会对照 `EXPOsan/exposan/bsm1` 与 `bsm2` 的装配、进水、评价方式。

## 1. 概念与命名映射

| QSDsan 概念 | AquaPilot 落点 | 备注 |
|---|---|---|
| `ASM1` 13/14 组分（含可选 `S_N2`） | `aquapilot-model/src/lib.rs` `Asm1State`（13 组分，不含 `S_N2`） | AquaPilot 当前 BSM1 仅用 13 个独立状态；`S_N2` 作为产气量单独统计 |
| `ASM2d` 18 独立组分 + H2O | `aquapilot-model/src/asm2d.rs` `Asm2dState`（18 组分） | 顺序一致：S_O2, S_N2, S_NH4, S_NO3, S_PO4, S_F, S_A, S_I, S_ALK, X_I, X_S, X_H, X_PAO, X_PP, X_PHA, X_AUT, X_MeOH, X_MeP |
| `ADM1` 24 动力学组分 + S_cat/S_an + H2O + 3 气相 | `aquapilot-model/src/adm1.rs` `Adm1State`（26：24+2）、`Adm1Gas`（H2/CH4/IC） | AquaPilot 用 kg COD/m3（有机及 H2/CH4）、kg C/m3（S_IC）、kg N/m3（S_IN）；气态单独积分 |
| `ASM1.aero_growth_hetero` / `anox_growth_hetero` | `lib.rs::process_rates` 的 `aerobic_growth_h` / `anoxic_growth_h` | QSDsan 两个异养生长速率都含 `S_NH/(K_NH+S_NH)` |
| `ASM2d.hetero_growth_S_F/S_A`、`denitri_S_F/S_A` | `asm2d.rs::process_rates` 的 `hetero_growth_sf/sa`、`denitri_sf/sa` | 系数由 `Y_H`、`i_N_*`、`i_P_*`、`COD_deN` 决定 |
| `ASM2d.aero_storage_PP` / `anox_storage_PP` | `aero_storage_pp` / `anox_storage_pp` | 缺氧 PP 储存的 N2/NO3 系数为 `Y_PHA/COD_deN` |
| `ASM2d.precipitation` / `redissolution` | `precipitation` / `redissolution` | QSDsan：`k_PRE*S_PO4*X_MeOH`；`k_RED*X_MeP*S_ALK/(K_ALK_PRE+S_ALK)` |
| `ADM1` Hill pH inhibition | `adm1.rs::ph_inhibit` | QSDsan 用 `Hill_inhibit(H_ion, ul, ll)`，非高斯截断式 |
| `ADM1.K_H_base` / `K_H_dH` | `Adm1Params.kh_h2/kh_ch4/kh_co2`（待补温度修正） | 需按本项目 COD/C 计量基准换算 |
| `pump`/`clarifier`/`bioreactor` 等单元 | `settler.rs`、`asm2d_plant.rs`、`bsm2_units.rs` | 下一轮对照 EXPOsan 时再展开动态单元细节 |

## 2. 逐行对照发现（P0/P1/P2）

### P0（确认错误或核心缺失，必须修）

1. **ASM1 异养菌生长缺少氨氮营养限制**
   - QSDsan `_asm1.tsv`：`aero_growth_hetero` 与 `anox_growth_hetero` 的速率都乘 `S_NH/(K_NH+S_NH)`；`K_NH` 默认 1.0。
   - AquaPilot `lib.rs::process_rates` 只对自养菌乘了 N 限制，两种异养生长都没有乘。
   - 影响：低氨氮条件下异养生长/反硝化速率偏高，与 IWA ASM1/QSDsan 不一致。
   - 修法：在 `process_rates` 中计算 `n_lim = snh / (k_nh + snh)`，乘到 `aerobic_growth_h` 与 `anoxic_growth_h`；补低氨氮回归测试。

2. **ASM2d 默认 `i_n_xs` 写错，且 `f_si` / `f_xi_*` / `i_n_*` / `i_p_*` 没参与反应计量**
   - QSDsan `ASM2d.__new__` 默认：`iN_XS=0.04`（不是 0.08）、`f_SI=0.0`、`f_XI_H=f_XI_PAO=f_XI_AUT=0.1`、`iN_SI=0.01, iN_SF=0.03, iN_XI=0.02, iN_BM=0.07`、`iP_SI=0, iP_SF=0.01, iP_XI=0.01, iP_XS=0.01, iP_BM=0.02`。
   - AquaPilot `Asm2dParams::default` 的 `i_n_xs` 为 `0.08`，与自身 `total_nitrogen()` 里硬编码的 `0.04 * xs` 以及 QSDsan 都不一致。
   - `reaction_rates` 中 `si` 恒为 0，`fs_si` 未使用；水解 `S_F` 直接写成 `h` 而不是 `(1-f_SI)*h`；三种 lysis 的 `X_I/X_S` 与 N/P 释放都用 0.1/0.032/0.01 硬编码，改参数不会联动。
   - 修法：以 `Asm2dParams` 为唯一来源重写 ASM2d 反应计量的 N/P/S_I/lolysis 分支，默认值必须与 QSDsan 完全一致。

3. **ASM2d 沉淀速率写成 Monod 形式**
   - QSDsan `_asm2d.tsv`：`precipitation` 速率 = `k_PRE * S_PO4 * X_MeOH`（线性），无半饱和项。
   - AquaPilot 写成了 `k_pre * monod(spo4, 1.0) * xmeoh`，在 `S_PO4=5` 时速率被压低约 6 倍（0.833x vs 5x 的线性因子），化学除磷明显偏慢。
   - 修法：改为线性 `k_pre * spo4 * xmeoh`（保留不超过当前磷酸盐的正性保护并注明与 QSDsan 的差异）；补典型浓度下 `rate = k_pre*S_PO4*X_MeOH` 断言。

4. **ASM2d 若干速率用错参数（默认值碰巧接近但参数化后错误）**
   - 发酵 `ferment` 的 O2/NO3 抑制应使用 `K_O2_H` / `K_NO3_H`（QSDsan），当前用了 `K_O2` / `K_NO3`（默认 0.2/0.5 相同，但改参数后会漂）。
   - 异养反硝化、PAO 反硝化、缺氧 PP 储存的 N2/NO3 系数当前用 0.21 / 0.07 近似，QSDsan 精确式为 `(1-Y)/(COD_deN*Y)` 与 `Y_PHA/COD_deN`。
   - 自养生长 O2 系数当前 18.0（ASM2d 代码），QSDsan/ASM1 化学计量为 `(Y_A - 32/7)/Y_A`（默认约 -18.0476）；NO3 生成 4.17 vs `1/Y_A`（4.1667），NH4 消耗 4.24 vs `i_N_BM + 1/Y_A`（4.2367）。
   - 修法：全部用 `Asm2dParams` 公式重写并锁定默认数值测试。

### P1（高价值缺口）

5. **ADM1 pH 抑制函数不一致**
   - QSDsan `_adm1.py::Hill_inhibit`：`1 / (1 + (H/K)^n)`，`n=3/(ul-ll)`，`K=10^(-(ul+ll)/2)`。
   - AquaPilot `adm1.rs::ph_inhibit` 用 `pH < ul` 时 `exp(-3*((pH-ul)/(ul-ll))^2)` 的高斯截断式；在阈值附近和低 pH 段数值不同。
   - 影响：产甲烷/产酸菌的 pH 抑制曲线与 QSDsan/IWA ADM1 有偏差。
   - 修法：Rust 实现 Hill 形式并保留现有函数名/pH 入口；补 Hill 与边界值测试。

6. **ADM1 气相 Henry 常数与温度修正偏离 QSDsan**
   - QSDsan `ADM1.__new__`：`K_H_base=[7.8e-4, 1.4e-3, 3.5e-2]`，`K_H_dH=[-4180, -14240, -19410]`，并随 `T_base=298.15` 用 Van't Hoff 修正；`KH` 还会除以 `unit_conversion` 换算到状态浓度计量基准。
   - AquaPilot `Adm1Params` 中 `kh_h2=0.001, kh_ch4=0.001, kh_co2=0.035` 固定不变，且没有温度修正；按本项目 kg COD/m3、kg C/m3 的浓度基准，缺省换算后的 Henry 值与 QSDsan 差异很大（需要以 QSDsan oracle 实测锁值）。
   - 修法：在 `Adm1Params` 中以 QSDsan 基准温度/焓值计算 `kh_*(T)`；用真实 QSDsan 输出校验气相分压/沼气组成。

7. **ADM1 衰减常数被合并成一个 `k_dec`**
   - QSDsan 支持 `b_su/b_aa/b_fa/b_c4/b_pro/b_ac/b_h2` 分别设置（默认均为 0.02）。
   - AquaPilot 只有一个 `k_dec`，不能做按菌群差异化标定/敏感性分析；列为 P1，后续补参数而不破坏默认数值。

8. **ADM1 化学计量参数未开放**
   - QSDsan 支持 `f_ch_xc/f_pr_xc/f_li_xc/f_xI_xc/f_fa_li/.../Y_*` 等二十余个化学计量参数，当前 AquaPilot `ADM1_STOICH` 是默认值常量矩阵；列为 P1，后续做参数化矩阵生成器 + 守恒测试。

### P2（观察项/暂不决）

9. **ASM1 `S_N2` 状态**：QSDsan 的 ASM1 组件集包含 `S_N2` 以做完整电子受体/氮守恒；AquaPilot 13 组分状态不含 `S_N2`，仅在 BSM 侧统计 gas denitrified。改状态布局会破坏 API/测试，暂列 P2 记录，不在本批强行改 13→14。
10. **S_ALK 参数化**：当前 ASM2d S_ALK 系数为 QSDsan 默认值体系；当用户改 `f_SI`/`i_N`/`i_P`/`Y_H` 时，S_ALK 的电荷平衡系数也应联动。本批先完成 N/P/S_I/lolysis 主链；S_ALK 参数化列 P1，随后用 QSDsan 对照补齐。
11. **正性保护差异**：AquaPilot 对 `PAO_storage_PHA`、`redissolution` 等加了不超过当前池量的 cap；QSDsan 连续 ODE 不显式 cap。保留 cap 作为显式数值保护，需在文档/测试中标注，不把它当成参考公式。

## 3. 本轮先落地的 P0 验收清单

- [ ] ASM1：`snh=0` 时异养好氧/缺氧生长速率为 0；正常 `snh=20` 与 QSDsan 公式一致。
- [ ] ASM2d：`i_n_xs == 0.04`；参数化 `f_si/f_xi_*/i_n_*/i_p_*` 生效；沉淀速率严格等于 `k_pre*S_PO4*X_MeOH`；默认速率与 QSDsan oracle 数值一致（容差 1e-9 或明确容差）。
- [ ] ADM1：Hill pH 抑制数值与 QSDsan 公式一致；Henry 常数按 QSDsan 基准换算并做温度修正；沼气组成/ADM1 回归测试通过。
- [ ] `cargo fmt --check`、`cargo clippy -D warnings`、`cargo test --workspace`、`cargo audit` 全绿。
- [ ] 更新 `docs/reference/PROGRESS.md`、`CHANGELOG.md`、`docs/V2-v0.2.39.md`；独立 commit。
## 4. v0.2.39 最终落地结果（2026-12-30）

本节覆盖上文中间阶段记录，作为本轮 QSDsan 对标最终结论。

### 4.1 ASM1（`aquapilot-model/src/lib.rs`）
- 新增 `Asm1Params::iwa_15c()`（更新版 QSDsan/IWA：异养好氧/缺氧生长含 `S_NH/(K_NH+S_NH)`，`cod_per_no3_n=20/7`、`o2_per_nh_n=32/7`，精确电荷计量）与 `bsm1_15c()`（BSM1/EXPOsan 报告约定：去掉异养氨限制，`2.86/4.57`，12 g C / 14 g N 碱度）。
- 修复 `S_ALK` 计量：AquaPilot 状态单位是 `mg/L as CaCO3`，由净电荷当量乘 50 g/eq 换算（即 7.14 mg CaCO3/mg N 的两当量硝化规则）；QSDsan oracle 的 g C/m3 日速率按 `×50×0.083259` 换算后一致。
- BSM1 官方 Table 6 复核：`S_S=0.878`、`S_NH=1.407`、`S_NO=11.073`、`S_O=0.517`、`SS=12.655`、`underflow TSS=6574.87`；5 个好氧/缺氧段剖面均在门限内。
- 新增 `matches_qsdsan_asm1_oracle_at_typical_state`：7 个过程速率 + 12 个净速率（含 S_ALK）逐项对 QSDsan 1.5.5 锁值。

### 4.2 ASM2d（`asm2d.rs` / `asm2d_plant.rs`）
- 默认 `i_n_xs=0.04`，`cod_den=2.8556690726580847`；`reaction_rates` 全面参数化：COD/N/P 与电荷守恒系数由 `Asm2dParams` 推导（`f_si`、`f_xi_h/pao/aut`、`i_n_*`、`i_p_*`、`Y_*`、`X_MeOH=-3.45`、`X_MeP=4.86916525894288`、自养 O2 系数 `1 + COD_NO3/Y_A` 等）。
- 修复底物竞争分母错误：`monod(sf, sf+sa)` 实际是 `SF/(2SF+SA)`；改为显式 `sf/(sf+sa)`、`sa/(sf+sa)`。
- 固定化化学沉淀：`k_pre * S_PO4 * X_MeOH`（线性）；去硬编码 cap，plant 子步改为任一分量将为负就减半步长。
- 全厂氧账 `cod_oxygen` 改为 `(1/Y_H-1)*(hetero_sf+hetero_sa) + (1/Y_PAO-1)*pao_aero_growth + Y_PHA*aero_storage_pp`。
- QSDsan oracle 测试锁定典型状态 21 个过程速率与 18 个净速率（×24 到日值，相对容差 1e-8）。

### 4.3 ADM1（`adm1.rs`）
- pH 抑制改为 QSDsan/IWA Hill 式；pH 求解采用 QSDsan 精确单位换算常数。
- Henry 常数按 QSDsan 的 mol/L/bar × COD/C 换算基准修正为 `0.012479532 / 0.08959664 / 0.4203745`，并实现 Van't Hoff 温度修正（dH = -4180 / -14240 / -19410 J/mol）。
- 数值稳定性：生物过程 0..19 显式积分 + H2/CH4/IC 液气传质与气相外排解析隐式算子分裂（含 `pipe_resistance=5e4 m3/d/bar`、`external_pressure=1.013 bar`），避免高 Henry 下显式积分 pH 崩塌。
- QSDsan oracle 测试锁定初始状态 pH 8.34408、22 个过程速率（含气体转移）；10 天 CSTR 测试 pH、甲烷/CO2 分率、乙酸盐与 COD/N 账闭合。
- `Adm1Config.legacy_gas_transfer` 仅作 BSM2 随仓参考夹具兼容开关：BSM2 全厂基准用旧气相传质约定 + 旧 kh 常数复现 `bsm2-python 0.0.19` y_eff 门限（17/17 行通过，S_NO 12.21 vs 9.19 在 rtol 0.3/atol 1 内）；AquaPilot 默认路径仍为 QSDsan 修正模型。

### 4.4 下游闭环修正与验收
- ASM2d 修正后默认 A2O 基线曝气负荷由 <36000 升到约 42967；默认 `DEFAULT_AERATION_CAP` 调整为 48000（= 3×2000 m3 好氧池 × 8 h^-1 满 KLa 容量），OpenAPI 与控制台默认值同步 48000（gzip 内嵌 HTML 重新生成）。
- MPC：气量接近上限（≥85%）时改用节能权重；DO 控制步长 0.5→0.10 mg/L、出水目标留 20% 裕量，保证修正后的强 TP 非线性下有可验证的候选；24 周期 local-policy 测试确认至少生成 1 个全厂/情景验证通过的 MPC 候选（本轮更便宜的本地 WAS 步在代理成本上胜出，因此不硬性要求 MPC 被执行）。
- 现场写入通信故障集成测试按单命令首写失败语义断言 `failed_hold` + dead-man safe hold（多命令回滚由 `field.rs` 单测覆盖）。
- 验收：`cargo fmt --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked` 全绿（cli 3 / engine 8 / model 61 / service 245 / worker 1 = 318 tests）；`web/build.py --check` PASS。

### 4.5 本轮未做 / 下一轮
- EXPOsan BSM2 全厂装配逐行对照（BSM2 组装、控制、评价函数），WaterTAP、wwtmodels/BSM、BSM2-Python 全厂、Batch 2–6。
- ADM1 按菌群衰减常数拆分（P1 #7）与 ADM1 化学计量参数化（P1 #8）、ASM1 S_N2（P2 #9）。

## 5. v0.2.40 补齐 QSDsan P1 剩余参数化能力

- **ADM1 分菌群衰减常数**：`Adm1Params` 由单一 `k_dec` 拆为 `b_su/b_aa/b_fa/b_c4/b_pro/b_ac/b_h2`（默认均 0.02，与 QSDsan 一致），`reaction_rates` 的 7 个 decay 过程分别使用对应常数；`adm1-tutorial.json`、`adm1-sludge-line.json` 夹具同步字段；新增独立衰减常数测试。
- **ADM1 化学计量参数化**：新增 `Adm1StoichParams`（31 个 QSDsan `_stoichio_params` 同名字段 + `n_xc/n_i/n_aa/n_bm/c_xc/c_i/c_aa/c_bm` 元素含量），`Adm1StoichParams::matrix()` 生成 22×24 矩阵，S_IN/S_IC 的 `?` 项由精确 N/C 元素守恒求解，不再依赖硬编码矩阵；`simulate_adm1` 每个模拟只构建一次矩阵并贯穿正常/legacy 气相传质路径。新增测试：默认矩阵与旧 `ADM1_STOICH` 常数一致（1e-9）；非默认参数矩阵与 QSDsan 1.5.5 oracle 的 11 个 S_IC/S_IN 值一致（1e-9）；默认/非默认矩阵 COD 守恒闭合。
- **ASM2d S_ALK 参数化**：`alk_from_charge` 已由电荷守恒从参数化 N/P/S_A/PP 计量推导（v0.2.39 已落地，本轮核对无硬编码残留）。
- 验收：`cargo fmt --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked` **320 passed**（cli 3 / engine 8 / model 63 / service 245 / worker 1）。
- QSDsan 剩余仅 P2 记录项：ASM1 S_N2 状态（我们有气相反硝化 N 账本等价能力）、正性保护 cap（我们保留显式保护并已文档化）；能力覆盖矩阵见 `docs/reference/README.md`。


## v0.2.48 P2 收口（B1-Q1/Q2/Q3）

- **ASM1 `S_N2`**：QSDsan `create_asm1_cmps` 的 14 组分中 `S_N2` 用于闭合氮质量平衡；本产品新增 `Asm1Rates.s_n2`（=阴氧生长脱硝氮 `nitrate_removed`，对应 `7/20*(1-Y_H)/Y_H*rho_anox`）、`values_14()`、`Asm1State14` 与 `sn2_rate()`。原有 13 组分向量/BSM1 门控保持不变。
- **`AnaerobicCSTR` 变体**：逐项对照 QSDsan `_anaerobic_reactor.py` 落地 config 开关：
  - `fixed_headspace_pressure` + `headspace_pressure_bar`：按理想气体由产气速率计算 `q_gas`（QSDsan `f_q_gas_fixed_P_headspace`）；
  - `include_water_vapor`：总压含 Antoine 饱和水蒸气压，干气压 = 总压 - 水蒸气分压（QSDsan `p_vapor`）；
  - `retained_components` + `retained_fraction`：出水项乘 `(1-f_retn)`（QSDsan `_f_retain`/`fraction_retain`）；
  - `ph_ctrl`：动力学与气液传质固定 pH（QSDsan `pH_ctrl`）；
  - `algebraic_h2`：每步解 S_h2 的流+生物零点并冻结其生物导数（QSDsan Newton 求解的 Rust 二分实现）。
  - 默认全部关闭，原 ADM1 教程与 BSM2 结果不变。
- **统一过程模型接口**：新增 `process_model::ProcessModel`（`id`/`component_ids`/`rates`），`Asm1Process`（14 组分含 S_N2）、`Asm2dProcess`（18 状态）、`Adm1Process`（液+气状态）通过 trait 调用并与直接速率函数逐值一致；不引入 Python/Pyomo。
